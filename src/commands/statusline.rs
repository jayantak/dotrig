//! Port of claude-statusline: render Claude Code's one-line status footer.
//! Output is best-effort per segment and carries NO trailing newline.
use serde_json::Value;
use std::io::Read;
use std::process::Command;

fn color_code(name: &str) -> u8 {
    match name {
        "black" => 30,
        "red" => 31,
        "green" => 32,
        "yellow" => 33,
        "blue" => 34,
        "magenta" => 35,
        "cyan" => 36,
        "white" => 37,
        _ => 39,
    }
}
fn paint(name: &str, text: &str) -> String {
    format!("\u{1b}[{}m{}\u{1b}[0m", color_code(name), text)
}
fn dim(text: &str) -> String {
    format!("\u{1b}[2m{}\u{1b}[0m", text)
}

fn jq_get(v: &Value, a: &str, b: &str) -> String {
    v.get(a)
        .and_then(|x| x.get(b))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

fn short_dir(p: &str) -> String {
    let home = std::env::var("HOME").unwrap_or_default();
    if !home.is_empty() && p == home {
        "~".to_string()
    } else if !home.is_empty() && p.starts_with(&format!("{home}/")) {
        format!("~/{}", &p[home.len() + 1..])
    } else {
        p.to_string()
    }
}

fn git(cwd: &str, args: &[&str]) -> Option<std::process::Output> {
    Command::new("git")
        .arg("-C")
        .arg(cwd)
        .args(args)
        .output()
        .ok()
}

fn which(bin: &str) -> bool {
    std::env::var("PATH")
        .map(|path| std::env::split_paths(&path).any(|d| d.join(bin).is_file()))
        .unwrap_or(false)
}

pub fn run() -> i32 {
    let mut raw = String::new();
    let _ = std::io::stdin().read_to_string(&mut raw);
    let v: Value = serde_json::from_str(&raw).unwrap_or(Value::Null);

    let model = jq_get(&v, "model", "display_name");
    let model_id = jq_get(&v, "model", "id");
    let mut cwd = jq_get(&v, "workspace", "current_dir");
    let transcript = v
        .get("transcript_path")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    if cwd.is_empty() {
        cwd = std::env::var("PWD").unwrap_or_default();
    }
    let dir = short_dir(&cwd);

    // git segment
    let mut git_seg = String::new();
    let branch = git(&cwd, &["symbolic-ref", "--quiet", "--short", "HEAD"])
        .filter(|o| o.status.success())
        .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        .or_else(|| {
            git(&cwd, &["rev-parse", "--short", "HEAD"])
                .filter(|o| o.status.success())
                .map(|o| String::from_utf8_lossy(&o.stdout).trim().to_string())
        });
    if let Some(b) = branch {
        let dirty = git(&cwd, &["diff", "--quiet", "--ignore-submodules", "HEAD"])
            .map(|o| if o.status.success() { "" } else { "*" })
            .unwrap_or("");
        git_seg = format!(" ({b}{dirty})");
    }

    // pr segment
    let mut pr_seg = String::new();
    let want_pr = std::env::var("CLAUDE_STATUSLINE_NO_PR").is_err();
    if want_pr && !git_seg.is_empty() && which("gh") {
        if let Ok(o) = Command::new("gh")
            .current_dir(&cwd)
            .args(["pr", "view", "--json", "number", "-q", ".number"])
            .output()
        {
            let pr = String::from_utf8_lossy(&o.stdout).trim().to_string();
            if !pr.is_empty() {
                pr_seg = format!(" {}", paint("magenta", &format!("#{pr}")));
            }
        }
    }

    // aws segment
    let mut aws_seg = String::new();
    if let Ok(pretty) = std::env::var("AWS_PROFILE_PRETTY") {
        if !pretty.is_empty() {
            let color = std::env::var("AWS_PROMPT_WARN")
                .or_else(|_| std::env::var("AWS_PROMPT_COLOR"))
                .unwrap_or_else(|_| "yellow".to_string());
            let mut text = format!("aws:{pretty}");
            if let Ok(exp) = std::env::var("AWS_PROMPT_EXPIRY") {
                if !exp.is_empty() {
                    text = format!("{text} {exp}");
                }
            }
            aws_seg = format!(" {}", paint(&color, &text));
        }
    }

    // sst segment
    let mut sst_seg = String::new();
    if let Ok(stage) = std::env::var("SST_STAGE") {
        let user = std::env::var("USER").unwrap_or_default();
        if !stage.is_empty() && stage != user {
            sst_seg = format!(" {}", dim(&format!("sst:{stage}")));
        }
    }

    // ctx segment
    let mut ctx_seg = String::new();
    let want_ctx = std::env::var("CLAUDE_STATUSLINE_NO_CTX").is_err();
    if want_ctx && !transcript.is_empty() {
        if let Ok(text) = std::fs::read_to_string(&transcript) {
            let mut last: Option<u64> = None;
            for line in text.lines() {
                if let Ok(j) = serde_json::from_str::<Value>(line) {
                    if j.get("type").and_then(Value::as_str) == Some("assistant") {
                        if let Some(u) = j.get("message").and_then(|m| m.get("usage")) {
                            let used = u.get("input_tokens").and_then(Value::as_u64).unwrap_or(0)
                                + u.get("cache_creation_input_tokens")
                                    .and_then(Value::as_u64)
                                    .unwrap_or(0)
                                + u.get("cache_read_input_tokens")
                                    .and_then(Value::as_u64)
                                    .unwrap_or(0);
                            last = Some(used);
                        }
                    }
                }
            }
            if let Some(used) = last {
                if used > 0 {
                    let (limit, label) = if model_id.contains("[1m]") || model_id.contains("-1m") {
                        (1_000_000u64, "1M")
                    } else {
                        (200_000u64, "200k")
                    };
                    let k = used / 1000;
                    let pct = used * 100 / limit;
                    let color = if pct >= 80 {
                        "red"
                    } else if pct >= 60 {
                        "yellow"
                    } else {
                        "default"
                    };
                    ctx_seg = format!(" {}", paint(color, &format!("ctx:{k}k/{label}")));
                }
            }
        }
    }

    let model_disp = if model.is_empty() {
        "claude".to_string()
    } else {
        model
    };
    print!(
        "{}{} {}{}{}{}{}",
        dim(&model_disp),
        ctx_seg,
        dir,
        git_seg,
        pr_seg,
        aws_seg,
        sst_seg
    );
    crate::exit::OK
}
