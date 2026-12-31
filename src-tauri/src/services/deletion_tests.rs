use super::*;

#[test]
fn refuses_drive_roots() {
    let err = deletable_path("C:\\", GuardMode::Delete).unwrap_err();
    assert!(matches!(err, AppError::DriveRoot(_)));
    let err = deletable_path("c:/", GuardMode::Delete).unwrap_err();
    assert!(matches!(err, AppError::DriveRoot(_)));
}

#[test]
fn delete_mode_refuses_windows_and_program_files() {
    assert!(matches!(
        deletable_path("C:\\Windows\\System32\\notepad.exe", GuardMode::Delete),
        Err(AppError::Protected(_))
    ));
    assert!(matches!(
        deletable_path("C:\\Windows\\Temp\\a.tmp", GuardMode::Delete),
        Err(AppError::Protected(_))
    ));
    assert!(matches!(
        deletable_path("C:\\Program Files\\App\\file.txt", GuardMode::Delete),
        Err(AppError::Protected(_))
    ));
    assert!(matches!(
        deletable_path("C:\\Program Files (x86)\\App\\file.txt", GuardMode::Delete),
        Err(AppError::Protected(_))
    ));
}

#[test]
fn delete_mode_allows_user_paths() {
    assert_eq!(
        deletable_path("C:\\Users\\me\\Downloads\\big.iso", GuardMode::Delete).unwrap(),
        "C:\\Users\\me\\Downloads\\big.iso"
    );
}

#[test]
fn reclaim_mode_allows_named_windows_caches() {
    assert_eq!(
        deletable_path("C:\\Windows\\Temp\\a.tmp", GuardMode::Reclaim).unwrap(),
        "C:\\Windows\\Temp\\a.tmp"
    );
    assert!(matches!(
        deletable_path("C:\\Windows\\System32\\notepad.exe", GuardMode::Reclaim),
        Err(AppError::Protected(_))
    ));
}

#[test]
fn refuses_empty_path() {
    assert!(matches!(
        deletable_path("", GuardMode::Delete),
        Err(AppError::Delete(_))
    ));
}

struct Scratch(std::path::PathBuf);

impl Scratch {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("lsm-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn file(&self, name: &str, bytes: usize) -> String {
        std::fs::write(self.0.join(name), vec![1u8; bytes]).unwrap();
        self.text(name)
    }

    fn text(&self, name: &str) -> String {
        self.0.join(name).to_string_lossy().to_string()
    }

    /// Creates a file that no other program may open or move until the handle is dropped.
    fn held(&self, name: &str) -> std::fs::File {
        use std::os::windows::fs::OpenOptionsExt;
        std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .share_mode(0)
            .open(self.0.join(name))
            .unwrap()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
        // Take only this test's files back out of the real Recycle Bin.
        let ours: Vec<_> = trash::os_limited::list()
            .unwrap_or_default()
            .into_iter()
            .filter(|item| {
                item.original_parent.starts_with(&self.0) || item.original_path() == self.0
            })
            .collect();
        let _ = trash::os_limited::purge_all(ours);
    }
}

fn run(targets: &[Target], method: Method) -> RecycleBatch {
    let go = AtomicBool::new(false);
    delete_many(&AppState::new(), targets, method, None, &go, |_| {})
}

fn whole(paths: &[&str]) -> Vec<Target> {
    paths
        .iter()
        .map(|path| Target::whole(path.to_string()))
        .collect()
}

#[test]
fn paths_inside_another_selected_path_are_dropped() {
    let targets = whole(&[
        "C:\\dev\\cache\\pkg\\node_modules",
        "C:\\dev\\cache",
        "C:\\dev\\cache-two",
        "c:/DEV/Cache/a.bin",
        "C:\\dev\\cache",
    ]);
    assert_eq!(
        outermost(&targets),
        whole(&["C:\\dev\\cache", "C:\\dev\\cache-two"])
    );
}

#[test]
fn a_batch_continues_past_a_failure_and_reports_both() {
    let dir = Scratch::new("batch");
    let first = dir.file("first.tmp", 3);
    let last = dir.file("last.tmp", 4);
    let missing = dir.text("missing.tmp");
    let system = "C:\\Windows\\System32\\notepad.exe";
    let batch = run(
        &whole(&[&first, &missing, system, &last]),
        Method::Trash(GuardMode::Duplicates),
    );
    assert_eq!(batch.results.len(), 2);
    assert!(batch.freed_bytes > 0);
    assert!(!Path::new(&first).exists() && !Path::new(&last).exists());
    let failed: Vec<&str> = batch
        .failures
        .iter()
        .map(|item| item.path.as_str())
        .collect();
    assert_eq!(failed, [missing.as_str(), system]);
    assert_eq!(batch.failures[0].reason, "It is no longer there.");
}

#[test]
fn a_whole_folder_with_an_open_file_stays_and_says_why() {
    let dir = Scratch::new("locked");
    let free = dir.file("free.tmp", 3);
    let held = dir.held("held.tmp");
    let path = dir.0.to_string_lossy().to_string();
    let batch = run(&whole(&[&path]), Method::Trash(GuardMode::Reclaim));
    assert!(batch.results.is_empty());
    assert!(Path::new(&free).exists());
    let reason = &batch.failures[0].reason;
    assert!(
        reason.contains("in use") && !reason.contains('{'),
        "{reason}"
    );
    drop(held);
}

#[test]
fn clearing_a_folder_leaves_only_the_items_in_use() {
    let dir = Scratch::new("clear");
    let free = dir.file("free.tmp", 3);
    std::fs::create_dir(dir.0.join("old")).unwrap();
    dir.file("old\\a.tmp", 5);
    std::fs::create_dir(dir.0.join("busy")).unwrap();
    let beside = dir.file("busy\\beside.tmp", 5);
    let held = dir.held("busy\\held.tmp");
    let target = Target {
        path: dir.0.to_string_lossy().to_string(),
        contents_only: true,
    };
    let batch = run(&[target], Method::Trash(GuardMode::Reclaim));
    assert!(!Path::new(&free).exists() && !dir.0.join("old").exists());
    // A program is working in this folder, so nothing in it is touched.
    assert!(Path::new(&beside).exists() && dir.0.exists());
    assert_eq!(batch.results.len(), 2);
    assert_eq!(batch.failures.len(), 1);
    assert!(batch.failures[0].path.ends_with("busy"));
    drop(held);
}

#[test]
fn a_permanent_delete_takes_several_items() {
    let dir = Scratch::new("erase");
    let one = dir.file("one.tmp", 3);
    let two = dir.file("two.tmp", 3);
    let held_path = dir.text("held.tmp");
    let held = dir.held("held.tmp");
    let batch = run(&whole(&[&one, &held_path, &two]), Method::Permanent);
    assert!(!Path::new(&one).exists() && !Path::new(&two).exists());
    assert_eq!(batch.results.len(), 2);
    assert!(batch.failures[0].reason.contains("in use"));
    drop(held);
}

#[test]
fn stopping_keeps_the_rest_and_progress_counts_up() {
    let dir = Scratch::new("stop");
    let paths = [
        dir.file("a.tmp", 1),
        dir.file("b.tmp", 1),
        dir.file("c.tmp", 1),
    ];
    let cancel = AtomicBool::new(false);
    let mut seen = Vec::new();
    let batch = delete_many(
        &AppState::new(),
        &whole(&[&paths[0], &paths[1], &paths[2]]),
        Method::Permanent,
        None,
        &cancel,
        |step| {
            seen.push((step.done, step.total));
            if step.done == 1 {
                cancel.store(true, Ordering::Relaxed);
            }
        },
    );
    assert!(batch.cancelled);
    assert_eq!(seen, [(0, 3), (1, 3), (2, 3)]);
    assert!(!Path::new(&paths[1]).exists() && Path::new(&paths[2]).exists());
}

#[test]
fn only_the_last_total_of_each_parent_is_sent() {
    use crate::services::index::ScanIndex;
    let dir = Scratch::new("totals");
    let root = normalize_path(&dir.0.to_string_lossy());
    let state = AppState::new();
    let (generation, _) = state.begin_scan(&root);
    let mut index = ScanIndex::new(generation);
    index.insert(&root, true, 0).unwrap();
    let paths = [dir.file("a.tmp", 1), dir.file("b.tmp", 1)];
    index.insert(&paths[0], false, 10).unwrap();
    index.insert(&paths[1], false, 20).unwrap();
    index.insert(&dir.text("kept.tmp"), false, 5).unwrap();
    assert!(state.finish_scan(generation, index));
    let batch = delete_many(
        &state,
        &whole(&[&paths[0], &paths[1]]),
        Method::Permanent,
        None,
        &AtomicBool::new(false),
        |_| {},
    );
    assert_eq!(batch.freed_bytes, 30);
    assert!(batch.results[0].ancestors.is_empty());
    assert_eq!(batch.results[1].ancestors[0].size_bytes, 5);
}
