use assert_cmd::Command;
use serde_json::{json, Value};

fn run_hook(hook: &str, cmd: &str) -> String {
    let input = json!({ "tool_name": "Bash", "tool_input": { "command": cmd } }).to_string();
    let out = Command::cargo_bin("dotrig")
        .unwrap()
        .args(["agent", "hook", hook])
        .write_stdin(input)
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    String::from_utf8(out).unwrap()
}

fn rewritten(cmd: &str) -> Option<String> {
    let v: Value = serde_json::from_str(&run_hook("gh-strip-token", cmd)).unwrap();
    v.pointer("/hookSpecificOutput/updatedInput/command")
        .and_then(Value::as_str)
        .map(str::to_owned)
}

fn codex_denies(cmd: &str) -> bool {
    let out = run_hook("codex-gh-guard", cmd);
    if out.trim().is_empty() {
        return false;
    }
    let v: Value = serde_json::from_str(&out).unwrap();
    v.pointer("/hookSpecificOutput/permissionDecision") == Some(&json!("deny"))
}

#[test]
fn strip_token_rewrites_simple_command() {
    assert_eq!(
        rewritten("gh pr list").as_deref(),
        Some("env -u GITHUB_TOKEN -u GH_TOKEN gh pr list")
    );
}

#[test]
fn strip_token_no_gh_prints_empty_object() {
    let out = run_hook("gh-strip-token", "ls -la");
    assert_eq!(out, "{}\n");
}

#[test]
fn strip_token_rewrites_every_line_of_a_multiline_command() {
    assert_eq!(
        rewritten("cd repo\ngh pr view\n  gh pr checks").as_deref(),
        Some(
            "cd repo\nenv -u GITHUB_TOKEN -u GH_TOKEN gh pr view\n  env -u GITHUB_TOKEN -u GH_TOKEN gh pr checks"
        )
    );
}

#[test]
fn strip_token_rewrites_command_substitution_and_pipes() {
    assert_eq!(
        rewritten("n=$(gh pr view --json number) && echo $n | gh api -").as_deref(),
        Some(
            "n=$(env -u GITHUB_TOKEN -u GH_TOKEN gh pr view --json number) && echo $n | env -u GITHUB_TOKEN -u GH_TOKEN gh api -"
        )
    );
}

#[test]
fn strip_token_keeps_tab_after_gh() {
    assert_eq!(
        rewritten("gh\tpr list").as_deref(),
        Some("env -u GITHUB_TOKEN -u GH_TOKEN gh\tpr list")
    );
}

#[test]
fn strip_token_leaves_guarded_command_alone() {
    let out = run_hook(
        "gh-strip-token",
        "env -u GITHUB_TOKEN -u GH_TOKEN gh pr list",
    );
    assert_eq!(out, "{}\n");
}

#[test]
fn codex_guard_denies_bare_gh() {
    assert!(codex_denies("gh pr list"));
}

#[test]
fn codex_guard_allows_guarded_gh() {
    assert!(!codex_denies("env -u GITHUB_TOKEN -u GH_TOKEN gh pr list"));
}

#[test]
fn codex_guard_denies_bare_gh_on_second_line() {
    assert!(codex_denies("cd repo\ngh pr view"));
}

#[test]
fn codex_guard_denies_when_only_some_runs_are_guarded() {
    assert!(codex_denies(
        "env -u GITHUB_TOKEN -u GH_TOKEN gh pr list; gh issue list"
    ));
}

#[test]
fn codex_guard_empty_command_is_silent() {
    Command::cargo_bin("dotrig")
        .unwrap()
        .args(["agent", "hook", "codex-gh-guard"])
        .write_stdin("{}")
        .assert()
        .success()
        .stdout("");
}
