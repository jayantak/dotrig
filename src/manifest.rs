//! Typed model + JSON Schema for agents-source/manifest.json.
use schemars::JsonSchema;
use serde::Deserialize;
use std::collections::BTreeMap;
use std::path::Path;

fn default_version() -> u32 {
    1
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
    /// Skills symlinked into ~/.codex/skills.
    #[serde(default)]
    pub codex_skills: Vec<String>,
    /// Helper binaries symlinked onto PATH (~/.local/bin).
    #[serde(default)]
    pub path_entries: Vec<PathEntry>,
    /// Public satellite repos each named skill is projected into. Drives the
    /// leak-lint publish surface. Empty until a repo is ready to receive them.
    #[serde(default)]
    pub skill_destinations: BTreeMap<String, SkillDestination>,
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
    /// Symlink basename: symlink_<name>.tmpl.
    pub name: String,
    /// Repo-relative path to the real file (from the chezmoi source root).
    pub source: String,
}

impl Manifest {
    /// Load + parse, mapping the two failure modes to the Python helper's
    /// messages (manifest not found / invalid JSON) for behavioral continuity.
    pub fn load(path: &Path) -> Result<Manifest, String> {
        let text = std::fs::read_to_string(path)
            .map_err(|_| format!("manifest not found: {}", path.display()))?;
        serde_json::from_str(&text).map_err(|e| format!("manifest is invalid JSON: {e}"))
    }
}
