//! The subtree a root context selects: the root and every context whose
//! parent chain reaches it, computed over the whole store.
//!
//! Membership ignores archival and every listing filter, so an archived
//! middle context still links its live descendants to the root; listings
//! narrow the members afterwards. A cycle is broken as the tree breaks it:
//! its members lose their parent edges.

use super::{entry_name, is_store_internal, read_optional_dir, scope_dirs};
use anyhow::{Context as _, bail};
use cuelib::artifact::extract_frontmatter_yaml;
use serde::Deserialize;
use std::collections::{HashMap, HashSet};
use std::path::Path;

#[derive(Deserialize)]
struct ParentOnly {
    parent: Option<String>,
}

/// Resolve a `--root` value to the canonical address of an existing context.
pub(crate) fn resolve(cwd: &Path, selector: &str, store_root: &Path) -> anyhow::Result<String> {
    let address = cuelib::head::resolve_selector(selector)?.address(cwd)?;
    ensure_context(&address, store_root)?;
    Ok(address)
}

fn ensure_context(address: &str, store_root: &Path) -> anyhow::Result<()> {
    if !store_root.join(address).join("context.md").is_file() {
        bail!("root context {address} does not exist in the store");
    }
    Ok(())
}

/// Every context address in the subtree under `root`, the root included.
pub(crate) fn members(store_root: &Path, root: &str) -> anyhow::Result<HashSet<String>> {
    let mut addresses = Vec::new();
    let mut parents = Vec::new();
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
            let metadata: ParentOnly = serde_yaml::from_str(&frontmatter).with_context(|| {
                format!("invalid context metadata at {}", context_path.display())
            })?;
            addresses.push(format!("{scope}/{}", entry_name(&context_dir)?));
            parents.push(metadata.parent);
        }
    }

    let index: HashMap<&str, usize> = addresses
        .iter()
        .enumerate()
        .map(|(i, address)| (address.as_str(), i))
        .collect();
    let mut parent_of: Vec<Option<usize>> = parents
        .iter()
        .enumerate()
        .map(|(i, parent)| {
            parent
                .as_deref()
                .and_then(|parent| index.get(parent).copied())
                .filter(|&parent| parent != i)
        })
        .collect();
    super::tree::break_cycles(&mut parent_of, &addresses);

    let Some(&root) = index.get(root) else {
        bail!("root context {root} does not exist in the store");
    };
    let mut reaches: Vec<Option<bool>> = vec![None; addresses.len()];
    reaches[root] = Some(true);
    for start in 0..addresses.len() {
        let mut path = Vec::new();
        let mut current = Some(start);
        let found = loop {
            match current {
                None => break false,
                Some(i) => match reaches[i] {
                    Some(known) => break known,
                    None => {
                        path.push(i);
                        current = parent_of[i];
                    }
                },
            }
        };
        for i in path {
            reaches[i] = Some(found);
        }
    }
    Ok(addresses
        .into_iter()
        .zip(reaches)
        .filter_map(|(address, reaches)| reaches.unwrap_or(false).then_some(address))
        .collect())
}
