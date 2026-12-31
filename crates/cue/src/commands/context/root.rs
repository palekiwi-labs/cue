//! The subtree a root context selects: the root and every context whose
//! parent chain reaches it, computed over the whole store.
//!
//! Membership ignores archival and every listing filter, so an archived
//! middle context still links its live descendants to the root; listings
//! narrow the members afterwards. `--stop-at` filters, unlike archival and
//! listing filters, do change membership: a stopped context is dropped
//! together with its subtree. A cycle is broken as the tree breaks it:
//! its members lose their parent edges.

use super::{entry_name, is_store_internal, read_optional_dir, scope_dirs};
use crate::list::{Filter, evaluate_any};
use anyhow::{Context as _, bail};
use cuelib::artifact::extract_frontmatter_yaml;
use std::collections::HashMap;
use std::path::Path;

/// The root a query narrows to: `--root`, else `$CUE_ROOT` unless
/// `--no-root`, else none. A root taken from `$CUE_ROOT` is announced on
/// stderr, since nothing on the command line shows it.
pub(crate) fn active(
    cwd: &Path,
    flag: Option<&str>,
    no_root: bool,
    store_root: &Path,
) -> anyhow::Result<Option<String>> {
    if let Some(selector) = flag {
        let address = cuelib::head::resolve_selector(selector)?.address(cwd)?;
        ensure_context(&address, store_root)?;
        return Ok(Some(address));
    }
    if no_root {
        return Ok(None);
    }
    let value = from_env(store_root)?;
    if let Some(value) = &value {
        eprintln!("root: {value}");
    }
    Ok(value)
}

/// The context address `$CUE_ROOT` names, validated; `None` when unset.
pub(crate) fn from_env(store_root: &Path) -> anyhow::Result<Option<String>> {
    let Some(value) = std::env::var("CUE_ROOT")
        .ok()
        .filter(|value| !value.is_empty())
    else {
        return Ok(None);
    };
    let segments: Vec<&str> = value.split('/').collect();
    if segments.len() != 3
        || segments
            .iter()
            .any(|s| cuelib::head::validate_slug(s).is_err())
    {
        bail!("Invalid CUE_ROOT '{value}': expected a context address <org>/<repo>/<slug>");
    }
    ensure_context(&value, store_root).context("Invalid CUE_ROOT")?;
    Ok(Some(value))
}

fn ensure_context(address: &str, store_root: &Path) -> anyhow::Result<()> {
    if !store_root.join(address).join("context.md").is_file() {
        bail!("root context {address} does not exist in the store");
    }
    Ok(())
}

/// The contexts under a root, each mapped to its parent inside the subtree
/// (`None` for the root itself), cycles already broken.
pub(crate) struct Subtree {
    parent_of: HashMap<String, Option<String>>,
    /// Cycles that include the root. Other cycles are broken but not reported.
    pub(super) cycles: Vec<super::tree::Diagnostic>,
}

impl Subtree {
    pub(crate) fn contains(&self, address: &str) -> bool {
        self.parent_of.contains_key(address)
    }

    /// The nearest ancestor of `address` that `shown` accepts, walking
    /// through members a listing left out.
    pub(crate) fn nearest_shown(
        &self,
        address: &str,
        shown: impl Fn(&str) -> bool,
    ) -> Option<String> {
        let mut current = self.parent_of.get(address)?.as_deref();
        while let Some(ancestor) = current {
            if shown(ancestor) {
                return Some(ancestor.to_string());
            }
            current = self.parent_of.get(ancestor)?.as_deref();
        }
        None
    }
}

/// Fail when `--stop-at` filters are given without an active root.
pub(crate) fn require_for_stop_at(root: Option<&str>, stop_at: &[Filter]) -> anyhow::Result<()> {
    if root.is_none() && !stop_at.is_empty() {
        bail!("--stop-at requires a root: pass --root or set CUE_ROOT");
    }
    Ok(())
}

/// Every context in the subtree under `root`, the root included. A context
/// other than the root that matches any `stop_at` filter is left out with
/// its whole subtree, archived or not.
pub(crate) fn subtree(
    store_root: &Path,
    root: &str,
    stop_at: &[Filter],
) -> anyhow::Result<Subtree> {
    let mut contexts = Vec::new();
    for (scope, scope_dir) in scope_dirs(store_root)? {
        if is_store_internal(&scope) {
            continue;
        }
        for context_dir in read_optional_dir(&scope_dir)? {
            let context_path = context_dir.join("context.md");
            if !context_path.is_file() {
                continue;
            }
            let frontmatter = extract_frontmatter_yaml(&context_path).with_context(|| {
                format!(
                    "could not read context metadata at {}",
                    context_path.display()
                )
            })?;
            let metadata: serde_json::Value =
                serde_yaml::from_str(&frontmatter).with_context(|| {
                    format!("invalid context metadata at {}", context_path.display())
                })?;
            let parent = match metadata.get("parent") {
                None | Some(serde_json::Value::Null) => None,
                Some(serde_json::Value::String(parent)) => Some(parent.clone()),
                Some(_) => bail!(
                    "invalid context metadata at {}: parent is not a string",
                    context_path.display()
                ),
            };
            let stopped = evaluate_any(&metadata, stop_at);
            contexts.push((
                format!("{scope}/{}", entry_name(&context_dir)?),
                (parent, stopped),
            ));
        }
    }
    contexts.sort();
    let (addresses, edges): (Vec<String>, Vec<(Option<String>, bool)>) =
        contexts.into_iter().unzip();
    let (parents, stopped): (Vec<Option<String>>, Vec<bool>) = edges.into_iter().unzip();

    let index: HashMap<&str, usize> = addresses
        .iter()
        .enumerate()
        .map(|(i, address)| (address.as_str(), i))
        .collect();
    let mut parent_index: Vec<Option<usize>> = parents
        .iter()
        .enumerate()
        .map(|(i, parent)| {
            parent
                .as_deref()
                .and_then(|parent| index.get(parent).copied())
                .filter(|&parent| parent != i)
        })
        .collect();
    let mut cycles = super::tree::break_cycles(&mut parent_index, &addresses);

    let Some(&root_index) = index.get(root) else {
        bail!("root context {root} does not exist in the store");
    };
    // Each parent chain is walked once; `reaches` caches whether it ends at
    // the root without passing a stopped context.
    let mut reaches: Vec<Option<bool>> = vec![None; addresses.len()];
    // Seeding the root before the walk exempts it from stopping: its cached
    // value is found before `stopped` is ever consulted for it.
    reaches[root_index] = Some(true);
    for start in 0..addresses.len() {
        let mut path = Vec::new();
        let mut current = Some(start);
        let found = loop {
            match current {
                None => break false,
                Some(i) => match reaches[i] {
                    Some(known) => break known,
                    None if stopped[i] => {
                        path.push(i);
                        break false;
                    }
                    None => {
                        path.push(i);
                        current = parent_index[i];
                    }
                },
            }
        };
        for i in path {
            reaches[i] = Some(found);
        }
    }
    let parent_of = (0..addresses.len())
        .filter(|&i| reaches[i] == Some(true))
        .map(|i| {
            let parent = (i != root_index)
                .then(|| parent_index[i].map(|parent| addresses[parent].clone()))
                .flatten();
            (addresses[i].clone(), parent)
        })
        .collect();
    cycles.retain(|cycle| cycle.contains(root));
    Ok(Subtree { parent_of, cycles })
}
