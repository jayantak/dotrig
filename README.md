# dotrig

A single Rust binary that acts as a **workstation + agent control plane**: a
canonical repo layout under `$DEV_DIR`, a Claude Code status line, agent-shell
token-hygiene hooks, AWS SSO helpers, and manifest-driven [chezmoi](https://chezmoi.io)
symlink generation. It shells out to `chezmoi` / `git` / `aws` rather than
wrapping or reimplementing them, and every failure class has a fixed
[exit code](#exit-codes) so agents can branch without parsing stderr.

`dotrig` is the generic core extracted from a personal dotfiles repo. It carries
no machine-specific identity — every path, profile, and account is driven by
environment variables with sensible defaults.

## Install

```sh
brew install jayantak/tap/dotrig
# or
cargo install dotrig
```

## Command tree

```
dotrig version
dotrig repos list [--json]            # every repo under $DEV_DIR as host/owner/repo
dotrig repos path <query>             # resolve a name / owner-repo / fragment to a path
dotrig repos clone <url|owner/repo>   # clone into $DEV_DIR/<host>/<owner>/<repo>
dotrig repos where                    # print $DEV_DIR
dotrig agent statusline               # Claude Code status line (reads JSON on stdin)
dotrig agent hook gh-strip-token      # Claude PreToolUse: strip GITHUB_TOKEN from bare `gh`
dotrig agent hook codex-gh-guard      # Codex PreToolUse: deny bare `gh`, ask to rerun guarded
dotrig agent hook dcg-pre-shell       # Codex/Cursor PreToolUse: bridge to a policy engine
dotrig aws context                    # emit AWS session context when AWS_PROFILE is set
dotrig aws sso [profile]              # refresh per-profile SSO creds; print the creds path
dotrig dots sync-links [--check]      # generate chezmoi symlink templates from manifest.json
dotrig dots commit [msg] [--no-push] [--dry-run]   # commit + push chezmoi source edits
dotrig dots schema <target>           # dump the JSON Schema for a config file
```

Run `dotrig --help` or `dotrig <group> --help` for the authoritative list, or
see [`docs/commands.md`](docs/commands.md) for the full per-subcommand
reference (flags, environment gating, exit codes).

## Environment contract

`dotrig` reads no config files; behavior is driven by environment variables.

| Group | Variable | Effect |
|---|---|---|
| repos | `DEV_DIR` | Codebase root (default `~/src`). |
| statusline | `CLAUDE_STATUSLINE_NO_PR` | Set to drop the PR segment. |
| statusline | `CLAUDE_STATUSLINE_NO_CTX` | Set to drop the context segment. |
| statusline | `AWS_PROFILE_PRETTY` | Renders an AWS segment when set. |
| statusline | `AWS_PROMPT_WARN` / `AWS_PROMPT_COLOR` / `AWS_PROMPT_EXPIRY` | AWS segment color + expiry. |
| statusline | `SST_STAGE` | Renders an SST stage segment when set. |
| aws context | `AWS_PROFILE`, `AGENT_NAME` | Emits context only when `AWS_PROFILE` is set. |
| hooks | `DCG_BIN` | Policy-engine binary for `dcg-pre-shell` (default `dcg`). |
| hooks | `DCG_TIMEOUT_MS` | Kill `$DCG_BIN` and allow after this many ms (default `30000`). |
| dots | `RIG_SYNC_ROOT` | chezmoi source root for `sync-links` (default: `chezmoi source-path`). |
| dots | `RIG_SOURCE_PATH` | chezmoi source repo for `commit` (default: `chezmoi source-path`). |

## Wiring the hooks

`dotrig agent statusline` and the `agent hook` filters read a JSON payload on
stdin and write JSON on stdout, matching the Claude Code / Codex / Cursor hook
contracts. Point your agent config at the binary:

**Claude Code** (`settings.json`):

```json
{
  "statusLine": { "type": "command", "command": "dotrig agent statusline" },
  "hooks": {
    "PreToolUse": [
      { "matcher": "Bash", "hooks": [
        { "type": "command", "command": "dotrig agent hook gh-strip-token" }
      ] }
    ]
  }
}
```

**Codex / Cursor** hook config:

```json
{ "type": "command", "command": "dotrig agent hook dcg-pre-shell" }
```

The `dcg-pre-shell` hook bridges a Bash command through an external policy engine
named by `DCG_BIN` (speaking the Claude hook JSON protocol) and degrades to
*allow* on every failure path.

## Manifest & sync-links

`dotrig dots sync-links` generates chezmoi symlink templates from an
`agents-source/manifest.json`. The schema is self-documenting:

```sh
dotrig dots schema manifest
```

The manifest's optional `links` block overrides the directory conventions
(`source_root`, `skills_target`, `bin_target`); omit it to accept the defaults.
The schema is versioned (`version`, default 1); additive fields bump the crate
minor, and a shape break bumps `version`.

## Exit codes

| Code | Meaning |
|---|---|
| 0 | Success. |
| 1 | Generic/unexpected error. |
| 2 | Bad usage / invalid arguments. |
| 3 | A drift/validation check found a mismatch (a non-crash "no"). |
| 4 | A required external tool (chezmoi, git, aws) was missing or failed. |

## Contributing

Working on dotrig itself (build/test/validate commands, module layout,
release process)? See [`AGENTS.md`](AGENTS.md) and
[`docs/architecture.md`](docs/architecture.md).

## License

MIT — see [`LICENSE`](LICENSE).
