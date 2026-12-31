use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

use crate::error::AppError;
use crate::models::{DuplicateFile, DuplicateGroup};
use crate::services::guard::{self, GuardMode};
use crate::services::paths::{is_drive_root, normalize_path};

use super::{AppState, lock};

impl AppState {
    pub fn begin_duplicates(&self) -> Result<(u64, Arc<AtomicBool>), AppError> {
        let mut session = lock(&self.session);
        if session.scanning {
            return Err(AppError::Duplicates("wait until the scan finishes".into()));
        }
        session.duplicate_cancel.store(true, Ordering::Relaxed);
        session.duplicate_generation = session.duplicate_generation.wrapping_add(1);
        let cancel = Arc::new(AtomicBool::new(false));
        session.duplicate_cancel = Arc::clone(&cancel);
        session.duplicate_groups.clear();
        Ok((session.duplicate_generation, cancel))
    }

    pub fn duplicate_generation(&self) -> u64 {
        lock(&self.session).duplicate_generation
    }

    pub fn cancel_duplicates(&self) {
        lock(&self.session)
            .duplicate_cancel
            .store(true, Ordering::Relaxed);
    }

    /// Starts a reclaim pass and cancels the previous one. The flag is relaxed; the walk only reads it.
    pub fn begin_reclaim(&self) -> (u64, Arc<AtomicBool>) {
        let mut session = lock(&self.session);
        session.reclaim_cancel.store(true, Ordering::Relaxed);
        session.reclaim_generation = session.reclaim_generation.wrapping_add(1);
        let cancel = Arc::new(AtomicBool::new(false));
        session.reclaim_cancel = Arc::clone(&cancel);
        (session.reclaim_generation, cancel)
    }

    pub fn reclaim_generation(&self) -> u64 {
        lock(&self.session).reclaim_generation
    }

    pub fn cancel_reclaim(&self) {
        lock(&self.session)
            .reclaim_cancel
            .store(true, Ordering::Relaxed);
    }

    /// One delete runs at a time. The flag is relaxed; the batch reads it between items.
    pub fn begin_delete(&self) -> Result<Arc<AtomicBool>, AppError> {
        let mut slot = lock(&self.delete);
        if slot.is_some() {
            return Err(AppError::Delete("another delete is still running".into()));
        }
        let cancel = Arc::new(AtomicBool::new(false));
        *slot = Some(Arc::clone(&cancel));
        Ok(cancel)
    }

    pub fn finish_delete(&self) {
        *lock(&self.delete) = None;
    }

    pub fn cancel_delete(&self) {
        if let Some(cancel) = lock(&self.delete).as_ref() {
            cancel.store(true, Ordering::Relaxed);
        }
    }

    pub fn finish_duplicates(&self, generation: u64, groups: Vec<DuplicateGroup>) -> bool {
        let mut session = lock(&self.session);
        if session.duplicate_generation != generation {
            return false;
        }
        session.duplicate_groups = groups;
        true
    }

    /// Any file of a group may go, the suggested keeper included, as long as one unchanged file stays.
    pub fn duplicate_copy_paths(&self, paths: &[String]) -> Result<Vec<String>, AppError> {
        let session = lock(&self.session);
        let mut allowed = std::collections::HashSet::new();
        for group in &session.duplicate_groups {
            for file in group.files() {
                allowed.insert(file.path.clone());
            }
        }
        if paths.is_empty() {
            return Err(AppError::Duplicates("nothing to recycle".into()));
        }
        let mut out = Vec::new();
        for path in paths {
            let path = normalize_path(path);
            if !allowed.contains(&path) {
                return Err(AppError::Duplicates(format!(
                    "not a duplicate copy: {path}"
                )));
            }
            if is_drive_root(&path) || guard::is_refused(&path, GuardMode::Duplicates) {
                return Err(AppError::Protected(path));
            }
            if !out.iter().any(|item| item == &path) {
                out.push(path);
            }
        }
        for group in &session.duplicate_groups {
            let touched = group.files().any(|file| out.contains(&file.path));
            let survivor = group
                .files()
                .any(|file| !out.contains(&file.path) && still_there(file));
            if touched && !survivor {
                return Err(AppError::Duplicates(
                    "the file to keep is missing or has changed. Find duplicates again".into(),
                ));
            }
        }
        Ok(out)
    }
}

fn still_there(file: &DuplicateFile) -> bool {
    std::fs::symlink_metadata(&file.path)
        .is_ok_and(|meta| meta.is_file() && meta.len() == file.size_bytes)
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Copies(std::path::PathBuf);

    impl Copies {
        fn new(tag: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("lsm-keep-{tag}-{}", std::process::id()));
            std::fs::create_dir_all(&dir).unwrap();
            for name in ["a", "b", "c"] {
                std::fs::write(dir.join(name), [1u8; 4]).unwrap();
            }
            Self(dir)
        }

        fn path(&self, name: &str) -> String {
            normalize_path(&self.0.join(name).to_string_lossy())
        }

        fn state(&self) -> AppState {
            let file = |name: &str| DuplicateFile {
                path: self.path(name),
                name: name.to_string(),
                size_bytes: 4,
                temporary: true,
            };
            let state = AppState::new();
            let (generation, _) = state.begin_duplicates().unwrap();
            state.finish_duplicates(
                generation,
                vec![DuplicateGroup {
                    id: "h".into(),
                    size_bytes: 4,
                    wasted_bytes: 8,
                    keeper: file("a"),
                    copies: vec![file("b"), file("c")],
                }],
            );
            state
        }
    }

    impl Drop for Copies {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn the_suggested_file_can_be_recycled_when_another_copy_stays() {
        let files = Copies::new("other");
        let picked = [files.path("a"), files.path("c")];
        assert_eq!(files.state().duplicate_copy_paths(&picked).unwrap(), picked);
    }

    #[test]
    fn recycling_every_copy_is_refused() {
        let files = Copies::new("all");
        let every = [files.path("a"), files.path("b"), files.path("c")];
        assert!(files.state().duplicate_copy_paths(&every).is_err());
    }

    #[test]
    fn copies_are_refused_when_the_kept_file_is_gone_or_changed() {
        let files = Copies::new("gone");
        let state = files.state();
        let picked = [files.path("b"), files.path("c")];
        std::fs::write(files.path("a"), [1u8; 9]).unwrap();
        assert!(state.duplicate_copy_paths(&picked).is_err());
        std::fs::remove_file(files.path("a")).unwrap();
        assert!(state.duplicate_copy_paths(&picked).is_err());
    }

    #[test]
    fn a_second_delete_waits_for_the_first() {
        let state = AppState::new();
        let cancel = state.begin_delete().unwrap();
        assert!(state.begin_delete().is_err());
        state.cancel_delete();
        assert!(cancel.load(Ordering::Relaxed));
        state.finish_delete();
        assert!(!state.begin_delete().unwrap().load(Ordering::Relaxed));
    }

    #[test]
    fn a_path_outside_the_groups_is_refused() {
        let files = Copies::new("outside");
        assert!(
            files
                .state()
                .duplicate_copy_paths(&["D:\\other.bin".to_string()])
                .is_err()
        );
    }
}
