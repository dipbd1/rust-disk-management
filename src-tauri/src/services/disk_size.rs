use windows_sys::Win32::Foundation::{GetLastError, NO_ERROR, SetLastError};
use windows_sys::Win32::Storage::FileSystem::{
    FILE_ATTRIBUTE_COMPRESSED, FILE_ATTRIBUTE_OFFLINE, FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS,
    FILE_ATTRIBUTE_RECALL_ON_OPEN, FILE_ATTRIBUTE_SPARSE_FILE, GetCompressedFileSizeW,
    GetFileAttributesW, INVALID_FILE_ATTRIBUTES, INVALID_FILE_SIZE,
};

use crate::services::elevation::wide;
use crate::services::index::Sizes;

/// `IO_REPARSE_TAG_CLOUD` with its version digit cleared. OneDrive uses several of the sixteen.
const CLOUD_TAG: u32 = 0x9000_001A;
const CLOUD_TAG_MASK: u32 = 0xFFFF_0FFF;

/// True for a file or folder that a sync client such as OneDrive manages. Its reparse point is
/// not a link: the contents belong to this folder and nowhere else.
pub fn is_cloud_tag(tag: u32) -> bool {
    tag & CLOUD_TAG_MASK == CLOUD_TAG
}

/// The contents are not on this drive. Windows downloads them when the file is opened.
pub fn is_cloud_only(attributes: u32) -> bool {
    attributes
        & (FILE_ATTRIBUTE_OFFLINE
            | FILE_ATTRIBUTE_RECALL_ON_OPEN
            | FILE_ATTRIBUTE_RECALL_ON_DATA_ACCESS)
        != 0
}

/// An allocation of zero is expected for these. For any other file with contents it means Windows
/// keeps the data in another stream, and [`on_disk`] has to be asked.
pub fn may_hold_nothing(attributes: u32) -> bool {
    is_cloud_only(attributes)
        || attributes & (FILE_ATTRIBUTE_COMPRESSED | FILE_ATTRIBUTE_SPARSE_FILE) != 0
}

pub fn round_up(bytes: u64, cluster: u64) -> u64 {
    if cluster == 0 {
        return bytes;
    }
    bytes.div_ceil(cluster).saturating_mul(cluster)
}

/// What Windows says the file takes. Reads no contents, so a cloud-only file is not downloaded.
pub fn on_disk(path: &str) -> Option<u64> {
    let path = wide(&verbatim(path));
    let mut high = 0u32;
    let low = unsafe {
        SetLastError(NO_ERROR);
        GetCompressedFileSizeW(path.as_ptr(), &mut high)
    };
    if low == INVALID_FILE_SIZE && unsafe { GetLastError() } != NO_ERROR {
        return None;
    }
    Some((u64::from(high) << 32) | u64::from(low))
}

/// Both sizes of a file whose length is already known.
pub fn measure(path: &str, length: u64) -> Sizes {
    let wide_path = wide(&verbatim(path));
    let attributes = unsafe { GetFileAttributesW(wide_path.as_ptr()) };
    Sizes {
        disk: on_disk(path).unwrap_or(length),
        file: length,
        cloud_only: attributes != INVALID_FILE_ATTRIBUTES && is_cloud_only(attributes),
    }
}

/// `\\?\C:\a`, so a path over 260 characters still opens.
pub fn verbatim(path: &str) -> String {
    if path.starts_with("\\\\") {
        path.to_string()
    } else {
        format!("\\\\?\\{path}")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn cloud_folders_are_told_apart_from_links() {
        // The tags Windows gave a cloud-only file and a cloud folder, then a junction and a symlink.
        assert!(is_cloud_tag(0x9000_401A));
        assert!(is_cloud_tag(0x9000_601A));
        assert!(!is_cloud_tag(0xA000_0003));
        assert!(!is_cloud_tag(0xA000_000C));
    }

    #[test]
    fn a_download_on_open_attribute_marks_a_cloud_only_file() {
        assert!(is_cloud_only(0x0040_0020));
        assert!(!is_cloud_only(0x20));
    }

    #[test]
    fn rounds_to_whole_clusters() {
        assert_eq!(round_up(0, 4096), 0);
        assert_eq!(round_up(1, 4096), 4096);
        assert_eq!(round_up(4096, 4096), 4096);
        assert_eq!(round_up(4097, 4096), 8192);
        assert_eq!(round_up(7, 0), 7);
    }

    #[test]
    fn a_missing_file_has_no_size() {
        assert_eq!(on_disk("C:\\lsm-no-such-file.bin"), None);
    }
}
