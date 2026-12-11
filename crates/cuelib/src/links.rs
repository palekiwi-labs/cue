//! Store-wide scan of the metadata references between contexts and
//! artifacts: frontmatter `parent` and `refs`, review JSON top-level
//! `parent` and `refs`, and log entry `trace`.

use anyhow::Result;
use std::path::{Path, PathBuf};

use crate::artifact::{collect_files, extract_frontmatter_yaml};

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Field {
    Parent,
    Refs,
    Trace,
}

impl Field {
    pub fn as_str(self) -> &'static str {
        match self {
            Field::Parent => "parent",
            Field::Refs => "refs",
            Field::Trace => "trace",
        }
    }
}

/// One address named in one field of one file.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Link {
    /// The file holding the reference.
    pub file: PathBuf,
    /// The address of the holder: a context for `context.md`, the
    /// artifact or log entry otherwise.
    pub from: String,
    pub field: Field,
    pub value: String,
}

/// Every reference in the store, archived contexts included. Hidden
/// top-level directories are skipped; `bin` and `tmp` hold no metadata.
pub fn scan(store: &Path) -> Result<Vec<Link>> {
    let mut files = Vec::new();
    for entry in std::fs::read_dir(store)? {
        let path = entry?.path();
        let hidden = path
            .file_name()
            .is_some_and(|name| name.to_string_lossy().starts_with('.'));
        if path.is_dir() && !hidden {
            files.extend(collect_files(&path)?);
        }
    }
    files.sort();
    let mut links = Vec::new();
    for file in files {
        let Ok(relative) = file.strip_prefix(store) else {
            continue;
        };
        let relative = relative.to_string_lossy().to_string();
        let kind = relative.split('/').nth(3);
        let json = relative.ends_with(".json");
        let mut push = |from: &str, field, value: String| {
            links.push(Link {
                file: file.clone(),
                from: from.to_string(),
                field,
                value,
            })
        };
        match kind {
            Some("log") if json => {
                if let Some(trace) = read_json(&file).and_then(|value| {
                    value
                        .get("trace")
                        .and_then(|t| t.as_str())
                        .map(String::from)
                }) {
                    push(&relative, Field::Trace, trace);
                }
            }
            Some("review") if json => {
                if let Some(value) = read_json(&file) {
                    if let Some(parent) = value.get("parent").and_then(|v| v.as_str()) {
                        push(&relative, Field::Parent, parent.to_string());
                    }
                    for item in value
                        .get("refs")
                        .and_then(|refs| refs.as_array())
                        .into_iter()
                        .flatten()
                        .filter_map(|item| item.as_str())
                    {
                        push(&relative, Field::Refs, item.to_string());
                    }
                }
            }
            Some("bin" | "tmp") => {}
            _ if relative.ends_with(".md") => {
                let Some(mapping) = extract_frontmatter_yaml(&file)
                    .and_then(|yaml| serde_yaml::from_str::<serde_yaml::Mapping>(&yaml).ok())
                else {
                    continue;
                };
                let from = relative.strip_suffix("/context.md").unwrap_or(&relative);
                if let Some(parent) = mapping.get("parent").and_then(|v| v.as_str()) {
                    push(from, Field::Parent, parent.to_string());
                }
                match mapping.get("refs") {
                    Some(serde_yaml::Value::Sequence(items)) => {
                        for item in items.iter().filter_map(|item| item.as_str()) {
                            push(from, Field::Refs, item.to_string());
                        }
                    }
                    Some(serde_yaml::Value::String(item)) => {
                        push(from, Field::Refs, item.clone());
                    }
                    _ => {}
                }
            }
            _ => {}
        }
    }
    Ok(links)
}

pub(crate) fn read_json(path: &Path) -> Option<serde_json::Value> {
    serde_json::from_str(&std::fs::read_to_string(path).ok()?).ok()
}
