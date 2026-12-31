use std::collections::HashMap;

use crate::limits::DUPLICATE_GROUP_CAP;
use crate::models::{DuplicateFile, DuplicateGroup};
use crate::services::guard::{self, GuardMode, segments};

pub struct Candidate {
    pub path: String,
    pub name: String,
    pub size_bytes: u64,
    pub volume: u32,
    pub file_index: u64,
    pub hash: String,
}

pub fn build_groups(items: Vec<Candidate>) -> (Vec<DuplicateGroup>, bool) {
    let mut by_hash: HashMap<String, Vec<Candidate>> = HashMap::new();
    for item in items {
        if guard::is_refused(&item.path, GuardMode::Duplicates) {
            continue;
        }
        by_hash.entry(item.hash.clone()).or_default().push(item);
    }
    let mut groups = Vec::new();
    for (hash, bucket) in by_hash {
        let unique = collapse_ids(bucket);
        if unique.len() < 2 {
            continue;
        }
        let Some(size) = unique.first().map(|item| item.size_bytes) else {
            continue;
        };
        let keeper_at = keeper_index(&unique);
        let wasted = size.saturating_mul(unique.len() as u64 - 1);
        let mut copies = Vec::new();
        let mut keeper = None;
        for (index, item) in unique.into_iter().enumerate() {
            let file = DuplicateFile {
                temporary: is_temporary(&item.path),
                path: item.path,
                name: item.name,
                size_bytes: item.size_bytes,
            };
            if index == keeper_at {
                keeper = Some(file);
            } else {
                copies.push(file);
            }
        }
        let Some(keeper) = keeper else { continue };
        groups.push(DuplicateGroup {
            id: hash,
            size_bytes: size,
            wasted_bytes: wasted,
            keeper,
            copies,
        });
    }
    groups.sort_by(|a, b| b.wasted_bytes.cmp(&a.wasted_bytes).then(a.id.cmp(&b.id)));
    let truncated = groups.len() > DUPLICATE_GROUP_CAP;
    groups.truncate(DUPLICATE_GROUP_CAP);
    (groups, truncated)
}

/// Personal folders first, then ordinary ones, then temp and cache folders. A shorter path breaks a tie.
pub fn better_keeper(path: &str, other: &str) -> bool {
    let rank = keep_rank(path);
    let other_rank = keep_rank(other);
    if rank != other_rank {
        return rank < other_rank;
    }
    path.len() < other.len() || (path.len() == other.len() && path < other)
}

fn keep_rank(path: &str) -> u8 {
    let segs = segments(path);
    let folders = parent_segments(&segs);
    if folders.iter().any(|seg| is_throwaway(seg)) {
        2
    } else if in_personal_folder(folders) {
        0
    } else {
        1
    }
}

fn is_temporary(path: &str) -> bool {
    parent_segments(&segments(path))
        .iter()
        .any(|seg| is_throwaway(seg))
}

/// Everything but the last segment, so a file's own name never decides.
fn parent_segments(segs: &[String]) -> &[String] {
    segs.split_last().map_or(&[], |(_, folders)| folders)
}

fn is_throwaway(seg: &str) -> bool {
    matches!(seg, "temp" | "tmp" | "cache2" | "caches") || seg.ends_with("cache")
}

fn collapse_ids(bucket: Vec<Candidate>) -> Vec<Candidate> {
    let mut unique: HashMap<(u32, u64), Candidate> = HashMap::new();
    for item in bucket {
        let key = (item.volume, item.file_index);
        match unique.get(&key) {
            Some(current) if !better_keeper(&item.path, &current.path) => {}
            _ => {
                unique.insert(key, item);
            }
        }
    }
    unique.into_values().collect()
}

fn keeper_index(items: &[Candidate]) -> usize {
    let mut best = 0;
    for (index, item) in items.iter().enumerate().skip(1) {
        if better_keeper(&item.path, &items[best].path) {
            best = index;
        }
    }
    best
}

/// `folders` starts at the drive: `c:`, `users`, the profile, then the folders inside it.
fn in_personal_folder(folders: &[String]) -> bool {
    if folders.get(1).is_none_or(|seg| seg != "users") {
        return false;
    }
    let inside = folders.get(3..).unwrap_or_default();
    !inside.iter().any(|seg| seg == "appdata")
        && inside.iter().any(|seg| {
            matches!(
                seg.as_str(),
                "documents" | "music" | "pictures" | "videos" | "desktop"
            )
        })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn item(path: &str, hash: &str, file_index: u64) -> Candidate {
        Candidate {
            path: path.to_string(),
            name: path.rsplit('\\').next().unwrap_or(path).to_string(),
            size_bytes: 10,
            volume: 1,
            file_index,
            hash: hash.to_string(),
        }
    }

    #[test]
    fn duplicate_groups_skip_different_content_same_file_id_and_protected_paths() {
        let items = vec![
            item("C:\\work\\a.bin", "hash-a", 1),
            item("C:\\work\\b.bin", "hash-b", 2),
            item("C:\\work\\link.bin", "hash-c", 3),
            item("C:\\work\\link-again.bin", "hash-c", 3),
            item("C:\\Windows\\System32\\e.bin", "hash-d", 4),
            item("C:\\work\\e-copy.bin", "hash-d", 5),
            item("C:\\Users\\me\\Documents\\photo.bin", "hash-e", 6),
            item("C:\\projects\\photo.bin", "hash-e", 7),
        ];
        let (groups, _) = build_groups(items);
        assert!(
            groups
                .iter()
                .all(|group| group.id != "hash-a" && group.id != "hash-b")
        );
        assert!(groups.iter().all(|group| group.id != "hash-c"));
        assert!(groups.iter().all(|group| group.id != "hash-d"));
        let photo = groups
            .iter()
            .find(|group| group.id == "hash-e")
            .expect("photo group");
        assert_eq!(photo.keeper.path, "C:\\Users\\me\\Documents\\photo.bin");
        assert_eq!(photo.wasted_bytes, 10);
        assert_eq!(photo.copies.len(), 1);
        assert!(!better_keeper(
            "C:\\Windows\\Temp\\a.bin",
            "C:\\work\\a.bin"
        ));
    }

    fn keeper_of(paths: &[&str]) -> String {
        let items = paths
            .iter()
            .enumerate()
            .map(|(index, path)| item(path, "h", index as u64))
            .collect();
        let (groups, _) = build_groups(items);
        groups[0].keeper.path.clone()
    }

    #[test]
    fn keeps_the_personal_copy_over_temp_and_ordinary_folders() {
        let pictures = "C:\\Users\\me\\OneDrive\\Pictures\\Trips\\2026\\photo.jpg";
        assert_eq!(
            keeper_of(&[
                "C:\\Users\\me\\AppData\\Local\\Temp\\photo.jpg",
                "D:\\photo.jpg",
                pictures,
            ]),
            pictures
        );
    }

    #[test]
    fn never_suggests_a_temp_or_cache_copy_when_another_exists() {
        let archive = "D:\\archive\\a\\long\\way\\down\\photo.jpg";
        for throwaway in [
            "D:\\Temp\\photo.jpg",
            "D:\\tmp\\photo.jpg",
            "D:\\x\\Cache\\photo.jpg",
            "D:\\x\\.cache\\photo.jpg",
            "D:\\x\\Code Cache\\photo.jpg",
            "D:\\npm-cache\\photo.jpg",
            "C:\\Users\\me\\Pictures\\Temp\\photo.jpg",
        ] {
            assert_eq!(keeper_of(&[throwaway, archive]), archive, "{throwaway}");
        }
    }

    #[test]
    fn app_data_is_not_a_personal_folder() {
        let plain = "D:\\work\\projects\\notes\\deep\\a.bin";
        assert_eq!(
            keeper_of(&[
                "C:\\Users\\me\\AppData\\Local\\App\\Documents\\a.bin",
                plain
            ]),
            "D:\\work\\projects\\notes\\deep\\a.bin"
        );
    }

    #[test]
    fn marks_copies_that_sit_in_a_temporary_folder() {
        let (groups, _) = build_groups(vec![
            item("D:\\keep\\a.bin", "h", 1),
            item("D:\\Temp\\a.bin", "h", 2),
        ]);
        assert!(!groups[0].keeper.temporary);
        assert!(groups[0].copies[0].temporary);
    }

    #[test]
    fn a_file_named_users_does_not_crash() {
        assert_eq!(keeper_of(&["D:\\a\\users", "D:\\b\\users"]), "D:\\a\\users");
        assert_eq!(
            keeper_of(&["D:\\a\\users\\users", "D:\\some\\other\\folder\\users"]),
            "D:\\a\\users\\users"
        );
    }
}
