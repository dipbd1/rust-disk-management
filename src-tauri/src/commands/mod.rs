pub(crate) mod delete_cmd;
pub(crate) mod elevation_cmd;
pub(crate) mod fs_ops_cmd;
pub(crate) mod insights_cmd;
pub(crate) mod reclaim_cmd;
pub(crate) mod scan_cmd;

use crate::error::AppError;

/// Runs disk or index work on the blocking pool, so the window keeps answering.
async fn background<T: Send + 'static>(
    work: impl FnOnce() -> Result<T, AppError> + Send + 'static,
) -> Result<T, AppError> {
    tauri::async_runtime::spawn_blocking(work)
        .await
        .map_err(|err| AppError::Scan(format!("background task stopped: {err}")))?
}
