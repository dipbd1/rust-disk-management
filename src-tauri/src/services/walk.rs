use std::collections::VecDeque;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::{Duration, Instant};

use crate::error::AppError;
use crate::limits::PROGRESS_INTERVAL_MS;
use crate::models::ScanProgress;
use crate::services::index::{ScanIndex, Sizes};
use crate::services::listing::{self, Found};
use crate::services::preview::snapshot;

struct Batch {
    denied: bool,
    entries: Vec<Found>,
    child_dirs: Vec<String>,
}

struct WorkState {
    dirs: VecDeque<String>,
    /// Directories queued or being read. Hits zero when the walk has nothing left.
    pending: usize,
    done: bool,
}

/// Parallel folder walk. Sizes and link tags come from the directory query, not from each file.
pub fn scan(
    root: &str,
    generation: u64,
    cancel: &Arc<AtomicBool>,
    mut on_progress: impl FnMut(ScanProgress),
) -> Result<(ScanIndex, ScanProgress), AppError> {
    let started = Instant::now();
    std::fs::symlink_metadata(root).map_err(|err| AppError::Scan(err.to_string()))?;
    let mut index = ScanIndex::new(generation);
    index.insert_ready(root.to_string(), true, Sizes::default())?;
    if cancel.load(Ordering::Relaxed) {
        return Ok(finish(index, 0, root, started, 0, true));
    }

    let shared = Arc::new((
        Mutex::new(WorkState {
            dirs: VecDeque::from([root.to_string()]),
            pending: 1,
            done: false,
        }),
        Condvar::new(),
    ));
    let (tx, rx) = std::sync::mpsc::sync_channel::<Batch>(32);
    let workers = std::thread::available_parallelism()
        .map(|n| n.get().clamp(1, 16))
        .unwrap_or(4);
    let mut handles = Vec::with_capacity(workers);
    for _ in 0..workers {
        let tx = tx.clone();
        let shared = Arc::clone(&shared);
        let cancel = Arc::clone(cancel);
        let handle = std::thread::Builder::new()
            .name("scan-walk".into())
            .spawn(move || worker(tx, shared, cancel))
            .map_err(|err| AppError::Scan(format!("walk thread failed: {err}")))?;
        handles.push(handle);
    }
    drop(tx);

    let mut scanned = 0u64;
    let mut denied = 0u64;
    let mut current = root.to_string();
    let mut last_emit = started;
    while !cancel.load(Ordering::Relaxed) {
        let batch = match rx.recv() {
            Ok(batch) => batch,
            Err(_) => break,
        };
        if batch.denied {
            denied += 1;
        }
        for entry in batch.entries {
            index.insert_ready(entry.path.clone(), entry.is_dir, entry.sizes)?;
            scanned += 1;
            current = entry.path;
            if last_emit.elapsed() >= Duration::from_millis(PROGRESS_INTERVAL_MS) {
                on_progress(snapshot(&index, scanned, &current, started, denied, false));
                last_emit = Instant::now();
            }
        }
    }
    stop(&shared);
    drop(rx);
    for handle in handles {
        let _ = handle.join();
    }
    Ok(finish(
        index,
        scanned,
        &current,
        started,
        denied,
        cancel.load(Ordering::Relaxed),
    ))
}

fn finish(
    mut index: ScanIndex,
    scanned: u64,
    current: &str,
    started: Instant,
    denied: u64,
    cancelled: bool,
) -> (ScanIndex, ScanProgress) {
    index.sort_children();
    let mut progress = snapshot(&index, scanned, current, started, denied, true);
    progress.cancelled = cancelled;
    (index, progress)
}

fn worker(
    tx: std::sync::mpsc::SyncSender<Batch>,
    shared: Arc<(Mutex<WorkState>, Condvar)>,
    cancel: Arc<AtomicBool>,
) {
    let (lock, cv) = &*shared;
    loop {
        if cancel.load(Ordering::Relaxed) {
            return;
        }
        let dir = {
            let mut state = lock_work(lock);
            loop {
                if state.done || cancel.load(Ordering::Relaxed) {
                    return;
                }
                if let Some(dir) = state.dirs.pop_front() {
                    break dir;
                }
                state = cv.wait(state).unwrap_or_else(|err| err.into_inner());
            }
        };
        let batch = read_batch(&dir);
        let stop = cancel.load(Ordering::Relaxed);
        {
            let mut state = lock_work(lock);
            if !stop && !state.done {
                state.dirs.extend(batch.child_dirs.iter().cloned());
                state.pending = state.pending.saturating_sub(1) + batch.child_dirs.len();
            } else {
                state.pending = state.pending.saturating_sub(1);
            }
            if state.pending == 0 {
                state.done = true;
            }
            cv.notify_all();
        }
        if tx.send(batch).is_err() {
            return;
        }
    }
}

fn stop(shared: &Arc<(Mutex<WorkState>, Condvar)>) {
    let (lock, cv) = &**shared;
    lock_work(lock).done = true;
    cv.notify_all();
}

fn lock_work(lock: &Mutex<WorkState>) -> MutexGuard<'_, WorkState> {
    lock.lock().unwrap_or_else(|err| err.into_inner())
}

fn read_batch(dir: &str) -> Batch {
    let listing = listing::read_dir(dir);
    let child_dirs = listing
        .entries
        .iter()
        .filter(|entry| entry.is_dir && !entry.link)
        .map(|entry| entry.path.clone())
        .collect();
    Batch {
        denied: listing.denied,
        entries: listing.entries,
        child_dirs,
    }
}
