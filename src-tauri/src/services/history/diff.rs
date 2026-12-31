use std::collections::HashMap;

use crate::limits::GROWTH_FILE_CAP;
use crate::models::{GrowthChange, GrowthDelta, GrowthEntry, NodeKind};

use super::store::{Measure, Snapshot};

pub(super) fn no_baseline(root: String, total_bytes: u64) -> GrowthDelta {
    GrowthDelta {
        root,
        has_baseline: false,
        previous_total: 0,
        total_bytes,
        entries: Vec::new(),
        snapshots: Vec::new(),
        baseline_ms: None,
        by_length: false,
    }
}

/// Folders and files that are new or bigger in `current`. Both must use the same measure.
pub(super) fn diff(previous: &Snapshot, current: &Snapshot) -> GrowthDelta {
    let folders_before: HashMap<&str, u64> = previous
        .children
        .iter()
        .map(|child| (child.path.as_str(), child.size_bytes))
        .collect();
    let files_before: HashMap<&str, u64> = previous
        .files
        .iter()
        .map(|file| (file.path.as_str(), file.size_bytes))
        .collect();
    // A full list hides every file up to this size. A short one held every file there was.
    let hidden_up_to = if previous.files.len() >= GROWTH_FILE_CAP {
        previous.files.iter().map(|file| file.size_bytes).min()
    } else {
        None
    };
    let folders = current
        .children
        .iter()
        .filter(|child| child.kind == NodeKind::Folder)
        .map(|child| {
            let before = folders_before.get(child.path.as_str()).copied();
            (
                child.path.as_str(),
                child.name.as_str(),
                NodeKind::Folder,
                before,
                None,
                child.size_bytes,
            )
        });
    let files = current.files.iter().map(|file| {
        let before = files_before.get(file.path.as_str()).copied();
        (
            file.path.as_str(),
            file.name.as_str(),
            NodeKind::File,
            before,
            hidden_up_to,
            file.size_bytes,
        )
    });
    let mut entries: Vec<GrowthEntry> = folders
        .chain(files)
        .filter_map(|(path, name, kind, before, hidden, size_bytes)| {
            let (change, previous_bytes) = match (before, hidden) {
                (Some(before), _) => (GrowthChange::Grew, before),
                (None, Some(hidden)) => (GrowthChange::Entered, hidden),
                (None, None) => (GrowthChange::New, 0),
            };
            (size_bytes > previous_bytes).then(|| GrowthEntry {
                path: path.to_string(),
                name: name.to_string(),
                kind,
                change,
                previous_bytes,
                size_bytes,
                delta_bytes: size_bytes - previous_bytes,
            })
        })
        .collect();
    entries.sort_by(|a, b| {
        b.delta_bytes
            .cmp(&a.delta_bytes)
            .then_with(|| a.path.cmp(&b.path))
    });
    GrowthDelta {
        has_baseline: true,
        previous_total: previous.total_bytes,
        entries,
        baseline_ms: Some(previous.taken_ms),
        by_length: previous.measure == Measure::Length,
        ..no_baseline(current.root.clone(), current.total_bytes)
    }
}
