//! Port of aws-use-sso: refresh per-profile AWS SSO creds and print the creds
//! file path on stdout (caller sources it). Status → stderr.
//!
//! Vendored from https://github.com/jordangarrison/aws-use-sso (MIT) and
//! extended locally; behavior preserved.
use chrono::{DateTime, Utc};
use std::path::PathBuf;
use std::process::Command;

fn home() -> PathBuf {
    PathBuf::from(std::env::var("HOME").unwrap_or_default())
}

/// Resolve the `BROWSER` to hand `aws sso login`, which opens the auth URL via
/// Python's `webbrowser` (honoring `$BROWSER`). Returns `None` to leave the
/// environment untouched and let the AWS CLI use its own default handler.
///
/// Precedence:
///   1. An explicit non-empty `$BROWSER` always wins, e.g.
///      `BROWSER='open -na "Google Chrome" --args --profile-directory="Profile 1" %s'`.
///   2. Otherwise `None` — leave `BROWSER` unset so the URL opens in the macOS
///      default browser (the AWS CLI also prints the URL as a fallback).
fn resolve_browser() -> Option<String> {
    resolve_browser_with(std::env::var("BROWSER").ok())
}

/// Pure precedence logic for [`resolve_browser`], split out for testing.
fn resolve_browser_with(explicit: Option<String>) -> Option<String> {
    explicit.filter(|v| !v.is_empty())
}

/// True if `file` holds AWS_CREDENTIAL_EXPIRATION more than 5 minutes out.
fn creds_valid(file: &PathBuf) -> bool {
    let Ok(text) = std::fs::read_to_string(file) else {
        return false;
    };
    let Some(line) = text
        .lines()
        .find(|l| l.starts_with("export AWS_CREDENTIAL_EXPIRATION="))
    else {
        return false;
    };
    let raw = line
        .split_once('=')
        .map(|x| x.1)
        .unwrap_or("")
        .trim()
        .trim_matches('"');
    if raw.is_empty() {
        return false;
    }
    let Ok(exp) = DateTime::parse_from_rfc3339(raw) else {
        return false;
    };
    let exp_utc = exp.with_timezone(&Utc);
    (exp_utc - Utc::now()).num_seconds() > 300
}

fn export(profile: &str, creds: &PathBuf, legacy: &PathBuf) -> bool {
    let out = Command::new("aws")
        .args([
            "configure",
            "export-credentials",
            "--profile",
            profile,
            "--format",
            "env",
        ])
        .output();
    match out {
        Ok(o) if o.status.success() => {
            if std::fs::write(creds, &o.stdout).is_err() {
                return false;
            }
            let _ = std::fs::copy(creds, legacy);
            true
        }
        _ => false,
    }
}

pub fn run(profile: Option<String>) -> i32 {
    let Some(profile) = profile.filter(|p| !p.is_empty()) else {
        eprintln!("Usage: aws-use-sso <profile-name>");
        return crate::exit::ERR;
    };
    let creds = home().join(".aws").join(format!("sso-creds-{profile}.sh"));
    let legacy = home().join(".aws").join("sso-creds.sh");

    if creds_valid(&creds) {
        println!("{}", creds.display());
        return crate::exit::OK;
    }
    if export(&profile, &creds, &legacy) {
        println!("{}", creds.display());
        return crate::exit::OK;
    }
    eprintln!("🔐 Logging into SSO for profile: {profile}...");
    let mut login = Command::new("aws");
    login.args(["sso", "login", "--profile", &profile]);
    if let Some(browser) = resolve_browser() {
        login.env("BROWSER", browser);
    }
    let login = login.status();
    if login.map(|s| !s.success()).unwrap_or(true) {
        eprintln!("aws-use-sso: `aws sso login` failed for {profile}");
        return crate::exit::EXTERNAL;
    }
    if !export(&profile, &creds, &legacy) {
        eprintln!("aws-use-sso: export-credentials failed after login");
        return crate::exit::EXTERNAL;
    }
    eprintln!("✅ Credentials exported to {}", creds.display());
    println!("{}", creds.display());
    crate::exit::OK
}

#[cfg(test)]
mod tests {
    use super::resolve_browser_with;

    #[test]
    fn explicit_browser_wins() {
        let explicit = Some("open -na Firefox %s".to_string());
        assert_eq!(
            resolve_browser_with(explicit.clone()),
            explicit,
            "an explicit BROWSER should be passed through unchanged"
        );
    }

    #[test]
    fn empty_browser_is_ignored() {
        assert_eq!(
            resolve_browser_with(Some(String::new())),
            None,
            "an empty BROWSER should fall through to the macOS default"
        );
    }

    #[test]
    fn no_browser_leaves_env_unset() {
        assert_eq!(
            resolve_browser_with(None),
            None,
            "with no BROWSER set, leave it unset so the URL opens in the macOS default browser"
        );
    }
}
