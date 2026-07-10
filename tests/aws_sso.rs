use assert_cmd::Command;
use std::fs;

#[test]
fn missing_profile_is_usage_error() {
    Command::cargo_bin("dotrig")
        .unwrap()
        .args(["aws", "sso"])
        .assert()
        .failure()
        .code(1)
        .stderr(predicates::str::contains(
            "Usage: dotrig aws sso <profile-name>",
        ));
}

#[test]
fn valid_creds_fast_path_prints_path_no_aws() {
    let home = std::env::temp_dir().join("dotrig-awssso-home");
    let _ = fs::remove_dir_all(&home);
    fs::create_dir_all(home.join(".aws")).unwrap();
    let creds = home.join(".aws/sso-creds-myprof.sh");
    // Far-future expiration so the fast path triggers; no `aws` binary is needed.
    fs::write(
        &creds,
        "export AWS_CREDENTIAL_EXPIRATION=\"2099-01-01T00:00:00+00:00\"\n",
    )
    .unwrap();
    Command::cargo_bin("dotrig")
        .unwrap()
        .args(["aws", "sso", "myprof"])
        .env("HOME", &home)
        // Empty PATH so any accidental `aws` lookup would fail loudly rather than hit the real CLI.
        .env("PATH", "")
        .assert()
        .success()
        .stdout(predicates::str::contains(creds.to_str().unwrap()));
}
