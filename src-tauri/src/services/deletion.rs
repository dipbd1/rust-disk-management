use std::collections::HashSet;
use std::path::Path;

use crate::error::AppError;
use crate::models::{DeleteResult, DeletionMethod, RecycleBatch, RecycleFailure};
use crate::services::deletion_log;
use crate::services::guard::{self, GuardMode};
use crate::services::paths::{is_drive_root, is_reparse_point, normalize_path, ready_parent};
use crate::state::AppState;

pub fn trash_indexed(
    state: &AppState,
    path: &str,
    log_dir: Option<&Path>,
) -> Result<DeleteResult, AppError> {
    trash_indexed_with(state, path, GuardMode::Delete, log_dir)
}

/// Recycles every path it can. A failure is recorded and the rest still run, so the caller can
/// say what moved and what stayed.
pub fn trash_many(
    state: &AppState,
    paths: &[String],
    mode: GuardMode,
    log_dir: Option<&Path>,
) -> RecycleBatch {
    let mut batch = RecycleBatch {
        freed_bytes: 0,
        results: Vec::new(),
        failures: Vec::new(),
    };
    for path in outermost(paths) {
        match trash_indexed_with(state, &path, mode, log_dir) {
            Ok(result) => {
                batch.freed_bytes = batch.freed_bytes.saturating_add(result.freed_bytes);
                batch.results.push(result);
            }
            Err(err) => batch.failures.push(RecycleFailure {
                path,
                reason: failure_reason(err),
            }),
        }
    }
    batch
}

/// Drops repeats and paths inside another selected path. Moving the outer folder moves them too.
fn outermost(paths: &[String]) -> Vec<String> {
    let keys: Vec<String> = paths
        .iter()
        .map(|path| normalize_path(path).to_lowercase())
        .collect();
    let selected: HashSet<&str> = keys.iter().map(String::as_str).collect();
    let mut kept: HashSet<&str> = HashSet::new();
    let mut out = Vec::new();
    for (path, key) in paths.iter().zip(&keys) {
        let mut outer = ready_parent(key);
        while let Some(dir) = outer {
            if selected.contains(dir) {
                break;
            }
            outer = ready_parent(dir);
        }
        if outer.is_none() && kept.insert(key) {
            out.push(path.clone());
        }
    }
    out
}

/// The crate's own text is its debug form. Keep only what the shell said.
fn trash_reason(path: &str, err: &trash::Error) -> String {
    let trash::Error::Os { description, .. } = err else {
        return err.to_string();
    };
    // One open file keeps the whole folder in place, and the shell then blames the destination.
    if description.contains("in use by another process") {
        return "It is in use by another program, or holds a file that is.".into();
    }
    let text = description
        .strip_prefix("windows error: ")
        .unwrap_or(description);
    text.strip_prefix(path)
        .and_then(|rest| rest.strip_prefix(": "))
        .unwrap_or(text)
        .to_string()
}

fn failure_reason(err: AppError) -> String {
    match err {
        AppError::NotFound(_) => "It is no longer there.".into(),
        AppError::Trash(reason) => reason,
        other => other.to_string(),
    }
}

pub fn permanent_delete(
    state: &AppState,
    path: &str,
    log_dir: Option<&Path>,
) -> Result<DeleteResult, AppError> {
    let path = deletable_path(path, GuardMode::Delete)?;
    let fallback = existing_file_len(&path).map_err(|err| AppError::Delete(err.to_string()))?;
    erase_path(&path)?;
    let result = patch_index(state, &path, fallback)?;
    note_log(
        log_dir,
        &result.removed_path,
        result.freed_bytes,
        DeletionMethod::Permanent,
    );
    Ok(result)
}

fn trash_indexed_with(
    state: &AppState,
    path: &str,
    mode: GuardMode,
    log_dir: Option<&Path>,
) -> Result<DeleteResult, AppError> {
    let path = deletable_path(path, mode)?;
    let fallback = existing_file_len(&path).map_err(|err| match err.kind() {
        std::io::ErrorKind::NotFound => AppError::NotFound(path.clone()),
        _ => AppError::Trash(err.to_string()),
    })?;
    trash::delete(&path).map_err(|err| AppError::Trash(trash_reason(&path, &err)))?;
    let result = patch_index(state, &path, fallback)?;
    note_log(
        log_dir,
        &result.removed_path,
        result.freed_bytes,
        DeletionMethod::RecycleBin,
    );
    Ok(result)
}

/// Backend path policy for any delete, independent of UI confirms.
pub fn deletable_path(path: &str, mode: GuardMode) -> Result<String, AppError> {
    let path = normalize_path(path);
    if path.is_empty() {
        return Err(AppError::Delete("empty path".into()));
    }
    if is_drive_root(&path) {
        return Err(AppError::DriveRoot(path));
    }
    if guard::is_refused(&path, mode) {
        return Err(AppError::Protected(path));
    }
    Ok(path)
}

fn note_log(dir: Option<&Path>, path: &str, size_bytes: u64, method: DeletionMethod) {
    let Some(dir) = dir else {
        return;
    };
    // Logging must not undo a successful delete.
    let _ = deletion_log::append(dir, path, size_bytes, method);
}

fn existing_file_len(path: &str) -> Result<u64, std::io::Error> {
    let meta = std::fs::symlink_metadata(path)?;
    if meta.file_type().is_file() {
        Ok(meta.len())
    } else {
        Ok(0)
    }
}

/// The only place that erases bytes. Reparse points are unlinked, not followed.
fn erase_path(path: &str) -> Result<(), AppError> {
    let meta = std::fs::symlink_metadata(path).map_err(|err| AppError::Delete(err.to_string()))?;
    let reparse = meta.file_type().is_symlink() || is_reparse_point(&meta);
    let removed = if reparse {
        if meta.is_dir() {
            std::fs::remove_dir(path)
        } else {
            std::fs::remove_file(path)
        }
    } else if meta.is_dir() {
        std::fs::remove_dir_all(path)
    } else {
        std::fs::remove_file(path)
    };
    removed.map_err(|err| AppError::Delete(err.to_string()))
}

fn patch_index(state: &AppState, path: &str, fallback: u64) -> Result<DeleteResult, AppError> {
    match state.with_index_mut(|index| index.remove_path(path)) {
        Ok(result) => Ok(result),
        Err(AppError::NotFound(_)) => Ok(DeleteResult {
            freed_bytes: fallback,
            removed_path: path.to_string(),
            ancestors: Vec::new(),
        }),
        Err(err) => Err(err),
    }
}

#[cfg(test)]
mod tests {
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

    #[test]
    fn paths_inside_another_selected_path_are_dropped() {
        let paths = [
            "C:\\dev\\cache\\pkg\\node_modules",
            "C:\\dev\\cache",
            "C:\\dev\\cache-two",
            "c:/DEV/Cache/a.bin",
            "C:\\dev\\cache",
        ]
        .map(String::from);
        assert_eq!(outermost(&paths), ["C:\\dev\\cache", "C:\\dev\\cache-two"]);
    }

    /// Uses the real Recycle Bin, with a throwaway folder made for the test.
    #[test]
    fn a_batch_continues_past_a_failure_and_reports_both() {
        let dir = std::env::temp_dir().join(format!("lsm-batch-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let first = dir.join("first.tmp");
        let last = dir.join("last.tmp");
        std::fs::write(&first, [0u8; 3]).unwrap();
        std::fs::write(&last, [0u8; 4]).unwrap();
        let text = |path: &std::path::Path| path.to_string_lossy().to_string();
        let paths = [
            text(&first),
            text(&dir.join("missing.tmp")),
            "C:\\Windows\\System32\\notepad.exe".to_string(),
            text(&last),
        ];
        let batch = trash_many(&AppState::new(), &paths, GuardMode::Duplicates, None);
        assert_eq!(batch.freed_bytes, 7);
        assert_eq!(batch.results.len(), 2);
        assert!(!first.exists() && !last.exists());
        let failed: Vec<&str> = batch
            .failures
            .iter()
            .map(|item| item.path.as_str())
            .collect();
        assert_eq!(failed, [paths[1].as_str(), paths[2].as_str()]);
        assert_eq!(batch.failures[0].reason, "It is no longer there.");
        let _ = std::fs::remove_dir_all(&dir);
        // Take only this test's files back out of the bin.
        let ours = trash::os_limited::list()
            .unwrap()
            .into_iter()
            .filter(|item| item.original_parent == dir);
        trash::os_limited::purge_all(ours).unwrap();
    }

    #[test]
    fn a_folder_with_an_open_file_stays_and_says_why() {
        use std::os::windows::fs::OpenOptionsExt;
        let dir = std::env::temp_dir().join(format!("lsm-locked-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        std::fs::write(dir.join("free.tmp"), [0u8; 3]).unwrap();
        let held = std::fs::OpenOptions::new()
            .write(true)
            .create(true)
            .truncate(true)
            .share_mode(0)
            .open(dir.join("held.tmp"))
            .unwrap();
        let path = dir.to_string_lossy().to_string();
        let batch = trash_many(&AppState::new(), &[path], GuardMode::Reclaim, None);
        assert!(batch.results.is_empty());
        assert!(dir.join("free.tmp").exists() && dir.join("held.tmp").exists());
        let reason = &batch.failures[0].reason;
        assert!(
            reason.contains("in use") && !reason.contains('{'),
            "{reason}"
        );
        drop(held);
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
