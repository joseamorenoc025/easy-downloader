use crate::binaries::{get_status, install_missing, update_ytdlp as run_update_ytdlp};
use crate::db::Database;
use crate::downloader::DownloadCoordinator;
use crate::models::{AppSettings, BinaryStatus, DownloadItem, EnqueueRequest, HistoryItem};
use crate::spotify::is_spotify_url;
use chrono::Utc;
use std::path::Path;
use std::sync::Arc;
use tauri::State;
use uuid::Uuid;

pub struct AppState {
    pub db: Arc<Database>,
    pub coordinator: Arc<DownloadCoordinator>,
}

fn detect_source(url: &str) -> String {
    if is_spotify_url(url) {
        "spotify".to_string()
    } else if url.contains("youtube.com") || url.contains("youtu.be") {
        "youtube".to_string()
    } else {
        "other".to_string()
    }
}

#[tauri::command]
pub fn get_queue(state: State<'_, AppState>) -> Result<Vec<DownloadItem>, String> {
    state.db.get_queue()
}

#[tauri::command]
pub fn enqueue_url(state: State<'_, AppState>, req: EnqueueRequest) -> Result<DownloadItem, String> {
    let url = req.url.trim().to_string();
    if url.is_empty() {
        return Err("La URL no puede estar vacía".to_string());
    }

    let item = DownloadItem {
        id: Uuid::new_v4().to_string(),
        url: url.clone(),
        title: url.clone(),
        status: "queued".to_string(),
        progress: 0.0,
        speed: String::new(),
        eta: String::new(),
        preset: req.preset,
        source: detect_source(&url),
        output_path: None,
        error: None,
        metadata: req.metadata,
        created_at: Utc::now().timestamp(),
    };

    state.db.insert_queue_item(&item)?;
    state.coordinator.trigger();
    Ok(item)
}

#[tauri::command]
pub async fn cancel_download(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.coordinator.cancel(&id).await
}

#[tauri::command]
pub fn retry_download(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state
        .db
        .update_queue_status(&id, "queued", 0.0, None, None, None)?;
    state.coordinator.trigger();
    Ok(())
}

#[tauri::command]
pub fn remove_queue_item(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.db.delete_queue_item(&id)
}

#[tauri::command]
pub fn clear_finished_queue(state: State<'_, AppState>) -> Result<(), String> {
    state.db.clear_finished_queue()
}

#[tauri::command]
pub fn search_history(
    state: State<'_, AppState>,
    query: String,
    preset_filter: String,
) -> Result<Vec<HistoryItem>, String> {
    state.db.search_history(&query, &preset_filter)
}

#[tauri::command]
pub fn delete_history_item(state: State<'_, AppState>, id: String) -> Result<(), String> {
    state.db.delete_history_item(&id)
}

#[tauri::command]
pub fn clear_history(state: State<'_, AppState>) -> Result<(), String> {
    state.db.clear_history()
}

#[tauri::command]
pub fn get_settings(state: State<'_, AppState>) -> Result<AppSettings, String> {
    state.db.get_settings()
}

#[tauri::command]
pub fn update_settings(state: State<'_, AppState>, settings: AppSettings) -> Result<(), String> {
    state.db.save_settings(&settings)?;
    state.coordinator.trigger();
    Ok(())
}

#[tauri::command]
pub fn get_binary_status(state: State<'_, AppState>) -> BinaryStatus {
    get_status(&state.db.bin_dir())
}

#[tauri::command]
pub async fn install_binaries(state: State<'_, AppState>) -> Result<BinaryStatus, String> {
    install_missing(&state.db.bin_dir()).await
}

#[tauri::command]
pub async fn update_ytdlp(state: State<'_, AppState>) -> Result<String, String> {
    run_update_ytdlp(&state.db.bin_dir()).await
}

#[tauri::command]
pub fn open_in_explorer(path: String) -> Result<(), String> {
    let p = Path::new(&path);
    let mut cmd = std::process::Command::new("explorer");
    if p.is_file() {
        cmd.arg(format!("/select,{}", path));
    } else {
        cmd.arg(p);
    }
    cmd.spawn().map_err(|e| e.to_string())?;
    Ok(())
}
