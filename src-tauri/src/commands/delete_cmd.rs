use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

use tauri::{AppHandle, Manager, State};
use tauri_remote_ui::EmitterExt;

use crate::error::AppError;
use crate::limits::PROGRESS_INTERVAL_MS;
use crate::models::{BinEmptyResult, DeleteProgress, RecycleBatch};
use crate::services::deletion::{self, Method, Target};
use crate::services::guard::GuardMode;
use crate::services::{reclaim, recycle_bin};
use crate::state::AppState;

/// One event for the desktop window and the browser. A batch has no `Channel` of its own.
const DELETE_PROGRESS_EVENT: &str = "delete-progress";

#[tauri::command]
pub async fn trash_paths(
    app: AppHandle,
    app_state: State<'_, Arc<AppState>>,
    paths: Vec<String>,
) -> Result<RecycleBatch, AppError> {
    let state = Arc::clone(app_state.inner());
    run(app, state, Method::Trash(GuardMode::Delete), |_| {
        Ok(whole(paths))
    })
    .await
}

#[tauri::command]
pub async fn permanent_delete_paths(
    app: AppHandle,
    app_state: State<'_, Arc<AppState>>,
    paths: Vec<String>,
) -> Result<RecycleBatch, AppError> {
    let state = Arc::clone(app_state.inner());
    run(app, state, Method::Permanent, |_| Ok(whole(paths))).await
}

#[tauri::command]
pub async fn recycle_reclaim(
    app: AppHandle,
    app_state: State<'_, Arc<AppState>>,
    ids: Vec<String>,
) -> Result<RecycleBatch, AppError> {
    let state = Arc::clone(app_state.inner());
    run(
        app,
        state,
        Method::Trash(GuardMode::Reclaim),
        move |state| {
            let facts = state.with_index(|index| Ok(reclaim::snapshot(index)))?;
            reclaim::recycle_targets(&facts, &ids)
        },
    )
    .await
}

#[tauri::command]
pub async fn recycle_duplicate_copies(
    app: AppHandle,
    app_state: State<'_, Arc<AppState>>,
    paths: Vec<String>,
) -> Result<RecycleBatch, AppError> {
    let state = Arc::clone(app_state.inner());
    let method = Method::Trash(GuardMode::Duplicates);
    run(app, state, method, move |state| {
        state.duplicate_copy_paths(&paths).map(whole)
    })
    .await
}

/// Stops the running batch after the item it is on.
#[tauri::command]
pub async fn cancel_delete(app_state: State<'_, Arc<AppState>>) -> Result<(), AppError> {
    app_state.cancel_delete();
    Ok(())
}

#[tauri::command]
pub async fn empty_recycle_bin() -> Result<BinEmptyResult, AppError> {
    tauri::async_runtime::spawn_blocking(recycle_bin::empty)
        .await
        .map_err(|err| AppError::Reclaim(format!("emptying the bin stopped: {err}")))?
}

fn whole(paths: Vec<String>) -> Vec<Target> {
    paths.into_iter().map(Target::whole).collect()
}

/// Works out the targets and deletes them away from the window's thread.
async fn run(
    app: AppHandle,
    state: Arc<AppState>,
    method: Method,
    plan: impl FnOnce(&AppState) -> Result<Vec<Target>, AppError> + Send + 'static,
) -> Result<RecycleBatch, AppError> {
    let cancel = state.begin_delete()?;
    let worker = Arc::clone(&state);
    let joined = tauri::async_runtime::spawn_blocking(move || {
        let log_dir: Option<PathBuf> = app.path().app_data_dir().ok();
        let targets = plan(&worker)?;
        let mut last: Option<Instant> = None;
        Ok(deletion::delete_many(
            &worker,
            &targets,
            method,
            log_dir.as_deref(),
            &cancel,
            |step| {
                let wait = Duration::from_millis(PROGRESS_INTERVAL_MS);
                if last.is_some_and(|sent| sent.elapsed() < wait) {
                    return;
                }
                last = Some(Instant::now());
                publish(
                    &app,
                    DeleteProgress {
                        done: step.done,
                        total: step.total,
                        freed_bytes: step.freed_bytes,
                        current_path: step.current_path.to_string(),
                    },
                );
            },
        ))
    })
    .await;
    state.finish_delete();
    joined.map_err(|err| AppError::Delete(format!("the delete stopped: {err}")))?
}

fn publish(app: &AppHandle, update: DeleteProgress) {
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        let Some(window) = app.get_webview_window("main") else {
            return;
        };
        let _ = window.emit(DELETE_PROGRESS_EVENT, update).await;
    });
}
