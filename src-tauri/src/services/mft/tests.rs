use super::*;

const ROOT: u64 = 5;

fn entry(number: u64, parent: u64, name: &str, is_dir: bool) -> Entry {
    Entry {
        number,
        parent,
        name: name.into(),
        in_root: parent == ROOT,
        is_dir,
        link: false,
        sizes: Sizes::default(),
        unsure: false,
    }
}

fn file(number: u64, parent: u64, name: &str, bytes: u64) -> Entry {
    Entry {
        sizes: Sizes::same(bytes),
        ..entry(number, parent, name, false)
    }
}

fn index_of(entries: Vec<Entry>) -> ScanIndex {
    let mut table = Table::default();
    for item in entries {
        table.add(item);
    }
    table.finish("X:\\", 1, Instant::now(), 0, false).unwrap().0
}

#[test]
fn a_cloud_folder_keeps_its_contents_and_a_junction_does_not() {
    let junction = Entry {
        link: true,
        ..entry(41, ROOT, "Link", true)
    };
    let index = index_of(vec![
        entry(40, ROOT, "OneDrive", true),
        file(50, 40, "notes.txt", 70),
        junction,
        file(51, 41, "elsewhere.txt", 90),
    ]);
    assert_eq!(index.size_of("X:\\OneDrive"), Some(70));
    assert_eq!(index.size_of("X:\\OneDrive\\notes.txt"), Some(70));
    assert_eq!(index.size_of("X:\\Link"), Some(0));
    assert_eq!(index.size_of("X:\\"), Some(70));
}

#[test]
fn contents_read_before_their_folder_still_count() {
    let index = index_of(vec![
        file(50, 40, "notes.txt", 70),
        entry(40, ROOT, "OneDrive", true),
    ]);
    assert_eq!(index.size_of("X:\\OneDrive"), Some(70));
}
