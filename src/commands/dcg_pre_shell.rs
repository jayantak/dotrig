//! Port of dcg-pre-shell.py: bridge a Bash command through the `dcg` policy
//! engine for Codex/Cursor PreToolUse. Default-allow on any failure, including
//! an engine that runs past `DCG_TIMEOUT_MS` (default 30s). Output
//! shape (key order, `json.dumps` spacing, no trailing newline) is frozen.
use serde_json::Value;
use std::io::{Read, Write};
use std::process::{Command, Stdio};
use std::time::{Duration, Instant};

/// How long `$DCG_BIN` may run before the hook gives up and allows, so a hung
/// policy engine can't stall every shell command. `DCG_TIMEOUT_MS` overrides.
const DEFAULT_TIMEOUT_MS: u64 = 30_000;

fn timeout() -> Duration {
    let ms = std::env::var("DCG_TIMEOUT_MS")
        .ok()
        .and_then(|v| v.trim().parse::<u64>().ok())
        .filter(|ms| *ms > 0)
        .unwrap_or(DEFAULT_TIMEOUT_MS);
    Duration::from_millis(ms)
}

/// Feed `input` to the spawned child and collect its stdout, killing it if it
/// runs past `limit`. `None` on any failure or timeout.
fn run_with_timeout(
    mut child: std::process::Child,
    input: &[u8],
    limit: Duration,
) -> Option<Vec<u8>> {
    if let Some(mut stdin) = child.stdin.take() {
        let _ = stdin.write_all(input);
    } // stdin dropped here: the child sees EOF
    let mut stdout = child.stdout.take()?;
    let reader = std::thread::spawn(move || {
        let mut buf = Vec::new();
        let _ = stdout.read_to_end(&mut buf);
        buf
    });
    // Drain stderr too, so a chatty engine can't block on a full pipe.
    if let Some(mut stderr) = child.stderr.take() {
        std::thread::spawn(move || {
            let _ = std::io::copy(&mut stderr, &mut std::io::sink());
        });
    }
    let deadline = Instant::now() + limit;
    loop {
        match child.try_wait() {
            Ok(Some(_)) => break,
            Ok(None) if Instant::now() < deadline => {
                std::thread::sleep(Duration::from_millis(5));
            }
            _ => {
                let _ = child.kill();
                let _ = child.wait();
                return None;
            }
        }
    }
    reader.join().ok()
}

const ALLOW: &str = r#"{"permission": "allow", "continue": true, "userMessage": "", "agentMessage": "", "user_message": "", "agent_message": ""}"#;

fn deny(reason: &str) {
    let r = serde_json::to_string(reason).unwrap(); // quoted + escaped
    print!(
        "{{\"permission\": \"deny\", \"continue\": false, \"userMessage\": {r}, \"agentMessage\": {r}, \"user_message\": {r}, \"agent_message\": {r}, \"hookSpecificOutput\": {{\"hookEventName\": \"PreToolUse\", \"permissionDecision\": \"deny\", \"permissionDecisionReason\": {r}}}}}"
    );
}

fn allow() {
    print!("{ALLOW}");
}

pub fn run() -> i32 {
    let mut raw = String::new();
    let _ = std::io::stdin().read_to_string(&mut raw);
    let payload: Value = match serde_json::from_str(&raw) {
        Ok(v) => v,
        Err(_) => {
            allow();
            return crate::exit::OK;
        }
    };
    let command = payload.get("command").and_then(Value::as_str).unwrap_or("");
    if let Some(cwd) = payload.get("cwd").and_then(Value::as_str) {
        if !cwd.is_empty() {
            let _ = std::env::set_current_dir(cwd);
        }
    }
    if command.is_empty() {
        allow();
        return crate::exit::OK;
    }

    let dcg_bin = std::env::var("DCG_BIN").unwrap_or_else(|_| "dcg".to_string());
    let hook_input =
        serde_json::json!({"tool_name": "Bash", "tool_input": {"command": command}}).to_string();
    let child = Command::new(&dcg_bin)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn();
    let child = match child {
        Ok(c) => c,
        Err(_) => {
            allow();
            return crate::exit::OK;
        }
    };
    let Some(out) = run_with_timeout(child, hook_input.as_bytes(), timeout()) else {
        allow();
        return crate::exit::OK;
    };
    let stdout = String::from_utf8_lossy(&out);
    let stdout = stdout.trim();
    if stdout.is_empty() {
        allow();
        return crate::exit::OK;
    }
    let dcg_out: Value = match serde_json::from_str(stdout) {
        Ok(v) => v,
        Err(_) => {
            allow();
            return crate::exit::OK;
        }
    };
    let hso = dcg_out.get("hookSpecificOutput");
    let decision = hso
        .and_then(|h| h.get("permissionDecision"))
        .and_then(Value::as_str);
    let reason = hso
        .and_then(|h| h.get("permissionDecisionReason"))
        .and_then(Value::as_str)
        .unwrap_or("Blocked by dcg");
    if decision == Some("deny") {
        deny(reason);
    } else {
        allow();
    }
    crate::exit::OK
}
