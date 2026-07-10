//! Shared resolution of the chezmoi source root (the `home/` dir). Test override
//! via RIG_SYNC_ROOT (same env var sync-links uses), else `chezmoi source-path`.
use std::path::PathBuf;
use std::process::Command;

pub fn source_root() -> Result<PathBuf, i32> {
    if let Ok(p) = std::env::var("RIG_SYNC_ROOT") {
        return Ok(PathBuf::from(p));
    }
    match Command::new("chezmoi").arg("source-path").output() {
        Ok(o) if o.status.success() => Ok(PathBuf::from(
            String::from_utf8_lossy(&o.stdout).trim().to_string(),
        )),
        _ => {
            eprintln!(
                "{}: could not resolve `chezmoi source-path`",
                crate::prog::name()
            );
            Err(crate::exit::EXTERNAL)
        }
    }
}
