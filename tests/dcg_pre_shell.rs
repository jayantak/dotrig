use assert_cmd::Command;
use std::fs;
use std::path::PathBuf;

const ALLOW: &str = r#"{"permission": "allow", "continue": true, "userMessage": "", "agentMessage": "", "user_message": "", "agent_message": ""}"#;

/// Write a fake `dcg` into a temp dir and return its path (for DCG_BIN).
/// `body` is the bash after the shebang.
fn fake_dcg(name: &str, body: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(format!("dotrig-dcg-{name}"));
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    let bin = dir.join("dcg");
    fs::write(
        &bin,
        format!("#!/usr/bin/env bash\ncat >/dev/null\n{body}\n"),
    )
    .unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&bin, fs::Permissions::from_mode(0o755)).unwrap();
    }
    bin
}

#[test]
fn bad_stdin_allows() {
    Command::cargo_bin("dotrig")
        .unwrap()
        .args(["agent", "hook", "dcg-pre-shell"])
        .write_stdin("not json")
        .assert()
        .success()
        .stdout(ALLOW);
}

#[test]
fn no_command_allows() {
    Command::cargo_bin("dotrig")
        .unwrap()
        .args(["agent", "hook", "dcg-pre-shell"])
        .write_stdin(r#"{"cwd":""}"#)
        .assert()
        .success()
        .stdout(ALLOW);
}

#[test]
fn dcg_deny_denies() {
    let bin = fake_dcg(
        "deny",
        r#"printf '%s' '{"hookSpecificOutput":{"permissionDecision":"deny","permissionDecisionReason":"nope"}}'"#,
    );
    let expected = r#"{"permission": "deny", "continue": false, "userMessage": "nope", "agentMessage": "nope", "user_message": "nope", "agent_message": "nope", "hookSpecificOutput": {"hookEventName": "PreToolUse", "permissionDecision": "deny", "permissionDecisionReason": "nope"}}"#;
    Command::cargo_bin("dotrig")
        .unwrap()
        .args(["agent", "hook", "dcg-pre-shell"])
        .env("DCG_BIN", &bin)
        .write_stdin(r#"{"command":"rm -rf /","cwd":""}"#)
        .assert()
        .success()
        .stdout(expected);
}

#[test]
fn dcg_allow_allows() {
    let bin = fake_dcg(
        "allow",
        r#"printf '%s' '{"hookSpecificOutput":{"permissionDecision":"allow"}}'"#,
    );
    Command::cargo_bin("dotrig")
        .unwrap()
        .args(["agent", "hook", "dcg-pre-shell"])
        .env("DCG_BIN", &bin)
        .write_stdin(r#"{"command":"ls","cwd":""}"#)
        .assert()
        .success()
        .stdout(ALLOW);
}
