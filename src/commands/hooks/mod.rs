pub mod codex_gh_guard;
pub mod gh_strip_token;

use std::io::Read;

/// Read all of stdin (hook payloads are small, single JSON objects).
pub fn read_stdin() -> String {
    let mut buf = String::new();
    let _ = std::io::stdin().read_to_string(&mut buf);
    buf
}

/// Extract `.tool_input.command`, returning "" when absent — mirrors
/// `jq -r '.tool_input.command // ""'` plus the original's
/// `2>/dev/null || true` swallow of malformed input.
pub fn tool_input_command(raw: &str) -> String {
    serde_json::from_str::<serde_json::Value>(raw)
        .ok()
        .and_then(|v| {
            v.get("tool_input")?
                .get("command")?
                .as_str()
                .map(str::to_owned)
        })
        .unwrap_or_default()
}

/// Positions where a `gh` invocation starts a command: the start of any line
/// (after optional indentation), after a `|`/`;`/`&` run, or inside a `$(…)` or
/// backtick command substitution. The original shell hooks used line-based
/// `grep`/`sed`, so `^` anchored every line of a multi-line command; `(?m)`
/// keeps that, and the indentation and substitution forms close gaps an agent's
/// multi-line script (`if …; then\n  gh …`) or `$(gh …)` would slip through.
pub const GH_PREFIX: &str =
    r"(?m)(^[[:space:]]*|[|;&]+[[:space:]]*|\$\([[:space:]]*|`[[:space:]]*)";

/// True if `cmd` contains a bare `gh` invocation at any [`GH_PREFIX`]
/// position. A guarded `env -u GITHUB_TOKEN … gh` never matches, because
/// there `gh` follows the env arguments rather than a command boundary — so a
/// match always means at least one unguarded `gh` run.
pub fn contains_bare_gh(cmd: &str) -> bool {
    use std::sync::OnceLock;
    static RE: OnceLock<regex::Regex> = OnceLock::new();
    RE.get_or_init(|| regex::Regex::new(&format!("{GH_PREFIX}gh[[:space:]]")).unwrap())
        .is_match(cmd)
}

/// True if `cmd` contains at least one `gh` run already prefixed with the
/// env-guard (`env -u (GITHUB_TOKEN|GH_TOKEN) [-u …] gh`). Note this says
/// nothing about *other* `gh` runs in the same command: use
/// [`contains_bare_gh`] to decide whether anything is still unguarded.
pub fn is_guarded_gh(cmd: &str) -> bool {
    use std::sync::OnceLock;
    static RE: OnceLock<regex::Regex> = OnceLock::new();
    RE.get_or_init(|| {
        regex::Regex::new(&format!(
            r"{GH_PREFIX}env[[:space:]]+(-u[[:space:]]+(GITHUB_TOKEN|GH_TOKEN)[[:space:]]+){{1,2}}gh[[:space:]]"
        ))
        .unwrap()
    })
    .is_match(cmd)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bare_gh_at_start_and_after_separators() {
        assert!(contains_bare_gh("gh pr list"));
        assert!(contains_bare_gh("cd x && gh pr list"));
        assert!(contains_bare_gh("echo a | gh api -"));
        assert!(contains_bare_gh("true; gh repo view"));
    }

    #[test]
    fn bare_gh_on_a_later_line() {
        assert!(contains_bare_gh("cd repo\ngh pr view"));
        assert!(contains_bare_gh("if true; then\n  gh pr view\nfi"));
    }

    #[test]
    fn bare_gh_in_command_substitution() {
        assert!(contains_bare_gh("n=$(gh pr view --json number)"));
        assert!(contains_bare_gh("n=`gh pr view`"));
    }

    #[test]
    fn guarded_or_unrelated_is_not_bare() {
        assert!(!contains_bare_gh(
            "env -u GITHUB_TOKEN -u GH_TOKEN gh pr list"
        ));
        assert!(!contains_bare_gh("ghq get foo"));
        assert!(!contains_bare_gh("echo high"));
        assert!(!contains_bare_gh("gh"));
    }

    #[test]
    fn mixed_guarded_and_bare_still_has_bare() {
        let cmd = "env -u GITHUB_TOKEN gh pr list; gh issue list";
        assert!(is_guarded_gh(cmd));
        assert!(contains_bare_gh(cmd));
    }
}
