# Architecture

How dotrig's modules fit together. For what each command does, see
[`commands.md`](commands.md); for build/test commands and conventions, see
[`../AGENTS.md`](../AGENTS.md).

## Module map

```
src/
  bin/dotrig.rs     entry point: calls dotrig::run(), nothing else
  lib.rs            CLI shape (clap enums) + dispatch_* routing; exported so
                     a downstream binary can compose these commands
  exit.rs           the 5 shared exit-code constants
  prog.rs           reads the running binary's own name, for error messages
  repo.rs           shared chezmoi source-root resolution (RIG_SYNC_ROOT env
                     override, else `chezmoi source-path`)
  manifest.rs       typed model + JSON Schema for agents-source/manifest.json
  commands/
    repos.rs         $DEV_DIR discovery, path resolution, clone
    statusline.rs    Claude Code status line renderer
    aws_context.rs   AWS session context banner
    aws_sso.rs       per-profile SSO credential refresh
    dcg_pre_shell.rs Codex/Cursor -> dcg policy engine bridge
    agent_sync.rs    commit+push wrapper for the chezmoi source repo
    sync_links.rs    manifest.json -> chezmoi symlink template generator
    schema.rs        JSON Schema dump for config targets
    hooks/
      mod.rs             shared stdin/regex helpers for the two hook filters
      gh_strip_token.rs  Claude PreToolUse: rewrite bare `gh`
      codex_gh_guard.rs  Codex PreToolUse: deny bare `gh`
```

`src/lib.rs` only holds the `clap` derive types and thin `dispatch_*` match
arms; it deliberately contains no business logic so a downstream composed
binary can `#[command(subcommand)]` these enums into its own CLI without
duplicating flag definitions. Each `commands/*.rs` module owns everything for
its slice: argument handling below the clap layer, the actual work, and the
exit-code decision. Most `run()` entry points return `i32` — that return
value is threaded straight back through `dispatch_*` and into
`std::process::exit` in `lib.rs::run()`.

## Composition model

Because the subcommand enums (`ReposCmd`, `AgentCmd`, `AwsCmd`, `DotsCmd`) and
their `dispatch_*` functions are `pub`, a separate crate can depend on
`dotrig` as a library and nest these subcommands under its own top-level CLI
(e.g. a private `rig` binary that adds org-specific subcommands alongside
dotrig's generic ones). This is why [`src/prog.rs`](../src/prog.rs) reads the
*running* binary's name rather than hardcoding `"dotrig"` — user-facing error
messages self-report correctly whichever binary embeds these commands.

## Manifest & sync-links

`dotrig dots sync-links` is the most involved command; the manifest schema
(`src/manifest.rs`) and the generator (`src/commands/sync_links.rs`) are
tightly coupled, so understanding one requires the other.

**`Manifest`** (`agents-source/manifest.json`) declares two kinds of
generated symlink:

- `codex_skills: [CodexSkill]` — skills symlinked into a skills directory.
  Each entry is either a bare name string, or `{name, source}` where `source`
  overrides the default location.
- `path_entries: [PathEntry]` — helper binaries symlinked onto `PATH`. Each
  entry is `{name, source}`; `source` is required (no default).

**Source resolution** (`resolve_source` / `resolve_skill` in
`sync_links.rs`) is the same three-way branch for both entry kinds:

| `source` form | On-disk path checked | Template body written |
|---|---|---|
| omitted (skills only) | `<source_root>/skills/<name>` | `{{ .chezmoi.sourceDir }}/<source_root>/skills/<name>` |
| repo-relative (`"foo/bar"`) | `<chezmoi-root>/foo/bar` | `{{ .chezmoi.sourceDir }}/foo/bar` |
| `~/...` or `$HOME/...` | `$HOME/...` | `{{ .chezmoi.homeDir }}/...` |
| absolute (`/...`) | the literal path | the literal path, unchanged |

The `~/`/`$HOME/`/absolute forms exist so a skill or PATH helper can live in
an external clone outside the chezmoi source tree while sync-links still
generates a correct chezmoi template for it.

**`links` block** (`Manifest.links`, defaults `source_root: "agents-source"`,
`skills_target: "dot_codex/skills"`, `bin_target: "dot_local/bin"`) lets a
manifest override where sync-links writes templates, without changing the
generator. Omitting `links` entirely reproduces today's defaults
byte-for-byte — this is deliberate backward compatibility with the manifest's
Python-era predecessor.

**Drift detection** (`sync_links::drift`, reused by both `--check` and by
callers embedding dotrig as a library for their own `validate`/`doctor`
commands) computes:

- *changed*: expected template paths whose on-disk content doesn't match.
- *stale*: `symlink_*.tmpl` files under `skills_target`/`bin_target` that
  exist on disk but aren't in the expected set — i.e. orphaned from a
  manifest entry that was removed.

`version` in the manifest is reserved for a future shape-breaking change (an
additive field bumps the crate's minor version and keeps `version: 1`; a
shape break bumps `version`). `Manifest::load` enforces it: a `version` newer
than `manifest::SUPPORTED_VERSION` (or `0`) is refused with an "upgrade"
message, so an old binary never renders templates from a shape it doesn't
understand.

Every skill and PATH-entry `name` must be a single file name (no `/`, `\`,
`.`, `..` or control characters), since it becomes `symlink_<name>.tmpl`.

## Why shell out instead of reimplement

`dotrig` deliberately does not vendor `git`, `chezmoi`, or `aws` logic — every
command that needs one spawns the real binary (`std::process::Command`) and
maps its exit status to dotrig's own exit codes. This keeps dotrig thin and
means its behavior tracks whatever `git`/`chezmoi`/`aws` version is actually
installed, at the cost of those tools being runtime dependencies (tests that
exercise them, e.g. `tests/repos.rs`'s git-backed cases, need those binaries
on `PATH`).

## Testing approach

- **Unit tests** (`#[cfg(test)] mod tests` inside `src/commands/*.rs`) cover
  pure logic with no process spawning — e.g. `repos.rs`'s `parse_clone_url`,
  `aws_sso.rs`'s browser-resolution precedence.
- **Integration tests** (`tests/*.rs`, using `assert_cmd`) invoke the built
  `dotrig` binary end-to-end: real stdin/stdout, real temp directories, and
  (where unavoidable, e.g. git-backed repo discovery) real subprocess calls
  to `git`. These are the tests that pin frozen output formats (statusline
  ANSI codes, `dcg-pre-shell`'s exact JSON) — treat a test change in these
  files as a signal you may be about to break a downstream consumer, not just
  a fixture update.
