# cue

The `cue` CLI (Rust): agent memory stored as contexts and artifacts.

- Prototyping stage: do not bump package or schema versions, and do not
  keep backwards compatibility.
- Use the `tdd` skill for Rust changes.
- Cargo builds of all worktrees share `~/.cache/cargo-targets/cue`. Do
  not set `CARGO_TARGET_DIR` or add a worktree-local cargo config.
  Prefer `cargo run` over `target/debug/cue`, which another worktree may
  have rebuilt.
