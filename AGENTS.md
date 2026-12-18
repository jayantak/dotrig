# AGENTS.md — working on this repo

`dotrig` is a single Rust binary published to crates.io and a Homebrew tap
(`jayantak/tap/dotrig`). It's a **workstation + agent control plane**:
canonical repo layout under `$DEV_DIR`, a Claude Code status line, agent-shell
token-hygiene hooks, AWS SSO helpers, and manifest-driven chezmoi symlink
generation. It shells out to `chezmoi` / `git` / `aws` / `zoxide` rather than
wrapping them, and every failure class has a fixed exit code (see
[`src/exit.rs`](src/exit.rs)) so calling agents can branch on the code instead
of parsing stderr.

It is the generic core extracted from a personal dotfiles repo: no
machine-specific identity, every path/profile/account is env-var driven. A
downstream binary (e.g. a private `rig` that adds FloSports-specific
subcommands) can compose dotrig's `Commands`/`dispatch_*` exports alongside
its own — see the doc comment at the top of [`src/lib.rs`](src/lib.rs).

**Start with [`ROADMAP.md`](ROADMAP.md)** (status, decisions waiting on Jay,
next steps) and [`CHANGELOG.md`](CHANGELOG.md) (what's on `main` but not yet
released). Update both when you change behavior.

## Build, test, validate

```sh
cargo build
cargo test                              # unit tests (src/**) + integration tests (tests/*.rs)
cargo clippy --all-targets -- -D warnings
cargo fmt --check
RUSTDOCFLAGS="-D warnings" cargo doc --no-deps
```

All five run in CI (`.github/workflows/ci.yml`) on `ubuntu-latest` and
`macos-latest`. Run all five locally before pushing — CI is the bar, not
a suggestion.

## Command surface — where to look

Each subcommand group is a `clap::Subcommand` enum in [`src/lib.rs`](src/lib.rs)
wired to a `dispatch_*` function, with one module per leaf command under
[`src/commands/`](src/commands/). To find or change a command's behavior, go
straight to its module — `src/lib.rs` only declares the CLI shape and routes.

| Group | Enum in `src/lib.rs` | Implementation |
|---|---|---|
| `dotrig repos ...` | `ReposCmd` | [`src/commands/repos.rs`](src/commands/repos.rs) |
| `dotrig agent statusline` | `AgentCmd` | [`src/commands/statusline.rs`](src/commands/statusline.rs) |
| `dotrig agent hook gh-strip-token` | `HookCmd` | [`src/commands/hooks/gh_strip_token.rs`](src/commands/hooks/gh_strip_token.rs) |
| `dotrig agent hook codex-gh-guard` | `HookCmd` | [`src/commands/hooks/codex_gh_guard.rs`](src/commands/hooks/codex_gh_guard.rs) |
| `dotrig agent hook dcg-pre-shell` | `HookCmd` | [`src/commands/dcg_pre_shell.rs`](src/commands/dcg_pre_shell.rs) |
| `dotrig aws context` / `aws sso` | `AwsCmd` | [`src/commands/aws_context.rs`](src/commands/aws_context.rs), [`src/commands/aws_sso.rs`](src/commands/aws_sso.rs) |
| `dotrig dots sync-links` | `DotsCmd` | [`src/commands/sync_links.rs`](src/commands/sync_links.rs) + [`src/manifest.rs`](src/manifest.rs) (typed schema) |
| `dotrig dots commit` | `DotsCmd` | [`src/commands/agent_sync.rs`](src/commands/agent_sync.rs) |
| `dotrig dots schema <target>` | `DotsCmd` | [`src/commands/schema.rs`](src/commands/schema.rs) |

Full per-subcommand reference (flags, env vars, exit codes, examples):
[`docs/commands.md`](docs/commands.md). Module/data-flow map:
[`docs/architecture.md`](docs/architecture.md). User-facing install/usage:
[`README.md`](README.md).

## Non-obvious conventions

- **Every command reads env vars, never a config file.** Adding a new
  behavior toggle means a new env var (documented in the README's
  "Environment contract" table), not a config schema — except
  `agents-source/manifest.json`, which is the one exception and has its own
  typed model in `src/manifest.rs` + `dotrig dots schema manifest`.
- **Fixed exit codes are part of the API.** Reuse the constants in
  `src/exit.rs` (`OK`, `ERR`, `USAGE`, `CHECK_FAILED`, `EXTERNAL`); don't
  invent new raw integers. `CHECK_FAILED` (3) is reserved for drift/validation
  "no" results (e.g. `sync-links --check`), `EXTERNAL` (4) for a missing/failed
  external tool.
- **Hook/statusline output shape is frozen.** `dcg_pre_shell.rs` and the
  `hooks/` modules were ported from shell scripts and their exact JSON key
  order / spacing / trailing-newline behavior is intentional (see the module
  doc comments) — downstream agent configs may depend on byte-for-byte output.
  Don't "clean up" the JSON construction without checking the module comment
  first.
- **`sync_links.rs` output is a byte-identical port of a Python predecessor**
  (`dotfiles-sync-agent-links`). Template bodies and the changed/stale
  reporting format are load-bearing for the consuming chezmoi repo — see the
  module doc comment before changing generated content.
- **Use `crate::prog::name()`, not a hardcoded `"dotrig"`,** in user-facing
  error messages — it reads the running binary's name so a downstream
  composed binary's errors self-report correctly.
- Business logic lives in `src/commands/*.rs` functions that return `i32`;
  `src/bin/dotrig.rs` is a two-line entry point. Keep new commands testable by
  following that split (pure logic returns a value / exit code; the `run()`
  fn does I/O).

## Release / publish

Tag-triggered, not push-to-main-triggered:

- `.github/workflows/release.yml` — cargo-dist (`v0.32.0`, pinned in
  `dist-workspace.toml`) builds cross-platform archives and a Homebrew formula
  on tags matching `v[0-9]+.[0-9]+.[0-9]+*`, publishing to the
  `jayantak/homebrew-tap` tap.
  `dist-workspace.toml` also inherits `[profile.dist]` from `Cargo.toml`
  (release + thin LTO) — keep those two files in sync if you touch either.
- `.github/workflows/publish-crates.yml` — publishes to crates.io on the same
  tag pattern, but no-ops cleanly if `CARGO_REGISTRY_TOKEN` isn't configured.
- Bump `version` in `Cargo.toml`, commit, tag `vX.Y.Z`, push the tag — do not
  hand-edit `Cargo.lock` version-only.
