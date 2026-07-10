//! Port of claude-aws-session-context: emit AWS session context for an agent
//! launched via an AWS wrapper that exported AWS_PROFILE. Silent when unset.
use std::env;

pub fn run() -> i32 {
    let Ok(profile) = env::var("AWS_PROFILE") else {
        return crate::exit::OK;
    };
    if profile.is_empty() {
        return crate::exit::OK;
    }
    let agent = env::var("AGENT_NAME").unwrap_or_else(|_| "Claude".to_string());
    print!(
        "AWS session context: this {agent} session is authenticated for AWS profile \"{profile}\" via env credentials (AWS_ACCESS_KEY_ID, AWS_SECRET_ACCESS_KEY, AWS_SESSION_TOKEN are set in the environment).\n\n\
- Run `aws` CLI commands without `--profile` so they use the active env credentials.\n\
- Other profiles in `~/.aws/config` are NOT authenticated in this session.\n\
- For a different AWS account, ask the user to exit and relaunch via the appropriate wrapper.\n"
    );
    crate::exit::OK
}
