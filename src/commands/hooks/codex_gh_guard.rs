//! Port of codex-gh-guard (Codex PreToolUse): Codex can't rewrite input, so
//! deny bare `gh` and instruct the agent to rerun guarded.
use super::{contains_bare_gh, is_guarded_gh, read_stdin, tool_input_command};
use serde_json::json;

const REASON: &str = "Run GitHub CLI as `env -u GITHUB_TOKEN -u GH_TOKEN gh ...` so gh uses keyring auth instead of the shell PAT.";

pub fn run() -> i32 {
    let raw = read_stdin();
    let cmd = tool_input_command(&raw);
    if cmd.is_empty() {
        return crate::exit::OK; // original: exit 0, no output
    }
    if contains_bare_gh(&cmd) && !is_guarded_gh(&cmd) {
        let out = json!({
            "hookSpecificOutput": {
                "hookEventName": "PreToolUse",
                "permissionDecision": "deny",
                "permissionDecisionReason": REASON
            }
        });
        println!("{}", serde_json::to_string_pretty(&out).unwrap());
    }
    crate::exit::OK
}
