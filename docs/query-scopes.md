# Collection query scopes

`cue list`, `cue context list` and `cue context pins` accept
`--scope <name>`. Built-in `repo` selects the cwd repository; `store`
selects the whole store; a literal `<org>/<repo>` selects that scope and
is an error when the store has no such scope.
Plain output always contains canonical `<org>/<repo>/<context>` addresses.
JSON context rows retain their existing shape.

Define named scopes in global `$CUE_CONFIG_DIR/cue.json`, or
`~/.config/cue/cue.json` when that variable is unset:

```json
{
  "scopes": {
    "team": ["palekiwi/*", "palekiwi-labs/*"]
  },
  "default_scope": "team"
}
```

A project `cue.json` at the Git toplevel overrides global config, including
when invoked from a subdirectory or with `-C`. Scope definitions merge by
name; a project matcher array replaces the global array of the same name.
Unknown config keys and malformed matchers are errors. No environment
config layer is used.

Explicit `--scope` overrides `default_scope`; without config, the default
is `repo`. Named definitions may shadow `repo` and `store`.

Matchers accept exact `<org>/<repo>` or `<org>/*`, optionally prefixed
with `!` to exclude matches. They select existing scope directories in the
chosen store, not Git remotes. Positive matches are unioned, then all
exclusions are subtracted regardless of order. Overlapping matchers do not
duplicate results; no positive matches means an empty listing, including
an exclusion-only array.

For example, `["palekiwi/*", "!palekiwi/spabreaks-org"]` selects every
existing palekiwi scope except spabreaks-org. `!palekiwi/*` excludes an
entire organization. This is not Gitignore syntax: `!` excludes rather
than re-includes, and a later positive matcher cannot undo an exclusion.
Named pin queries omit scopes existing only in pin state, whereas built-in
`store` continues to report all pins, including stale ones.

```sh
cue context list --scope team --filter "metadata.title~=release"
cue context list --scope team --pinned --limit 10
cue context pins --scope team
```

Named and whole-store queries work outside a Git repository. Only built-in
`repo` requires a cwd origin. Scope config affects neither singular
operations nor selectors: a bare context slug still resolves against the
cwd repository, regardless of `default_scope`.

`cue list` is a collection query too: `$CUE_CONTEXT` and the branch's
`cue-context` never narrow it; only an explicit `--context` does, and
`--context` cannot be combined with `--scope`. Archived contexts are
skipped unless `--archived` is given or the context is named. Every row
carries its canonical `address` and `scope`. With `--type`, only those
type directories are read.

```sh
cue list --scope store --type task --frontmatter \
  --filter "metadata.status!=complete"
```

## Root subtrees

`cue context tree`, `cue context list` and `cue list` accept
`--root <context>` (slug or `<org>/<repo>/<slug>`). The root and every
context whose parent chain reaches it are members, computed over the whole
store; refs never count. Archived contexts still link their descendants to
the root and are shown only with `--archived`. `--pinned`, `--filter`
and `--scope` narrow the members; a known root they leave out is not an
error, and the tree hangs each shown context under its nearest shown
ancestor. An unknown root is an error. `cue list --root` cannot be combined
with `--context`.

`CUE_ROOT=<org>/<repo>/<slug>` is the default root for exactly these three
commands. It must be a full context address of an existing context; a
command narrowed by it prints `root: <address>` on stderr. `--no-root`
ignores it for one command; `--root` and `--no-root` together are an
error. An active root makes the default scope `store`; an explicit
`--scope` still applies. `cue context create` without `--parent` takes
`CUE_ROOT` as the parent and says so on stderr; `--no-root` creates it
without a parent. No other command reads `CUE_ROOT`.

```sh
cue list --root palekiwi/casm-home/spabreaks --type task
CUE_ROOT=palekiwi/casm-home/spabreaks cue context tree
```
