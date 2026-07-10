//! The invoked binary's name, for user-facing diagnostics. The command modules
//! are shared source: built standalone the binary is `dotrig`, but a downstream
//! binary can compose them (e.g. `rig`). Reading the name at runtime keeps each
//! binary's error messages self-consistent without branching the source.
pub fn name() -> String {
    std::env::current_exe()
        .ok()
        .and_then(|p| p.file_name().map(|s| s.to_string_lossy().into_owned()))
        .unwrap_or_else(|| env!("CARGO_PKG_NAME").to_string())
}
