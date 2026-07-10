//! Port of dcg-pre-shell.py: bridge a Bash command through the `dcg` policy
//! engine for Codex/Cursor PreToolUse. Default-allow on any failure. Output
//! shape (key order, `json.dumps` spacing, no trailing newline) is frozen.
use serde_json::Value;
use std::io::{Read, Write};
use std::process::{Command, Stdio};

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
    let mut child = match child {
        Ok(c) => c,
        Err(_) => {
            allow();
            return crate::exit::OK;
        }
    };
    if let Some(stdin) = child.stdin.as_mut() {
        let _ = stdin.write_all(hook_input.as_bytes());
    }
    let out = match child.wait_with_output() {
        Ok(o) => o,
        Err(_) => {
            allow();
            return crate::exit::OK;
        }
    };
    let stdout = String::from_utf8_lossy(&out.stdout);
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
