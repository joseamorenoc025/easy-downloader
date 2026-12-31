use crate::binaries::{resolve_binary, CREATE_NO_WINDOW};
use crate::db::Database;
use crate::models::{AppSettings, DownloadItem, HistoryItem, ProgressPayload};
use crate::spotify::{
    fetch_spotify_collection, fetch_spotify_track, is_spotify_collection_url, is_spotify_url,
    resolve_spotify_to_youtube,
};
use chrono::Utc;
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::sync::Arc;
use tauri::{AppHandle, Emitter};
use tokio::io::{AsyncBufReadExt, BufReader};
use tokio::process::Command;
use tokio::sync::{oneshot, Mutex, Notify};

fn sanitize_folder_name(name: &str) -> String {
    let cleaned: String = name
        .chars()
        .map(|c| match c {
            '<' | '>' | ':' | '"' | '/' | '\\' | '|' | '?' | '*' => '_',
            c if c.is_control() => ' ',
            _ => c,
        })
        .collect();
    let trimmed = cleaned.trim().trim_end_matches('.');
    if trimmed.is_empty() {
        "Playlist".to_string()
    } else {
        trimmed.chars().take(120).collect()
    }
}

fn is_ytdlp_playlist_url(raw_url: &str) -> bool {
    let lower = raw_url.to_lowercase();
    if lower.contains("youtube.com/playlist") || lower.contains("music.youtube.com/playlist") {
        return true;
    }
    if lower.contains("soundcloud.com/") && lower.contains("/sets/") {
        return true;
    }
    if let Ok(parsed) = url::Url::parse(raw_url) {
        if let Some((_, list_id)) = parsed.query_pairs().find(|(k, _)| k == "list") {
            let id_upper = list_id.to_uppercase();
            // Skip auto-generated YouTube Radio/Mix playlists on watch URLs
            if !id_upper.starts_with("RD") {
                return true;
            }
        }
    }
    false
}

fn push_preset_args(args: &mut Vec<String>, preset: &str) {
    match preset {
        "music_mp3" => {
            args.extend([
                "-x".into(),
                "--audio-format".into(),
                "mp3".into(),
                "--audio-quality".into(),
                "320K".into(),
                "--embed-thumbnail".into(),
                "--add-metadata".into(),
            ]);
        }
        "audio_flac" => {
            args.extend([
                "-x".into(),
                "--audio-format".into(),
                "flac".into(),
                "--embed-thumbnail".into(),
                "--add-metadata".into(),
            ]);
        }
        "video_sd" => {
            args.extend([
                "-f".into(),
                "bestvideo[height<=720][ext=mp4]+bestaudio[ext=m4a]/bestvideo[height<=720]+bestaudio/best[height<=720]".into(),
                "--merge-output-format".into(),
                "mp4".into(),
            ]);
        }
        _ => {
            args.extend([
                "-f".into(),
                "bestvideo[height<=1080][ext=mp4]+bestaudio[ext=m4a]/bestvideo[height<=1080]+bestaudio/best[height<=1080]".into(),
                "--merge-output-format".into(),
                "mp4".into(),
            ]);
        }
    }
}

pub struct DownloadCoordinator {
    db: Arc<Database>,
    app: AppHandle,
    notify: Arc<Notify>,
    active_ids: Arc<Mutex<HashSet<String>>>,
    cancel_senders: Arc<Mutex<HashMap<String, oneshot::Sender<()>>>>,
}

impl DownloadCoordinator {
    pub fn new(db: Arc<Database>, app: AppHandle) -> Arc<Self> {
        let coord = Arc::new(Self {
            db,
            app,
            notify: Arc::new(Notify::new()),
            active_ids: Arc::new(Mutex::new(HashSet::new())),
            cancel_senders: Arc::new(Mutex::new(HashMap::new())),
        });

        let runner = Arc::clone(&coord);
        tauri::async_runtime::spawn(async move {
            runner.scheduler_loop().await;
        });

        coord
    }

    pub fn trigger(&self) {
        self.notify.notify_one();
    }

    pub async fn cancel(&self, id: &str) -> Result<(), String> {
        if let Some(tx) = self.cancel_senders.lock().await.remove(id) {
            let _ = tx.send(());
        } else {
            // If it was still queued, mark it cancelled directly
            self.db
                .update_queue_status(id, "cancelled", 0.0, None, None, None)?;
            self.emit_progress(ProgressPayload {
                id: id.to_string(),
                title: None,
                status: "cancelled".to_string(),
                progress: 0.0,
                speed: String::new(),
                eta: String::new(),
                output_path: None,
                error: None,
            });
        }
        Ok(())
    }

    fn emit_progress(&self, payload: ProgressPayload) {
        let _ = self.app.emit("download-progress", payload);
    }

    async fn scheduler_loop(self: Arc<Self>) {
        loop {
            let max_concurrent = self
                .db
                .get_settings()
                .map(|s| s.max_concurrent as usize)
                .unwrap_or(3);

            let queued = self.db.get_queued_items().unwrap_or_default();
            let mut active = self.active_ids.lock().await;

            for item in queued {
                if active.len() >= max_concurrent {
                    break;
                }
                if active.contains(&item.id) {
                    continue;
                }

                active.insert(item.id.clone());
                let (tx, rx) = oneshot::channel::<()>();
                self.cancel_senders.lock().await.insert(item.id.clone(), tx);

                let coord = Arc::clone(&self);
                tauri::async_runtime::spawn(async move {
                    coord.run_item(item, rx).await;
                });
            }
            drop(active);

            self.notify.notified().await;
        }
    }

    async fn run_item(self: Arc<Self>, item: DownloadItem, mut cancel_rx: oneshot::Receiver<()>) {
        let id = item.id.clone();
        let res = self.execute_download(&item, &mut cancel_rx).await;

        self.cancel_senders.lock().await.remove(&id);
        self.active_ids.lock().await.remove(&id);

        match res {
            Ok((final_title, final_path)) => {
                let _ = self.db.update_queue_status(
                    &id,
                    "completed",
                    100.0,
                    Some(&final_title),
                    Some(&final_path),
                    None,
                );
                let _ = self.db.insert_history(&HistoryItem {
                    id: id.clone(),
                    url: item.url.clone(),
                    title: final_title.clone(),
                    preset: item.preset.clone(),
                    source: item.source.clone(),
                    output_path: final_path.clone(),
                    completed_at: Utc::now().timestamp(),
                });
                self.emit_progress(ProgressPayload {
                    id,
                    title: Some(final_title),
                    status: "completed".to_string(),
                    progress: 100.0,
                    speed: String::new(),
                    eta: String::new(),
                    output_path: Some(final_path),
                    error: None,
                });
            }
            Err(e) if e == "__CANCELLED__" => {
                let _ = self
                    .db
                    .update_queue_status(&id, "cancelled", 0.0, None, None, None);
                self.emit_progress(ProgressPayload {
                    id,
                    title: None,
                    status: "cancelled".to_string(),
                    progress: 0.0,
                    speed: String::new(),
                    eta: String::new(),
                    output_path: None,
                    error: None,
                });
            }
            Err(e) => {
                let _ = self
                    .db
                    .update_queue_status(&id, "failed", 0.0, None, None, Some(&e));
                self.emit_progress(ProgressPayload {
                    id,
                    title: None,
                    status: "failed".to_string(),
                    progress: 0.0,
                    speed: String::new(),
                    eta: String::new(),
                    output_path: None,
                    error: Some(e),
                });
            }
        }

        self.notify.notify_one();
    }

    async fn execute_spotify_collection(
        &self,
        item: &DownloadItem,
        ytdlp: &Path,
        ffmpeg: Option<&Path>,
        settings: &AppSettings,
        cancel_rx: &mut oneshot::Receiver<()>,
    ) -> Result<(String, String), String> {
        let collection = fetch_spotify_collection(&item.url).await?;
        let total = collection.tracks.len();
        let target_dir = if settings.playlist_subfolders {
            PathBuf::from(&settings.download_dir).join(sanitize_folder_name(&collection.name))
        } else {
            PathBuf::from(&settings.download_dir)
        };
        std::fs::create_dir_all(&target_dir).map_err(|e| e.to_string())?;
        let target_dir_str = target_dir.to_string_lossy().to_string();

        let _ = self.db.update_queue_status(
            &item.id,
            "downloading",
            1.0,
            Some(&collection.name),
            Some(&target_dir_str),
            None,
        );
        self.emit_progress(ProgressPayload {
            id: item.id.clone(),
            title: Some(format!("{} (0/{})", collection.name, total)),
            status: "downloading".to_string(),
            progress: 1.0,
            speed: String::new(),
            eta: String::new(),
            output_path: Some(target_dir_str.clone()),
            error: None,
        });

        let mut downloaded = 0usize;
        let mut last_err = String::new();

        for (idx, track) in collection.tracks.iter().enumerate() {
            if cancel_rx.try_recv().is_ok() {
                return Err("__CANCELLED__".to_string());
            }

            let base_pct = ((idx as f64) / (total as f64)) * 100.0;
            let track_label = if track.artist.is_empty() {
                track.title.clone()
            } else {
                format!("{} - {}", track.artist, track.title)
            };
            self.emit_progress(ProgressPayload {
                id: item.id.clone(),
                title: Some(format!("{} ({}/{}) — {}", collection.name, idx + 1, total, track_label)),
                status: "downloading".to_string(),
                progress: base_pct.clamp(1.0, 99.0),
                speed: String::new(),
                eta: String::new(),
                output_path: Some(target_dir_str.clone()),
                error: None,
            });

            let yt_url = match resolve_spotify_to_youtube(ytdlp, track).await {
                Ok(u) => u,
                Err(e) => {
                    last_err = e;
                    continue;
                }
            };

            let mut args: Vec<String> = vec![
                "--newline".into(),
                "--no-playlist".into(),
                "--no-warnings".into(),
                "-P".into(),
                target_dir_str.clone(),
                "-o".into(),
                format!("{:02} - %(title).180s.%(ext)s", idx + 1),
            ];
            if let Some(ff) = ffmpeg {
                if let Some(parent) = ff.parent() {
                    args.push("--ffmpeg-location".into());
                    args.push(parent.to_string_lossy().to_string());
                }
            }
            if !settings.cookies_path.trim().is_empty() && PathBuf::from(&settings.cookies_path).is_file() {
                args.push("--cookies".into());
                args.push(settings.cookies_path.clone());
            }
            push_preset_args(&mut args, &item.preset);
            args.push(yt_url);

            let mut cmd = Command::new(ytdlp);
            cmd.args(&args)
                .stdout(Stdio::null())
                .stderr(Stdio::piped());
            #[cfg(windows)]
            cmd.creation_flags(CREATE_NO_WINDOW);

            let mut child = cmd.spawn().map_err(|e| e.to_string())?;
            let status = tokio::select! {
                _ = &mut *cancel_rx => {
                    let _ = child.kill().await;
                    return Err("__CANCELLED__".to_string());
                }
                res = child.wait() => {
                    res.map_err(|e| e.to_string())?
                }
            };

            if status.success() {
                downloaded += 1;
            } else {
                last_err = format!("Falló pista {} ({})", idx + 1, track.title);
            }
        }

        if downloaded == 0 {
            return Err(if last_err.is_empty() {
                "No se pudo descargar ninguna canción de la playlist".to_string()
            } else {
                last_err
            });
        }

        Ok((
            format!("{} ({}/{} canciones)", collection.name, downloaded, total),
            target_dir_str,
        ))
    }

    async fn execute_download(
        &self,
        item: &DownloadItem,
        cancel_rx: &mut oneshot::Receiver<()>,
    ) -> Result<(String, String), String> {
        let bin_dir = self.db.bin_dir();
        let ytdlp = resolve_binary(&bin_dir, "yt-dlp.exe")
            .ok_or_else(|| "yt-dlp.exe no está instalado. Ve a Ajustes para instalarlo.".to_string())?;
        let ffmpeg = resolve_binary(&bin_dir, "ffmpeg.exe");
        let settings = self.db.get_settings()?;

        std::fs::create_dir_all(&settings.download_dir).map_err(|e| e.to_string())?;

        let _ = self
            .db
            .update_queue_status(&item.id, "downloading", 0.0, None, None, None);
        self.emit_progress(ProgressPayload {
            id: item.id.clone(),
            title: None,
            status: "downloading".to_string(),
            progress: 0.0,
            speed: String::new(),
            eta: String::new(),
            output_path: None,
            error: None,
        });

        // Spotify playlist or album -> automatic subfolder
        if is_spotify_collection_url(&item.url) {
            return self
                .execute_spotify_collection(item, &ytdlp, ffmpeg.as_deref(), &settings, cancel_rx)
                .await;
        }

        let mut target_url = item.url.clone();
        let mut resolved_title = item.title.clone();
        let is_playlist = !is_spotify_url(&item.url) && is_ytdlp_playlist_url(&item.url);

        if is_spotify_url(&item.url) {
            let track = fetch_spotify_track(&item.url).await?;
            resolved_title = if track.artist.is_empty() {
                track.title.clone()
            } else {
                format!("{} - {}", track.artist, track.title)
            };
            let _ = self.db.update_queue_status(
                &item.id,
                "downloading",
                2.0,
                Some(&resolved_title),
                None,
                None,
            );
            self.emit_progress(ProgressPayload {
                id: item.id.clone(),
                title: Some(resolved_title.clone()),
                status: "downloading".to_string(),
                progress: 2.0,
                speed: String::new(),
                eta: String::new(),
                output_path: None,
                error: None,
            });
            target_url = resolve_spotify_to_youtube(&ytdlp, &track).await?;
        }

        let output_template = if is_playlist && settings.playlist_subfolders {
            "%(playlist_title,playlist)s/%(playlist_index)02d - %(title).180s.%(ext)s"
        } else {
            "%(title).180s.%(ext)s"
        };

        let mut args: Vec<String> = vec![
            "--newline".into(),
            if is_playlist { "--yes-playlist" } else { "--no-playlist" }.into(),
            "--no-warnings".into(),
            "--progress-template".into(),
            "download:PROG:%(progress._percent_str)s|%(progress._speed_str)s|%(progress._eta_str)s".into(),
            "--print".into(),
            "before_dl:DL_TITLE:%(title)s".into(),
            "--print".into(),
            "before_dl:PL_META:%(playlist_title)s|%(playlist_index)s|%(n_entries)s".into(),
            "--print".into(),
            "after_move:FINAL_PATH:%(filepath)s".into(),
            "-P".into(),
            settings.download_dir.clone(),
            "-o".into(),
            output_template.into(),
        ];

        if is_playlist {
            args.push("--ignore-errors".into());
        }

        if let Some(ff) = ffmpeg {
            if let Some(parent) = ff.parent() {
                args.push("--ffmpeg-location".into());
                args.push(parent.to_string_lossy().to_string());
            }
        }

        if !settings.cookies_path.trim().is_empty() && PathBuf::from(&settings.cookies_path).is_file() {
            args.push("--cookies".into());
            args.push(settings.cookies_path.clone());
        }

        push_preset_args(&mut args, &item.preset);

        // Apply custom ID3 metadata if provided for audio presets
        if let Some(meta) = &item.metadata {
            let mut ff_meta = Vec::new();
            if let Some(t) = &meta.title {
                if !t.trim().is_empty() {
                    ff_meta.push(format!("-metadata title=\"{}\"", t.replace('"', "")));
                    resolved_title = t.trim().to_string();
                }
            }
            if let Some(a) = &meta.artist {
                if !a.trim().is_empty() {
                    ff_meta.push(format!("-metadata artist=\"{}\"", a.replace('"', "")));
                }
            }
            if let Some(al) = &meta.album {
                if !al.trim().is_empty() {
                    ff_meta.push(format!("-metadata album=\"{}\"", al.replace('"', "")));
                }
            }
            if let Some(y) = &meta.year {
                if !y.trim().is_empty() {
                    ff_meta.push(format!("-metadata date=\"{}\"", y.replace('"', "")));
                }
            }
            if !ff_meta.is_empty() {
                args.push("--postprocessor-args".into());
                args.push(format!("Metadata:{}", ff_meta.join(" ")));
            }
        }

        args.push(target_url);

        let mut cmd = Command::new(&ytdlp);
        cmd.args(&args)
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());
        #[cfg(windows)]
        cmd.creation_flags(CREATE_NO_WINDOW);

        let mut child = cmd.spawn().map_err(|e| e.to_string())?;
        let stdout = child.stdout.take().ok_or("No stdout")?;
        let stderr = child.stderr.take().ok_or("No stderr")?;

        let mut out_lines = BufReader::new(stdout).lines();
        let mut err_lines = BufReader::new(stderr).lines();
        let mut last_err = String::new();
        let mut final_path = String::new();
        let mut playlist_title = String::new();
        let mut playlist_index: usize = 0;
        let mut playlist_total: usize = 0;

        loop {
            tokio::select! {
                _ = &mut *cancel_rx => {
                    let _ = child.kill().await;
                    return Err("__CANCELLED__".to_string());
                }
                line = out_lines.next_line() => {
                    match line {
                        Ok(Some(l)) => {
                            if let Some(pl) = l.strip_prefix("PL_META:") {
                                if is_playlist {
                                    let parts: Vec<&str> = pl.split('|').collect();
                                    if parts.len() == 3 {
                                        let pt = parts[0].trim();
                                        if !pt.is_empty() && pt != "NA" {
                                            playlist_title = pt.to_string();
                                        }
                                        playlist_index = parts[1].trim().parse::<usize>().unwrap_or(playlist_index);
                                        playlist_total = parts[2].trim().parse::<usize>().unwrap_or(playlist_total);
                                        if !playlist_title.is_empty() {
                                            resolved_title = playlist_title.clone();
                                            let display = if playlist_total > 0 && playlist_index > 0 {
                                                format!("{} ({}/{})", playlist_title, playlist_index, playlist_total)
                                            } else {
                                                playlist_title.clone()
                                            };
                                            let _ = self.db.update_queue_status(&item.id, "downloading", 0.0, Some(&resolved_title), None, None);
                                            self.emit_progress(ProgressPayload {
                                                id: item.id.clone(),
                                                title: Some(display),
                                                status: "downloading".to_string(),
                                                progress: if playlist_total > 0 && playlist_index > 0 {
                                                    (((playlist_index - 1) as f64) / (playlist_total as f64) * 100.0).clamp(0.0, 99.0)
                                                } else {
                                                    0.0
                                                },
                                                speed: String::new(),
                                                eta: String::new(),
                                                output_path: None,
                                                error: None,
                                            });
                                        }
                                    }
                                }
                            } else if let Some(t) = l.strip_prefix("DL_TITLE:") {
                                if !t.trim().is_empty() && !is_spotify_url(&item.url) && !is_playlist {
                                    resolved_title = t.trim().to_string();
                                    let _ = self.db.update_queue_status(&item.id, "downloading", 0.0, Some(&resolved_title), None, None);
                                    self.emit_progress(ProgressPayload {
                                        id: item.id.clone(),
                                        title: Some(resolved_title.clone()),
                                        status: "downloading".to_string(),
                                        progress: 0.0,
                                        speed: String::new(),
                                        eta: String::new(),
                                        output_path: None,
                                        error: None,
                                    });
                                }
                            } else if let Some(p) = l.strip_prefix("PROG:") {
                                let parts: Vec<&str> = p.split('|').collect();
                                if parts.len() == 3 {
                                    let pct_str = parts[0].trim().trim_end_matches('%');
                                    let raw_pct = pct_str.parse::<f64>().unwrap_or(0.0).clamp(0.0, 99.0);
                                    let pct = if is_playlist && playlist_total > 0 && playlist_index > 0 {
                                        (((playlist_index - 1) as f64 + raw_pct / 100.0) / (playlist_total as f64) * 100.0).clamp(0.0, 99.0)
                                    } else {
                                        raw_pct
                                    };
                                    let speed = parts[1].trim().to_string();
                                    let eta = parts[2].trim().to_string();
                                    let status = if !is_playlist && raw_pct >= 99.0 { "processing" } else { "downloading" };
                                    self.emit_progress(ProgressPayload {
                                        id: item.id.clone(),
                                        title: None,
                                        status: status.to_string(),
                                        progress: pct,
                                        speed,
                                        eta,
                                        output_path: None,
                                        error: None,
                                    });
                                }
                            } else if let Some(fp) = l.strip_prefix("FINAL_PATH:") {
                                final_path = fp.trim().to_string();
                            }
                        }
                        Ok(None) => break,
                        Err(_) => break,
                    }
                }
                err_line = err_lines.next_line() => {
                    if let Ok(Some(el)) = err_line {
                        if !el.trim().is_empty() {
                            last_err = el;
                        }
                    }
                }
            }
        }

        let status = child.wait().await.map_err(|e| e.to_string())?;
        if !status.success() && !(is_playlist && !final_path.is_empty()) {
            let msg = if last_err.is_empty() {
                format!("yt-dlp salió con código {:?}", status.code())
            } else {
                last_err
            };
            return Err(msg);
        }

        if final_path.is_empty() {
            final_path = settings.download_dir;
        } else if is_playlist && settings.playlist_subfolders {
            if let Some(parent) = Path::new(&final_path).parent() {
                final_path = parent.to_string_lossy().to_string();
            }
        }
        Ok((resolved_title, final_path))
    }
}
