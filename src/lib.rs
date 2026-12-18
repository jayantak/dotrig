//! dotrig library root: the generic, publishable core of a workstation + agent
//! control plane — canonical repo layout, Claude Code status line, agent-shell
//! token-hygiene hooks, AWS SSO helpers, and manifest-driven chezmoi symlink
//! generation.
//!
//! The public subcommand enums and per-group `dispatch_*` functions are exported
//! so a downstream binary can compose dotrig's commands alongside its own
//! (private) ones with `#[command(subcommand)]` — no per-flag surface to drift.
use clap::{Parser, Subcommand};

pub mod commands;
pub mod exit;
pub mod manifest;
pub mod prog;
pub mod repo;

#[derive(Parser)]
#[command(name = "dotrig", version, about = "workstation + agent control plane")]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Print the dotrig version.
    Version,
    /// chezmoi / dotfiles repo management.
    #[command(subcommand)]
    Dots(DotsCmd),
    /// Agent runtime: status line and PreToolUse hooks.
    #[command(subcommand)]
    Agent(AgentCmd),
    /// AWS session helpers.
    #[command(subcommand)]
    Aws(AwsCmd),
    /// Codebase layout helpers ($DEV_DIR, ~/src).
    #[command(subcommand)]
    Repos(ReposCmd),
}

#[derive(Subcommand)]
pub enum DotsCmd {
    /// Generate (or --check) chezmoi symlink templates from manifest.json.
    SyncLinks {
        /// Report drift without writing files.
        #[arg(long)]
        check: bool,
    },
    /// Commit (and push) agent edits in the chezmoi source repo.
    Commit {
        /// Commit message (suffix of "agents: ").
        message: Option<String>,
        /// Commit only; do not push.
        #[arg(long)]
        no_push: bool,
        /// Report what would happen without mutating.
        #[arg(long)]
        dry_run: bool,
    },
    /// Dump the JSON Schema for a config file.
    Schema {
        #[arg(value_enum)]
        target: commands::schema::Target,
    },
}

#[derive(Subcommand)]
pub enum AgentCmd {
    /// Render the Claude Code status line (reads JSON on stdin).
    Statusline,
    /// PreToolUse hook filters (read JSON on stdin, write JSON on stdout).
    #[command(subcommand)]
    Hook(HookCmd),
}

#[derive(Subcommand)]
pub enum HookCmd {
    /// Claude: rewrite bare `gh` to strip GITHUB_TOKEN.
    GhStripToken,
    /// Codex: deny bare `gh` and tell the agent to rerun guarded.
    CodexGhGuard,
    /// Codex/Cursor: bridge a Bash command through the `dcg` policy engine.
    DcgPreShell,
}

#[derive(Subcommand)]
pub enum AwsCmd {
    /// Emit AWS session context when AWS_PROFILE is set (else silent).
    Context,
    /// Refresh per-profile AWS SSO creds; print the creds-file path on stdout.
    Sso {
        /// AWS profile name.
        profile: Option<String>,
    },
}

#[derive(Subcommand)]
pub enum ReposCmd {
    /// List every repo under $DEV_DIR as host/owner/repo (or --json).
    List {
        /// Emit a JSON array with path, remote, and dirty status.
        #[arg(long)]
        json: bool,
    },
    /// Resolve a repo name / owner-repo / fragment to its absolute path.
    Path {
        /// Repo name, `owner/repo`, or a unique fragment.
        query: String,
    },
    /// Clone a repo into `$DEV_DIR/<host>/<owner>/<repo>` and seed zoxide.
    Clone {
        /// Clone URL (https / ssh) or `owner/repo` shorthand.
        url: String,
    },
    /// Print the canonical codebase root ($DEV_DIR).
    Where,
}

/// Run a `dots` subcommand and return its process exit code.
pub fn dispatch_dots(cmd: DotsCmd) -> i32 {
    match cmd {
        DotsCmd::SyncLinks { check } => commands::sync_links::run(check),
        DotsCmd::Commit {
            message,
            no_push,
            dry_run,
        } => commands::agent_sync::run(commands::agent_sync::Args {
            message: message.unwrap_or_else(|| "sync agent edits".to_string()),
            push: !no_push,
            dry_run,
        }),
        DotsCmd::Schema { target } => commands::schema::run(target),
    }
}

/// Run an `agent` subcommand and return its process exit code.
pub fn dispatch_agent(cmd: AgentCmd) -> i32 {
    match cmd {
        AgentCmd::Statusline => commands::statusline::run(),
        AgentCmd::Hook(h) => match h {
            HookCmd::GhStripToken => commands::hooks::gh_strip_token::run(),
            HookCmd::CodexGhGuard => commands::hooks::codex_gh_guard::run(),
            HookCmd::DcgPreShell => commands::dcg_pre_shell::run(),
        },
    }
}

/// Run an `aws` subcommand and return its process exit code.
pub fn dispatch_aws(cmd: AwsCmd) -> i32 {
    match cmd {
        AwsCmd::Context => commands::aws_context::run(),
        AwsCmd::Sso { profile } => commands::aws_sso::run(profile),
    }
}

/// Run a `repos` subcommand and return its process exit code.
pub fn dispatch_repos(cmd: ReposCmd) -> i32 {
    match cmd {
        ReposCmd::List { json } => commands::repos::list(json),
        ReposCmd::Path { query } => commands::repos::resolve_path(&query),
        ReposCmd::Clone { url } => commands::repos::clone(&url),
        ReposCmd::Where => commands::repos::where_root(),
    }
}

pub fn run() {
    let cli = Cli::parse();
    match cli.command {
        Commands::Version => println!("dotrig {}", env!("CARGO_PKG_VERSION")),
        Commands::Dots(c) => std::process::exit(dispatch_dots(c)),
        Commands::Agent(c) => std::process::exit(dispatch_agent(c)),
        Commands::Aws(c) => std::process::exit(dispatch_aws(c)),
        Commands::Repos(c) => std::process::exit(dispatch_repos(c)),
    }
}
