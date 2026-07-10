//! Port of gh-strip-token (Claude PreToolUse): rewrite bare `gh` to
//! `env -u GITHUB_TOKEN -u GH_TOKEN gh` so gh uses keyring auth.
use super::{contains_bare_gh, read_stdin, tool_input_command};
use serde_json::json;

pub fn run() -> i32 {
    let raw = read_stdin();
    let cmd = tool_input_command(&raw);
    if cmd.is_empty() || !contains_bare_gh(&cmd) {
        println!("{}", serde_json::to_string_pretty(&json!({})).unwrap());
        return crate::exit::OK;
    }
    // sed -E 's/(^|[|;&]+[[:space:]]*)gh /\1env -u GITHUB_TOKEN -u GH_TOKEN gh /g'
    let re = regex::Regex::new(r"(^|[|;&]+[[:space:]]*)gh ").unwrap();
    let rewritten = re.replace_all(&cmd, "${1}env -u GITHUB_TOKEN -u GH_TOKEN gh ");
    let out = json!({
        "hookSpecificOutput": {
            "hookEventName": "PreToolUse",
            "updatedInput": { "command": rewritten }
        }
    });
    println!("{}", serde_json::to_string_pretty(&out).unwrap());
    crate::exit::OK
}
