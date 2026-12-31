mod diff;
mod store;

use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::error::AppError;
use crate::limits::GROWTH_FILE_CAP;
use crate::models::{GrowthDelta, GrowthSnapshot, NodeKind};
use crate::services::index::ScanIndex;

use store::{ChildSnap, FileSnap, Measure, Snapshot};

/// Saves this scan beside the earlier ones and returns the time it was saved under.
pub fn record(dir: &Path, index: &ScanIndex) -> Result<u64, AppError> {
    record_at(dir, index, unix_ms_now())
}

fn record_at(dir: &Path, index: &ScanIndex, now: u64) -> Result<u64, AppError> {
    let mut snap = snapshot(index, Measure::Disk)?;
    let mut store = store::read(dir);
    // The time is also the id, so two scans of a root never share one.
    let newest = store.of_root(&snap.root).map(|item| item.taken_ms).max();
    snap.taken_ms = newest.map_or(now, |last| now.max(last + 1));
    let taken = snap.taken_ms;
    store.add(snap);
    store::write(dir, &store)?;
    Ok(taken)
}

/// Compares the scan in memory with an earlier one: `baseline`, or the scan before this one.
/// `taken` is what [`record`] returned for the scan in memory.
pub fn compare(
    dir: &Path,
    index: &ScanIndex,
    taken: Option<u64>,
    baseline: Option<u64>,
) -> Result<GrowthDelta, AppError> {
    let root = index
        .root_path()
        .ok_or_else(|| AppError::History("scan has no root".into()))?;
    let mut earlier: Vec<Snapshot> = match taken {
        Some(taken) => store::read(dir)
            .snaps
            .into_iter()
            .filter(|snap| snap.root == root && snap.taken_ms < taken)
            .collect(),
        // A stopped scan is not saved. Its totals are partial and would look like a loss.
        None => Vec::new(),
    };
    earlier.sort_by_key(|snap| std::cmp::Reverse(snap.taken_ms));
    let previous = match baseline {
        Some(id) => earlier.iter().find(|snap| snap.taken_ms == id),
        None => earlier.first(),
    };
    let mut delta = match previous {
        Some(previous) => diff::diff(previous, &snapshot(index, previous.measure)?),
        None => diff::no_baseline(root, index.root_size()),
    };
    delta.snapshots = earlier
        .iter()
        .map(|snap| GrowthSnapshot {
            taken_ms: snap.taken_ms,
            total_bytes: snap.total_bytes,
        })
        .collect();
    Ok(delta)
}

fn snapshot(index: &ScanIndex, measure: Measure) -> Result<Snapshot, AppError> {
    let root = index
        .root_path()
        .ok_or_else(|| AppError::History("scan has no root".into()))?;
    let children = index
        .direct_children()
        .into_iter()
        .map(|node| ChildSnap {
            size_bytes: match measure {
                Measure::Disk => node.size_bytes,
                Measure::Length => node.file_bytes,
            },
            path: node.path,
            name: node.name,
            kind: node.kind,
        })
        .collect();
    Ok(Snapshot {
        root,
        taken_ms: 0,
        measure,
        total_bytes: match measure {
            Measure::Disk => index.root_size(),
            Measure::Length => index.root_length(),
        },
        children,
        files: largest_files(index, measure),
    })
}

fn largest_files(index: &ScanIndex, measure: Measure) -> Vec<FileSnap> {
    let size = |id: u32| match measure {
        Measure::Disk => index.size_at(id).unwrap_or(0),
        Measure::Length => index.length_at(id).unwrap_or(0),
    };
    let mut files: Vec<(u64, u32)> = index
        .live_ids()
        .into_iter()
        .filter(|id| index.kind_at(*id) == Some(NodeKind::File))
        .map(|id| (size(id), id))
        .collect();
    let order = |a: &(u64, u32), b: &(u64, u32)| {
        b.0.cmp(&a.0)
            .then_with(|| index.path_at(a.1).cmp(&index.path_at(b.1)))
    };
    // Paths are copied only for the files that are kept, because the session is locked here.
    if files.len() > GROWTH_FILE_CAP {
        files.select_nth_unstable_by(GROWTH_FILE_CAP, order);
        files.truncate(GROWTH_FILE_CAP);
    }
    files.sort_by(order);
    files
        .into_iter()
        .filter_map(|(size_bytes, id)| {
            Some(FileSnap {
                path: index.path_at(id)?.to_string(),
                name: index.name_at(id)?.to_string(),
                size_bytes,
            })
        })
        .collect()
}

fn unix_ms_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|duration| duration.as_millis() as u64)
        .unwrap_or(0)
}

#[cfg(test)]
mod tests;
