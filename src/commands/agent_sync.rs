//! Port of chezmoi-agent-sync: commit (+push) agent-driven edits in the
//! chezmoi source repo. Adds `--dry-run` (additive, agent-friendly).
use std::path::PathBuf;
use std::process::Command;

pub struct Args {
    pub message: String,
    pub push: bool,
    pub dry_run: bool,
}

fn source_path() -> Result<PathBuf, i32> {
    if let Ok(p) = std::env::var("RIG_SOURCE_PATH") {
        return Ok(PathBuf::from(p));
    }
    let out = Command::new("chezmoi").arg("source-path").output();
    match out {
        Ok(o) if o.status.success() => Ok(PathBuf::from(
            String::from_utf8_lossy(&o.stdout).trim().to_string(),
        )),
        _ => {
            eprintln!("chezmoi-agent-sync: could not resolve `chezmoi source-path`");
            Err(crate::exit::EXTERNAL)
        }
    }
}

fn git(dir: &PathBuf, args: &[&str]) -> std::io::Result<std::process::ExitStatus> {
    Command::new("git").args(args).current_dir(dir).status()
}

pub fn run(args: Args) -> i32 {
    let dir = match source_path() {
        Ok(d) => d,
        Err(code) => return code,
    };
    let commit_msg = format!("agents: {}", args.message);

    if args.dry_run {
        // Match the real run's "nothing to commit" no-op, so an agent can
        // dry-run first and trust the answer.
        let porcelain = Command::new("git")
            .args(["status", "--porcelain"])
            .current_dir(&dir)
            .output();
        match porcelain {
            Ok(o) if o.status.success() && o.stdout.is_empty() => {
                println!("chezmoi-agent-sync: no changes to commit");
                return crate::exit::OK;
            }
            Ok(o) if o.status.success() => {}
            _ => {
                eprintln!("chezmoi-agent-sync: git status failed");
                return crate::exit::EXTERNAL;
            }
        }
        // Show staged-vs-not without mutating. `git add -A --dry-run` lists
        // what would be staged.
        let _ = git(&dir, &["add", "-A", "--dry-run"]);
        println!("chezmoi-agent-sync: would commit with message \"{commit_msg}\"");
        if args.push {
            println!("chezmoi-agent-sync: would push");
        }
        return crate::exit::OK;
    }

    if git(&dir, &["add", "-A"])
        .map(|s| !s.success())
        .unwrap_or(true)
    {
        eprintln!("chezmoi-agent-sync: git add failed");
        return crate::exit::EXTERNAL;
    }
    // `git diff --cached --quiet` exits 1 when there ARE staged changes.
    let nothing_staged = git(&dir, &["diff", "--cached", "--quiet"])
        .map(|s| s.success())
        .unwrap_or(false);
    if nothing_staged {
        println!("chezmoi-agent-sync: no changes to commit");
        return crate::exit::OK;
    }
    if git(&dir, &["commit", "-m", &commit_msg])
        .map(|s| !s.success())
        .unwrap_or(true)
    {
        eprintln!("chezmoi-agent-sync: git commit failed");
        return crate::exit::EXTERNAL;
    }
    if args.push {
        if git(&dir, &["push"]).map(|s| !s.success()).unwrap_or(true) {
            eprintln!("chezmoi-agent-sync: git push failed");
            return crate::exit::EXTERNAL;
        }
        println!("chezmoi-agent-sync: committed and pushed");
    } else {
        println!("chezmoi-agent-sync: committed (push skipped)");
    }
    crate::exit::OK
}
