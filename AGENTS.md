# Agent Context: cue

<important>always load the "cue" skill first</important>

<important>
we are at a prototyping stage:
- do not bump package or schema versions
- do not worry about backwards compatibility
</important>

This repository is the home of the `cue` CLI tool and protocol—a system designed to manage **Agent Memory** and ensure cross-session continuity.

## Purpose
The `cue` tool solves the problem of "context drift" and redundant research by providing a structured, branch-isolated storage for an agent's intent, plans, and historical discoveries.

## Development Protocol
This project strictly follows the `cue` protocol for its own development:
1. **Load Skills**: Always load the `cue` skill and the `tdd` skill (for Rust development).
2. **Consult the Anchor**: Read `.cue/master/spec/index.md` for the current project state and general specification.
3. **Log Progress**: Use `cue log add` to record milestones and decisions.

## External directories

- `/home/pl/code/palekiwi-labs/cue.nvim`: a neovim plugin for cue
- `/home/pl/.config/opencode/plugin/palekiwi-labs/cue-plugins`: cue plugins for agent harnesses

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
