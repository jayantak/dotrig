//! Stable, documented exit codes shared by all subcommands.
//! 0 = success. Each failure class gets a fixed code so agents can branch
//! on the code without parsing stderr.
//!
//! This is a deliberate cross-plan API surface: some codes are first used in
//! later plans, so the module tolerates currently-unused constants.
#![allow(dead_code)]

pub const OK: i32 = 0;
/// Generic/unexpected error.
pub const ERR: i32 = 1;
/// Bad usage / invalid arguments.
pub const USAGE: i32 = 2;
/// A drift/validation check found a mismatch (non-crash "no").
pub const CHECK_FAILED: i32 = 3;
/// A required external tool (chezmoi, git, aws) was missing or failed.
pub const EXTERNAL: i32 = 4;
