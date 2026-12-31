mod catalog;
mod facts;
mod walk;

use std::sync::atomic::AtomicBool;
use std::time::{SystemTime, UNIX_EPOCH};

use crate::error::AppError;
use crate::limits::{RECLAIM_DOWNLOAD_AGE_DAYS, RECLAIM_DOWNLOAD_MIN_BYTES};
use crate::models::{ReclaimReport, ReclaimRow, ReclaimTier, RecycleBinStatus};
use crate::services::deletion::Target;
use crate::services::guard::{self, GuardMode};
#[cfg(test)]
use crate::services::index::ScanIndex;
use crate::services::paths::is_drive_root;

use facts::NodeFact;
pub use facts::snapshot;
pub use walk::{bin_tick, cancelled_tick, index_tick, walk};

#[cfg(test)]
pub fn report(index: &ScanIndex, recycle_bin: RecycleBinStatus) -> ReclaimReport {
    report_from(&snapshot(index), recycle_bin)
}

#[cfg_attr(not(test), allow(dead_code))]
pub fn report_from(facts: &[NodeFact], recycle_bin: RecycleBinStatus) -> ReclaimReport {
    ReclaimReport {
        rows: quiet_rows(facts),
        recycle_bin,
    }
}

#[cfg(test)]
pub fn recycle_paths(index: &ScanIndex, ids: &[String]) -> Result<Vec<String>, AppError> {
    let targets = recycle_targets(&snapshot(index), ids)?;
    Ok(targets.into_iter().map(|target| target.path).collect())
}

/// What to recycle for these rows, worked out again from the scan and not taken from the caller.
pub fn recycle_targets(facts: &[NodeFact], ids: &[String]) -> Result<Vec<Target>, AppError> {
    if ids.is_empty() {
        return Err(AppError::Reclaim("nothing to recycle".into()));
    }
    let rows = quiet_rows(facts);
    let mut targets: Vec<Target> = Vec::new();
    for id in ids {
        let Some(row) = rows.iter().find(|row| row.id == id.as_str()) else {
            return Err(AppError::Reclaim(format!("unknown reclaim item {id}")));
        };
        if !row.can_recycle {
            return Err(AppError::Reclaim(format!(
                "no delete action for {}",
                row.title
            )));
        }
        for path in &row.paths {
            if is_drive_root(path) || guard::is_refused(path, GuardMode::Reclaim) {
                return Err(AppError::Protected(path.clone()));
            }
            if !targets.iter().any(|existing| existing.path == *path) {
                targets.push(Target {
                    path: path.clone(),
                    contents_only: is_temp_row(&row.id),
                });
            }
        }
    }
    if targets.is_empty() {
        return Err(AppError::Reclaim("nothing to recycle".into()));
    }
    Ok(targets)
}

/// Programs expect the Temp folder to exist, and some always have a file open in it.
fn is_temp_row(id: &str) -> bool {
    id.starts_with("user-temp:") || id.starts_with("windows-temp:")
}

fn quiet_rows(facts: &[NodeFact]) -> Vec<ReclaimRow> {
    walk(facts, &AtomicBool::new(false), |_| {}).rows
}

fn download_row(path: &str, name: &str, size: u64) -> Option<ReclaimRow> {
    if size < RECLAIM_DOWNLOAD_MIN_BYTES || !download_is_old(path) {
        return None;
    }
    Some(row(
        format!("download:{path}"),
        ReclaimTier::Review,
        name,
        "This file has been in Downloads for over 30 days. Review it before recycling.",
        path,
        size,
        1,
        true,
        vec![path.to_string()],
    ))
}

pub(crate) fn download_is_old(path: &str) -> bool {
    let Ok(meta) = std::fs::metadata(path) else {
        return false;
    };
    let Ok(modified) = meta.modified() else {
        return false;
    };
    let Ok(modified_secs) = modified.duration_since(UNIX_EPOCH) else {
        return false;
    };
    let Ok(now) = SystemTime::now().duration_since(UNIX_EPOCH) else {
        return false;
    };
    now.as_secs().saturating_sub(modified_secs.as_secs())
        >= RECLAIM_DOWNLOAD_AGE_DAYS * 24 * 60 * 60
}

// Builds a ReclaimRow in one place; a struct literal at each call site would sprawl.
#[allow(clippy::too_many_arguments)]
fn row(
    id: String,
    tier: ReclaimTier,
    title: &str,
    sentence: &str,
    reveal: &str,
    size: u64,
    count: u64,
    can_recycle: bool,
    paths: Vec<String>,
) -> ReclaimRow {
    ReclaimRow {
        id,
        tier,
        title: title.to_string(),
        sentence: sentence.to_string(),
        reveal_path: reveal.to_string(),
        size_bytes: size,
        item_count: count,
        can_recycle,
        paths,
    }
}

fn tier_rank(tier: ReclaimTier) -> u8 {
    match tier {
        ReclaimTier::Safe => 0,
        ReclaimTier::Rebuild => 1,
        ReclaimTier::Review => 2,
        ReclaimTier::System => 3,
    }
}

#[cfg(test)]
mod tests;
