use assert_cmd::Command;
use std::fs;

/// Build a minimal fake chezmoi root with one skill + one path entry.
fn fake_root(dir: &std::path::Path) {
    fs::create_dir_all(dir.join("agents-source/skills/demo-skill")).unwrap();
    fs::write(dir.join("agents-source/skills/demo-skill/SKILL.md"), "x").unwrap();
    fs::create_dir_all(dir.join("agents-source/bin")).unwrap();
    fs::write(dir.join("agents-source/bin/demo-helper"), "#!/bin/sh\n").unwrap();
    fs::create_dir_all(dir.join("dot_codex/skills")).unwrap();
    fs::create_dir_all(dir.join("dot_local/bin")).unwrap();
    fs::write(
        dir.join("agents-source/manifest.json"),
        r#"{"codex_skills":["demo-skill"],"path_entries":[{"name":"demo-helper","source":"agents-source/bin/demo-helper"}]}"#,
    )
    .unwrap();
}

#[test]
fn write_generates_expected_templates() {
    let tmp = std::env::temp_dir().join("dotrig-synclinks-write");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();
    fake_root(&tmp);

    Command::cargo_bin("dotrig")
        .unwrap()
        .args(["dots", "sync-links"])
        .env("RIG_SYNC_ROOT", &tmp)
        .assert()
        .success()
        .stdout(predicates::str::contains(
            "wrote dot_codex/skills/symlink_demo-skill.tmpl",
        ))
        .stdout(predicates::str::contains(
            "wrote dot_local/bin/symlink_demo-helper.tmpl",
        ));

    let skill = fs::read_to_string(tmp.join("dot_codex/skills/symlink_demo-skill.tmpl")).unwrap();
    assert_eq!(
        skill,
        "{{ .chezmoi.sourceDir }}/agents-source/skills/demo-skill\n"
    );
    let helper = fs::read_to_string(tmp.join("dot_local/bin/symlink_demo-helper.tmpl")).unwrap();
    assert_eq!(
        helper,
        "{{ .chezmoi.sourceDir }}/agents-source/bin/demo-helper\n"
    );
}

#[test]
fn second_run_reports_already_current() {
    let tmp = std::env::temp_dir().join("dotrig-synclinks-current");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();
    fake_root(&tmp);
    Command::cargo_bin("dotrig")
        .unwrap()
        .args(["dots", "sync-links"])
        .env("RIG_SYNC_ROOT", &tmp)
        .assert()
        .success();
    Command::cargo_bin("dotrig")
        .unwrap()
        .args(["dots", "sync-links"])
        .env("RIG_SYNC_ROOT", &tmp)
        .assert()
        .success()
        .stdout(predicates::str::contains(
            "agent link templates already current",
        ));
}

#[test]
fn stale_template_is_removed() {
    let tmp = std::env::temp_dir().join("dotrig-synclinks-stale");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();
    fake_root(&tmp);
    fs::write(tmp.join("dot_local/bin/symlink_obsolete.tmpl"), "old\n").unwrap();
    Command::cargo_bin("dotrig")
        .unwrap()
        .args(["dots", "sync-links"])
        .env("RIG_SYNC_ROOT", &tmp)
        .assert()
        .success()
        .stdout(predicates::str::contains(
            "removed dot_local/bin/symlink_obsolete.tmpl",
        ));
    assert!(!tmp.join("dot_local/bin/symlink_obsolete.tmpl").exists());
}

#[test]
fn missing_skill_dir_errors() {
    let tmp = std::env::temp_dir().join("dotrig-synclinks-badskill");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(tmp.join("agents-source")).unwrap();
    fs::write(
        tmp.join("agents-source/manifest.json"),
        r#"{"codex_skills":["ghost"],"path_entries":[]}"#,
    )
    .unwrap();
    Command::cargo_bin("dotrig")
        .unwrap()
        .args(["dots", "sync-links", "--check"])
        .env("RIG_SYNC_ROOT", &tmp)
        .assert()
        .failure()
        .stderr(predicates::str::contains("listed skill does not exist"));
}
