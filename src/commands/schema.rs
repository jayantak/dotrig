//! `rig dots schema <target>` — dump JSON Schema for a config file so agents can
//! discover valid shapes without reading source.
use clap::ValueEnum;

#[derive(Clone, ValueEnum)]
pub enum Target {
    /// agents-source/manifest.json
    Manifest,
}

pub fn run(target: Target) -> i32 {
    let schema = match target {
        Target::Manifest => schemars::schema_for!(crate::manifest::Manifest),
    };
    match serde_json::to_string_pretty(&schema) {
        Ok(s) => {
            println!("{s}");
            crate::exit::OK
        }
        Err(e) => {
            eprintln!("{} dots schema: {e}", crate::prog::name());
            crate::exit::ERR
        }
    }
}
