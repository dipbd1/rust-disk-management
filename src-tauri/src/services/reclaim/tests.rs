use std::sync::atomic::{AtomicBool, Ordering};

use crate::models::{ReclaimGroupStatus, ReclaimPhase};

use super::{RecycleBinStatus, ScanIndex, index_tick, recycle_paths, report, snapshot, walk};

fn sample() -> ScanIndex {
    let mut index = ScanIndex::new(1);
    let nodes = [
        ("C:\\", true, 0),
        ("C:\\Windows", true, 0),
        ("C:\\Windows\\System32", true, 0),
        ("C:\\Windows\\System32\\notepad.exe", false, 1000),
        ("C:\\Windows\\System32\\node_modules", true, 0),
        ("C:\\Windows\\System32\\node_modules\\pkg.js", false, 500),
        ("C:\\Windows\\Temp", true, 0),
        ("C:\\Windows\\Temp\\a.tmp", false, 40),
        ("C:\\Program Files", true, 0),
        ("C:\\Program Files\\App", true, 0),
        ("C:\\Program Files\\App\\node_modules", true, 0),
        ("C:\\Program Files\\App\\node_modules\\x.js", false, 80),
        ("C:\\Users", true, 0),
        ("C:\\Users\\me", true, 0),
        ("C:\\Users\\me\\AppData", true, 0),
        ("C:\\Users\\me\\AppData\\Local", true, 0),
        ("C:\\Users\\me\\AppData\\Local\\Temp", true, 0),
        ("C:\\Users\\me\\AppData\\Local\\Temp\\b.tmp", false, 70),
        ("C:\\Users\\me\\proj", true, 0),
        ("C:\\Users\\me\\proj\\package.json", false, 0),
        ("C:\\Users\\me\\proj\\node_modules", true, 0),
        ("C:\\Users\\me\\proj\\node_modules\\leftpad.js", false, 20),
        ("C:\\hiberfil.sys", false, 100),
    ];
    for (path, is_dir, size) in nodes {
        index.insert(path, is_dir, size).unwrap();
    }
    index.sort_children();
    index
}

#[test]
fn reclaim_never_matches_system32_or_program_files() {
    let rows = report(
        &sample(),
        RecycleBinStatus {
            size_bytes: 0,
            item_count: 0,
            available: false,
        },
    )
    .rows;
    assert!(
        rows.iter()
            .all(|row| !row.reveal_path.to_ascii_lowercase().contains("system32"))
    );
    assert!(rows.iter().all(|row| {
        !row.paths
            .iter()
            .any(|path| path.to_ascii_lowercase().contains("system32"))
    }));
    assert!(rows.iter().all(|row| {
        !row.reveal_path
            .to_ascii_lowercase()
            .contains("program files")
    }));
    assert!(rows.iter().any(|row| row.id.starts_with("windows-temp:")));
    assert!(rows.iter().any(|row| row.id.starts_with("user-temp:")));
    assert!(
        rows.iter()
            .any(|row| row.reveal_path == "C:\\Users\\me\\proj\\node_modules")
    );
    let hiber = rows
        .iter()
        .find(|row| row.title == "hiberfil.sys")
        .expect("hiberfil");
    assert!(!hiber.can_recycle);
    assert!(recycle_paths(&sample(), std::slice::from_ref(&hiber.id)).is_err());
}

#[test]
fn walk_reports_group_bytes_and_stops_when_cancelled() {
    let facts = snapshot(&sample());
    let quiet = walk(&facts, &AtomicBool::new(false), |_| {});
    assert!(!quiet.cancelled);
    assert_eq!(quiet.group_bytes[0], 110);
    assert_eq!(quiet.group_bytes[3], 20);
    assert_eq!(quiet.group_bytes[5], 100);
    let cancel = AtomicBool::new(true);
    let stopped = walk(&facts, &cancel, |_| {});
    assert!(stopped.cancelled);
    assert!(cancel.load(Ordering::Relaxed));
    assert!(stopped.rows.is_empty());
}

#[test]
fn index_tick_leaves_the_recycle_bin_pending() {
    let facts = snapshot(&sample());
    let mut pending = false;
    walk(&facts, &AtomicBool::new(false), |step| {
        if step.checked != 1 {
            return;
        }
        let progress = index_tick(step);
        pending = progress.phase == ReclaimPhase::Index
            && !progress.done
            && progress.groups[6].id == "bin"
            && progress.groups[6].status == ReclaimGroupStatus::Pending
            && progress
                .groups
                .iter()
                .take(6)
                .all(|group| group.status == ReclaimGroupStatus::Scanning);
    });
    assert!(pending);
}

/// Inserts every missing parent folder, so a test lists only the files it cares about.
fn index_of(files: &[(&str, u64)]) -> ScanIndex {
    let mut index = ScanIndex::new(1);
    index.insert("C:\\", true, 0).unwrap();
    for (path, size) in files {
        for (at, _) in path.match_indices('\\').skip(1) {
            index.insert(&path[..at], true, 0).unwrap();
        }
        index.insert(path, false, *size).unwrap();
    }
    index
}

fn revealed(index: &ScanIndex) -> Vec<String> {
    let bin = RecycleBinStatus {
        size_bytes: 0,
        item_count: 0,
        available: false,
    };
    report(index, bin)
        .rows
        .into_iter()
        .map(|row| row.reveal_path)
        .collect()
}

#[test]
fn node_modules_needs_a_package_json_beside_it() {
    let index = index_of(&[
        ("C:\\work\\app\\package.json", 1),
        ("C:\\work\\app\\node_modules\\x\\package.json", 1),
        ("C:\\work\\app\\node_modules\\x\\node_modules\\y.js", 1),
        ("C:\\nvm\\v24\\node_modules\\npm\\package.json", 1),
    ]);
    assert_eq!(revealed(&index), ["C:\\work\\app\\node_modules"]);
}

#[test]
fn node_modules_of_installed_programs_are_never_offered() {
    let index = index_of(&[
        (
            "C:\\Users\\me\\AppData\\Local\\Programs\\VS\\package.json",
            1,
        ),
        (
            "C:\\Users\\me\\AppData\\Local\\Programs\\VS\\node_modules\\a.js",
            1,
        ),
        ("C:\\Users\\me\\AppData\\Roaming\\npm\\package.json", 1),
        (
            "C:\\Users\\me\\AppData\\Roaming\\npm\\node_modules\\a.js",
            1,
        ),
        ("C:\\Users\\me\\.vscode\\extensions\\lint\\package.json", 1),
        (
            "C:\\Users\\me\\.vscode\\extensions\\lint\\node_modules\\a.js",
            1,
        ),
        ("C:\\Users\\me\\.cursor\\extensions\\lint\\package.json", 1),
        (
            "C:\\Users\\me\\.cursor\\extensions\\lint\\node_modules\\a.js",
            1,
        ),
        ("C:\\tools\\Code\\resources\\app\\package.json", 1),
        ("C:\\tools\\Code\\resources\\app\\node_modules\\a.js", 1),
        ("C:\\ProgramData\\tool\\package.json", 1),
        ("C:\\ProgramData\\tool\\node_modules\\a.js", 1),
        ("C:\\Users\\me\\scoop\\apps\\tool\\package.json", 1),
        ("C:\\Users\\me\\scoop\\apps\\tool\\node_modules\\a.js", 1),
    ]);
    assert_eq!(revealed(&index), Vec::<String>::new());
}

#[test]
fn a_row_inside_another_row_is_listed_and_counted_once() {
    let index = index_of(&[
        ("C:\\dev\\npm-cache\\pkg\\package.json", 1),
        ("C:\\dev\\npm-cache\\pkg\\node_modules\\a.js", 30),
        (
            "C:\\Windows.old\\Users\\me\\AppData\\Local\\Temp\\b.tmp",
            50,
        ),
    ]);
    assert_eq!(revealed(&index), ["C:\\dev\\npm-cache", "C:\\Windows.old"]);
    let outcome = walk(&snapshot(&index), &AtomicBool::new(false), |_| {});
    assert_eq!(outcome.group_bytes, [0, 0, 0, 31, 50, 0]);
}

#[test]
fn temp_rows_clear_the_contents_and_other_rows_take_the_folder() {
    let facts = snapshot(&sample());
    let rows = report(
        &sample(),
        RecycleBinStatus {
            size_bytes: 0,
            item_count: 0,
            available: false,
        },
    )
    .rows;
    let ids: Vec<String> = rows
        .iter()
        .filter(|row| row.can_recycle)
        .map(|row| row.id.clone())
        .collect();
    let targets = super::recycle_targets(&facts, &ids).unwrap();
    let contents_only = |path: &str| {
        targets
            .iter()
            .find(|target| target.path == path)
            .map(|target| target.contents_only)
    };
    let temp = "C:\\Users\\me\\AppData\\Local\\Temp";
    assert_eq!(contents_only(temp), Some(true));
    assert_eq!(contents_only("C:\\Windows\\Temp"), Some(true));
    let modules = "C:\\Users\\me\\proj\\node_modules";
    assert_eq!(contents_only(modules), Some(false));
}
