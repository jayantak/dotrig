//! Port of dotfiles-sync-agent-links: generate chezmoi symlink templates from
//! agents-source/manifest.json. Output content + drift report are byte-identical
//! to the Python helper; error text is upgraded but still exits non-zero.
use crate::manifest::{CodexSkill, Links, Manifest};
use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};
use std::process::Command;

/// Resolve the chezmoi source root (the `home/` dir): test override first,
/// else `chezmoi source-path`.
fn root() -> Result<PathBuf, i32> {
    if let Ok(p) = std::env::var("RIG_SYNC_ROOT") {
        return Ok(PathBuf::from(p));
    }
    match Command::new("chezmoi").arg("source-path").output() {
        Ok(o) if o.status.success() => Ok(PathBuf::from(
            String::from_utf8_lossy(&o.stdout).trim().to_string(),
        )),
        _ => {
            eprintln!(
                "{} dots sync-links: could not resolve `chezmoi source-path`",
                crate::prog::name()
            );
            Err(crate::exit::EXTERNAL)
        }
    }
}

fn dedup(items: &[String], label: &str) -> Result<Vec<String>, String> {
    let mut seen = BTreeSet::new();
    let mut out = Vec::new();
    for item in items {
        if !seen.insert(item.clone()) {
            return Err(format!("duplicate {label}: {item}"));
        }
        out.push(item.clone());
    }
    Ok(out)
}

/// A link name becomes a file name (`symlink_<name>.tmpl`) and the symlink's
/// basename, so it must be a single plain path component.
fn check_link_name(name: &str, label: &str) -> Result<(), String> {
    let bad = name == "."
        || name == ".."
        || name.contains('/')
        || name.contains('\\')
        || name.chars().any(char::is_control);
    if bad {
        return Err(format!(
            "{label} name must be a single file name (no '/', '\\', '.', '..' or control characters): {name:?}"
        ));
    }
    Ok(())
}

/// Resolve an explicit `source` string (shared by skill and PATH entries) to
/// (on-disk path to validate, template body to write). Absolute → literal;
/// `~/`|`$HOME/` → rendered under `.chezmoi.homeDir` (an external clone outside
/// the source tree); else repo-relative → rendered under `.chezmoi.sourceDir`
/// (byte-identical to the in-tree default).
fn resolve_source(root: &Path, src: &str) -> (PathBuf, String) {
    if let Some(rest) = src
        .strip_prefix("~/")
        .or_else(|| src.strip_prefix("$HOME/"))
    {
        let home = std::env::var("HOME").unwrap_or_default();
        (
            PathBuf::from(home).join(rest),
            format!("{{{{ .chezmoi.homeDir }}}}/{rest}\n"),
        )
    } else if src.starts_with('/') {
        (PathBuf::from(src), format!("{src}\n"))
    } else {
        (
            root.join(src),
            format!("{{{{ .chezmoi.sourceDir }}}}/{src}\n"),
        )
    }
}

/// Resolve a skill entry to (on-disk dir to validate, template body to write).
/// An entry with no `source` keeps today's in-tree default, byte-identical. An
/// explicit `source` resolves via [`resolve_source`].
fn resolve_skill(root: &Path, links: &Links, entry: &CodexSkill) -> (PathBuf, String) {
    match entry.source() {
        None => {
            let name = entry.name();
            let check = root.join(&links.source_root).join("skills").join(name);
            let body = format!(
                "{{{{ .chezmoi.sourceDir }}}}/{}/skills/{name}\n",
                links.source_root
            );
            (check, body)
        }
        Some(src) => resolve_source(root, src),
    }
}

/// Map of expected target file -> exact content.
pub fn expected(root: &Path, m: &Manifest) -> Result<BTreeMap<PathBuf, String>, String> {
    let mut exp = BTreeMap::new();

    let skill_names: Vec<String> = m
        .codex_skills
        .iter()
        .map(|s| s.name().to_string())
        .collect();
    if skill_names.iter().any(|n| n.is_empty()) {
        return Err("codex_skills entries must include name".to_string());
    }
    dedup(&skill_names, "codex skill")?;
    for n in &skill_names {
        check_link_name(n, "codex skill")?;
    }

    for entry in &m.codex_skills {
        let name = entry.name();
        let (check, body) = resolve_skill(root, &m.links, entry);
        if !check.is_dir() {
            return Err(format!("listed skill does not exist: {}", check.display()));
        }
        let target = root
            .join(&m.links.skills_target)
            .join(format!("symlink_{name}.tmpl"));
        exp.insert(target, body);
    }

    let names: Vec<String> = m.path_entries.iter().map(|e| e.name.clone()).collect();
    if names.iter().any(|n| n.is_empty()) {
        return Err("path_entries entries must include name".to_string());
    }
    dedup(&names, "PATH entry")?;
    for n in &names {
        check_link_name(n, "PATH entry")?;
    }

    for entry in &m.path_entries {
        if entry.source.is_empty() {
            return Err(format!("path entry {} is missing source", entry.name));
        }
        let (check, body) = resolve_source(root, &entry.source);
        if !check.exists() {
            return Err(format!(
                "listed path entry source does not exist: {}",
                check.display()
            ));
        }
        let target = root
            .join(&m.links.bin_target)
            .join(format!("symlink_{}.tmpl", entry.name));
        exp.insert(target, body);
    }

    Ok(exp)
}

pub fn generated(root: &Path, links: &Links) -> BTreeSet<PathBuf> {
    let mut files = BTreeSet::new();
    for dir in [
        root.join(&links.skills_target),
        root.join(&links.bin_target),
    ] {
        if let Ok(rd) = std::fs::read_dir(&dir) {
            for e in rd.flatten() {
                let p = e.path();
                if let Some(name) = p.file_name().and_then(|n| n.to_str()) {
                    if name.starts_with("symlink_") && name.ends_with(".tmpl") {
                        files.insert(p);
                    }
                }
            }
        }
    }
    files
}

fn rel(root: &Path, p: &Path) -> String {
    p.strip_prefix(root).unwrap_or(p).display().to_string()
}

/// Compute drift for `doctor`/`validate` reuse: (out-of-date paths, stale paths).
/// Returns Err(message) on manifest/expected errors (mirrors the helper's failures).
pub fn drift(root: &Path) -> Result<(Vec<PathBuf>, Vec<PathBuf>), String> {
    let manifest_path = root.join("agents-source").join("manifest.json");
    let manifest = Manifest::load(&manifest_path)?;
    let exp = expected(root, &manifest)?;
    let exp_paths: BTreeSet<PathBuf> = exp.keys().cloned().collect();
    let stale: Vec<PathBuf> = generated(root, &manifest.links)
        .difference(&exp_paths)
        .cloned()
        .collect();
    let mut changed: Vec<PathBuf> = Vec::new();
    for (path, content) in &exp {
        if std::fs::read_to_string(path).ok().as_deref() != Some(content.as_str()) {
            changed.push(path.clone());
        }
    }
    changed.sort();
    Ok((changed, stale))
}

pub fn run(check: bool) -> i32 {
    let root = match root() {
        Ok(r) => r,
        Err(c) => return c,
    };
    let manifest_path = root.join("agents-source").join("manifest.json");
    let manifest = match Manifest::load(&manifest_path) {
        Ok(m) => m,
        Err(msg) => {
            eprintln!("{msg}");
            return crate::exit::ERR;
        }
    };
    let exp = match expected(&root, &manifest) {
        Ok(e) => e,
        Err(msg) => {
            eprintln!("{msg}");
            return crate::exit::ERR;
        }
    };
    let exp_paths: BTreeSet<PathBuf> = exp.keys().cloned().collect();
    let stale: BTreeSet<PathBuf> = generated(&root, &manifest.links)
        .difference(&exp_paths)
        .cloned()
        .collect();

    let mut changed: Vec<PathBuf> = Vec::new();
    for (path, content) in &exp {
        let cur = std::fs::read_to_string(path).ok();
        if cur.as_deref() != Some(content.as_str()) {
            changed.push(path.clone());
        }
    }
    changed.sort();

    if check {
        for p in &changed {
            println!("out of date: {}", rel(&root, p));
        }
        for p in &stale {
            println!("stale: {}", rel(&root, p));
        }
        return if changed.is_empty() && stale.is_empty() {
            crate::exit::OK
        } else {
            crate::exit::CHECK_FAILED
        };
    }

    for (path, content) in &exp {
        let cur = std::fs::read_to_string(path).ok();
        if cur.as_deref() != Some(content.as_str()) {
            if let Some(parent) = path.parent() {
                let _ = std::fs::create_dir_all(parent);
            }
            if std::fs::write(path, content).is_err() {
                eprintln!(
                    "{} dots sync-links: failed to write {}",
                    crate::prog::name(),
                    rel(&root, path)
                );
                return crate::exit::ERR;
            }
            println!("wrote {}", rel(&root, path));
        }
    }
    for p in &stale {
        if std::fs::remove_file(p).is_err() {
            eprintln!(
                "{} dots sync-links: failed to remove {}",
                crate::prog::name(),
                rel(&root, p)
            );
            return crate::exit::ERR;
        }
        println!("removed {}", rel(&root, p));
    }
    if changed.is_empty() && stale.is_empty() {
        println!("agent link templates already current");
    }
    crate::exit::OK
}
