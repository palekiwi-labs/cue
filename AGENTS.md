# Agent Context: cue

<important>
we are at a prototyping stage:
- do not bump package or schema versions
- do not worry about backwards compatibility
</important>

This repository is the home of the `cue` CLI tool and protocol—a system designed to manage **Agent Memory** and ensure cross-session continuity.

## Purpose
The `cue` tool solves the problem of "context drift" and redundant research by providing a structured, branch-isolated storage for an agent's intent, plans, and historical discoveries.

## Development Protocol
- Use the `tdd` skill for Rust development.
- Log milestones and decisions with `cue log add`.
- Work on a branch in a worktree made with
  `cue-worktree add <branch> --context <org>/<repo>/<context>`.
  Never commit on master directly; never write branch config by hand.

## Release path

cue is consumed via GitHub: cue-platform pins
`github:palekiwi-labs/cue/master`, and the host uses it through
nix-config. After merging to master, publishing is an operator action
(`git fetch vm` then `git push` on the host); list it under
"Operator actions". cue-platform's `nix flake update cue` waits for
that push; to test earlier, use `--override-input cue path:<checkout>`.

## External directories

- `/home/pl/code/palekiwi-labs/cue.nvim`: a neovim plugin for cue
- `/home/pl/.agents/plugins/palekiwi-labs/cue-plugins`: cue plugins for
  agent harnesses

## Builds

Cargo builds (all worktrees included) share one target directory
at `~/.cache/cargo-targets/cue`, provisioned by the palekiwi init
script (`.cargo/config.toml` symlink, git-excluded). Do not set
`CARGO_TARGET_DIR` or add a worktree-local cargo config: a closer
config would override the shared one. Concurrent cargo invocations
serialize on the shared dir; `cargo clean` from any worktree clears
the whole cache; `target/debug/cue` is last-build-wins, so prefer
`cargo run` over reusing the binary.

<important>
In order to access depencencies of projects in external directories,
use `nix develop` from within those directories to mak use of devshells
defined in their `flake.nix`
</important>
