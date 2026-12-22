---
name: cue
description: "Store, address and query agent memory with the cue CLI: contexts, artifacts, frontmatter and logs."
---

# Agent Memory System (cue)

cue keeps agent memory in a central store of contexts and artifacts. This
skill covers the store, its artifacts and the `cue` CLI. It assumes no
other tooling.

## Core Philosophy

Context is the base unit of cue. A context is a container for related
information with its own identity, character, and memory. Everything else
in cue is an artifact inside a context.

The system is organized around four altitudes:

- **WHAT** - `task/`: the primary unit of work. Defined by a goal and a
  completion condition. Namespaced inside a context.
- **WHY** - `spec/`: context or feature specification (`spec/index.md`).
  Defines intent, scope, and what should be true.
- **HOW** - `plan/`: technical approach (`plan/<name>.md`). Subordinate to a
  specific task goal (or a context-level master plan). Contains step-by-step
  progress checkboxes.
- **THINK** - `note/`: idea capture and conversation anchors (`note/<name>.md`
  or nested notes such as `note/ideas/<slug>.md`).

Alongside these four altitudes, a context holds:

- **`trace/`**: markdown artifacts about a revision (diagnostics, review
  walkthroughs, hand-overs) stamped with `repo_id` and `commit_hash`.
- **`review/`**: JSON-native review artifacts (findings, manifests) written
  programmatically; the object's top-level keys are its metadata channel.
- **`bin/`**: executable scripts stored verbatim with the executable bit;
  they carry no metadata.
- **`tmp/`**: path-encoded ephemeral data and external outputs
  (`tmp/<created_at>-<commit_hash>/<filename>`).
- **`log/`**: per-entry chronological milestone stream
  (`log/<timestamp>.json`).

## Frontmatter

Markdown artifacts use YAML frontmatter as the single source of truth for
metadata. cue is the sole writer of frontmatter: pass structured fields and
never author raw YAML. Frontmatter MUST be preserved on edits.

- `status`: `open|in-progress|complete|closed`, on tasks, plans and notes.
- `priority`: `critical|high|normal|low`, on tasks only.
- `kind`: on tasks and contexts; what sort of work it is. On tasks:
  `research|design|build|review|learn`. cue stores any lowercase word and
  gives it no meaning; the vocabulary for contexts belongs to the tooling
  built on cue. Set a context's kind with `cue context create --kind` or
  `cue update --kind`.
- `parent`: exactly one scalar canonical address, pointing upward
  (child -> parent). Children are derived by scanning, never declared on
  the parent. Never a partial form such as `plan/index.md`.
- `refs`: flat list of canonical addresses of related contexts or
  artifacts. Always a YAML list, even with one entry:

  ```yaml
  refs:
    - acme/webapp/auth-redesign/spec/index.md
  ```

- `created_at`: stamped by cue on all markdown artifacts (Unix timestamp).
- `repo_id`, `commit_hash`: stamped by cue on `trace` artifacts.

### Contexts Carry No Status

A context is never marked complete and carries no `status` or
`priority`. cue folds what is outstanding (open tasks, unfinished children)
and displays it without asserting completion.

### Archived Contexts

A context may carry `archived_at` (Unix timestamp) in `context.md`.
Archived contexts are left out of `cue context list` and `cue context
tree` unless `--archived` is given. Archiving never moves a context: its
address still resolves everywhere. When a context you expect is missing
from a listing, retry with `--archived` before concluding it does not
exist.

### The `repo` Context Convention

Each scope may hold an ordinary context named `repo` for information that
applies to the repository as a whole. cue never resolves to it
automatically; name it explicitly.

## Central Store & Context Structure

Artifacts live in a single central store at `$CUE_STORE` (default
`~/cue`). cue writes nothing into the project working tree.

### Store Layout

```
$CUE_STORE/
  <org>/<repo>/                  # Scope directory derived from git origin remote
    <context-slug>/              # Context directory
      context.md                 # Context descriptor and briefing
      spec/                      # WHY: spec/index.md
      task/                      # WHAT: named task files (<name>.md)
      plan/                      # HOW: named plan files (<name>.md)
      note/                      # THINK: named notes (<name>.md, ideas/<slug>.md)
      trace/                     # REVISION: named traces with repo_id/commit_hash
      review/                    # JSON review artifacts (top-level keys are metadata)
      bin/                       # Executable scripts, stored verbatim
      tmp/                       # Path-encoded ephemeral files (<ts>-<hash>/<file>)
      log/                       # Per-entry milestone JSON files (<ts>.json)
```

### Addressing

- Artifact address: `<scope>/<context>/<type>/<name>`
  (e.g. `acme/webapp/auth-redesign/spec/index.md`)
- Context address: `<scope>/<context>`
  (e.g. `acme/webapp/auth-redesign`)

Resolution is direct concatenation against `$CUE_STORE`. There is no slug
search or fallback search path.

### Addresses Are the Only Reference Form

An address is identity; a filesystem path is location. Derive location
from identity, never the reverse:

```
<absolute path> = $CUE_STORE + "/" + <canonical address>
```

Every reference recorded inside an artifact (`parent:`, `refs:`, a log
entry's `trace`) MUST be a full canonical address. Absolute paths and
partial forms (`trace/handover.md`, `plan/index.md`) are invalid: they
break store portability and sharing. When a cue command prints a path, do
not copy it into frontmatter.

### Naming and Paths

Metadata lives in the artifact; the path carries it only when the artifact
cannot.

- Markdown artifacts (`task`, `spec`, `plan`, `note`, `trace`) are named
  files at `<type>/<name>.md`, with no timestamp or hash in the path.
- `review` keeps metadata in its JSON keys; `bin` carries none.
- `tmp/` is the sole path-encoded type:
  `tmp/<created_at>-<commit_hash>/<filename>`.

### Context Resolution

1. Explicit `--context <slug>` flag
2. `$CUE_CONTEXT` environment variable
3. Current branch configuration: `git config branch.<branch>.cue-context`
4. **unset**

When context is unset, reads widen to the query scope and writes fail.
cue has no default or fallback context.

### Root Subtrees

`cue list`, `cue context list` and `cue context tree` take
`--root <context>` to narrow to that context and every context whose
parent chain reaches it, across the whole store (refs never count).
`$CUE_ROOT` (a full context address) is the default root for these three
commands only; `--no-root` ignores it for one command. An active root
makes the default scope `store`. `cue list --root` cannot be combined
with `--context`.

### Context Creation

A new piece of work begins by creating its context:

```bash
cue context create <slug> --title "Title" \
  --parent <scope>/<parent-context>
```

Every new context gets a parent; one created without a parent becomes a
new root by accident; without `--parent`, `$CUE_ROOT` is used as the
parent when set. Find the nearest fitting context with
`cue context list` or `cue context tree`. A related context that is not
the parent goes in `refs`.

### Isolation Rules

1. Pass `--context <slug>` explicitly on every cue write and query.
2. Never run `cue context switch` or change git branch configuration;
   branch association is operator state.
3. When spawning another agent process, pass the context along (in its
   prompt and as `$CUE_CONTEXT`).

## Artifact Contracts

### `task` (WHAT)

- Lives at `task/<slug>.md`; carries `status`, `priority` and `kind`.
- Defined by a goal and a completion condition: problem context, goals,
  done-conditions. No implementation detail.

### `spec` (WHY)

- Lives at `spec/index.md`. Intent, scope and requirements only; no
  technical implementation details or code snippets.

### `plan` (HOW)

- Lives at `plan/<name>.md`. Step-by-step progress as GFM checkboxes
  (`- [ ]` / `- [x]`).
- `parent:` is the task it serves, or the context itself for a
  context-level master plan.

### `note` (THINK)

- Idea capture, conversation anchors and exploratory reasoning at
  `note/<name>.md` or nested (`note/ideas/<slug>.md`).
- `open` -> `complete` (agreed or incorporated) or `closed` (rejected).

### `trace`

- Markdown about a specific revision (diagnostics, review walkthroughs,
  hand-overs) at `trace/<name>.md`, stamped with `repo_id` and
  `commit_hash`. JSON payloads are not traces; they belong in `review/`.

### `review`

- JSON object at `review/<name>.json`, written with `cue add -t review`.
- cue validates only that the payload is a JSON object.
- `--frontmatter` fields merge as top-level keys; no stamps.
- Names and nested paths are caller-controlled
  (e.g. `review/<run-id>/findings.json`).

### `bin`

- Executable script stored verbatim and marked executable. Carries no
  metadata; supplying any is an error.

## Artifact Lifecycle Operations

- **Creation**: `cue add -t <type> <name> --context <slug>`, metadata as
  repeatable `-f KEY=VALUE` (a repeated key becomes a list), body on stdin
  through a quoted heredoc (`<<'EOF'`) so backticks and quotes survive:

      cue add -t task fix-login.md --context auth -f title="Fix login" \
        -f parent=<scope>/auth <<'EOF'
      ## Goal
      ...
      EOF

  Never pass a body as a command-line argument. List fields take the
  field's exact name: `-f refs=<a> -f refs=<b>`.
- **Metadata changes**: change frontmatter only with `cue update`, never
  by editing the file. It covers `title`, `status`, `priority`, `parent`
  and `refs` on tasks, plans and notes, and `title`, `description`,
  `parent` and `refs` on contexts, plus `kind` on tasks and contexts
  (`--kind`, `--clear-kind`). Several flags in one call are one atomic
  write:

      cue update <scope>/<context>/task/<name>.md --status complete
      cue update <address> --add-ref <address> --remove-ref <address>
      cue update <scope>/<context> --parent <scope>/<parent-context>

  Edit refs with `--add-ref` / `--remove-ref`; use `--set-refs` or
  `--clear-refs` only to replace the whole list on purpose. `--dry-run`
  previews, `--json` prints old and new values. Archiving uses
  `cue context archive`.
- **Deletion**: remove a mistaken or duplicate artifact with
  `cue delete <address>`, never `rm`. Delete is refused while anything
  names the artifact as `parent:` or in `refs:`; fix those links with
  `cue update` first. Contexts and log entries cannot be deleted.
- **Body changes**: edit the body in place with a text editing tool,
  leaving the frontmatter block untouched. Never overwrite an artifact
  with a tool that would strip its frontmatter.

## Querying & Discovery (`cue list`)

Discover and inspect artifacts with `cue list`, never by searching the
store with `grep` or `find`.

- `--context <slug>`: one context.
- `--scope <scope>`: `repo`, `store`, a configured name, or
  `<org>/<repo>`. Without `--context` or `--scope`, the scope comes from
  config, then the current repository.
- `--type <type>` / `-t`: filter by type; repeatable.
- `--filter <EXPR>`: `KEY=VALUE`, `KEY!=VALUE`, `KEY~=SUBSTRING`; dot
  notation supported; repeatable (ANDed).
- `--frontmatter`: include parsed frontmatter (implies `--json`).
- `--archived`: include archived contexts.
- `-C <PATH>`: run as if started in `<PATH>`.
- `--store <PATH>`: overrides `$CUE_STORE`.

Common patterns:

- Tasks of a context: `cue list --context <slug> --type task`
- Unfinished tasks in a scope:
  `cue list --type task --filter "status!=complete" --filter "status!=closed"`
- Children of a task: `cue list --type task --filter "parent=<address>"`
- Contexts: `cue context list` or `cue context tree`

Run `cue <command> --help` for every flag of a command.

## History & Logging (`cue log add`)

The context log records durable milestones, architectural choices,
non-obvious discoveries and dead ends. Keep entries high-signal; put deep
output in a companion `trace`.

- **Title**: concise summary of the milestone, commit or discovery.
- **Trace**: optional canonical address of a trace artifact. The
  context-relative form `trace/<name>.md` is rejected.
- **Found**: surprising discoveries, edge cases, system quirks (never test
  passes or linter output).
- **Decided**: trade-offs, invariants, abandoned dead ends (never code
  diffs or renames).
- **Open**: unresolved domain ambiguities or external blockers (never
  next steps).

Write an entry with `cue log add --context <slug> --title "..."`, plus
`--found`, `--decided`, `--open` (each repeatable, one bullet per flag)
and `--trace <address>`. Omit empty fields; a routine milestone needs only
a title.

Inspect recent history with
`cue log list --context <slug> --format md --limit 5`.

## Style

- Keep artifact lines under 80 columns (132 maximum when readability
  requires it).
- No emojis in artifacts or logs.
- Never add cue artifacts to a project's git repository; the store is
  external.
