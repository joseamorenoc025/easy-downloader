use crate::models::{AppSettings, DownloadItem, HistoryItem, Id3Metadata};
use rusqlite::{params, Connection};
use std::path::{Path, PathBuf};
use std::sync::Mutex;

pub struct Database {
    conn: Mutex<Connection>,
    pub data_dir: PathBuf,
    pub is_portable: bool,
}

pub fn detect_portable_dir() -> Option<PathBuf> {
    let exe_path = std::env::current_exe().ok()?;
    let exe_dir = exe_path.parent()?;
    let has_flag = std::env::args().any(|a| a == "--portable")
        || exe_dir.join("portable.flag").exists()
        || exe_dir
            .to_string_lossy()
            .to_lowercase()
            .contains("portable");
    if has_flag {
        Some(exe_dir.join("data"))
    } else {
        None
    }
}

impl Database {
    pub fn init(app_data_dir: PathBuf) -> Result<Self, String> {
        let (data_dir, is_portable) = match detect_portable_dir() {
            Some(dir) => (dir, true),
            None => (app_data_dir, false),
        };

        std::fs::create_dir_all(&data_dir).map_err(|e| e.to_string())?;
        let db_path = data_dir.join("easydownloader.db");
        let conn = Connection::open(db_path).map_err(|e| e.to_string())?;

        conn.execute_batch(
            "
            PRAGMA journal_mode = WAL;
            PRAGMA synchronous = NORMAL;

            CREATE TABLE IF NOT EXISTS queue (
                id TEXT PRIMARY KEY,
                url TEXT NOT NULL,
                title TEXT NOT NULL,
                status TEXT NOT NULL,
                progress REAL NOT NULL DEFAULT 0,
                speed TEXT NOT NULL DEFAULT '',
                eta TEXT NOT NULL DEFAULT '',
                preset TEXT NOT NULL,
                source TEXT NOT NULL,
                output_path TEXT,
                error TEXT,
                meta_title TEXT,
                meta_artist TEXT,
                meta_album TEXT,
                meta_year TEXT,
                created_at INTEGER NOT NULL
            );

            CREATE TABLE IF NOT EXISTS history (
                id TEXT PRIMARY KEY,
                url TEXT NOT NULL,
                title TEXT NOT NULL,
                preset TEXT NOT NULL,
                source TEXT NOT NULL,
                output_path TEXT NOT NULL,
                completed_at INTEGER NOT NULL
            );

            CREATE INDEX IF NOT EXISTS idx_history_completed ON history(completed_at DESC);

            CREATE TABLE IF NOT EXISTS settings (
                key TEXT PRIMARY KEY,
                value TEXT NOT NULL
            );
            ",
        )
        .map_err(|e| e.to_string())?;

        // Reset any interrupted downloads from previous crash/exit back to queued
        conn.execute(
            "UPDATE queue SET status = 'queued', progress = 0, speed = '', eta = '' WHERE status IN ('downloading', 'processing')",
            [],
        )
        .map_err(|e| e.to_string())?;

        Ok(Self {
            conn: Mutex::new(conn),
            data_dir,
            is_portable,
        })
    }

    pub fn bin_dir(&self) -> PathBuf {
        self.data_dir.join("bin")
    }

    pub fn get_settings(&self) -> Result<AppSettings, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let default_dl = dirs::download_dir()
            .unwrap_or_else(|| Path::new("C:\\").to_path_buf())
            .to_string_lossy()
            .to_string();

        let get_val = |k: &str| -> Option<String> {
            conn.query_row("SELECT value FROM settings WHERE key = ?1", [k], |row| {
                row.get(0)
            })
            .ok()
        };

        Ok(AppSettings {
            download_dir: get_val("download_dir").unwrap_or(default_dl),
            max_concurrent: get_val("max_concurrent")
                .and_then(|v| v.parse().ok())
                .unwrap_or(3),
            minimize_to_tray: get_val("minimize_to_tray")
                .map(|v| v == "true")
                .unwrap_or(true),
            cookies_path: get_val("cookies_path").unwrap_or_default(),
            default_preset: get_val("default_preset").unwrap_or_else(|| "music_mp3".to_string()),
            playlist_subfolders: get_val("playlist_subfolders")
                .map(|v| v == "true")
                .unwrap_or(true),
            is_portable: self.is_portable,
        })
    }

    pub fn save_settings(&self, s: &AppSettings) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let pairs = [
            ("download_dir", s.download_dir.as_str()),
            ("max_concurrent", &s.max_concurrent.clamp(1, 5).to_string()),
            (
                "minimize_to_tray",
                if s.minimize_to_tray { "true" } else { "false" },
            ),
            ("cookies_path", s.cookies_path.as_str()),
            ("default_preset", s.default_preset.as_str()),
            (
                "playlist_subfolders",
                if s.playlist_subfolders { "true" } else { "false" },
            ),
        ];

        for (k, v) in pairs {
            conn.execute(
                "INSERT INTO settings (key, value) VALUES (?1, ?2)
                 ON CONFLICT(key) DO UPDATE SET value = excluded.value",
                params![k, v],
            )
            .map_err(|e| e.to_string())?;
        }
        Ok(())
    }

    pub fn insert_queue_item(&self, item: &DownloadItem) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let (mt, ma, mal, my) = match &item.metadata {
            Some(m) => (
                m.title.as_deref(),
                m.artist.as_deref(),
                m.album.as_deref(),
                m.year.as_deref(),
            ),
            None => (None, None, None, None),
        };
        conn.execute(
            "INSERT INTO queue (id, url, title, status, progress, speed, eta, preset, source, output_path, error, meta_title, meta_artist, meta_album, meta_year, created_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13, ?14, ?15, ?16)",
            params![
                item.id,
                item.url,
                item.title,
                item.status,
                item.progress,
                item.speed,
                item.eta,
                item.preset,
                item.source,
                item.output_path,
                item.error,
                mt,
                ma,
                mal,
                my,
                item.created_at
            ],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn update_queue_status(
        &self,
        id: &str,
        status: &str,
        progress: f64,
        title: Option<&str>,
        output_path: Option<&str>,
        error: Option<&str>,
    ) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "UPDATE queue SET
                status = ?2,
                progress = ?3,
                title = COALESCE(?4, title),
                output_path = COALESCE(?5, output_path),
                error = ?6
             WHERE id = ?1",
            params![id, status, progress, title, output_path, error],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn get_queue(&self) -> Result<Vec<DownloadItem>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let mut stmt = conn
            .prepare(
                "SELECT id, url, title, status, progress, speed, eta, preset, source, output_path, error,
                        meta_title, meta_artist, meta_album, meta_year, created_at
                 FROM queue ORDER BY created_at DESC",
            )
            .map_err(|e| e.to_string())?;

        let rows = stmt
            .query_map([], |row| {
                let mt: Option<String> = row.get(11)?;
                let ma: Option<String> = row.get(12)?;
                let mal: Option<String> = row.get(13)?;
                let my: Option<String> = row.get(14)?;
                let metadata = if mt.is_some() || ma.is_some() || mal.is_some() || my.is_some() {
                    Some(Id3Metadata {
                        title: mt,
                        artist: ma,
                        album: mal,
                        year: my,
                    })
                } else {
                    None
                };
                Ok(DownloadItem {
                    id: row.get(0)?,
                    url: row.get(1)?,
                    title: row.get(2)?,
                    status: row.get(3)?,
                    progress: row.get(4)?,
                    speed: row.get(5)?,
                    eta: row.get(6)?,
                    preset: row.get(7)?,
                    source: row.get(8)?,
                    output_path: row.get(9)?,
                    error: row.get(10)?,
                    metadata,
                    created_at: row.get(15)?,
                })
            })
            .map_err(|e| e.to_string())?;

        let mut items = Vec::new();
        for r in rows {
            items.push(r.map_err(|e| e.to_string())?);
        }
        Ok(items)
    }

    pub fn get_queued_items(&self) -> Result<Vec<DownloadItem>, String> {
        Ok(self
            .get_queue()?
            .into_iter()
            .filter(|i| i.status == "queued")
            .collect())
    }

    pub fn delete_queue_item(&self, id: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute("DELETE FROM queue WHERE id = ?1", [id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn clear_finished_queue(&self) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "DELETE FROM queue WHERE status IN ('completed', 'failed', 'cancelled')",
            [],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn insert_history(&self, item: &HistoryItem) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute(
            "INSERT INTO history (id, url, title, preset, source, output_path, completed_at)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                item.id,
                item.url,
                item.title,
                item.preset,
                item.source,
                item.output_path,
                item.completed_at
            ],
        )
        .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn search_history(&self, query: &str, preset_filter: &str) -> Result<Vec<HistoryItem>, String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        let like = format!("%{}%", query.trim());
        let mut stmt = conn
            .prepare(
                "SELECT id, url, title, preset, source, output_path, completed_at
                 FROM history
                 WHERE (title LIKE ?1 OR url LIKE ?1)
                   AND (?2 = 'all' OR preset = ?2)
                 ORDER BY completed_at DESC
                 LIMIT 200",
            )
            .map_err(|e| e.to_string())?;

        let rows = stmt
            .query_map(params![like, preset_filter], |row| {
                Ok(HistoryItem {
                    id: row.get(0)?,
                    url: row.get(1)?,
                    title: row.get(2)?,
                    preset: row.get(3)?,
                    source: row.get(4)?,
                    output_path: row.get(5)?,
                    completed_at: row.get(6)?,
                })
            })
            .map_err(|e| e.to_string())?;

        let mut items = Vec::new();
        for r in rows {
            items.push(r.map_err(|e| e.to_string())?);
        }
        Ok(items)
    }

    pub fn delete_history_item(&self, id: &str) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute("DELETE FROM history WHERE id = ?1", [id])
            .map_err(|e| e.to_string())?;
        Ok(())
    }

    pub fn clear_history(&self) -> Result<(), String> {
        let conn = self.conn.lock().map_err(|e| e.to_string())?;
        conn.execute("DELETE FROM history", [])
            .map_err(|e| e.to_string())?;
        Ok(())
    }
}
