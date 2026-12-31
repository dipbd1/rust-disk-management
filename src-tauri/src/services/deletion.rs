use std::collections::HashSet;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::error::AppError;
use crate::models::{DeleteResult, DeletionMethod, RecycleBatch, RecycleFailure};
use crate::services::deletion_log;
use crate::services::disk_size;
use crate::services::guard::{self, GuardMode};
use crate::services::paths::{is_drive_root, is_reparse_point, normalize_path, ready_parent};
use crate::state::AppState;

/// One thing to delete.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Target {
    pub path: String,
    /// Delete what the folder holds and keep the folder. An item that is in use then stays by
    /// itself instead of keeping everything beside it.
    pub contents_only: bool,
}

impl Target {
    pub fn whole(path: String) -> Self {
        Self {
            path,
            contents_only: false,
        }
    }
}

#[derive(Clone, Copy)]
pub enum Method {
    Trash(GuardMode),
    Permanent,
}

/// Where a batch is. Sent before each item and once at the end.
pub struct Step<'a> {
    pub done: u64,
    pub total: u64,
    pub freed_bytes: u64,
    pub current_path: &'a str,
}

/// Deletes everything it can. A failure is recorded and the rest still run, so the caller can
/// say what went and what stayed. `cancel` stops it before the next item.
pub fn delete_many(
    state: &AppState,
    targets: &[Target],
    method: Method,
    log_dir: Option<&Path>,
    cancel: &AtomicBool,
    mut on_step: impl FnMut(Step<'_>),
) -> RecycleBatch {
    let mut batch = RecycleBatch {
        freed_bytes: 0,
        results: Vec::new(),
        failures: Vec::new(),
        cancelled: false,
    };
    let paths = expand(targets, method, &mut batch.failures);
    let total = paths.len() as u64;
    for (done, path) in paths.iter().enumerate() {
        if cancel.load(Ordering::Relaxed) {
            batch.cancelled = true;
            break;
        }
        on_step(Step {
            done: done as u64,
            total,
            freed_bytes: batch.freed_bytes,
            current_path: path,
        });
        let outcome = match method {
            Method::Trash(mode) => trash_one(state, path, mode, log_dir),
            Method::Permanent => erase_one(state, path, log_dir),
        };
        match outcome {
            Ok(result) => {
                batch.freed_bytes = batch.freed_bytes.saturating_add(result.freed_bytes);
                batch.results.push(result);
            }
            Err(err) => batch.failures.push(RecycleFailure {
                path: path.clone(),
                reason: failure_reason(err),
            }),
        }
    }
    on_step(Step {
        done: (batch.results.len() + batch.failures.len()) as u64,
        total,
        freed_bytes: batch.freed_bytes,
        current_path: "",
    });
    keep_last_totals(&mut batch.results);
    batch
}

/// Targets as single items, with the contents of `contents_only` folders listed from the drive.
fn expand(targets: &[Target], method: Method, failures: &mut Vec<RecycleFailure>) -> Vec<String> {
    let mut paths = Vec::new();
    for target in outermost(targets) {
        if !target.contents_only {
            paths.push(target.path);
            continue;
        }
        match folder_items(&target.path, method) {
            Ok(items) => paths.extend(items),
            Err(err) => failures.push(RecycleFailure {
                path: target.path,
                reason: failure_reason(err),
            }),
        }
    }
    paths
}

fn folder_items(path: &str, method: Method) -> Result<Vec<String>, AppError> {
    let mode = match method {
        Method::Trash(mode) => mode,
        Method::Permanent => GuardMode::Delete,
    };
    let path = deletable_path(path, mode)?;
    let failed = |err: std::io::Error| match err.kind() {
        std::io::ErrorKind::NotFound => AppError::NotFound(path.clone()),
        _ => AppError::Trash(err.to_string()),
    };
    // A link's contents belong to the folder it points at.
    if is_reparse_point(&std::fs::symlink_metadata(&path).map_err(failed)?) {
        return Err(AppError::Trash("It is a link to another folder.".into()));
    }
    let mut items = Vec::new();
    for entry in std::fs::read_dir(&path).map_err(failed)? {
        let entry = entry.map_err(failed)?;
        items.push(normalize_path(&entry.path().to_string_lossy()));
    }
    Ok(items)
}

/// Every result carries the new totals of its parents. Only the last total of each parent is
/// still true after the batch, so the others are dropped before they are sent.
fn keep_last_totals(results: &mut [DeleteResult]) {
    let mut seen: HashSet<String> = HashSet::new();
    for result in results.iter_mut().rev() {
        result
            .ancestors
            .retain(|ancestor| seen.insert(ancestor.path.clone()));
    }
}

/// Drops repeats and paths inside another selected path. Moving the outer folder moves them too.
fn outermost(targets: &[Target]) -> Vec<Target> {
    let keys: Vec<String> = targets
        .iter()
        .map(|target| normalize_path(&target.path).to_lowercase())
        .collect();
    let selected: HashSet<&str> = keys.iter().map(String::as_str).collect();
    let mut kept: HashSet<&str> = HashSet::new();
    let mut out = Vec::new();
    for (target, key) in targets.iter().zip(&keys) {
        let mut outer = ready_parent(key);
        while let Some(dir) = outer {
            if selected.contains(dir) {
                break;
            }
            outer = ready_parent(dir);
        }
        if outer.is_none() && kept.insert(key) {
            out.push(target.clone());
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
        AppError::Trash(reason) | AppError::Delete(reason) => reason,
        AppError::Protected(_) | AppError::DriveRoot(_) => {
            "Windows or an installed program needs it, so it is not deleted here.".into()
        }
        other => other.to_string(),
    }
}

fn erase_one(
    state: &AppState,
    path: &str,
    log_dir: Option<&Path>,
) -> Result<DeleteResult, AppError> {
    let path = deletable_path(path, GuardMode::Delete)?;
    let fallback = existing_size(&path).map_err(|err| match err.kind() {
        std::io::ErrorKind::NotFound => AppError::NotFound(path.clone()),
        _ => AppError::Delete(err.to_string()),
    })?;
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

fn trash_one(
    state: &AppState,
    path: &str,
    mode: GuardMode,
    log_dir: Option<&Path>,
) -> Result<DeleteResult, AppError> {
    let path = deletable_path(path, mode)?;
    let fallback = existing_size(&path).map_err(|err| match err.kind() {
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

/// Space on disk of a file the scan did not see. A folder counts as nothing.
fn existing_size(path: &str) -> Result<u64, std::io::Error> {
    let meta = std::fs::symlink_metadata(path)?;
    if meta.file_type().is_file() {
        Ok(disk_size::on_disk(path).unwrap_or(meta.len()))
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
    removed.map_err(|err| AppError::Delete(erase_reason(&err)))
}

fn erase_reason(err: &std::io::Error) -> String {
    const SHARING_VIOLATION: i32 = 32;
    match err.raw_os_error() {
        Some(SHARING_VIOLATION) => {
            "It is in use by another program, or holds a file that is. Part of a folder may be gone."
                .into()
        }
        _ => err.to_string(),
    }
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
#[path = "deletion_tests.rs"]
mod tests;
