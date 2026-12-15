//! Moving a context or an artifact to a new address, rewriting every
//! metadata reference to it.

use anyhow::{Context as _, Result, bail};
use serde::Serialize;
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

use crate::frontmatter;
use crate::links::{self, Field, Link};
use crate::update::{Address, lock, write_atomic};

const MOVABLE: &[&str] = &[
    "task", "plan", "note", "spec", "trace", "review", "bin", "tmp",
];

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "lowercase")]
pub enum Kind {
    Context,
    Artifact,
}

/// What moved and which holders had references rewritten.
#[derive(Debug, Serialize)]
pub struct Moved {
    pub kind: Kind,
    pub old: String,
    pub new: String,
    /// Addresses, after the move, of every context, artifact and log entry
    /// whose metadata was rewritten.
    pub rewritten: Vec<String>,
}

/// The outcome of a move.
#[derive(Debug, Serialize)]
pub struct Move {
    pub mutation_id: String,
    #[serde(flatten)]
    pub moved: Moved,
}

/// Move the context or artifact at `old` to `new` in the store at `store`.
///
/// Both addresses must have the same shape. A context move renames the
/// context directory and rewrites every address under it; an artifact move
/// renames one file, keeping its type, into an existing context. References
/// are rewritten in frontmatter `parent`/`refs`, review JSON
/// `parent`/`refs` and log `trace`; body text is never touched. A trace
/// named by a log entry cannot leave its context. With `dry_run` nothing is
/// written.
pub fn move_(store: &Path, old: &str, new: &str, dry_run: bool) -> Result<Move> {
    let old = Address::parse(old)?;
    let new = Address::parse(new)?;
    if old == new {
        bail!("source and target are the same address");
    }
    if new
        .as_str()
        .split('/')
        .any(|segment| segment.starts_with('.'))
    {
        bail!("{} has a hidden segment", new.as_str());
    }
    let kind = match (old.is_context(), new.is_context()) {
        (true, true) => Kind::Context,
        (false, false) => Kind::Artifact,
        _ => bail!("cannot move between a context and an artifact address"),
    };
    let _lock = if dry_run { None } else { Some(lock(store)?) };
    let (from, to) = match kind {
        Kind::Context => check_context(store, &old, &new)?,
        Kind::Artifact => check_artifact(store, &old, &new)?,
    };
    let map = |value: &str| rename(kind, old.as_str(), new.as_str(), value);

    let links = links::scan(store)?;
    if kind == Kind::Artifact && context_of(old.as_str()) != context_of(new.as_str()) {
        let logs: Vec<&str> = links
            .iter()
            .filter(|link| link.field == Field::Trace && link.value == old.as_str())
            .map(|link| link.from.as_str())
            .collect();
        if !logs.is_empty() {
            bail!(
                "{} is the trace of log entries and cannot leave its context:\n  {}",
                old.as_str(),
                logs.join("\n  ")
            );
        }
    }

    let mut edits: BTreeMap<PathBuf, (String, Vec<&Link>)> = BTreeMap::new();
    for link in &links {
        if map(&link.value).is_some() {
            edits
                .entry(link.file.clone())
                .or_insert_with(|| (link.from.clone(), Vec::new()))
                .1
                .push(link);
        }
    }
    let mut planned = Vec::new();
    for (file, (from, links)) in &edits {
        let text = std::fs::read_to_string(file)
            .with_context(|| format!("could not read {}", file.display()))?;
        let edited = if file.extension().is_some_and(|ext| ext == "json") {
            rewrite_json(&text, links, &map)
        } else {
            rewrite_frontmatter(&text, &map).with_context(|| format!("could not rewrite {from}"))?
        };
        planned.push((
            file.clone(),
            edited,
            map(from).unwrap_or_else(|| from.clone()),
        ));
    }
    let mut rewritten: Vec<String> = planned.iter().map(|(_, _, from)| from.clone()).collect();
    rewritten.sort();
    rewritten.dedup();

    if !dry_run {
        let mut written = Vec::new();
        let result = (|| -> Result<()> {
            for (file, text, from) in &planned {
                write_atomic(file, text)?;
                written.push(from.clone());
            }
            if let Some(dir) = to.parent() {
                std::fs::create_dir_all(dir)?;
            }
            std::fs::rename(&from, &to).with_context(|| {
                format!("could not rename {} to {}", from.display(), to.display())
            })?;
            Ok(())
        })();
        if let Err(err) = result {
            return Err(err.context(format!(
                "move of {} stopped partway; references already rewritten in:\n  {}",
                old.as_str(),
                written.join("\n  ")
            )));
        }
        prune(store, from.parent());
        if kind == Kind::Context {
            move_pin(store, old.as_str(), new.as_str())?;
        }
    }

    Ok(Move {
        mutation_id: uuid::Uuid::new_v4().to_string(),
        moved: Moved {
            kind,
            old: old.as_str().to_string(),
            new: new.as_str().to_string(),
            rewritten,
        },
    })
}

fn check_context(store: &Path, old: &Address, new: &Address) -> Result<(PathBuf, PathBuf)> {
    if !old.exists(store) {
        bail!("no context at {}", old.as_str());
    }
    let to = store.join(new.as_str());
    if to.exists() {
        bail!("{} already exists", new.as_str());
    }
    check_parents(store, &to)?;
    Ok((store.join(old.as_str()), to))
}

fn check_artifact(store: &Path, old: &Address, new: &Address) -> Result<(PathBuf, PathBuf)> {
    let kind = old.artifact_type().unwrap_or_default();
    match kind {
        "log" => bail!("log entries cannot be moved"),
        kind if !MOVABLE.contains(&kind) => bail!("unknown artifact type '{kind}'"),
        _ => {}
    }
    if new.artifact_type() != Some(kind) {
        bail!(
            "an artifact keeps its type: {} stays a {kind}",
            old.as_str()
        );
    }
    let from = old.path(store);
    if !from.is_file() {
        bail!("no {kind} at {}", old.as_str());
    }
    let extension = |address: &Address| {
        Path::new(address.as_str())
            .extension()
            .map(|ext| ext.to_os_string())
    };
    if kind != "tmp" && extension(old) != extension(new) {
        bail!("an artifact keeps its file extension: {}", new.as_str());
    }
    let to = new.path(store);
    if to.exists() {
        bail!("{} already exists", new.as_str());
    }
    let context = context_of(new.as_str());
    if !store.join(context).join("context.md").is_file() {
        bail!("no context at {context}");
    }
    check_parents(store, &to)?;
    Ok((from, to))
}

fn move_pin(store: &Path, old: &str, new: &str) -> Result<()> {
    let pins = store.join(".state").join("pins");
    let from = pins.join(old);
    if !from.is_file() {
        return Ok(());
    }
    let to = pins.join(new);
    if let Some(dir) = to.parent() {
        std::fs::create_dir_all(dir)?;
    }
    std::fs::rename(&from, &to).context("could not move the pin of the context")?;
    prune(&pins, from.parent());
    Ok(())
}

fn check_parents(store: &Path, to: &Path) -> Result<()> {
    let mut dir = to.parent();
    while let Some(path) = dir {
        if path == store {
            break;
        }
        if path.exists() && !path.is_dir() {
            bail!("{} is a file, not a directory", path.display());
        }
        dir = path.parent();
    }
    Ok(())
}

fn context_of(address: &str) -> &str {
    let end = address
        .match_indices('/')
        .nth(2)
        .map_or(address.len(), |(index, _)| index);
    &address[..end]
}

fn rename(kind: Kind, old: &str, new: &str, value: &str) -> Option<String> {
    if value == old {
        return Some(new.to_string());
    }
    match kind {
        Kind::Context => value
            .strip_prefix(old)
            .filter(|rest| rest.starts_with('/'))
            .map(|rest| format!("{new}{rest}")),
        Kind::Artifact => None,
    }
}

fn rewrite_frontmatter(text: &str, map: &dyn Fn(&str) -> Option<String>) -> Result<String> {
    let mapping = frontmatter::validate(text)?;
    let mut text = text.to_string();
    if let Some(new) = mapping
        .get("parent")
        .and_then(|value| value.as_str())
        .and_then(map)
    {
        text = frontmatter::set(&text, "parent", &serde_yaml::Value::from(new))?;
    }
    let refs: Option<Vec<serde_yaml::Value>> = match mapping.get("refs") {
        Some(serde_yaml::Value::Sequence(items)) => Some(items.clone()),
        Some(item @ serde_yaml::Value::String(_)) => Some(vec![item.clone()]),
        _ => None,
    };
    let renamed = |item: &serde_yaml::Value| item.as_str().and_then(map);
    if let Some(refs) = refs
        && refs.iter().any(|item| renamed(item).is_some())
    {
        let list = refs
            .iter()
            .map(|item| renamed(item).map_or_else(|| item.clone(), serde_yaml::Value::from))
            .collect();
        text = frontmatter::set(&text, "refs", &serde_yaml::Value::Sequence(list))?;
    }
    Ok(text)
}

fn rewrite_json(text: &str, links: &[&Link], map: &dyn Fn(&str) -> Option<String>) -> String {
    let mut text = text.to_string();
    let mut values: Vec<&str> = links.iter().map(|link| link.value.as_str()).collect();
    values.sort();
    values.dedup();
    for value in values {
        if let Some(new) = map(value) {
            let quote = |s: &str| serde_json::Value::from(s).to_string();
            text = text.replace(&quote(value), &quote(&new));
        }
    }
    text
}

fn prune(store: &Path, mut dir: Option<&Path>) {
    while let Some(path) = dir {
        if path == store || !path.starts_with(store) || std::fs::remove_dir(path).is_err() {
            break;
        }
        dir = path.parent();
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use tempfile::TempDir;

    const CTX: &str = "o/r/ctx";
    const TASK: &str = "o/r/ctx/task/t.md";
    const PLAN: &str = "o/r/ctx/plan/p.md";
    const TRACE: &str = "o/r/ctx/trace/h.md";
    const LOG: &str = "o/r/ctx/log/1.json";
    const OTHER: &str = "o/r/other";
    const CHILD: &str = "x/y/child";
    const REVIEW: &str = "x/y/child/review/r.json";

    struct Store(TempDir);

    impl Store {
        fn new() -> Self {
            let store = Self(TempDir::new().unwrap());
            store.write(&format!("{CTX}/context.md"), "---\nkind: work\n---\n");
            store.write(
                &format!("{OTHER}/context.md"),
                &format!("---\nkind: work\nrefs:\n- {TASK}\n---\n"),
            );
            store.write(
                &format!("{CHILD}/context.md"),
                &format!("---\nparent: {CTX}\n---\n"),
            );
            store.write(
                TASK,
                &format!("---\nstatus: open\nrefs:\n- {CTX}\n---\nbody {TASK}\n"),
            );
            store.write(PLAN, &format!("---\nparent: {TASK}\n---\n"));
            store.write(TRACE, "---\nrepo_id: x\n---\n");
            store.write(
                LOG,
                &format!("{{\n  \"title\": \"t\",\n  \"trace\": \"{TRACE}\"\n}}\n"),
            );
            store.write(REVIEW, &format!("{{\"refs\": [\"{PLAN}\"], \"x\": 1}}"));
            store
        }

        fn path(&self) -> &Path {
            self.0.path()
        }

        fn write(&self, address: &str, text: &str) {
            let path = self.path().join(address);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        }

        fn read(&self, address: &str) -> String {
            std::fs::read_to_string(self.path().join(address)).unwrap()
        }

        fn exists(&self, address: &str) -> bool {
            self.path().join(address).exists()
        }
    }

    #[test]
    fn an_artifact_moves_and_references_follow() {
        let store = Store::new();
        let moved = move_(store.path(), TASK, "o/r/other/task/t2.md", false).unwrap();
        assert!(!store.exists(TASK));
        assert!(!store.exists("o/r/ctx/task"));
        assert_eq!(
            store.read("o/r/other/task/t2.md"),
            format!("---\nstatus: open\nrefs:\n- {CTX}\n---\nbody {TASK}\n")
        );
        assert_eq!(store.read(PLAN), "---\nparent: o/r/other/task/t2.md\n---\n");
        assert!(
            store
                .read("o/r/other/context.md")
                .contains("- o/r/other/task/t2.md")
        );
        assert_eq!(moved.moved.kind, Kind::Artifact);
        assert_eq!(
            moved.moved.rewritten,
            vec![PLAN.to_string(), OTHER.to_string()]
        );
    }

    #[test]
    fn a_dry_run_writes_nothing() {
        let store = Store::new();
        let moved = move_(store.path(), TASK, "o/r/ctx/task/t2.md", true).unwrap();
        assert!(store.exists(TASK));
        assert_eq!(store.read(PLAN), format!("---\nparent: {TASK}\n---\n"));
        assert_eq!(moved.moved.rewritten.len(), 2);
    }

    #[test]
    fn review_json_keeps_its_layout() {
        let store = Store::new();
        move_(store.path(), PLAN, "o/r/ctx/plan/q.md", false).unwrap();
        assert_eq!(
            store.read(REVIEW),
            "{\"refs\": [\"o/r/ctx/plan/q.md\"], \"x\": 1}"
        );
    }

    #[test]
    fn a_trace_named_by_a_log_cannot_leave_its_context() {
        let store = Store::new();
        let err = move_(store.path(), TRACE, "o/r/other/trace/h.md", false).unwrap_err();
        assert!(err.to_string().contains(LOG), "{err}");
        assert!(store.exists(TRACE));
        move_(store.path(), TRACE, "o/r/ctx/trace/h2.md", false).unwrap();
        assert!(
            store
                .read(LOG)
                .contains("\"trace\": \"o/r/ctx/trace/h2.md\"")
        );
    }

    #[test]
    fn a_context_moves_across_scopes_with_everything_under_it() {
        let store = Store::new();
        let moved = move_(store.path(), CTX, "n/s/ctx2", false).unwrap();
        assert!(!store.exists(CTX));
        assert_eq!(
            store.read("n/s/ctx2/plan/p.md"),
            "---\nparent: n/s/ctx2/task/t.md\n---\n"
        );
        assert!(store.read("n/s/ctx2/task/t.md").contains("- n/s/ctx2\n"));
        assert!(
            store
                .read("n/s/ctx2/task/t.md")
                .contains(&format!("body {TASK}"))
        );
        assert!(
            store
                .read("n/s/ctx2/log/1.json")
                .contains("n/s/ctx2/trace/h.md")
        );
        assert_eq!(
            store.read(&format!("{CHILD}/context.md")),
            "---\nparent: n/s/ctx2\n---\n"
        );
        assert!(
            store
                .read("o/r/other/context.md")
                .contains("- n/s/ctx2/task/t.md")
        );
        assert!(store.read(REVIEW).contains("n/s/ctx2/plan/p.md"));
        assert_eq!(moved.moved.kind, Kind::Context);
        assert!(
            moved
                .moved
                .rewritten
                .contains(&"n/s/ctx2/log/1.json".to_string())
        );
    }

    #[test]
    fn a_context_prefix_does_not_match_a_longer_slug() {
        let store = Store::new();
        store.write(
            "o/r/ctx-two/context.md",
            "---\nparent: o/r/ctx-two-parent\n---\n",
        );
        move_(store.path(), CTX, "o/r/moved", false).unwrap();
        assert_eq!(
            store.read("o/r/ctx-two/context.md"),
            "---\nparent: o/r/ctx-two-parent\n---\n"
        );
    }

    #[test]
    fn a_pin_follows_its_context() {
        let store = Store::new();
        store.write(&format!(".state/pins/{CTX}"), "");
        move_(store.path(), CTX, "n/s/ctx2", false).unwrap();
        assert!(!store.exists(&format!(".state/pins/{CTX}")));
        assert!(!store.exists(".state/pins/o"));
        assert!(store.exists(".state/pins/n/s/ctx2"));
    }

    #[test]
    fn a_tmp_file_moves_freely() {
        let store = Store::new();
        store.write("o/r/ctx/tmp/1-abc/a.txt", "x");
        move_(
            store.path(),
            "o/r/ctx/tmp/1-abc/a.txt",
            "o/r/ctx/tmp/b.diff",
            false,
        )
        .unwrap();
        assert!(!store.exists("o/r/ctx/tmp/1-abc/a.txt"));
        assert_eq!(store.read("o/r/ctx/tmp/b.diff"), "x");
    }

    #[test]
    fn non_string_refs_are_kept() {
        let store = Store::new();
        store.write(PLAN, &format!("---\nrefs:\n- {TASK}\n- 7\n---\n"));
        move_(store.path(), TASK, "o/r/ctx/task/t2.md", false).unwrap();
        assert_eq!(
            store.read(PLAN),
            "---\nrefs:\n- o/r/ctx/task/t2.md\n- 7\n---\n"
        );
    }

    #[test]
    fn invalid_moves_are_refused() {
        let store = Store::new();
        let cases = [
            (CTX, TASK, "between a context and an artifact"),
            (CTX, OTHER, "already exists"),
            ("o/r/none", "o/r/n2", "no context"),
            (TASK, "o/r/ctx/plan/t.md", "keeps its type"),
            (TASK, "o/r/missing/task/t.md", "no context at o/r/missing"),
            (LOG, "o/r/ctx/log/2.json", "log entries cannot be moved"),
            (TASK, "o/r/ctx/task/t.md", "same address"),
            (TASK, "o/r/ctx/task/t", "file extension"),
            (TASK, "o/r/ctx/task/t.md/x.md", "not a directory"),
            (CTX, "o/.state/ctx", "hidden segment"),
        ];
        for (old, new, message) in cases {
            let err = move_(store.path(), old, new, false).unwrap_err();
            assert!(
                format!("{err:#}").contains(message),
                "{old} -> {new}: {err:#}"
            );
        }
        assert!(store.exists(TASK));
    }
}
