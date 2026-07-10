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

/// True if `cmd` contains a `gh ` invocation at start or after a `|`/`;`/`&`
/// run, matching the original grep `(^|[|;&]+[[:space:]]*)gh[[:space:]]`.
pub fn contains_bare_gh(cmd: &str) -> bool {
    use std::sync::OnceLock;
    static RE: OnceLock<regex::Regex> = OnceLock::new();
    RE.get_or_init(|| regex::Regex::new(r"(^|[|;&]+[[:space:]]*)gh[[:space:]]").unwrap())
        .is_match(cmd)
}

/// True if every `gh` run is already prefixed with the env-guard, matching the
/// original's second grep: `env -u (GITHUB_TOKEN|GH_TOKEN) [-u ...] gh`.
pub fn is_guarded_gh(cmd: &str) -> bool {
    use std::sync::OnceLock;
    static RE: OnceLock<regex::Regex> = OnceLock::new();
    RE.get_or_init(|| {
        regex::Regex::new(
            r"(^|[|;&]+[[:space:]]*)env[[:space:]]+(-u[[:space:]]+(GITHUB_TOKEN|GH_TOKEN)[[:space:]]+){1,2}gh[[:space:]]",
        )
        .unwrap()
    })
    .is_match(cmd)
}
