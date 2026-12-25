# cue

`cue` is a shared, addressable workspace for an operator and their agents.
Work is organised into **contexts**, each holding **artifacts**: tasks (what
to do), a spec (why), plans (how), notes (thinking), traces and reviews (about
a revision) and a log (what happened). Every context and artifact has a
canonical address, so humans and agents in any session can find and build on
the same work. The `cue` CLI and the `cuelib` library manage the store.

This repository is a Cargo workspace containing the `cue` CLI and the
`cuelib` library, plus `sections/cue.md`, the cue section for an agent's
system prompt, exported as the `sections.cue` flake output.

The artifact store is central, at `$CUE_STORE` (default `~/cue`), with one
scope per repository derived from its origin remote. Scoped commands resolve
their context in this order: an explicit `--context`, then `$CUE_CONTEXT`,
then the current branch's `branch.<name>.cue-context` Git configuration.
With none of these the context is unset: reads widen to the repository
scope and writes fail.

## Install (Nix)

A Nix flake is provided. `cue` is the default package; `sections.cue` is
the system prompt section.

Run without installing:

```
nix run github:palekiwi-labs/cue
```

Install to your user profile:

```
nix profile add github:palekiwi-labs/cue
```

A dev shell is available via `nix develop` (or `direnv allow`).

## Git PR Metadata Scripts

The Git PR metadata scripts (`git-pr-sync`, `get-pr-base`, `get-pr-number`)
and the `branch.<branch>.base` / `.pr` / `.behindBase` / `.behindDefault`
storage contract they implement now live in
[palekiwi-labs/git-pr-sync](https://github.com/palekiwi-labs/git-pr-sync).

## Docs

- [cue](docs/cue.md) — the memory CLI
- [query scopes](docs/query-scopes.md)
