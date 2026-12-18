# Command reference

Per-subcommand reference for the `dotrig` binary. For install and a quick
overview see [`README.md`](../README.md); for how the modules fit together
see [`architecture.md`](architecture.md).

Every command follows the same contract: no config file, behavior driven by
environment variables, and a fixed [exit code](#exit-codes) per failure
class.

## `dotrig version`

Prints `dotrig <version>` and exits 0. No flags, no environment inputs.

## `dotrig repos`

Standardized codebase layout: every repo lives at
`$DEV_DIR/<host>/<owner>/<repo>` (default `$DEV_DIR` is `$HOME/src`), and a
directory only counts as a repo if it contains a `.git` entry.

### `dotrig repos where`

Prints the resolved `$DEV_DIR` and exits `OK`.

### `dotrig repos list [--json]`

Walks `$DEV_DIR` three levels deep (`host/owner/repo`) and lists every match.

- Plain mode: one `host/owner/repo` slug per line.
- `--json`: an array of `{path, host, owner, repo, remote, dirty}`. `remote`
  is `git remote get-url origin` (empty string if it fails); `dirty` is
  whether `git status --porcelain` produced output.

Always exits `OK`, even with zero repos found.

### `dotrig repos path <query>`

Resolves `query` to exactly one absolute repo path, for shelling into
`cd $(dotrig repos path <query>)`. Two match tiers, first non-empty tier
wins:

1. **Exact**: `query` equals the repo's bare name, its `owner/repo`, or its
   full `host/owner/repo` slug (as `repos list` prints it).
2. **Fuzzy**: `query` is a substring of `owner/repo` or of the repo name.

| Matches | Behavior | Exit |
|---|---|---|
| Exactly 1 | Prints the absolute path | `OK` |
| 0 | `no repo matches '<query>'` on stderr | `ERR` |
| 2+ | `'<query>' is ambiguous:` + the candidate slugs, on stderr | `ERR` |

### `dotrig repos clone <url-or-owner/repo>`

Parses a clone URL or `owner/repo` shorthand, clones into
`$DEV_DIR/<host>/<owner>/<repo>`, and prints that path on success.

Accepted spec forms (see `parse_clone_url` in
[`src/commands/repos.rs`](../src/commands/repos.rs)):

- `https://host/owner/repo(.git)`
- `ssh://git@host/owner/repo(.git)`
- scp-like `git@host:owner/repo(.git)`
- bare `owner/repo` — assumes `github.com`
- a browser URL: `https://github.com/owner/repo/tree/main/…` keeps the first
  two path segments (GitHub repos are always `owner/repo`), and a GitLab
  `…/repo/-/blob/…` URL drops everything from the `-` segment on. A query or
  fragment is ignored. The trimmed URL is what gets cloned.

Full URLs otherwise clone exactly as given (an SSH URL keeps SSH auth); only
the shorthand is expanded to `https://github.com/owner/repo.git`. A spec whose
host, owner or repo would be empty, `.`, `..` or contain `\` is refused
(`USAGE`), so a spec can never write outside `$DEV_DIR`. For nested GitLab
groups (`grp/sub/proj`) only the first and last segments name the directory
(`<host>/grp/proj`).

If the target directory already has a `.git` entry, clone is a no-op (prints
the existing path, still `OK`) — safe to call repeatedly. On a fresh clone it
also best-effort runs `zoxide add <path>`; a missing `zoxide` or non-zero exit
is silently ignored.

| Failure | Exit |
|---|---|
| Spec doesn't parse, or has an unsafe segment | `USAGE` |
| Can't create the parent directory | `ERR` |
| `git clone` fails | `EXTERNAL` |

## `dotrig agent statusline`

Renders one line for Claude Code's `statusLine` hook. Reads a JSON payload on
stdin (`{model: {display_name, id}, workspace: {current_dir}, transcript_path}`)
and writes the rendered line to stdout with **no trailing newline** — the
contract Claude Code expects.

Segments, in order, each best-effort (a segment that can't be computed is
simply omitted, never a hard failure):

| Segment | Source | Gate |
|---|---|---|
| model | dimmed `model.display_name` (falls back to `claude`) | always |
| ctx | `ctx:<used-tokens-in-k>/<200k\|1M>`, colored by % of context used (red ≥80%, yellow ≥60%) | `transcript_path` readable and `CLAUDE_STATUSLINE_NO_CTX` unset |
| dir | `cwd` shortened to `~/...` when under `$HOME` | always |
| git | ` (<branch-or-short-sha><*-if-dirty>)` | cwd is a git repo |
| pr | magenta `#<number>` via `gh pr view` | git segment present, `gh` on `PATH`, `CLAUDE_STATUSLINE_NO_PR` unset |
| aws | colored `aws:<AWS_PROFILE_PRETTY>[ <AWS_PROMPT_EXPIRY>]` | `AWS_PROFILE_PRETTY` set |
| sst | dim `sst:<SST_STAGE>` | `SST_STAGE` set and differs from `$USER` |

The 1M-vs-200k context limit is chosen by whether `model.id` contains
`[1m]` or `-1m`.

## `dotrig agent hook <name>`

PreToolUse filters. Each reads a hook-shaped JSON payload on stdin and writes
a hook-shaped JSON response to stdout; all default to a safe allow/no-op on
malformed input rather than failing the calling agent's tool call.

### `gh-strip-token`

Claude Code hook. If `tool_input.command` contains a bare `gh` invocation
(matched at the start of any line, after optional indentation, after a
`|`/`;`/`&` run, or inside a `$(…)` / backtick substitution — see `GH_PREFIX`
and `contains_bare_gh` in
[`src/commands/hooks/mod.rs`](../src/commands/hooks/mod.rs)),
rewrites it to `env -u GITHUB_TOKEN -u GH_TOKEN gh ...` so `gh` falls back to
keyring auth instead of a shell-exported PAT, and returns the rewrite via
`hookSpecificOutput.updatedInput.command`. No match → prints `{}`.

### `codex-gh-guard`

Codex hook. Codex can't rewrite tool input, so instead of rewriting it denies:
if the command contains any bare `gh` invocation (same matching as
`gh-strip-token`; a `gh` already behind `env -u GITHUB_TOKEN …` never counts as
bare, but one guarded run doesn't excuse another bare one), responds with `permissionDecision: "deny"` and a reason telling
the agent to rerun with the `env -u GITHUB_TOKEN -u GH_TOKEN gh ...` prefix.
Empty command → exits `OK` with no stdout at all (matches the original shell
hook's silent pass-through).

### `dcg-pre-shell`

Codex/Cursor hook. Bridges a Bash command through an external policy engine
(`$DCG_BIN`, default `dcg`), which must speak the Claude PreToolUse hook JSON
protocol. Builds `{"tool_name": "Bash", "tool_input": {"command": <cmd>}}`,
pipes it to `$DCG_BIN` on stdin, and maps its `hookSpecificOutput.permissionDecision`
back to this hook's own allow/deny shape.

**Degrades to allow on every failure path** — unparsable stdin, empty
command, `$DCG_BIN` not spawnable, no output, unparsable output, or
`$DCG_BIN` still running after `DCG_TIMEOUT_MS` (default `30000`; the engine
is killed). The only way
to get a deny is an explicit `permissionDecision: "deny"` from `$DCG_BIN`.
Also honors the payload's top-level `cwd` by `chdir`-ing into it before
invoking `$DCG_BIN`, best-effort. (This hook reads the Codex/Cursor shape: the
command and cwd are top-level `command` / `cwd`, not under `tool_input`.)

The exact JSON key order and spacing in the allow/deny responses is frozen
(ported from a shell/jq implementation); don't reformat it without checking
downstream consumers.

## `dotrig aws`

### `dotrig aws context`

Emits a human-readable note about the active AWS session — intended to be
piped into an agent's context/session-start hook. Silent (`OK`, no output) if
`AWS_PROFILE` is unset or empty; otherwise prints a fixed message naming the
profile and `AGENT_NAME` (default `Claude`), explaining env credentials are
already active and other `~/.aws/config` profiles are not authenticated.

### `dotrig aws sso [profile]`

Refreshes SSO credentials for `profile` and prints the path to a sourceable
creds file (`~/.aws/sso-creds-<profile>.sh`) on **stdout**; all status/log
messages go to **stderr**, so callers can safely do
`source "$(dotrig aws sso myprofile)"`.

Flow:

1. If `~/.aws/sso-creds-<profile>.sh` already holds a still-valid
   `AWS_CREDENTIAL_EXPIRATION` (>5 minutes out), reuse it — no network call.
2. Else try `aws configure export-credentials --profile <profile> --format env`
   directly (covers already-cached SSO sessions); write the result to the
   per-profile file and mirror it to the legacy `~/.aws/sso-creds.sh`.
3. Else run `aws sso login --profile <profile>` interactively (opening a
   browser — honors `$BROWSER` if set and non-empty, otherwise leaves it
   unset so the OS default handler opens the URL), then retry the export.

| Failure | Exit |
|---|---|
| No profile argument | `ERR` (usage message to stderr) |
| `aws sso login` fails | `EXTERNAL` |
| export-credentials fails after a successful login | `EXTERNAL` |

## `dotrig dots`

Dotfiles/chezmoi source-repo management. All three subcommands resolve the
chezmoi source root the same way: an env var override first
(`RIG_SYNC_ROOT` for `sync-links`/`schema`, `RIG_SOURCE_PATH` for `commit`),
else `chezmoi source-path`. If neither is available, exits `EXTERNAL`.

### `dotrig dots sync-links [--check]`

Generates chezmoi symlink templates from `agents-source/manifest.json` (see
[`src/manifest.rs`](../src/manifest.rs) for the schema and
[`architecture.md`](architecture.md#manifest--sync-links) for how resolution
works). This is a byte-identical Rust port of a prior Python helper
(`dotfiles-sync-agent-links`) — generated template content and the
`--check` drift-report format are intentionally unchanged.

- Without `--check`: writes/updates every expected symlink template, removes
  stale ones no longer listed in the manifest, and prints one `wrote <path>` /
  `removed <path>` line per change (or `agent link templates already current`
  if nothing changed). Exits `ERR` if the manifest is missing/invalid, has a
  `version` this binary doesn't support, has a duplicate or non-file-name
  entry `name`, or a listed skill/path-entry source doesn't exist on disk; `ERR` if a write/remove
  fails.
- With `--check`: reports drift without writing — `out of date: <path>` for
  templates whose content differs, `stale: <path>` for templates that exist
  but are no longer expected. Exits `CHECK_FAILED` if anything is out of date
  or stale, `OK` if clean.

### `dotrig dots commit [message] [--no-push] [--dry-run]`

Port of `chezmoi-agent-sync`: `git add -A`, commit with message
`agents: <message>` (default message `sync agent edits`), then `git push`
unless `--no-push`. No-ops cleanly (`OK`, "no changes to commit") if nothing
was staged. `--dry-run` mutates nothing: on a clean tree it prints the same
"no changes to commit" line, otherwise it runs `git add -A --dry-run` and
prints the commit message (and whether it would push).

| Failure | Exit |
|---|---|
| `git status` fails (`--dry-run`) | `EXTERNAL` |
| `git add` fails | `EXTERNAL` |
| `git commit` fails | `EXTERNAL` |
| `git push` fails (when pushing) | `EXTERNAL` |

### `dotrig dots schema <target>`

Dumps the JSON Schema for a config file so agents can discover its valid
shape without reading Rust source. Currently one target: `manifest`
(`agents-source/manifest.json`, schema generated from
[`src/manifest.rs`](../src/manifest.rs) via `schemars`).

## Exit codes

Defined in [`src/exit.rs`](../src/exit.rs); shared across every subcommand.

| Code | Constant | Meaning |
|---|---|---|
| 0 | `OK` | Success. |
| 1 | `ERR` | Generic/unexpected error. |
| 2 | `USAGE` | Bad usage / invalid arguments. |
| 3 | `CHECK_FAILED` | A drift/validation check found a mismatch (a non-crash "no"). |
| 4 | `EXTERNAL` | A required external tool (`chezmoi`, `git`, `aws`) was missing or failed. |
