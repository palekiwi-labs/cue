use std::path::Path;

pub fn handle(
    cwd: &Path,
    old: String,
    new: String,
    dry_run: bool,
    json: bool,
    store_root: Option<&Path>,
) -> anyhow::Result<()> {
    let store = cuelib::store::root(store_root)?;
    let moved = cuelib::move_::move_(&store, &old, &new, dry_run)?;
    if !dry_run {
        crate::hooks::dispatch_move(&moved, &store);
    }
    if json {
        println!("{}", serde_json::to_string_pretty(&moved)?);
    } else {
        let (verb, rewrite) = if dry_run {
            ("would move to", "would rewrite")
        } else {
            ("moved to", "rewrote")
        };
        println!("{} {verb} {}", moved.moved.old, moved.moved.new);
        for address in &moved.moved.rewritten {
            println!("  {rewrite} {address}");
        }
    }
    if moved.moved.kind == cuelib::move_::Kind::Context {
        for branch in branches_naming(cwd, &moved.moved.old) {
            eprintln!(
                "warning: branch {branch} has cue-context {}; to follow the move run:\n  \
                 git config branch.{branch}.cue-context {}",
                moved.moved.old, moved.moved.new
            );
        }
    }
    Ok(())
}

fn branches_naming(cwd: &Path, context: &str) -> Vec<String> {
    let Ok(output) = cuelib::git::run_git(
        [
            "config",
            "--local",
            "--get-regexp",
            r"^branch\..*\.cue-context$",
        ],
        cwd,
    ) else {
        return Vec::new();
    };
    let scope = cuelib::store::repository_scope(cwd)
        .ok()
        .map(|scope| scope.to_string_lossy().to_string());
    output
        .lines()
        .filter_map(|line| line.split_once(' '))
        .filter(|(_, value)| {
            *value == context
                || scope
                    .as_deref()
                    .is_some_and(|scope| format!("{scope}/{value}") == context)
        })
        .filter_map(|(key, _)| {
            key.strip_prefix("branch.")
                .and_then(|key| key.strip_suffix(".cue-context"))
                .map(String::from)
        })
        .collect()
}
