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
