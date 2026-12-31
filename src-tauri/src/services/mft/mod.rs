mod build;
mod entry;

use std::collections::HashMap;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use ntfs_reader::{MftScan, NtfsFile, Volume};

use crate::error::AppError;
use crate::limits::PROGRESS_INTERVAL_MS;
use crate::models::ScanProgress;
use crate::services::disk_size;
use crate::services::elevation::wide;
use crate::services::index::{ScanIndex, Sizes};
use crate::services::listing::skipped_dir;
use crate::services::paths::ntfs_device_path;

use entry::Entry;

const METAFILES: &[&str] = &[
    "$MFT", "$MFTMirr", "$LogFile", "$Volume", "$AttrDef", "$Bitmap", "$Boot", "$BadClus",
    "$Secure", "$UpCase", "$Extend",
];

struct Rec {
    parent: u64,
    name: String,
    sizes: Sizes,
    rolled: u64,
    child_count: u64,
    folder_count: u64,
    file_count: u64,
    is_dir: bool,
    link: bool,
    skip: bool,
}

#[derive(Default)]
struct Table {
    records: HashMap<u64, Rec>,
    pending: HashMap<u64, u64>,
    root_children: Vec<u64>,
    /// Direct child record numbers, so a progress tick can pick moons without scanning every record.
    children: HashMap<u64, Vec<u64>>,
    root_number: Option<u64>,
    root_rolled: u64,
    root_folders: u64,
    root_files: u64,
    scanned: u64,
    last: Option<u64>,
    /// Bytes in one cluster of the volume.
    cluster: u64,
    /// Files to ask Windows about once the read ends.
    unsure: Vec<u64>,
}

/// `Ok(None)` means the volume cannot be read this way; the caller walks instead.
pub fn try_scan(
    root: &str,
    generation: u64,
    cancel: &Arc<AtomicBool>,
    mut on_progress: impl FnMut(ScanProgress),
) -> Result<Option<(ScanIndex, ScanProgress)>, AppError> {
    let Some(device) = ntfs_device_path(root) else {
        return Ok(None);
    };
    if !is_ntfs_volume(root) {
        return Ok(None);
    }
    let volume = match Volume::new(&device) {
        Ok(volume) => volume,
        Err(_) => return Ok(None),
    };
    let cluster = volume.cluster_size();
    let mut scan = match MftScan::new(volume) {
        Ok(scan) => scan,
        Err(_) => return Ok(None),
    };
    let started = Instant::now();
    let mut table = Table {
        cluster,
        ..Table::default()
    };
    let mut last_emit = started;
    while let Some(chunk) = scan
        .next_chunk()
        .map_err(|err| AppError::Scan(err.to_string()))?
    {
        for file in chunk.files() {
            if cancel.load(Ordering::Relaxed) {
                return Ok(Some(table.finish(root, generation, started, 0, true)?));
            }
            table.ingest(&file);
            if last_emit.elapsed() >= Duration::from_millis(PROGRESS_INTERVAL_MS) {
                on_progress(table.progress(root, generation, started, false));
                last_emit = Instant::now();
            }
        }
    }
    let denied = scan.corrupt_records();
    table.settle_sizes(root, cancel);
    Ok(Some(table.finish(
        root,
        generation,
        started,
        denied,
        cancel.load(Ordering::Relaxed),
    )?))
}

impl Table {
    fn ingest(&mut self, file: &NtfsFile<'_>) {
        if file.is_extension() || file.is_deleted() || !file.is_used() {
            return;
        }
        let Some(best) = file.best_name() else {
            return;
        };
        // `best_name` is the Win32 name when the file has one, so the DOS alias is not stored twice.
        let name = best.to_os_string().to_string_lossy().into_owned();
        if name.is_empty() || name == "." || name == ".." {
            return;
        }
        self.add(Entry::read(file, &best, name, self.cluster));
    }

    fn add(&mut self, entry: Entry) {
        let Entry {
            number,
            parent,
            name,
            in_root,
            is_dir,
            link,
            sizes,
            unsure,
        } = entry;
        if in_root {
            self.note_root(parent);
        }
        if number == parent {
            self.note_root(number);
            return;
        }
        if self.records.contains_key(&number) {
            return;
        }
        if self
            .records
            .get(&parent)
            .is_some_and(|rec| rec.skip || rec.link)
        {
            return;
        }
        let skip = skipped_dir(&name) || (in_root && is_meta(&name));
        self.records.insert(
            number,
            Rec {
                parent,
                name,
                sizes,
                rolled: 0,
                child_count: 0,
                folder_count: 0,
                file_count: 0,
                is_dir,
                link,
                skip,
            },
        );
        self.scanned += 1;
        self.last = Some(number);
        if !skip {
            if unsure {
                self.unsure.push(number);
            }
            self.children.entry(parent).or_default().push(number);
            if self.root_number == Some(parent) {
                self.root_children.push(number);
            }
            self.note_parent(parent, is_dir);
        }
        if skip || link {
            self.pending.remove(&number);
        } else if let Some(bytes) = self.pending.remove(&number) {
            self.add_bytes(number, bytes);
        }
        if !skip && sizes.disk > 0 {
            self.add_bytes(number, sizes.disk);
        }
    }

    /// Asks Windows about the files whose record does not say how much is on disk.
    fn settle_sizes(&mut self, root: &str, cancel: &AtomicBool) {
        let asked: Vec<(u64, String, u64)> = std::mem::take(&mut self.unsure)
            .into_iter()
            .filter_map(|id| {
                let length = self.records.get(&id)?.sizes.file;
                Some((id, self.path_of(id, root)?, length))
            })
            .collect();
        if asked.is_empty() {
            return;
        }
        let workers = std::thread::available_parallelism()
            .map(|n| n.get().clamp(1, 8))
            .unwrap_or(4);
        let settled: Vec<(u64, Sizes)> = std::thread::scope(|scope| {
            let handles: Vec<_> = asked
                .chunks(asked.len().div_ceil(workers))
                .map(|chunk| {
                    scope.spawn(move || {
                        chunk
                            .iter()
                            .take_while(|_| !cancel.load(Ordering::Relaxed))
                            .map(|(id, path, length)| (*id, disk_size::measure(path, *length)))
                            .collect::<Vec<_>>()
                    })
                })
                .collect();
            handles
                .into_iter()
                .filter_map(|handle| handle.join().ok())
                .flatten()
                .collect()
        });
        for (id, sizes) in settled {
            if let Some(rec) = self.records.get_mut(&id) {
                rec.sizes = sizes;
            }
        }
    }

    fn note_root(&mut self, number: u64) {
        if self.root_number.is_some() {
            return;
        }
        self.root_number = Some(number);
        if let Some(bytes) = self.pending.remove(&number) {
            self.root_rolled = self.root_rolled.saturating_add(bytes);
        }
    }

    fn note_parent(&mut self, parent: u64, is_dir: bool) {
        if self.root_number == Some(parent) {
            if is_dir {
                self.root_folders += 1;
            } else {
                self.root_files += 1;
            }
            return;
        }
        let Some(rec) = self.records.get_mut(&parent) else {
            return;
        };
        rec.child_count += 1;
        if is_dir {
            rec.folder_count += 1;
        } else {
            rec.file_count += 1;
        }
    }

    fn add_bytes(&mut self, start: u64, bytes: u64) {
        if bytes == 0 {
            return;
        }
        let mut cur = start;
        let mut first = true;
        for _ in 0..1024 {
            if self.root_number == Some(cur) {
                self.root_rolled = self.root_rolled.saturating_add(bytes);
                return;
            }
            let parent = {
                let Some(rec) = self.records.get_mut(&cur) else {
                    *self.pending.entry(cur).or_default() += bytes;
                    return;
                };
                if rec.skip || (rec.link && !first) {
                    return;
                }
                rec.rolled = rec.rolled.saturating_add(bytes);
                rec.parent
            };
            first = false;
            if parent == cur {
                return;
            }
            cur = parent;
        }
    }
}

fn is_meta(name: &str) -> bool {
    METAFILES.iter().any(|item| name.eq_ignore_ascii_case(item))
}

fn is_ntfs_volume(root: &str) -> bool {
    let wide_root = wide(root);
    let mut name = [0u16; 16];
    let ok = unsafe {
        windows_sys::Win32::Storage::FileSystem::GetVolumeInformationW(
            wide_root.as_ptr(),
            std::ptr::null_mut(),
            0,
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            std::ptr::null_mut(),
            name.as_mut_ptr(),
            name.len() as u32,
        )
    };
    if ok == 0 {
        return false;
    }
    let end = name
        .iter()
        .position(|unit| *unit == 0)
        .unwrap_or(name.len());
    String::from_utf16_lossy(&name[..end]).eq_ignore_ascii_case("NTFS")
}

#[cfg(test)]
mod tests;
