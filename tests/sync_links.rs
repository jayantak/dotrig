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
fn external_home_source_generates_home_template() {
    let tmp = std::env::temp_dir().join("dotrig-synclinks-exthome");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();
    fake_root(&tmp);

    // An external clone reached via $HOME, outside the chezmoi source tree.
    let home = tmp.join("home");
    fs::create_dir_all(home.join("clones/vaultmem/skills/vaultmem")).unwrap();
    fs::write(
        tmp.join("agents-source/manifest.json"),
        r#"{"codex_skills":["demo-skill",{"name":"vaultmem","source":"~/clones/vaultmem/skills/vaultmem"}],"path_entries":[{"name":"demo-helper","source":"agents-source/bin/demo-helper"}]}"#,
    )
    .unwrap();

    Command::cargo_bin("dotrig")
        .unwrap()
        .args(["dots", "sync-links"])
        .env("RIG_SYNC_ROOT", &tmp)
        .env("HOME", &home)
        .assert()
        .success()
        .stdout(predicates::str::contains(
            "wrote dot_codex/skills/symlink_vaultmem.tmpl",
        ));

    // In-tree entry stays byte-identical alongside the external one.
    let in_tree = fs::read_to_string(tmp.join("dot_codex/skills/symlink_demo-skill.tmpl")).unwrap();
    assert_eq!(
        in_tree,
        "{{ .chezmoi.sourceDir }}/agents-source/skills/demo-skill\n"
    );
    let external = fs::read_to_string(tmp.join("dot_codex/skills/symlink_vaultmem.tmpl")).unwrap();
    assert_eq!(
        external,
        "{{ .chezmoi.homeDir }}/clones/vaultmem/skills/vaultmem\n"
    );
}

#[test]
fn external_absolute_source_generates_literal_template() {
    let tmp = std::env::temp_dir().join("dotrig-synclinks-extabs");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();
    fake_root(&tmp);

    let abs = tmp.join("opt/vaultmem/skills/vaultmem");
    fs::create_dir_all(&abs).unwrap();
    fs::write(
        tmp.join("agents-source/manifest.json"),
        format!(
            r#"{{"codex_skills":[{{"name":"vaultmem","source":"{}"}}],"path_entries":[]}}"#,
            abs.display()
        ),
    )
    .unwrap();

    Command::cargo_bin("dotrig")
        .unwrap()
        .args(["dots", "sync-links"])
        .env("RIG_SYNC_ROOT", &tmp)
        .assert()
        .success();

    let external = fs::read_to_string(tmp.join("dot_codex/skills/symlink_vaultmem.tmpl")).unwrap();
    assert_eq!(external, format!("{}\n", abs.display()));
}

#[test]
fn missing_external_source_errors() {
    let tmp = std::env::temp_dir().join("dotrig-synclinks-extmissing");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();
    fake_root(&tmp);
    fs::write(
        tmp.join("agents-source/manifest.json"),
        r#"{"codex_skills":[{"name":"ghost","source":"~/nope/skills/ghost"}],"path_entries":[]}"#,
    )
    .unwrap();
    Command::cargo_bin("dotrig")
        .unwrap()
        .args(["dots", "sync-links", "--check"])
        .env("RIG_SYNC_ROOT", &tmp)
        .env("HOME", tmp.join("home"))
        .assert()
        .failure()
        .stderr(predicates::str::contains("listed skill does not exist"));
}

#[test]
fn external_home_path_entry_generates_home_template() {
    let tmp = std::env::temp_dir().join("dotrig-synclinks-pathhome");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();
    fake_root(&tmp);

    // An extracted helper binary living in an external clone reached via $HOME.
    let home = tmp.join("home");
    fs::create_dir_all(home.join("clones/vaultmem/target/release")).unwrap();
    fs::write(
        home.join("clones/vaultmem/target/release/vaultmem"),
        "#!/bin/sh\n",
    )
    .unwrap();
    fs::write(
        tmp.join("agents-source/manifest.json"),
        r#"{"codex_skills":["demo-skill"],"path_entries":[{"name":"demo-helper","source":"agents-source/bin/demo-helper"},{"name":"vaultmem","source":"~/clones/vaultmem/target/release/vaultmem"}]}"#,
    )
    .unwrap();

    Command::cargo_bin("dotrig")
        .unwrap()
        .args(["dots", "sync-links"])
        .env("RIG_SYNC_ROOT", &tmp)
        .env("HOME", &home)
        .assert()
        .success()
        .stdout(predicates::str::contains(
            "wrote dot_local/bin/symlink_vaultmem.tmpl",
        ));

    // In-tree entry stays byte-identical alongside the external one.
    let in_tree = fs::read_to_string(tmp.join("dot_local/bin/symlink_demo-helper.tmpl")).unwrap();
    assert_eq!(
        in_tree,
        "{{ .chezmoi.sourceDir }}/agents-source/bin/demo-helper\n"
    );
    let external = fs::read_to_string(tmp.join("dot_local/bin/symlink_vaultmem.tmpl")).unwrap();
    assert_eq!(
        external,
        "{{ .chezmoi.homeDir }}/clones/vaultmem/target/release/vaultmem\n"
    );
}

#[test]
fn external_absolute_path_entry_generates_literal_template() {
    let tmp = std::env::temp_dir().join("dotrig-synclinks-pathabs");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();
    fake_root(&tmp);

    let abs = tmp.join("opt/vaultmem/vaultmem");
    fs::create_dir_all(abs.parent().unwrap()).unwrap();
    fs::write(&abs, "#!/bin/sh\n").unwrap();
    fs::write(
        tmp.join("agents-source/manifest.json"),
        format!(
            r#"{{"codex_skills":[],"path_entries":[{{"name":"vaultmem","source":"{}"}}]}}"#,
            abs.display()
        ),
    )
    .unwrap();

    Command::cargo_bin("dotrig")
        .unwrap()
        .args(["dots", "sync-links"])
        .env("RIG_SYNC_ROOT", &tmp)
        .assert()
        .success();

    let external = fs::read_to_string(tmp.join("dot_local/bin/symlink_vaultmem.tmpl")).unwrap();
    assert_eq!(external, format!("{}\n", abs.display()));
}

#[test]
fn missing_external_path_entry_errors() {
    let tmp = std::env::temp_dir().join("dotrig-synclinks-pathmissing");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();
    fake_root(&tmp);
    fs::write(
        tmp.join("agents-source/manifest.json"),
        r#"{"codex_skills":[],"path_entries":[{"name":"ghost","source":"~/nope/bin/ghost"}]}"#,
    )
    .unwrap();
    Command::cargo_bin("dotrig")
        .unwrap()
        .args(["dots", "sync-links", "--check"])
        .env("RIG_SYNC_ROOT", &tmp)
        .env("HOME", tmp.join("home"))
        .assert()
        .failure()
        .stderr(predicates::str::contains(
            "listed path entry source does not exist",
        ));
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

#[test]
fn newer_manifest_version_is_refused() {
    let tmp = std::env::temp_dir().join("dotrig-synclinks-version");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();
    fake_root(&tmp);
    fs::write(
        tmp.join("agents-source/manifest.json"),
        r#"{"version":2,"codex_skills":["demo-skill"]}"#,
    )
    .unwrap();
    Command::cargo_bin("dotrig")
        .unwrap()
        .args(["dots", "sync-links", "--check"])
        .env("RIG_SYNC_ROOT", &tmp)
        .assert()
        .code(1)
        .stderr(predicates::str::contains("manifest version 2 is newer"));
}

#[test]
fn path_entry_name_with_slash_is_refused() {
    let tmp = std::env::temp_dir().join("dotrig-synclinks-badname");
    let _ = fs::remove_dir_all(&tmp);
    fs::create_dir_all(&tmp).unwrap();
    fake_root(&tmp);
    fs::write(
        tmp.join("agents-source/manifest.json"),
        r#"{"path_entries":[{"name":"../escape","source":"agents-source/bin/demo-helper"}]}"#,
    )
    .unwrap();
    Command::cargo_bin("dotrig")
        .unwrap()
        .args(["dots", "sync-links"])
        .env("RIG_SYNC_ROOT", &tmp)
        .assert()
        .code(1)
        .stderr(predicates::str::contains("must be a single file name"));
    assert!(!tmp.join("dot_local/escape.tmpl").exists());
}
