use super::*;
use std::process::Command;

struct Scratch(std::path::PathBuf);

impl Scratch {
    fn new(tag: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("lsm-list-{tag}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn text(&self) -> String {
        self.0.to_string_lossy().to_string()
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn one<'a>(listing: &'a Listing, name: &str) -> &'a Found {
    listing
        .entries
        .iter()
        .find(|entry| entry.path.ends_with(name))
        .unwrap()
}

#[test]
fn both_queries_agree_on_names_and_lengths() {
    let dir = Scratch::new("agree");
    // Enough long names to need a second buffer.
    for n in 0..700 {
        std::fs::write(dir.0.join(format!("{n:0>80}.bin")), vec![1u8; n % 5]).unwrap();
    }
    std::fs::create_dir(dir.0.join("folder")).unwrap();
    let key = |listing: Listing| {
        let mut rows: Vec<_> = listing
            .entries
            .into_iter()
            .map(|entry| (entry.path, entry.is_dir, entry.sizes.file))
            .collect();
        rows.sort();
        rows
    };
    let by_handle = key(read_by_handle(&dir.text()).unwrap());
    assert_eq!(by_handle.len(), 701);
    assert_eq!(by_handle, key(read_by_name(&dir.text())));
}

#[test]
fn a_compressed_file_counts_the_space_it_takes() {
    let dir = Scratch::new("compact");
    std::fs::write(dir.0.join("plain.bin"), vec![3u8; 1_000_000]).unwrap();
    std::fs::write(dir.0.join("packed.exe"), vec![3u8; 1_000_000]).unwrap();
    let packed = Command::new("compact.exe")
        .args(["/c", "/exe:lzx"])
        .arg(dir.0.join("packed.exe"))
        .output()
        .unwrap();
    assert!(packed.status.success());
    let listing = read_dir(&dir.text());
    let plain = one(&listing, "plain.bin").sizes;
    assert!(plain.disk >= 1_000_000 && plain.disk < 1_100_000);
    let packed = one(&listing, "packed.exe").sizes;
    assert_eq!(packed.file, 1_000_000);
    assert!(packed.disk > 0 && packed.disk < 100_000, "{}", packed.disk);
}

#[test]
fn a_junction_is_a_link_and_a_cloud_folder_is_not() {
    let raw = |tag| Raw {
        name: "x".into(),
        attributes: FILE_ATTRIBUTE_DIRECTORY | FILE_ATTRIBUTE_REPARSE_POINT,
        tag,
        length: 0,
        allocated: Some(0),
    };
    assert!(found("C:\\a", raw(0xA000_0003)).unwrap().link);
    assert!(!found("C:\\a", raw(0x9000_601A)).unwrap().link);
}

#[test]
fn a_cloud_only_file_takes_no_space_and_is_marked() {
    let raw = Raw {
        name: "film.mp4".into(),
        attributes: 0x0040_1620,
        tag: 0x9000_401A,
        length: 500_000_000,
        allocated: Some(0),
    };
    let sizes = found("C:\\a", raw).unwrap().sizes;
    assert_eq!((sizes.disk, sizes.file), (0, 500_000_000));
    assert!(sizes.cloud_only);
}

#[test]
fn a_missing_folder_lists_nothing() {
    let listing = read_dir("C:\\lsm-no-such-folder");
    assert!(listing.entries.is_empty() && !listing.denied);
}
