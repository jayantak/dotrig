use assert_cmd::Command;
use predicates::prelude::PredicateBooleanExt;
use std::fs;
use std::path::Path;

/// Build a fake $DEV_DIR with three repos across two owners.
fn fake_dev_dir(root: &Path) {
    for rel in [
        "github.com/example/widgets",
        "github.com/acme/frontend",
        "github.com/acme/backend",
    ] {
        let repo = root.join(rel);
        fs::create_dir_all(repo.join(".git")).unwrap();
    }
    // A non-repo directory that must be ignored.
    fs::create_dir_all(root.join("github.com/acme/not-a-repo")).unwrap();
}

fn fresh(name: &str) -> std::path::PathBuf {
    let tmp = std::env::temp_dir().join(name);
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();
    tmp
}

#[test]
fn where_prints_dev_dir() {
    let tmp = fresh("dotrig-repos-where");
    Command::cargo_bin("dotrig")
        .unwrap()
        .args(["repos", "where"])
        .env("DEV_DIR", &tmp)
        .assert()
        .success()
        .stdout(predicates::str::contains(tmp.to_string_lossy().to_string()));
}

#[test]
fn list_plain_shows_repos_not_plain_dirs() {
    let tmp = fresh("dotrig-repos-list");
    fake_dev_dir(&tmp);
    Command::cargo_bin("dotrig")
        .unwrap()
        .args(["repos", "list"])
        .env("DEV_DIR", &tmp)
        .assert()
        .success()
        .stdout(predicates::str::contains("github.com/example/widgets"))
        .stdout(predicates::str::contains("github.com/acme/frontend"))
        .stdout(predicates::str::contains("github.com/acme/backend"))
        .stdout(predicates::str::contains("not-a-repo").not());
}

#[test]
fn list_json_has_fields() {
    let tmp = fresh("dotrig-repos-list-json");
    fake_dev_dir(&tmp);
    Command::cargo_bin("dotrig")
        .unwrap()
        .args(["repos", "list", "--json"])
        .env("DEV_DIR", &tmp)
        .assert()
        .success()
        .stdout(predicates::str::contains("\"repo\": \"widgets\""))
        .stdout(predicates::str::contains("\"owner\": \"acme\""));
}

#[test]
fn path_resolves_unique_repo_name() {
    let tmp = fresh("dotrig-repos-path-unique");
    fake_dev_dir(&tmp);
    Command::cargo_bin("dotrig")
        .unwrap()
        .args(["repos", "path", "widgets"])
        .env("DEV_DIR", &tmp)
        .assert()
        .success()
        .stdout(predicates::str::contains("github.com/example/widgets"));
}

#[test]
fn path_resolves_owner_slash_repo() {
    let tmp = fresh("dotrig-repos-path-ownerrepo");
    fake_dev_dir(&tmp);
    Command::cargo_bin("dotrig")
        .unwrap()
        .args(["repos", "path", "acme/backend"])
        .env("DEV_DIR", &tmp)
        .assert()
        .success()
        .stdout(predicates::str::contains("github.com/acme/backend"));
}

#[test]
fn path_missing_errors() {
    let tmp = fresh("dotrig-repos-path-missing");
    fake_dev_dir(&tmp);
    Command::cargo_bin("dotrig")
        .unwrap()
        .args(["repos", "path", "nope"])
        .env("DEV_DIR", &tmp)
        .assert()
        .failure()
        .stderr(predicates::str::contains("no repo matches"));
}

#[test]
fn path_ambiguous_fuzzy_errors() {
    let tmp = fresh("dotrig-repos-path-ambig");
    fake_dev_dir(&tmp);
    // Fragment "ac" matches owner `acme` for both frontend and backend -> ambiguous.
    Command::cargo_bin("dotrig")
        .unwrap()
        .args(["repos", "path", "ac"])
        .env("DEV_DIR", &tmp)
        .assert()
        .failure()
        .stderr(predicates::str::contains("ambiguous"));
}

#[test]
fn clone_is_noop_when_already_present() {
    let tmp = fresh("dotrig-repos-clone-noop");
    // Pre-create the exact target so clone short-circuits without touching git/network.
    let target = tmp.join("github.com/example/widgets");
    fs::create_dir_all(target.join(".git")).unwrap();
    Command::cargo_bin("dotrig")
        .unwrap()
        .args(["repos", "clone", "https://github.com/example/widgets.git"])
        .env("DEV_DIR", &tmp)
        // Force zoxide lookup to a guaranteed-absent name so the best-effort
        // seed is exercised without depending on zoxide being installed.
        .env("PATH", "/nonexistent")
        .assert()
        .success()
        .stdout(predicates::str::contains("github.com/example/widgets"));
}

/// Run `repos clone <spec>` against a fake `git` that records its arguments.
fn clone_args(name: &str, spec: &str) -> String {
    use std::os::unix::fs::PermissionsExt;
    let tmp = fresh(name);
    let bin = tmp.join("bin");
    fs::create_dir_all(&bin).unwrap();
    let log = tmp.join("git.args");
    let git = bin.join("git");
    fs::write(
        &git,
        format!("#!/bin/sh\necho \"$@\" > '{}'\n", log.display()),
    )
    .unwrap();
    fs::set_permissions(&git, fs::Permissions::from_mode(0o755)).unwrap();
    Command::cargo_bin("dotrig")
        .unwrap()
        .args(["repos", "clone", spec])
        .env("DEV_DIR", tmp.join("dev"))
        .env("PATH", &bin)
        .assert()
        .success();
    fs::read_to_string(log).unwrap()
}

#[test]
fn clone_keeps_an_ssh_url() {
    let args = clone_args("dotrig-repos-clone-ssh", "git@github.com:acme/widgets");
    assert!(
        args.starts_with("clone git@github.com:acme/widgets "),
        "{args}"
    );
}

#[test]
fn clone_expands_shorthand_to_https() {
    let args = clone_args("dotrig-repos-clone-shorthand", "acme/widgets");
    assert!(
        args.starts_with("clone https://github.com/acme/widgets.git "),
        "{args}"
    );
}

#[test]
fn clone_trims_a_github_browser_url() {
    let args = clone_args(
        "dotrig-repos-clone-browser",
        "https://github.com/acme/widgets/tree/main",
    );
    assert!(
        args.starts_with("clone https://github.com/acme/widgets "),
        "{args}"
    );
    assert!(args.contains("github.com/acme/widgets"), "{args}");
}

#[test]
fn clone_refuses_dot_dot_shorthand() {
    let tmp = fresh("dotrig-repos-clone-dotdot");
    Command::cargo_bin("dotrig")
        .unwrap()
        .args(["repos", "clone", "../escape"])
        .env("DEV_DIR", &tmp)
        .env("PATH", "/nonexistent")
        .assert()
        .code(2)
        .stderr(predicates::str::contains("unsafe path segment"));
}

#[test]
fn path_resolves_full_host_slug() {
    let tmp = fresh("dotrig-repos-path-slug");
    fake_dev_dir(&tmp);
    Command::cargo_bin("dotrig")
        .unwrap()
        .args(["repos", "path", "github.com/acme/frontend"])
        .env("DEV_DIR", &tmp)
        .assert()
        .success()
        .stdout(predicates::str::contains("github.com/acme/frontend"));
}

#[test]
fn list_json_keeps_path_order_across_many_repos() {
    let tmp = fresh("dotrig-repos-list-json-order");
    let mut want = Vec::new();
    for i in 0..25 {
        let rel = format!("github.com/owner{:02}/repo{:02}", i % 7, i);
        fs::create_dir_all(tmp.join(&rel).join(".git")).unwrap();
        want.push(tmp.join(&rel).display().to_string());
    }
    want.sort();
    let out = Command::cargo_bin("dotrig")
        .unwrap()
        .args(["repos", "list", "--json"])
        .env("DEV_DIR", &tmp)
        .assert()
        .success()
        .get_output()
        .stdout
        .clone();
    let rows: Vec<serde_json::Value> = serde_json::from_slice(&out).unwrap();
    let got: Vec<String> = rows
        .iter()
        .map(|r| r["path"].as_str().unwrap().to_string())
        .collect();
    assert_eq!(got, want);
}
