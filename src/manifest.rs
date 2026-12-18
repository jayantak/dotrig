//! Typed model + JSON Schema for agents-source/manifest.json.
use schemars::JsonSchema;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::Path;

/// The newest manifest `version` this binary understands.
pub const SUPPORTED_VERSION: u32 = 1;

fn default_version() -> u32 {
    SUPPORTED_VERSION
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Manifest {
    /// Manifest schema version. A field-shape break bumps this and the tool
    /// refuses to run against an older binary. Additive fields keep version 1.
    #[serde(default = "default_version")]
    pub version: u32,
    /// sync-links path conventions. Defaults equal today's literals, so an
    /// existing manifest keeps rendering byte-identical templates.
    #[serde(default)]
    pub links: Links,
    /// Skills symlinked into ~/.codex/skills. Each entry is either a bare
    /// skill name (source defaults to `<source_root>/skills/<name>`) or a
    /// `{name, source}` object whose `source` may live outside the chezmoi
    /// source tree (absolute or `$HOME`/`~`-relative external clone).
    #[serde(default)]
    pub codex_skills: Vec<CodexSkill>,
    /// Helper binaries symlinked onto PATH (~/.local/bin). Each `{name, source}`
    /// entry's `source` is repo-relative by default, or may live outside the
    /// chezmoi source tree (absolute or `$HOME`/`~`-relative external clone).
    #[serde(default)]
    pub path_entries: Vec<PathEntry>,
    /// Public satellite repos each named skill is projected into. Drives the
    /// leak-lint publish surface. Empty until a repo is ready to receive them.
    #[serde(default)]
    pub skill_destinations: BTreeMap<String, SkillDestination>,
}

/// A `codex_skills` entry: a bare name, or a `{name, source}` object that can
/// point at a source outside the chezmoi source tree.
#[derive(Debug, Deserialize, JsonSchema)]
#[serde(untagged)]
pub enum CodexSkill {
    Name(String),
    Entry(SkillEntry),
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SkillEntry {
    /// Symlink basename: `symlink_<name>.tmpl`.
    pub name: String,
    /// Where the skill lives. Repo-relative (from the chezmoi source root),
    /// absolute (`/…`), or `$HOME`/`~`-relative (`~/…`, an external clone).
    /// Omit to default to `<source_root>/skills/<name>`.
    #[serde(default)]
    pub source: Option<String>,
}

impl CodexSkill {
    /// Symlink basename this entry maps to.
    pub fn name(&self) -> &str {
        match self {
            CodexSkill::Name(n) => n,
            CodexSkill::Entry(e) => &e.name,
        }
    }
    /// Explicit source override, if any.
    pub fn source(&self) -> Option<&str> {
        match self {
            CodexSkill::Name(_) => None,
            CodexSkill::Entry(e) => e.source.as_deref(),
        }
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct SkillDestination {
    /// Destination repo (placeholder until the satellite exists). Part of the
    /// manifest schema + consumed by the publish flow; not read by validate yet.
    #[allow(dead_code)]
    pub repo: String,
    /// Path within the destination repo that receives the skills.
    #[allow(dead_code)]
    pub path: String,
    /// Skill directory names (under agents-source/skills) projected here.
    pub skills: Vec<String>,
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Links {
    /// Repo-relative dir holding skills + bins (source of the symlinks).
    #[serde(default = "Links::default_source_root")]
    pub source_root: String,
    /// Repo-relative dir the codex skill symlink templates are written to.
    #[serde(default = "Links::default_skills_target")]
    pub skills_target: String,
    /// Repo-relative dir the PATH-helper symlink templates are written to.
    #[serde(default = "Links::default_bin_target")]
    pub bin_target: String,
}

impl Links {
    fn default_source_root() -> String {
        "agents-source".to_string()
    }
    fn default_skills_target() -> String {
        "dot_codex/skills".to_string()
    }
    fn default_bin_target() -> String {
        "dot_local/bin".to_string()
    }
}

impl Default for Links {
    fn default() -> Self {
        Links {
            source_root: Links::default_source_root(),
            skills_target: Links::default_skills_target(),
            bin_target: Links::default_bin_target(),
        }
    }
}

#[derive(Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct PathEntry {
    /// Symlink basename: `symlink_<name>.tmpl`.
    pub name: String,
    /// Where the real file lives. Repo-relative (from the chezmoi source root,
    /// the default and byte-identical to prior manifests), absolute (`/…`), or
    /// `$HOME`/`~`-relative (`~/…`, a file in an external clone outside the
    /// source tree).
    pub source: String,
}

impl Manifest {
    /// Load + parse, mapping the two failure modes to the Python helper's
    /// messages (manifest not found / invalid JSON) for behavioral continuity.
    pub fn load(path: &Path) -> Result<Manifest, String> {
        let text = std::fs::read_to_string(path)
            .map_err(|_| format!("manifest not found: {}", path.display()))?;
        let m: Manifest =
            serde_json::from_str(&text).map_err(|e| format!("manifest is invalid JSON: {e}"))?;
        m.check_version()?;
        Ok(m)
    }

    /// Refuse a manifest whose `version` this binary doesn't understand, so a
    /// shape break fails loudly instead of rendering wrong templates.
    pub fn check_version(&self) -> Result<(), String> {
        match self.version {
            0 => Err("manifest version 0 is invalid (versions start at 1)".to_string()),
            v if v > SUPPORTED_VERSION => Err(format!(
                "manifest version {v} is newer than this {} supports ({SUPPORTED_VERSION}); upgrade it",
                crate::prog::name()
            )),
            _ => Ok(()),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(json: &str) -> Manifest {
        serde_json::from_str(json).unwrap()
    }

    #[test]
    fn missing_version_defaults_to_supported() {
        let m = parse("{}");
        assert_eq!(m.version, SUPPORTED_VERSION);
        assert!(m.check_version().is_ok());
    }

    #[test]
    fn newer_version_is_refused() {
        let err = parse(r#"{"version": 2}"#).check_version().unwrap_err();
        assert!(err.contains("manifest version 2 is newer"), "{err}");
    }

    #[test]
    fn version_zero_is_refused() {
        assert!(parse(r#"{"version": 0}"#).check_version().is_err());
    }
}
