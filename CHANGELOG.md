# Changelog

All notable changes to `dotrig`. Versions follow semver for a 0.x crate: a
patch bump may add features; anything that changes a frozen output shape or an
exit code waits for a minor bump.

## Unreleased

Not yet tagged. The `rig` binary in jayantak/dotfiles pins dotrig by git
`rev`, so it picks these up by bumping that rev (or the crates.io version once
tagged).

### Fixed

- **gh token hooks missed multi-line commands.** `gh-strip-token` and
  `codex-gh-guard` only matched `gh` at the very start of the command (the
  shell originals were line-based), so `cd repo\ngh pr view` kept the PAT.
  They now match at every line start (with indentation), after `|`/`;`/`&`,
  and inside `$(…)`/backticks. `codex-gh-guard` also denies a command where
  one `gh` run is guarded but another isn't.
- **Manifest `version` is enforced.** A manifest with `version` 0 or newer than
  this binary supports is refused instead of silently rendered.
- **sync-links entry names** must be a single file name (no `/`, `\`, `.`,
  `..`, control characters).
- **`repos clone`** refuses specs with `.`/`..`/empty segments (they could
  write outside `$DEV_DIR`), and accepts browser URLs
  (`github.com/o/r/tree/main`, GitLab `…/-/…`, query/fragment), cloning the
  trimmed repo URL.
- **`repos clone git@…`** clones the URL as given, so an SSH remote keeps SSH
  auth (it used to be rebuilt as https).
- **`repos path`** matches the full `host/owner/repo` slug that `repos list`
  prints.
- **`dots commit --dry-run`** says "no changes to commit" on a clean tree,
  like the real run.
- **statusline** no longer shows a dirty `*` for a fresh repo with no commits.

### Added

- AGENTS.md, `docs/commands.md` and `docs/architecture.md` for agents working
  on the repo; this changelog and `ROADMAP.md`.
- `DCG_TIMEOUT_MS` (default 30000): `dcg-pre-shell` kills a hung policy
  engine and allows, like its other failure paths.
- CI builds rustdoc with warnings as errors.
- Tests for the gh hooks, `aws context`, `dots commit`, the statusline
  context segment, and the new parsing rules.

### Changed

- statusline reads the transcript from the end to find the context size
  (same output, much less work on long sessions).
- `repos list --json` runs its per-repo `git` calls on up to 8 threads (same
  output order).
- clap help for `repos clone` and the manifest schema's `name` descriptions
  now show backticks around path patterns (rustdoc fix).

## 0.2.0 — 2026-07-13

- `sync-links`: `codex_skills` and `path_entries` sources may live outside the
  chezmoi source tree (absolute or `~`/`$HOME`-relative).

## 0.1.x

- Initial public release, cargo-dist release workflow, crates.io publish job.
