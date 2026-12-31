use std::collections::HashSet;
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::AppError;
use crate::limits::{GROWTH_RECENT_KEEP, GROWTH_SNAPSHOT_CAP};
use crate::models::NodeKind;

const FILE_NAME: &str = "growth-snapshots.json";
const DAY_MS: u64 = 24 * 60 * 60 * 1000;

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub(super) struct SnapshotStore {
    pub snaps: Vec<Snapshot>,
}

/// What `size_bytes` means in a snapshot. Files written before 0.2.0 hold lengths.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize, Default)]
#[serde(rename_all = "lowercase")]
pub(super) enum Measure {
    #[default]
    Length,
    Disk,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct Snapshot {
    pub root: String,
    /// 0 in files written before 0.2.0, which kept one undated scan for each root.
    #[serde(default)]
    pub taken_ms: u64,
    #[serde(default)]
    pub measure: Measure,
    pub total_bytes: u64,
    pub children: Vec<ChildSnap>,
    pub files: Vec<FileSnap>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct ChildSnap {
    pub path: String,
    pub name: String,
    pub kind: NodeKind,
    pub size_bytes: u64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub(super) struct FileSnap {
    pub path: String,
    pub name: String,
    pub size_bytes: u64,
}

impl SnapshotStore {
    pub fn of_root<'a>(&'a self, root: &'a str) -> impl Iterator<Item = &'a Snapshot> {
        self.snaps.iter().filter(move |snap| snap.root == root)
    }

    /// Adds a scan and thins the older ones of the same root: the last few all stay, then one
    /// for each day, up to the cap.
    pub fn add(&mut self, snap: Snapshot) {
        let root = snap.root.clone();
        self.snaps.push(snap);
        let mut times: Vec<u64> = self.of_root(&root).map(|item| item.taken_ms).collect();
        times.sort_unstable_by(|a, b| b.cmp(a));
        let mut days = HashSet::new();
        let mut keep = HashSet::new();
        for (rank, taken) in times.into_iter().enumerate() {
            let first_of_day = days.insert(taken / DAY_MS);
            if keep.len() < GROWTH_SNAPSHOT_CAP && (rank < GROWTH_RECENT_KEEP || first_of_day) {
                keep.insert(taken);
            }
        }
        self.snaps
            .retain(|item| item.root != root || keep.contains(&item.taken_ms));
    }
}

pub(super) fn path(dir: &Path) -> PathBuf {
    dir.join(FILE_NAME)
}

pub(super) fn read(dir: &Path) -> SnapshotStore {
    let Ok(text) = std::fs::read_to_string(path(dir)) else {
        return SnapshotStore::default();
    };
    serde_json::from_str(&text).unwrap_or_default()
}

/// Written beside the old file and renamed over it, so a crash cannot lose the history.
pub(super) fn write(dir: &Path, store: &SnapshotStore) -> Result<(), AppError> {
    let failed = |err: std::io::Error| AppError::History(err.to_string());
    std::fs::create_dir_all(dir).map_err(failed)?;
    let text = serde_json::to_string(store).map_err(|err| AppError::History(err.to_string()))?;
    let target = path(dir);
    let fresh = target.with_extension("json.tmp");
    std::fs::write(&fresh, text).map_err(failed)?;
    std::fs::rename(&fresh, &target).map_err(failed)
}
