use assert_cmd::Command;

#[test]
fn silent_without_aws_profile() {
    Command::cargo_bin("dotrig")
        .unwrap()
        .args(["aws", "context"])
        .env_remove("AWS_PROFILE")
        .assert()
        .success()
        .stdout("");
}

#[test]
fn silent_with_empty_aws_profile() {
    Command::cargo_bin("dotrig")
        .unwrap()
        .args(["aws", "context"])
        .env("AWS_PROFILE", "")
        .assert()
        .success()
        .stdout("");
}

#[test]
fn names_profile_and_agent() {
    Command::cargo_bin("dotrig")
        .unwrap()
        .args(["aws", "context"])
        .env("AWS_PROFILE", "data-prod")
        .env("AGENT_NAME", "Codex")
        .assert()
        .success()
        .stdout(predicates::str::starts_with(
            "AWS session context: this Codex session is authenticated for AWS profile \"data-prod\"",
        ))
        .stdout(predicates::str::contains("without `--profile`"));
}

#[test]
fn agent_defaults_to_claude() {
    Command::cargo_bin("dotrig")
        .unwrap()
        .args(["aws", "context"])
        .env("AWS_PROFILE", "p")
        .env_remove("AGENT_NAME")
        .assert()
        .success()
        .stdout(predicates::str::contains("this Claude session"));
}
