use assert_cmd::Command;

fn input(dir: &str) -> String {
    format!(
        r#"{{"model":{{"display_name":"Sonnet 4.6","id":"claude-sonnet-4-6"}},"workspace":{{"current_dir":"{dir}"}}}}"#
    )
}

/// Minimal deterministic case: non-git dir, PR+ctx disabled, no aws/sst → just model + dir.
#[test]
fn minimal_model_and_dir() {
    let dir = std::env::temp_dir().join("dotrig-sl-nogit");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let d = dir.to_str().unwrap();
    let expected = format!("\u{1b}[2mSonnet 4.6\u{1b}[0m {d}");
    Command::cargo_bin("dotrig")
        .unwrap()
        .args(["agent", "statusline"])
        .env("CLAUDE_STATUSLINE_NO_PR", "1")
        .env("CLAUDE_STATUSLINE_NO_CTX", "1")
        .env_remove("AWS_PROFILE_PRETTY")
        .env_remove("SST_STAGE")
        .write_stdin(input(d))
        .assert()
        .success()
        .stdout(expected);
}

#[test]
fn aws_and_sst_segments() {
    let dir = std::env::temp_dir().join("dotrig-sl-aws");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let d = dir.to_str().unwrap();
    // aws: yellow(33) "aws:prod 12m" ; sst dim "sst:mystage"
    let expected = format!(
        "\u{1b}[2mSonnet 4.6\u{1b}[0m {d} \u{1b}[33maws:prod 12m\u{1b}[0m \u{1b}[2msst:mystage\u{1b}[0m"
    );
    Command::cargo_bin("dotrig")
        .unwrap()
        .args(["agent", "statusline"])
        .env("CLAUDE_STATUSLINE_NO_PR", "1")
        .env("CLAUDE_STATUSLINE_NO_CTX", "1")
        .env("AWS_PROFILE_PRETTY", "prod")
        .env("AWS_PROMPT_EXPIRY", "12m")
        .env("SST_STAGE", "mystage")
        .env("USER", "someoneelse")
        .write_stdin(input(d))
        .assert()
        .success()
        .stdout(expected);
}

#[test]
fn git_segment_in_repo() {
    let dir = std::env::temp_dir().join("dotrig-sl-git");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    for args in [
        ["init", "-q", "-b", "main"].as_slice(),
        ["config", "user.email", "t@t"].as_slice(),
        ["config", "user.name", "t"].as_slice(),
    ] {
        std::process::Command::new("git")
            .args(args)
            .current_dir(&dir)
            .status()
            .unwrap();
    }
    std::fs::write(dir.join("f"), "x").unwrap();
    std::process::Command::new("git")
        .args(["add", "-A"])
        .current_dir(&dir)
        .status()
        .unwrap();
    std::process::Command::new("git")
        .args(["commit", "-qm", "i"])
        .current_dir(&dir)
        .status()
        .unwrap();
    let d = dir.to_str().unwrap();
    Command::cargo_bin("dotrig")
        .unwrap()
        .args(["agent", "statusline"])
        .env("CLAUDE_STATUSLINE_NO_PR", "1")
        .env("CLAUDE_STATUSLINE_NO_CTX", "1")
        .env_remove("AWS_PROFILE_PRETTY")
        .env_remove("SST_STAGE")
        .write_stdin(input(d))
        .assert()
        .success()
        .stdout(predicates::str::contains("(main)"));
}

#[test]
fn ctx_segment_from_transcript() {
    let dir = std::env::temp_dir().join("dotrig-sl-ctx");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let transcript = dir.join("t.jsonl");
    std::fs::write(
        &transcript,
        concat!(
            r#"{"type":"assistant","message":{"usage":{"input_tokens":1,"cache_read_input_tokens":9000}}}"#,
            "\n",
            r#"{"type":"assistant","message":{"usage":{"input_tokens":2000,"cache_creation_input_tokens":1000,"cache_read_input_tokens":42000}}}"#,
            "\n",
            r#"{"type":"user","message":{"content":"next"}}"#,
            "\n"
        ),
    )
    .unwrap();
    let d = dir.to_str().unwrap();
    let payload = format!(
        r#"{{"model":{{"display_name":"Sonnet 4.6","id":"claude-sonnet-4-6"}},"workspace":{{"current_dir":"{d}"}},"transcript_path":"{}"}}"#,
        transcript.to_str().unwrap()
    );
    let expected = format!("\u{1b}[2mSonnet 4.6\u{1b}[0m \u{1b}[39mctx:45k/200k\u{1b}[0m {d}");
    Command::cargo_bin("dotrig")
        .unwrap()
        .args(["agent", "statusline"])
        .env("CLAUDE_STATUSLINE_NO_PR", "1")
        .env_remove("CLAUDE_STATUSLINE_NO_CTX")
        .env_remove("AWS_PROFILE_PRETTY")
        .env_remove("SST_STAGE")
        .write_stdin(payload)
        .assert()
        .success()
        .stdout(expected);
}

fn git_in(dir: &std::path::Path, args: &[&str]) {
    let ok = std::process::Command::new("git")
        .args(args)
        .current_dir(dir)
        .status()
        .unwrap()
        .success();
    assert!(ok, "git {args:?}");
}

fn statusline_in(d: &str) -> String {
    let out = Command::cargo_bin("dotrig")
        .unwrap()
        .args(["agent", "statusline"])
        .env("CLAUDE_STATUSLINE_NO_PR", "1")
        .env("CLAUDE_STATUSLINE_NO_CTX", "1")
        .env_remove("AWS_PROFILE_PRETTY")
        .env_remove("SST_STAGE")
        .write_stdin(input(d))
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    String::from_utf8(out).unwrap()
}

#[test]
fn fresh_repo_without_commits_is_not_dirty() {
    let dir = std::env::temp_dir().join("dotrig-sl-unborn");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git_in(&dir, &["init", "-q", "-b", "main"]);
    let out = statusline_in(dir.to_str().unwrap());
    assert!(out.ends_with(" (main)"), "{out:?}");
}

#[test]
fn modified_tracked_file_marks_dirty() {
    let dir = std::env::temp_dir().join("dotrig-sl-dirty");
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    git_in(&dir, &["init", "-q", "-b", "main"]);
    git_in(&dir, &["config", "user.email", "t@t"]);
    git_in(&dir, &["config", "user.name", "t"]);
    std::fs::write(dir.join("f"), "x").unwrap();
    git_in(&dir, &["add", "-A"]);
    git_in(&dir, &["commit", "-qm", "i"]);
    std::fs::write(dir.join("f"), "y").unwrap();
    let out = statusline_in(dir.to_str().unwrap());
    assert!(out.ends_with(" (main*)"), "{out:?}");
}
