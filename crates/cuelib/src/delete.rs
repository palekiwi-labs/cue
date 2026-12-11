//! Removal of one artifact, refused while other artifacts link to it.

use anyhow::{Context as _, Result, bail};
use serde::Serialize;
use std::path::Path;

use crate::links::{self, Field};
use crate::update::{Address, lock};

const TYPES: &[&str] = &[
    "task", "plan", "note", "spec", "trace", "review", "bin", "tmp",
];

/// The outcome of a delete.
#[derive(Debug, Serialize)]
pub struct Deletion {
    pub mutation_id: String,
    pub address: String,
    /// Log entries whose `trace` names the deleted artifact.
    pub warnings: Vec<String>,
}

/// A link from another artifact or context to the target.
#[derive(Debug, PartialEq, Eq)]
pub struct Link {
    pub from: String,
    pub field: &'static str,
}

/// Delete the artifact at `address` from the store at `store`.
///
/// Refused when the address is not an artifact file, or while any context
/// or artifact in the store names it as `parent` or lists it in `refs`.
/// Log entries naming it as `trace` are reported as warnings. With
/// `dry_run` nothing is removed.
pub fn delete(store: &Path, address: &str, dry_run: bool) -> Result<Deletion> {
    let address = Address::parse(address)?;
    match address.artifact_type() {
        None => bail!("contexts cannot be deleted; use cue context archive"),
        Some("log") => bail!("log entries cannot be deleted"),
        Some(kind) if !TYPES.contains(&kind) => bail!("unknown artifact type '{kind}'"),
        Some(_) => {}
    }
    let _lock = if dry_run { None } else { Some(lock(store)?) };
    let path = address.path(store);
    if path.is_dir() {
        bail!("not a file: {}", address.as_str());
    }
    if !path.is_file() {
        bail!(
            "no {} at {}",
            address.artifact_type().unwrap_or_default(),
            address.as_str()
        );
    }

    let (links, warnings) = inbound(store, address.as_str())?;
    if !links.is_empty() {
        let lines: Vec<String> = links
            .iter()
            .map(|link| format!("  {} ({})", link.from, link.field))
            .collect();
        bail!("{} is linked from:\n{}", address.as_str(), lines.join("\n"));
    }

    if !dry_run {
        std::fs::remove_file(&path)
            .with_context(|| format!("could not delete {}", path.display()))?;
        if address.artifact_type() == Some("tmp")
            && let Some(dir) = path.parent()
        {
            let _ = std::fs::remove_dir(dir);
        }
    }
    Ok(Deletion {
        mutation_id: uuid::Uuid::new_v4().to_string(),
        address: address.as_str().to_string(),
        warnings,
    })
}

fn inbound(store: &Path, target: &str) -> Result<(Vec<Link>, Vec<String>)> {
    let mut links = Vec::new();
    let mut warnings = Vec::new();
    for link in links::scan(store)? {
        if link.value != target || link.from == target {
            continue;
        }
        match link.field {
            Field::Trace => warnings.push(link.from),
            field => {
                let entry = Link {
                    from: link.from,
                    field: field.as_str(),
                };
                if !links.contains(&entry) {
                    links.push(entry);
                }
            }
        }
    }
    Ok((links, warnings))
}
