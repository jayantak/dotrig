use assert_cmd::Command;
use predicates::prelude::PredicateBooleanExt;
use std::fs;
use std::path::{Path, PathBuf};

fn git(dir: &Path, args: &[&str]) -> String {
    let o = std::process::Command::new("git")
        .args(args)
        .current_dir(dir)
        .output()
        .unwrap();
    assert!(o.status.success(), "git {args:?} failed");
    String::from_utf8(o.stdout).unwrap()
}

/// A fresh git repo with one commit, standing in for the chezmoi source repo.
fn source_repo(name: &str) -> PathBuf {
    let dir = std::env::temp_dir().join(name);
    let _ = fs::remove_dir_all(&dir);
    fs::create_dir_all(&dir).unwrap();
    git(&dir, &["init", "-q", "-b", "main"]);
    git(&dir, &["config", "user.email", "t@t"]);
    git(&dir, &["config", "user.name", "t"]);
    fs::write(dir.join("a"), "1").unwrap();
    git(&dir, &["add", "-A"]);
    git(&dir, &["commit", "-qm", "init"]);
    dir
}

fn commits(dir: &Path) -> usize {
    git(dir, &["rev-list", "--count", "HEAD"])
        .trim()
        .parse()
        .unwrap()
}

#[test]
fn clean_tree_is_a_noop() {
    let dir = source_repo("dotrig-commit-clean");
    Command::cargo_bin("dotrig")
        .unwrap()
        .args(["dots", "commit", "--no-push"])
        .env("RIG_SOURCE_PATH", &dir)
        .assert()
        .success()
        .stdout(predicates::str::contains("no changes to commit"));
    assert_eq!(commits(&dir), 1);
}

#[test]
fn dry_run_on_clean_tree_says_nothing_to_commit() {
    let dir = source_repo("dotrig-commit-dry-clean");
    Command::cargo_bin("dotrig")
        .unwrap()
        .args(["dots", "commit", "--dry-run"])
        .env("RIG_SOURCE_PATH", &dir)
        .assert()
        .success()
        .stdout(predicates::str::contains("no changes to commit"))
        .stdout(predicates::str::contains("would commit").not());
}

#[test]
fn dry_run_with_changes_does_not_mutate() {
    let dir = source_repo("dotrig-commit-dry-dirty");
    fs::write(dir.join("b"), "2").unwrap();
    Command::cargo_bin("dotrig")
        .unwrap()
        .args(["dots", "commit", "tweak", "--dry-run"])
        .env("RIG_SOURCE_PATH", &dir)
        .assert()
        .success()
        .stdout(predicates::str::contains(
            "would commit with message \"agents: tweak\"",
        ))
        .stdout(predicates::str::contains("would push"));
    assert_eq!(commits(&dir), 1);
    assert_eq!(git(&dir, &["diff", "--cached", "--name-only"]), "");
}

#[test]
fn commits_without_push() {
    let dir = source_repo("dotrig-commit-real");
    fs::write(dir.join("b"), "2").unwrap();
    Command::cargo_bin("dotrig")
        .unwrap()
        .args(["dots", "commit", "add b", "--no-push"])
        .env("RIG_SOURCE_PATH", &dir)
        .assert()
        .success()
        .stdout(predicates::str::contains("committed (push skipped)"));
    assert_eq!(commits(&dir), 2);
    assert_eq!(
        git(&dir, &["log", "-1", "--format=%s"]).trim(),
        "agents: add b"
    );
}

#[test]
fn push_failure_is_external() {
    // No remote configured, so `git push` fails after a successful commit.
    let dir = source_repo("dotrig-commit-push-fail");
    fs::write(dir.join("b"), "2").unwrap();
    Command::cargo_bin("dotrig")
        .unwrap()
        .args(["dots", "commit"])
        .env("RIG_SOURCE_PATH", &dir)
        .assert()
        .code(4)
        .stderr(predicates::str::contains("git push failed"));
    assert_eq!(commits(&dir), 2);
}
