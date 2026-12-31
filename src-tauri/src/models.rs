use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Id3Metadata {
    pub title: Option<String>,
    pub artist: Option<String>,
    pub album: Option<String>,
    pub year: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DownloadItem {
    pub id: String,
    pub url: String,
    pub title: String,
    pub status: String, // queued | downloading | processing | completed | failed | cancelled
    pub progress: f64,
    pub speed: String,
    pub eta: String,
    pub preset: String,
    pub source: String, // youtube | spotify | other
    pub output_path: Option<String>,
    pub error: Option<String>,
    pub metadata: Option<Id3Metadata>,
    pub created_at: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct HistoryItem {
    pub id: String,
    pub url: String,
    pub title: String,
    pub preset: String,
    pub source: String,
    pub output_path: String,
    pub completed_at: i64,
}

fn default_true() -> bool {
    true
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AppSettings {
    pub download_dir: String,
    pub max_concurrent: u32,
    pub minimize_to_tray: bool,
    pub cookies_path: String,
    pub default_preset: String,
    #[serde(default = "default_true")]
    pub playlist_subfolders: bool,
    pub is_portable: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BinaryStatus {
    pub ytdlp_installed: bool,
    pub ytdlp_path: Option<String>,
    pub ffmpeg_installed: bool,
    pub ffmpeg_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct EnqueueRequest {
    pub url: String,
    pub preset: String,
    pub metadata: Option<Id3Metadata>,
}

#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ProgressPayload {
    pub id: String,
    pub title: Option<String>,
    pub status: String,
    pub progress: f64,
    pub speed: String,
    pub eta: String,
    pub output_path: Option<String>,
    pub error: Option<String>,
}
