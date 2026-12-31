use ntfs_reader::{NtfsAttributeType, NtfsFile, NtfsFileName};

use crate::services::disk_size;
use crate::services::index::Sizes;

const TAG_WOF: u32 = 0x8000_0017;
/// Windows keeps the data of a file it compressed itself (`compact /exe`) in this stream.
const WOF_STREAM: &str = "WofCompressedData";
const ATTRIBUTE_REPARSE: u32 = 0x400;

/// One file record, reduced to what the scan keeps.
pub(super) struct Entry {
    pub number: u64,
    pub parent: u64,
    pub name: String,
    pub in_root: bool,
    pub is_dir: bool,
    /// A junction, symlink, or mount point. A cloud folder is not one.
    pub link: bool,
    pub sizes: Sizes,
    /// The record does not say how much of the file is on disk. Windows is asked after the read.
    pub unsure: bool,
}

/// Size facts of a record, before they are read as sizes.
#[derive(Default)]
struct Facts {
    attributes: u32,
    tag: Option<u32>,
    length: u64,
    resident: bool,
    wof: Option<u64>,
}

impl Entry {
    pub fn read(file: &NtfsFile<'_>, best: &NtfsFileName, name: String, cluster: u64) -> Self {
        let is_dir = file.is_directory();
        let facts = Facts::read(file);
        let reparse = best.is_reparse_point() || facts.attributes & ATTRIBUTE_REPARSE != 0;
        let (sizes, unsure) = if is_dir {
            (Sizes::default(), false)
        } else {
            facts.sizes(cluster)
        };
        Self {
            number: file.number(),
            parent: best.parent_number(),
            name,
            in_root: best.is_in_root(),
            is_dir,
            link: reparse && !facts.tag.is_some_and(disk_size::is_cloud_tag),
            sizes,
            unsure,
        }
    }
}

impl Facts {
    fn read(file: &NtfsFile<'_>) -> Self {
        let mut facts = Self::default();
        for attribute in file.attributes() {
            match attribute.attribute_type() {
                Some(NtfsAttributeType::StandardInformation) => {
                    if let Some(info) = attribute.standard_information() {
                        facts.attributes = info.file_attributes();
                    }
                }
                Some(NtfsAttributeType::ReparsePoint) => {
                    facts.tag = attribute
                        .resident()
                        .and_then(|value| value.first_chunk::<4>())
                        .map(|bytes| u32::from_le_bytes(*bytes));
                }
                Some(NtfsAttributeType::Data) => {
                    // Later extents of a split stream carry no size.
                    let Some(size) = attribute.value_size() else {
                        continue;
                    };
                    match attribute.name() {
                        None => {
                            facts.length = facts.length.saturating_add(size);
                            facts.resident = attribute.is_resident();
                        }
                        Some(name) if name == WOF_STREAM => facts.wof = Some(size),
                        Some(_) => {}
                    }
                }
                _ => {}
            }
        }
        facts
    }

    fn sizes(&self, cluster: u64) -> (Sizes, bool) {
        let cloud = self.tag.is_some_and(disk_size::is_cloud_tag);
        let cloud_only = disk_size::is_cloud_only(self.attributes);
        let mut unsure = false;
        let disk = if self.tag == Some(TAG_WOF) && self.wof.is_some() {
            disk_size::round_up(self.wof.unwrap_or(0), cluster)
        } else if self.resident {
            // Small contents live inside the file record, in steps of 8 bytes.
            disk_size::round_up(self.length, 8)
        } else if cloud || disk_size::may_hold_nothing(self.attributes) {
            unsure = self.length > 0;
            // Shown until Windows is asked, or if it will not say.
            if cloud_only { 0 } else { self.length }
        } else {
            disk_size::round_up(self.length, cluster)
        };
        let sizes = Sizes {
            disk,
            file: self.length,
            cloud_only,
        };
        (sizes, unsure)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CLUSTER: u64 = 4096;

    #[test]
    fn an_ordinary_file_takes_whole_clusters() {
        let facts = Facts {
            length: 5000,
            ..Facts::default()
        };
        let (sizes, unsure) = facts.sizes(CLUSTER);
        assert_eq!((sizes.disk, sizes.file, unsure), (8192, 5000, false));
    }

    #[test]
    fn small_contents_inside_the_record_take_no_cluster() {
        let facts = Facts {
            length: 300,
            resident: true,
            ..Facts::default()
        };
        assert_eq!(facts.sizes(CLUSTER).0.disk, 304);
    }

    #[test]
    fn a_file_windows_compressed_takes_its_compressed_stream() {
        let facts = Facts {
            attributes: 0x620,
            tag: Some(TAG_WOF),
            length: 1_000_000,
            wof: Some(3000),
            ..Facts::default()
        };
        let (sizes, unsure) = facts.sizes(CLUSTER);
        assert_eq!((sizes.disk, sizes.file, unsure), (4096, 1_000_000, false));
    }

    #[test]
    fn a_cloud_only_file_starts_at_nothing_and_is_checked() {
        let facts = Facts {
            attributes: 0x0040_1620,
            tag: Some(0x9000_401A),
            length: 500,
            ..Facts::default()
        };
        let (sizes, unsure) = facts.sizes(CLUSTER);
        assert_eq!((sizes.disk, sizes.file), (0, 500));
        assert!(sizes.cloud_only && unsure);
    }
}
