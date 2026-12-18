//! `rig repos` — standardized codebase layout under $DEV_DIR
//! (default ~/src), forge-mirrored as `<host>/<owner>/<repo>`.
use std::path::{Path, PathBuf};
use std::process::Command;

/// Canonical codebase root: $DEV_DIR if set and non-empty, else $HOME/src.
pub fn dev_dir() -> PathBuf {
    if let Ok(p) = std::env::var("DEV_DIR") {
        if !p.is_empty() {
            return PathBuf::from(p);
        }
    }
    let home = std::env::var("HOME").unwrap_or_else(|_| ".".to_string());
    PathBuf::from(home).join("src")
}

/// Forge coordinates of a repo.
#[derive(Debug, PartialEq, Eq)]
pub struct Coords {
    pub host: String,
    pub owner: String,
    pub repo: String,
}

impl Coords {
    /// Absolute target path for this repo under `root`.
    pub fn path_under(&self, root: &Path) -> PathBuf {
        root.join(&self.host).join(&self.owner).join(&self.repo)
    }
    /// Normalized https clone URL for this repo.
    pub fn https_url(&self) -> String {
        format!("https://{}/{}/{}.git", self.host, self.owner, self.repo)
    }
}

/// Parse a clone URL or `owner/repo` shorthand into forge coordinates.
/// Supports: `https://host/owner/repo(.git)`, `ssh://git@host/owner/repo(.git)`,
/// scp-like `git@host:owner/repo(.git)`, and bare `owner/repo` (assumes github.com).
/// A browser URL is accepted too: `https://github.com/owner/repo/tree/main`
/// (GitHub repos are always the first two path segments) and GitLab's
/// `…/repo/-/blob/…` (everything from the `-` segment on is dropped).
pub fn parse_clone_url(input: &str) -> Result<Coords, String> {
    parse(input).map(|p| p.coords)
}

/// [`parse_clone_url`] plus, for a browser URL, the URL trimmed to the repo
/// itself (what `git clone` needs).
struct Parsed {
    coords: Coords,
    trimmed_url: Option<String>,
}

/// A path segment that would escape or alias the `$DEV_DIR` layout.
fn unsafe_segment(seg: &str) -> bool {
    seg.is_empty() || seg == "." || seg == ".." || seg.contains('\\')
}

fn parse(input: &str) -> Result<Parsed, String> {
    let s = input.trim();
    let strip_git = |p: &str| p.strip_suffix(".git").unwrap_or(p).to_string();
    let checked = |c: Coords| -> Result<Coords, String> {
        if [&c.host, &c.owner, &c.repo]
            .iter()
            .any(|seg| unsafe_segment(seg))
        {
            return Err(format!("unsafe path segment in repo spec: {input}"));
        }
        Ok(c)
    };

    // Bare `owner/repo` shorthand: no scheme, no `@`, no `:`.
    if !s.contains("://") && !s.contains('@') && !s.contains(':') {
        let parts: Vec<&str> = s.split('/').filter(|p| !p.is_empty()).collect();
        if parts.len() == 2 {
            return Ok(Parsed {
                coords: checked(Coords {
                    host: "github.com".to_string(),
                    owner: parts[0].to_string(),
                    repo: strip_git(parts[1]),
                })?,
                trimmed_url: None,
            });
        }
        return Err(format!("cannot parse repo spec: {input}"));
    }

    // Reduce every URL form to `host[:port]/owner/.../repo`.
    let rest = if let Some(idx) = s.find("://") {
        s[idx + 3..].to_string()
    } else if let Some(at) = s.find('@') {
        // scp-like git@host:owner/repo -> host/owner/repo
        s[at + 1..].replacen(':', "/", 1)
    } else {
        s.to_string()
    };
    // A browser URL may carry a query or fragment.
    let rest = rest.split(['?', '#']).next().unwrap_or("").to_string();
    // Drop any leading `user@` left over from ssh:// forms.
    let rest = rest.rsplit('@').next().unwrap_or(&rest).to_string();

    let parts: Vec<&str> = rest.split('/').filter(|p| !p.is_empty()).collect();
    if parts.len() < 3 {
        return Err(format!("cannot parse clone URL: {input}"));
    }
    let host = parts[0].split(':').next().unwrap_or(parts[0]).to_string();
    let mut segs: Vec<&str> = parts[1..].to_vec();
    let all_segs = segs.len();
    if let Some(dash) = segs.iter().position(|p| *p == "-") {
        segs.truncate(dash);
    } else if host.eq_ignore_ascii_case("github.com") && segs.len() > 2 {
        segs.truncate(2);
    }
    if segs.len() < 2 {
        return Err(format!("cannot parse clone URL: {input}"));
    }
    let coords = checked(Coords {
        host,
        owner: segs[0].to_string(),
        repo: strip_git(segs[segs.len() - 1]),
    })?;

    // Only a scheme URL can be a browser URL; rebuild it from the kept segments.
    let trimmed_url = match s.find("://") {
        Some(idx) if segs.len() < all_segs => {
            let scheme = &s[..idx];
            let authority = s[idx + 3..].split('/').next().unwrap_or("");
            Some(format!("{scheme}://{authority}/{}", segs.join("/")))
        }
        _ => None,
    };
    Ok(Parsed {
        coords,
        trimmed_url,
    })
}

/// One discovered repo.
pub struct RepoEntry {
    pub path: PathBuf,
    pub host: String,
    pub owner: String,
    pub repo: String,
}

impl RepoEntry {
    /// `host/owner/repo` short label.
    pub fn slug(&self) -> String {
        format!("{}/{}/{}", self.host, self.owner, self.repo)
    }
}

/// Walk `root/<host>/<owner>/<repo>`, keeping only dirs that contain `.git`.
pub fn discover(root: &Path) -> Vec<RepoEntry> {
    let mut out = Vec::new();
    let Ok(hosts) = std::fs::read_dir(root) else {
        return out;
    };
    for h in hosts.flatten() {
        if !h.path().is_dir() {
            continue;
        }
        let host = h.file_name().to_string_lossy().to_string();
        let Ok(owners) = std::fs::read_dir(h.path()) else {
            continue;
        };
        for o in owners.flatten() {
            if !o.path().is_dir() {
                continue;
            }
            let owner = o.file_name().to_string_lossy().to_string();
            let Ok(repos) = std::fs::read_dir(o.path()) else {
                continue;
            };
            for r in repos.flatten() {
                let p = r.path();
                if p.is_dir() && p.join(".git").exists() {
                    out.push(RepoEntry {
                        path: p,
                        host: host.clone(),
                        owner: owner.clone(),
                        repo: r.file_name().to_string_lossy().to_string(),
                    });
                }
            }
        }
    }
    out.sort_by(|a, b| a.path.cmp(&b.path));
    out
}

/// Best-effort `git -C <path> <args...>` returning trimmed stdout, or "".
fn git_out(path: &Path, args: &[&str]) -> String {
    Command::new("git")
        .arg("-C")
        .arg(path)
        .args(args)
        .output()
        .ok()
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .unwrap_or_default()
}

/// `rig repos where` — print the canonical root.
pub fn where_root() -> i32 {
    println!("{}", dev_dir().display());
    crate::exit::OK
}

/// One `repos list --json` row. Runs two `git` commands, so it's the slow part.
fn json_row(e: &RepoEntry) -> serde_json::Value {
    let remote = git_out(&e.path, &["remote", "get-url", "origin"]);
    let dirty = !git_out(&e.path, &["status", "--porcelain"]).is_empty();
    serde_json::json!({
        "path": e.path.display().to_string(),
        "host": e.host,
        "owner": e.owner,
        "repo": e.repo,
        "remote": remote,
        "dirty": dirty,
    })
}

/// Build every row on a few threads (`git status` on a big repo can take a
/// while, and `$DEV_DIR` can hold dozens), keeping `entries` order.
fn json_rows(entries: &[RepoEntry]) -> Vec<serde_json::Value> {
    let workers = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(4)
        .clamp(1, 8);
    let chunk = entries.len().div_ceil(workers).max(1);
    std::thread::scope(|scope| {
        let handles: Vec<_> = entries
            .chunks(chunk)
            .map(|part| scope.spawn(move || part.iter().map(json_row).collect::<Vec<_>>()))
            .collect();
        handles
            .into_iter()
            .flat_map(|h| h.join().unwrap_or_default())
            .collect()
    })
}

/// `rig repos list [--json]`.
pub fn list(json: bool) -> i32 {
    let entries = discover(&dev_dir());
    if json {
        let arr = json_rows(&entries);
        println!("{}", serde_json::to_string_pretty(&arr).unwrap_or_default());
    } else {
        for e in &entries {
            println!("{}", e.slug());
        }
    }
    crate::exit::OK
}

/// `rig repos path <query>` — resolve to exactly one absolute path.
/// Match tiers: (1) exact `repo`, `owner/repo` or `host/owner/repo`;
/// (2) substring of `owner/repo`.
/// Exactly one match -> print path, OK. Zero -> ERR. Many -> ERR (ambiguous).
pub fn resolve_path(query: &str) -> i32 {
    let entries = discover(&dev_dir());
    let full = |e: &RepoEntry| format!("{}/{}", e.owner, e.repo);

    let exact: Vec<&RepoEntry> = entries
        .iter()
        .filter(|e| e.repo == query || full(e) == query || e.slug() == query)
        .collect();
    let chosen = if !exact.is_empty() {
        exact
    } else {
        entries
            .iter()
            .filter(|e| full(e).contains(query) || e.repo.contains(query))
            .collect()
    };

    match chosen.len() {
        1 => {
            println!("{}", chosen[0].path.display());
            crate::exit::OK
        }
        0 => {
            eprintln!(
                "{} repos path: no repo matches '{query}'",
                crate::prog::name()
            );
            crate::exit::ERR
        }
        _ => {
            eprintln!(
                "{} repos path: '{query}' is ambiguous:",
                crate::prog::name()
            );
            for e in &chosen {
                eprintln!("  {}", e.slug());
            }
            crate::exit::ERR
        }
    }
}

/// Best-effort `zoxide add <path>` so a new repo is immediately jumpable.
/// Never fails the caller: missing zoxide or a non-zero exit is ignored.
fn zoxide_add(path: &Path) {
    let _ = Command::new("zoxide").arg("add").arg(path).status();
}

/// `rig repos clone <url-or-shorthand>` — clone into the canonical path.
pub fn clone(spec: &str) -> i32 {
    let parsed = match parse(spec) {
        Ok(p) => p,
        Err(msg) => {
            eprintln!("{} repos clone: {msg}", crate::prog::name());
            return crate::exit::USAGE;
        }
    };
    let coords = &parsed.coords;
    let target = coords.path_under(&dev_dir());

    if target.join(".git").exists() {
        zoxide_add(&target);
        println!("{}", target.display());
        return crate::exit::OK;
    }

    if let Some(parent) = target.parent() {
        if std::fs::create_dir_all(parent).is_err() {
            eprintln!(
                "{} repos clone: cannot create {}",
                crate::prog::name(),
                parent.display()
            );
            return crate::exit::ERR;
        }
    }

    // A full URL clones as given, so an SSH remote keeps SSH auth; only the
    // `owner/repo` shorthand needs a URL built for it, and a browser URL is
    // trimmed back to the repo.
    let url = if let Some(u) = parsed.trimmed_url {
        u
    } else if spec.contains(':') || spec.contains('@') {
        spec.trim().to_string()
    } else {
        coords.https_url()
    };
    let status = Command::new("git")
        .arg("clone")
        .arg(&url)
        .arg(&target)
        .status();
    match status {
        Ok(s) if s.success() => {
            zoxide_add(&target);
            println!("{}", target.display());
            crate::exit::OK
        }
        _ => {
            eprintln!(
                "{} repos clone: git clone failed for {url}",
                crate::prog::name(),
            );
            crate::exit::EXTERNAL
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn coords(h: &str, o: &str, r: &str) -> Coords {
        Coords {
            host: h.into(),
            owner: o.into(),
            repo: r.into(),
        }
    }

    #[test]
    fn parses_https_with_git_suffix() {
        assert_eq!(
            parse_clone_url("https://github.com/acme/widgets.git").unwrap(),
            coords("github.com", "acme", "widgets")
        );
    }

    #[test]
    fn parses_https_without_git_suffix() {
        assert_eq!(
            parse_clone_url("https://github.com/acme/frontend").unwrap(),
            coords("github.com", "acme", "frontend")
        );
    }

    #[test]
    fn parses_scp_like_ssh() {
        assert_eq!(
            parse_clone_url("git@github.com:acme/widgets.git").unwrap(),
            coords("github.com", "acme", "widgets")
        );
    }

    #[test]
    fn parses_ssh_scheme() {
        assert_eq!(
            parse_clone_url("ssh://git@gitlab.com/grp/proj.git").unwrap(),
            coords("gitlab.com", "grp", "proj")
        );
    }

    #[test]
    fn parses_owner_repo_shorthand_as_github() {
        assert_eq!(
            parse_clone_url("acme/widgets").unwrap(),
            coords("github.com", "acme", "widgets")
        );
    }

    #[test]
    fn github_browser_url_keeps_owner_and_repo() {
        let p = parse("https://github.com/acme/widgets/tree/main/src").unwrap();
        assert_eq!(p.coords, coords("github.com", "acme", "widgets"));
        assert_eq!(
            p.trimmed_url.as_deref(),
            Some("https://github.com/acme/widgets")
        );
    }

    #[test]
    fn github_url_with_query_or_fragment() {
        assert_eq!(
            parse_clone_url("https://github.com/acme/widgets?tab=readme#install").unwrap(),
            coords("github.com", "acme", "widgets")
        );
    }

    #[test]
    fn gitlab_browser_url_drops_dash_segments() {
        let p = parse("https://gitlab.com/grp/sub/proj/-/blob/main/README.md").unwrap();
        assert_eq!(p.coords, coords("gitlab.com", "grp", "proj"));
        assert_eq!(
            p.trimmed_url.as_deref(),
            Some("https://gitlab.com/grp/sub/proj")
        );
    }

    #[test]
    fn plain_clone_url_is_not_trimmed() {
        assert!(parse("https://github.com/acme/widgets.git")
            .unwrap()
            .trimmed_url
            .is_none());
        assert!(parse("git@github.com:acme/widgets.git")
            .unwrap()
            .trimmed_url
            .is_none());
    }

    #[test]
    fn rejects_dot_segments() {
        assert!(parse_clone_url("../widgets").is_err());
        assert!(parse_clone_url("acme/..").is_err());
        assert!(parse_clone_url("https://github.com/../..").is_err());
        assert!(parse_clone_url("git@github.com:acme/..").is_err());
    }

    #[test]
    fn rejects_single_token() {
        assert!(parse_clone_url("widgets").is_err());
    }

    #[test]
    fn path_and_url_helpers() {
        let c = coords("github.com", "acme", "widgets");
        assert_eq!(
            c.path_under(Path::new("/root")),
            PathBuf::from("/root/github.com/acme/widgets")
        );
        assert_eq!(c.https_url(), "https://github.com/acme/widgets.git");
    }

    #[test]
    fn dev_dir_honors_env() {
        std::env::set_var("DEV_DIR", "/tmp/somedev");
        assert_eq!(dev_dir(), PathBuf::from("/tmp/somedev"));
        std::env::remove_var("DEV_DIR");
    }
}
