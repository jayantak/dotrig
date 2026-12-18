# ROADMAP

Where dotrig stands and what to pick up next. Kept current by whoever works on
the repo (human or agent); read this, `AGENTS.md`, and `CHANGELOG.md` first.

## Status (2026-12-18)

- `main` is green on CI (fmt, clippy `-D warnings`, tests, rustdoc
  `-D warnings`; ubuntu + macOS).
- Last tag: **v0.2.0**. Everything under "Unreleased" in `CHANGELOG.md` is on
  `main` but not published to crates.io / the Homebrew tap.
- Consumer: `rig` in jayantak/dotfiles composes dotrig's subcommands and pins
  it by git `rev` (`rig/Cargo.toml`). Its comment says to switch back to a
  crates.io version once dotrig 0.2.1 exists.
- No open issues on GitHub.

## Done in the Dec 2026 pass

See `CHANGELOG.md` → Unreleased for the full list. In short: the gh token
hooks now catch `gh` on every line and inside `$(…)`; manifest `version` and
entry names are validated; `repos clone` refuses `..` and accepts browser
URLs; `repos path` takes the full slug; `dots commit --dry-run` reports a
clean tree; `dcg-pre-shell` has a timeout; statusline is faster on long
transcripts and no longer marks fresh repos dirty; `repos list --json` is
parallel; rustdoc is checked in CI; tests added for every command group.

## Next steps

### Needs Jay's OK first

1. **Release 0.2.1.** Bump `version` in `Cargo.toml`, move "Unreleased" in
   `CHANGELOG.md` under `0.2.1`, commit, tag `v0.2.1`, push the tag
   (release.yml builds archives + the Homebrew formula; publish-crates.yml
   publishes if `CARGO_REGISTRY_TOKEN` is set). Then point dotfiles'
   `rig/Cargo.toml` at `dotrig = "0.2.1"`.
2. **Write `~/.aws/sso-creds-<profile>.sh` with mode 0600.** It holds AWS
   session keys and is written with the default umask (usually 0644), as is
   the legacy `sso-creds.sh` copy. Changes how a secret file is stored, so it
   waits for a yes.
3. **Redact credentials in `repos clone` errors.** On failure the message
   prints the URL as given; an `https://user:token@host/…` URL would echo the
   token to stderr. Strip userinfo from the printed URL.

### Breaking (save for 0.3.0)

- `aws sso` with no profile exits `ERR` (1); every other usage error exits
  `USAGE` (2). Tests and docs pin 1 today.
- `dots commit` prints `chezmoi-agent-sync:` (the old script's name) instead
  of the binary name used everywhere else.
- `repo::source_root()` and `sync_links::root()` duplicate the chezmoi
  source-path lookup with different error text; merge them behind one helper
  that takes a context label.

### Ideas, not started

- Nested GitLab groups: `grp/sub/proj` clones to `<host>/grp/proj`, so two
  repos with the same first and last segments collide. A fix needs `discover`
  to walk deeper than three levels.
- `statusline`: the context limit is inferred from the model id (`[1m]` /
  `-1m` → 1M, else 200k). If Claude Code's status-line JSON carries the
  window size, prefer that.
- `statusline`: `gh pr view` runs on every render; a short-lived cache keyed
  by repo + branch would cut latency.
- `skill_destinations` in the manifest is parsed but nothing validates that
  its `skills` exist.

## How to work here

- Pre-push checks (all must pass, same as CI):
  `cargo fmt --check && cargo clippy --all-targets -- -D warnings && cargo test && RUSTDOCFLAGS="-D warnings" cargo doc --no-deps`
- Frozen output: hook JSON shapes, `sync-links` templates/report text, exit
  codes. See AGENTS.md "Non-obvious conventions" before touching them.
- Before changing `sync_links`, run `dots sync-links --check` against the real
  dotfiles `home/` dir with the old and new binary and diff the output.
