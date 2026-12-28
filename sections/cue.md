# cue

cue is a shared, addressable workspace that the operator and agents
work in. It holds the work itself: what to do, why, how, the thinking
behind it and what happened. Work done in a session belongs in cue,
where others can find it by address, not in the session.

## Contexts and artifacts

A context is a unit of work with its own artifacts and log. Contexts
form a tree through `parent`; related contexts link through `refs`.
Every artifact lives inside one context:

- `task/<name>.md` (what): a goal and a completion condition, with
  `status`, `priority` and `kind` in its metadata. No implementation
  detail.
- `spec/index.md` (why): intent, scope and requirements. No code.
- `plan/<name>.md` (how): steps as GFM checkboxes; `parent` is the
  task it serves, or the context for a context-level plan.
- `note/<name>.md` (thinking): ideas and open questions, nestable
  (`note/ideas/<slug>.md`); `open`, then `complete` or `closed`.
- `trace/<name>.md`: markdown about a revision (diagnostics,
  walkthroughs, hand-overs), stamped with `metadata.repo_id` and
  `metadata.commit_hash`.
- `review/<name>.json`: a JSON object; its top-level keys are its
  metadata.
- `bin/<name>`: an executable script, stored verbatim, no metadata.
- `tmp/<created_at>-<commit_hash>/<file>`: ephemeral output.
- `log/`: the context's milestone stream, written with `cue log add`.

Frontmatter has two tiers. The top level holds only `created_at`,
`updated_at`, `archived_at`, `parent`, `refs` and `metadata`; every
other key, `title` and `description` included, is a string in the
`metadata` map. cue sets no defaults, so give a new task its `status`
and `priority`.

Statuses are `open|in-progress|complete|closed`; priorities
`critical|high|normal|low`. `kind` is a free lowercase word on tasks
and contexts. Contexts carry no status: cue derives what is
outstanding from their tasks and children. An archived context still
resolves; list commands hide it unless given `--archived`.

## Addresses

An artifact's address is `<org>/<repo>/<context>/<type>/<name>`, a
context's `<org>/<repo>/<context>`. The address is its identity. Every
reference written into cue (`parent`, `refs`, a log entry's trace)
is a full address: never a filesystem path, never a partial form such
as `plan/index.md`. The scope `<org>/<repo>` comes from the git origin
remote. A scope may hold an ordinary context named `repo` for
repository-wide information.

## Rules

- Pass `--context <address>` on every cue command. When no context
  resolves, reads widen to the scope and writes fail.
- Give every new context a parent: `cue context create <slug>
  --set title=... --parent <address>`. Find it with `cue context tree`.
- Create artifacts with `cue add -t <type> <name> -f KEY=VALUE`, the
  body on stdin through a quoted heredoc (`<<'EOF'`), never as an
  argument. `parent` and `refs` stay top level; every other key goes
  under `metadata`, and a key may be given once.
- cue alone writes frontmatter. Change it with `cue update`
  (`--set KEY=VALUE`, `--unset KEY`, `--parent`, `--add-ref`); edit
  only the body by hand and leave the frontmatter block intact.
- Find artifacts with `cue list` (`--type`, `--filter KEY=VALUE`,
  `--frontmatter`), never by grepping the store. Address metadata
  with dots: `--filter metadata.status=open`.
- Remove artifacts with `cue delete`, never `rm`; fix links to them
  first. Use `cue move` to rename, so references are rewritten.
- Never add cue artifacts to a project repository.

## Log

Log milestones, decisions, surprises and dead ends with
`cue log add --context <address> --title "..."` and, when they apply,
`--found` (surprising facts), `--decided` (trade-offs, dead ends),
`--open` (unresolved ambiguities or blockers, not next steps) and
`--trace <address>`. Keep entries high-signal; put long output in a
trace. Read recent history with `cue log list --context <address>
--format md --limit 5`.

## Style

Artifact lines stay under 80 columns (132 at most). No emojis.

Run `cue <command> --help` for flags and filter syntax.
