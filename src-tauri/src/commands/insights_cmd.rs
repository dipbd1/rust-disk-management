use std::sync::Arc;
use std::time::{Duration, Instant};

use tauri::ipc::Channel;
use tauri::{AppHandle, Manager, State};
use tauri_plugin_dialog::DialogExt;
use tauri_remote_ui::EmitterExt;

use super::background;
use crate::error::AppError;
use crate::models::{DuplicateProgress, ExtensionRollup, GrowthDelta, InsightPage, LargestSort};
use crate::services::index::ScanIndex;
use crate::services::insights::InsightCache;
use crate::services::{duplicates, history, insights};
use crate::state::AppState;

const DUPLICATE_PROGRESS_EVENT: &str = "duplicate-progress";
const DUPLICATE_ERROR_EVENT: &str = "duplicate-error";

#[tauri::command]
pub async fn largest_files(
    app_state: State<'_, Arc<AppState>>,
    offset: u32,
    limit: u32,
    sort: LargestSort,
    descending: bool,
) -> Result<InsightPage, AppError> {
    insight(&app_state, move |index, cache| {
        insights::largest_files(index, cache, offset, limit, sort, descending)
    })
    .await
}

#[tauri::command]
pub async fn search_index(
    app_state: State<'_, Arc<AppState>>,
    query: String,
    offset: u32,
    limit: u32,
) -> Result<InsightPage, AppError> {
    insight(&app_state, move |index, cache| {
        insights::search_index(index, cache, &query, offset, limit)
    })
    .await
}

#[tauri::command]
pub async fn extension_rollup(
    app_state: State<'_, Arc<AppState>>,
) -> Result<ExtensionRollup, AppError> {
    insight(&app_state, insights::extension_rollup).await
}

#[tauri::command]
pub async fn extension_files(
    app_state: State<'_, Arc<AppState>>,
    extension: String,
    other: bool,
    offset: u32,
    limit: u32,
) -> Result<InsightPage, AppError> {
    insight(&app_state, move |index, cache| {
        insights::extension_files(index, cache, &extension, other, offset, limit)
    })
    .await
}

/// `baseline` is the `takenMs` of an earlier scan. Without it, the scan before this one.
#[tauri::command]
pub async fn growth_delta(
    app: AppHandle,
    app_state: State<'_, Arc<AppState>>,
    baseline: Option<u64>,
) -> Result<GrowthDelta, AppError> {
    let dir = app
        .path()
        .app_data_dir()
        .map_err(|err| AppError::History(err.to_string()))?;
    let state = Arc::clone(app_state.inner());
    background(move || {
        let taken = state.growth_taken();
        state.with_index(|index| history::compare(&dir, index, taken, baseline))
    })
    .await
}

/// Runs a query off the window's thread. It holds the session lock, and a first sort of a large
/// scan takes most of a second.
async fn insight<T: Send + 'static>(
    state: &Arc<AppState>,
    query: impl FnOnce(&ScanIndex, &mut Option<InsightCache>) -> Result<T, AppError> + Send + 'static,
) -> Result<T, AppError> {
    let state = Arc::clone(state);
    background(move || state.with_insight(query)).await
}

#[tauri::command]
pub async fn pick_scan_folder(app: AppHandle) -> Result<Option<String>, AppError> {
    let picked = tauri::async_runtime::spawn_blocking(move || {
        app.dialog()
            .file()
            .set_title("Scan a folder")
            .blocking_pick_folder()
    })
    .await
    .map_err(|err| AppError::Scan(format!("folder dialog stopped: {err}")))?;
    let Some(path) = picked else {
        return Ok(None);
    };
    Ok(Some(crate::services::paths::normalize_path(
        &path.to_string(),
    )))
}

#[tauri::command]
pub async fn start_duplicate_review(
    app: AppHandle,
    app_state: State<'_, Arc<AppState>>,
    on_progress: Channel<DuplicateProgress>,
) -> Result<DuplicateProgress, AppError> {
    run_duplicates(app, Arc::clone(app_state.inner()), Some(on_progress)).await
}

#[tauri::command]
pub async fn start_duplicate_review_remote(
    app: AppHandle,
    app_state: State<'_, Arc<AppState>>,
) -> Result<(), AppError> {
    let state = Arc::clone(app_state.inner());
    tauri::async_runtime::spawn(async move {
        if let Err(error) = run_duplicates(app.clone(), state, None).await {
            emit_text(&app, DUPLICATE_ERROR_EVENT, error.to_string()).await;
        }
    });
    Ok(())
}

#[tauri::command]
pub async fn cancel_duplicate_review(app_state: State<'_, Arc<AppState>>) -> Result<(), AppError> {
    app_state.cancel_duplicates();
    Ok(())
}

async fn run_duplicates(
    app: AppHandle,
    state: Arc<AppState>,
    on_progress: Option<Channel<DuplicateProgress>>,
) -> Result<DuplicateProgress, AppError> {
    let (generation, cancel) = state.begin_duplicates()?;
    let files = match state.with_index(|index| Ok(duplicates::candidate_files(index))) {
        Ok(files) => files,
        Err(error) => {
            state.finish_duplicates(generation, Vec::new());
            return Err(error);
        }
    };
    let emit_state = Arc::clone(&state);
    let emit_app = app.clone();
    let channel = on_progress.clone();
    let joined = tauri::async_runtime::spawn_blocking(move || {
        let mut last = Instant::now() - Duration::from_secs(1);
        duplicates::review_files(files, &cancel, |update| {
            if last.elapsed() < Duration::from_millis(100) {
                return;
            }
            last = Instant::now();
            publish_duplicate(&emit_state, &emit_app, generation, &channel, update.clone());
        })
    })
    .await;
    let progress = match joined {
        Ok(progress) => progress,
        Err(err) => {
            state.finish_duplicates(generation, Vec::new());
            return Err(AppError::Duplicates(format!(
                "duplicate review stopped: {err}"
            )));
        }
    };
    if state.finish_duplicates(generation, progress.groups.clone()) {
        publish_duplicate(&state, &app, generation, &on_progress, progress.clone());
    }
    Ok(progress)
}

fn publish_duplicate(
    state: &AppState,
    app: &AppHandle,
    generation: u64,
    channel: &Option<Channel<DuplicateProgress>>,
    update: DuplicateProgress,
) {
    if state.duplicate_generation() != generation {
        return;
    }
    if let Some(channel) = channel {
        let _ = channel.send(update.clone());
    }
    let app = app.clone();
    tauri::async_runtime::spawn(async move {
        emit_duplicate(&app, update).await;
    });
}

async fn emit_duplicate(app: &AppHandle, update: DuplicateProgress) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    let _ = window.emit(DUPLICATE_PROGRESS_EVENT, update).await;
}

async fn emit_text(app: &AppHandle, event: &str, payload: String) {
    let Some(window) = app.get_webview_window("main") else {
        return;
    };
    let _ = window.emit(event, payload).await;
}
