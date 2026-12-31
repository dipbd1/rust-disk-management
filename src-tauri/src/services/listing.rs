use windows_sys::Win32::Foundation::{
    CloseHandle, ERROR_ACCESS_DENIED, ERROR_NO_MORE_FILES, GetLastError, HANDLE,
    INVALID_HANDLE_VALUE,
};
use windows_sys::Win32::Storage::FileSystem::{
    CreateFileW, FILE_ATTRIBUTE_DIRECTORY, FILE_ATTRIBUTE_REPARSE_POINT,
    FILE_FLAG_BACKUP_SEMANTICS, FILE_FULL_DIR_INFO, FILE_LIST_DIRECTORY, FILE_SHARE_DELETE,
    FILE_SHARE_READ, FILE_SHARE_WRITE, FIND_FIRST_EX_LARGE_FETCH, FileFullDirectoryInfo, FindClose,
    FindExInfoBasic, FindExSearchNameMatch, FindFirstFileExW, FindNextFileW,
    GetFileInformationByHandleEx, OPEN_EXISTING, WIN32_FIND_DATAW,
};

use crate::services::disk_size;
use crate::services::elevation::wide;
use crate::services::index::Sizes;

const BUFFER_BYTES: usize = 64 * 1024;

pub struct Found {
    pub path: String,
    pub is_dir: bool,
    pub sizes: Sizes,
    /// A junction, symlink, or mount point. Its contents belong to another folder.
    pub link: bool,
}

#[derive(Default)]
pub struct Listing {
    pub denied: bool,
    pub entries: Vec<Found>,
}

/// One entry as either Windows call reports it.
struct Raw {
    name: String,
    attributes: u32,
    tag: u32,
    length: u64,
    /// `None` when the call does not report it.
    allocated: Option<u64>,
}

/// Lists a folder with sizes, space on disk, and link tags from one directory query.
/// No file is opened, except one whose data Windows keeps in another stream.
pub fn read_dir(dir: &str) -> Listing {
    match read_by_handle(dir) {
        Some(listing) => listing,
        None => read_by_name(dir),
    }
}

/// `None` when this drive does not answer the query, so the caller uses the older one.
fn read_by_handle(dir: &str) -> Option<Listing> {
    let path = wide(&disk_size::verbatim(dir));
    let handle = unsafe {
        CreateFileW(
            path.as_ptr(),
            FILE_LIST_DIRECTORY,
            FILE_SHARE_READ | FILE_SHARE_WRITE | FILE_SHARE_DELETE,
            std::ptr::null(),
            OPEN_EXISTING,
            FILE_FLAG_BACKUP_SEMANTICS,
            std::ptr::null_mut(),
        )
    };
    if handle == INVALID_HANDLE_VALUE {
        return Some(Listing {
            denied: unsafe { GetLastError() } == ERROR_ACCESS_DENIED,
            entries: Vec::new(),
        });
    }
    let listing = read_open(handle, dir);
    unsafe { CloseHandle(handle) };
    listing
}

fn read_open(handle: HANDLE, dir: &str) -> Option<Listing> {
    let mut listing = Listing::default();
    // `u64` keeps the 8-byte alignment that `FILE_FULL_DIR_INFO` needs.
    let mut buffer = vec![0u64; BUFFER_BYTES / size_of::<u64>()];
    let mut first = true;
    loop {
        let ok = unsafe {
            GetFileInformationByHandleEx(
                handle,
                FileFullDirectoryInfo,
                buffer.as_mut_ptr().cast(),
                BUFFER_BYTES as u32,
            )
        };
        if ok == 0 {
            let done = unsafe { GetLastError() } == ERROR_NO_MORE_FILES;
            return if done || !first { Some(listing) } else { None };
        }
        first = false;
        let mut offset = 0usize;
        while let Some((raw, next)) = raw_at(&buffer, offset) {
            listing.entries.extend(found(dir, raw));
            if next == 0 {
                break;
            }
            offset += next;
        }
    }
}

/// The entry at `offset` and the distance to the next one. `None` if it does not fit the buffer.
fn raw_at(buffer: &[u64], offset: usize) -> Option<(Raw, usize)> {
    const NAME: usize = std::mem::offset_of!(FILE_FULL_DIR_INFO, FileName);
    let total = size_of_val(buffer);
    if offset % align_of::<FILE_FULL_DIR_INFO>() != 0
        || offset.checked_add(size_of::<FILE_FULL_DIR_INFO>())? > total
    {
        return None;
    }
    // SAFETY: the whole header is inside the buffer and aligned (both checked above), and it is
    // plain integers.
    let base = unsafe { buffer.as_ptr().cast::<u8>().add(offset) };
    let info = unsafe { &*base.cast::<FILE_FULL_DIR_INFO>() };
    let units = info.FileNameLength as usize / 2;
    if offset + NAME + units * 2 > total {
        return None;
    }
    // SAFETY: the name is inside the buffer (checked above) and follows a `u16` aligned header.
    let name = unsafe { std::slice::from_raw_parts(base.add(NAME).cast::<u16>(), units) };
    let raw = Raw {
        name: String::from_utf16_lossy(name),
        attributes: info.FileAttributes,
        // For a reparse point Windows returns its tag in this field.
        tag: info.EaSize,
        length: u64::try_from(info.EndOfFile).unwrap_or(0),
        allocated: Some(u64::try_from(info.AllocationSize).unwrap_or(0)),
    };
    Some((raw, info.NextEntryOffset as usize))
}

fn read_by_name(dir: &str) -> Listing {
    let pattern = wide(&format!(
        "{}\\*",
        disk_size::verbatim(dir.trim_end_matches('\\'))
    ));
    let mut data: WIN32_FIND_DATAW = unsafe { std::mem::zeroed() };
    let handle = unsafe {
        FindFirstFileExW(
            pattern.as_ptr(),
            FindExInfoBasic,
            &mut data as *mut _ as *mut _,
            FindExSearchNameMatch,
            std::ptr::null(),
            FIND_FIRST_EX_LARGE_FETCH,
        )
    };
    let mut listing = Listing::default();
    if handle == INVALID_HANDLE_VALUE {
        listing.denied = unsafe { GetLastError() } == ERROR_ACCESS_DENIED;
        return listing;
    }
    loop {
        let end = data
            .cFileName
            .iter()
            .position(|unit| *unit == 0)
            .unwrap_or(data.cFileName.len());
        let raw = Raw {
            name: String::from_utf16_lossy(&data.cFileName[..end]),
            attributes: data.dwFileAttributes,
            tag: data.dwReserved0,
            length: (u64::from(data.nFileSizeHigh) << 32) | u64::from(data.nFileSizeLow),
            allocated: None,
        };
        listing.entries.extend(found(dir, raw));
        if unsafe { FindNextFileW(handle, &mut data) } == 0 {
            break;
        }
    }
    unsafe { FindClose(handle) };
    listing
}

fn found(dir: &str, raw: Raw) -> Option<Found> {
    if raw.name.is_empty() || raw.name == "." || raw.name == ".." || skipped_dir(&raw.name) {
        return None;
    }
    let is_dir = raw.attributes & FILE_ATTRIBUTE_DIRECTORY != 0;
    let link =
        raw.attributes & FILE_ATTRIBUTE_REPARSE_POINT != 0 && !disk_size::is_cloud_tag(raw.tag);
    let path = join_child(dir, &raw.name);
    let sizes = if is_dir {
        Sizes::default()
    } else {
        Sizes {
            disk: space_taken(&path, &raw),
            file: raw.length,
            cloud_only: disk_size::is_cloud_only(raw.attributes),
        }
    };
    Some(Found {
        path,
        is_dir,
        sizes,
        link,
    })
}

fn space_taken(path: &str, raw: &Raw) -> u64 {
    match raw.allocated {
        Some(bytes) if bytes > 0 || raw.length == 0 => bytes,
        Some(_) if disk_size::may_hold_nothing(raw.attributes) => 0,
        // `None` still needs the real figure only for a file that can take less than its length.
        None if !disk_size::may_hold_nothing(raw.attributes) => raw.length,
        _ => disk_size::on_disk(path).unwrap_or(raw.length),
    }
}

pub fn skipped_dir(name: &str) -> bool {
    name.eq_ignore_ascii_case("System Volume Information")
        || name.eq_ignore_ascii_case("$Recycle.Bin")
}

pub fn join_child(parent: &str, name: &str) -> String {
    if parent.ends_with('\\') {
        format!("{parent}{name}")
    } else {
        format!("{parent}\\{name}")
    }
}

#[cfg(test)]
#[path = "listing_tests.rs"]
mod tests;
