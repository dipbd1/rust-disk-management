use super::*;
use crate::limits::{GROWTH_RECENT_KEEP, GROWTH_SNAPSHOT_CAP};
use crate::models::{GrowthChange, GrowthEntry};
use crate::services::index::Sizes;

const DAY: u64 = 24 * 60 * 60 * 1000;
/// Midday, so hours around it are the same day.
const NOON: u64 = 20_000 * DAY + DAY / 2;

struct Scratch(std::path::PathBuf);

impl Scratch {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("lsm-growth-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn tree(files: &[(&str, u64)]) -> ScanIndex {
    let mut index = ScanIndex::new(1);
    index.insert("C:\\data", true, 0).unwrap();
    for (path, size) in files {
        if path.contains("\\docs\\") {
            index.insert("C:\\data\\docs", true, 0).unwrap();
        }
        index.insert(path, false, *size).unwrap();
    }
    index.sort_children();
    index
}

/// `count` files of 1000, 1001, … bytes, so `f0` is the smallest.
fn many(count: usize) -> ScanIndex {
    let names: Vec<String> = (0..count).map(|n| format!("C:\\data\\f{n}")).collect();
    let rows: Vec<(&str, u64)> = names
        .iter()
        .enumerate()
        .map(|(n, name)| (name.as_str(), 1000 + n as u64))
        .collect();
    tree(&rows)
}

fn row<'a>(delta: &'a GrowthDelta, path: &str) -> Option<&'a GrowthEntry> {
    delta.entries.iter().find(|entry| entry.path == path)
}

#[test]
fn lists_folders_that_grew_and_files_that_are_new_or_bigger() {
    let dir = Scratch::new("basic");
    let first = tree(&[("C:\\data\\docs\\a.txt", 10), ("C:\\data\\big.bin", 100)]);
    let taken = record_at(&dir.0, &first, NOON).unwrap();
    let alone = compare(&dir.0, &first, Some(taken), None).unwrap();
    assert!(!alone.has_baseline && alone.entries.is_empty());
    let second = tree(&[
        ("C:\\data\\docs\\a.txt", 15),
        ("C:\\data\\docs\\b.txt", 50),
        ("C:\\data\\big.bin", 100),
        ("C:\\data\\new.bin", 80),
    ]);
    let taken = record_at(&dir.0, &second, NOON + 1).unwrap();
    let delta = compare(&dir.0, &second, Some(taken), None).unwrap();
    assert!(delta.has_baseline && !delta.by_length);
    let docs = row(&delta, "C:\\data\\docs").unwrap();
    assert_eq!((docs.change, docs.delta_bytes), (GrowthChange::Grew, 55));
    let new = row(&delta, "C:\\data\\new.bin").unwrap();
    assert_eq!((new.change, new.previous_bytes), (GrowthChange::New, 0));
    let bigger = row(&delta, "C:\\data\\docs\\a.txt").unwrap();
    assert_eq!((bigger.change, bigger.delta_bytes), (GrowthChange::Grew, 5));
    assert!(row(&delta, "C:\\data\\big.bin").is_none());
}

#[test]
fn an_old_file_that_moves_up_the_list_is_not_growth() {
    let dir = Scratch::new("cutoff");
    // f0 is file 201, so the first snapshot leaves it out.
    let mut index = many(GROWTH_FILE_CAP + 1);
    record_at(&dir.0, &index, NOON).unwrap();
    index.remove_path("C:\\data\\f150").unwrap();
    let taken = record_at(&dir.0, &index, NOON + 1).unwrap();
    let delta = compare(&dir.0, &index, Some(taken), None).unwrap();
    assert!(delta.entries.is_empty(), "{:?}", delta.entries);
}

#[test]
fn a_file_above_the_old_cutoff_says_it_entered_the_list() {
    let dir = Scratch::new("entered");
    let mut index = many(GROWTH_FILE_CAP + 1);
    record_at(&dir.0, &index, NOON).unwrap();
    index.insert("C:\\data\\late.bin", false, 9000).unwrap();
    let taken = record_at(&dir.0, &index, NOON + 1).unwrap();
    let delta = compare(&dir.0, &index, Some(taken), None).unwrap();
    assert_eq!(delta.entries.len(), 1);
    let late = &delta.entries[0];
    assert_eq!(late.change, GrowthChange::Entered);
    assert_eq!((late.previous_bytes, late.delta_bytes), (1001, 7999));
}

#[test]
fn an_earlier_date_can_be_chosen() {
    let dir = Scratch::new("dates");
    let sizes = [100, 300, 350];
    let mut taken = 0;
    for (day, size) in sizes.iter().enumerate() {
        let index = tree(&[("C:\\data\\a.bin", *size)]);
        taken = record_at(&dir.0, &index, NOON + day as u64 * DAY).unwrap();
    }
    let now = tree(&[("C:\\data\\a.bin", 350)]);
    let last = compare(&dir.0, &now, Some(taken), None).unwrap();
    assert_eq!(last.entries[0].delta_bytes, 50);
    let dates: Vec<u64> = last.snapshots.iter().map(|snap| snap.taken_ms).collect();
    assert_eq!(dates, [NOON + DAY, NOON]);
    let first = compare(&dir.0, &now, Some(taken), Some(NOON)).unwrap();
    assert_eq!(first.entries[0].delta_bytes, 250);
    assert_eq!(first.baseline_ms, Some(NOON));
}

#[test]
fn a_stopped_scan_is_not_compared() {
    let dir = Scratch::new("stopped");
    record_at(&dir.0, &tree(&[("C:\\data\\a.bin", 5)]), NOON).unwrap();
    let partial = tree(&[("C:\\data\\a.bin", 9)]);
    assert!(!compare(&dir.0, &partial, None, None).unwrap().has_baseline);
}

#[test]
fn the_undated_file_from_older_versions_still_compares_by_length() {
    let dir = Scratch::new("old");
    let old = r#"{"snaps":[{"root":"C:\\data","total_bytes":500,
        "children":[{"path":"C:\\data\\a.bin","name":"a.bin","kind":"file","size_bytes":500}],
        "files":[{"path":"C:\\data\\a.bin","name":"a.bin","size_bytes":500}]}]}"#;
    std::fs::write(store::path(&dir.0), old).unwrap();
    let mut index = tree(&[]);
    let sizes = Sizes {
        disk: 8,
        file: 600,
        cloud_only: false,
    };
    index
        .insert_ready("C:\\data\\a.bin".into(), false, sizes)
        .unwrap();
    let taken = record_at(&dir.0, &index, NOON).unwrap();
    let delta = compare(&dir.0, &index, Some(taken), None).unwrap();
    assert!(delta.by_length);
    assert_eq!(delta.baseline_ms, Some(0));
    assert_eq!((delta.previous_total, delta.total_bytes), (500, 600));
    assert_eq!(delta.entries[0].delta_bytes, 100);
}

#[test]
fn old_scans_thin_to_one_a_day_and_other_roots_stay() {
    let dir = Scratch::new("thin");
    let mut other = ScanIndex::new(1);
    other.insert("D:\\", true, 0).unwrap();
    record_at(&dir.0, &other, NOON).unwrap();
    let index = tree(&[("C:\\data\\a.bin", 5)]);
    let days = GROWTH_SNAPSHOT_CAP as u64 + 10;
    for day in 0..days {
        for hour in 0..3 {
            record_at(&dir.0, &index, NOON + day * DAY + hour * 3_600_000).unwrap();
        }
    }
    let kept = store::read(&dir.0);
    assert_eq!(kept.of_root("D:\\").count(), 1);
    let mut times: Vec<u64> = kept.of_root("C:\\data").map(|snap| snap.taken_ms).collect();
    times.sort_unstable_by(|a, b| b.cmp(a));
    assert_eq!(times.len(), GROWTH_SNAPSHOT_CAP);
    let older: std::collections::HashSet<u64> = times[GROWTH_RECENT_KEEP..]
        .iter()
        .map(|taken| taken / DAY)
        .collect();
    assert_eq!(older.len(), GROWTH_SNAPSHOT_CAP - GROWTH_RECENT_KEEP);
}

#[test]
fn two_scans_in_the_same_moment_keep_separate_ids() {
    let dir = Scratch::new("ids");
    let index = tree(&[("C:\\data\\a.bin", 5)]);
    assert_eq!(record_at(&dir.0, &index, NOON).unwrap(), NOON);
    assert_eq!(record_at(&dir.0, &index, NOON).unwrap(), NOON + 1);
}
