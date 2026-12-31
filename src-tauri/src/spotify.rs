use crate::binaries::CREATE_NO_WINDOW;
use serde::Deserialize;
use std::path::Path;
use tokio::process::Command;

#[derive(Debug, Clone)]
pub struct SpotifyTrackInfo {
    pub title: String,
    pub artist: String,
    pub duration_secs: Option<f64>,
}

#[derive(Debug, Clone)]
pub struct SpotifyPlaylistInfo {
    pub name: String,
    pub tracks: Vec<SpotifyTrackInfo>,
}

#[derive(Debug, Deserialize)]
struct YtCandidate {
    webpage_url: Option<String>,
    url: Option<String>,
    title: Option<String>,
    uploader: Option<String>,
    channel: Option<String>,
    duration: Option<f64>,
}

pub fn is_spotify_url(url: &str) -> bool {
    url.contains("open.spotify.com/") || url.starts_with("spotify:")
}

pub fn is_spotify_collection_url(url: &str) -> bool {
    let lower = url.to_lowercase();
    lower.contains("/playlist/")
        || lower.contains("/album/")
        || lower.starts_with("spotify:playlist:")
        || lower.starts_with("spotify:album:")
}

fn extract_spotify_next_data(html: &str) -> Option<serde_json::Value> {
    let start = html.find("<script id=\"__NEXT_DATA__\" type=\"application/json\">")?;
    let rest = &html[start + 51..];
    let end = rest.find("</script>")?;
    serde_json::from_str::<serde_json::Value>(&rest[..end]).ok()
}

/// Extracts playlist or album name and track list from Spotify's public embed page.
pub async fn fetch_spotify_collection(url: &str) -> Result<SpotifyPlaylistInfo, String> {
    let clean_url = url.split('?').next().unwrap_or(url);
    let (kind, id) = if let Some(rest) = clean_url.split("/playlist/").nth(1) {
        ("playlist", rest.split('/').next().unwrap_or(""))
    } else if let Some(rest) = clean_url.split("/album/").nth(1) {
        ("album", rest.split('/').next().unwrap_or(""))
    } else if let Some(rest) = clean_url.strip_prefix("spotify:playlist:") {
        ("playlist", rest.split(':').next().unwrap_or(""))
    } else if let Some(rest) = clean_url.strip_prefix("spotify:album:") {
        ("album", rest.split(':').next().unwrap_or(""))
    } else {
        return Err("Enlace de playlist/álbum de Spotify no válido".to_string());
    };

    if id.is_empty() {
        return Err("No se encontró el ID de la playlist/álbum de Spotify".to_string());
    }

    let embed_url = format!("https://open.spotify.com/embed/{}/{}", kind, id);
    let client = reqwest::Client::builder()
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36")
        .build()
        .map_err(|e| e.to_string())?;

    let html = client
        .get(&embed_url)
        .send()
        .await
        .map_err(|e| e.to_string())?
        .text()
        .await
        .map_err(|e| e.to_string())?;

    let val = extract_spotify_next_data(&html)
        .ok_or_else(|| "No se pudo leer la playlist de Spotify".to_string())?;

    let entity = &val["props"]["pageProps"]["state"]["data"]["entity"];
    let name = entity["name"]
        .as_str()
        .or_else(|| entity["title"].as_str())
        .unwrap_or("Spotify Playlist")
        .to_string();

    let mut tracks = Vec::new();
    if let Some(list) = entity["trackList"].as_array() {
        for item in list {
            let title = item["title"]
                .as_str()
                .or_else(|| item["name"].as_str())
                .unwrap_or("")
                .trim()
                .to_string();
            if title.is_empty() {
                continue;
            }
            let artist = item["subtitle"]
                .as_str()
                .unwrap_or("")
                .split(',')
                .next()
                .unwrap_or("")
                .trim()
                .to_string();
            let duration_secs = item["duration"].as_f64().map(|ms| ms / 1000.0);
            tracks.push(SpotifyTrackInfo {
                title,
                artist,
                duration_secs,
            });
        }
    }

    if tracks.is_empty() {
        return Err("La playlist/álbum de Spotify está vacía o es privada".to_string());
    }

    Ok(SpotifyPlaylistInfo { name, tracks })
}

/// Extracts track title, artist, and optional duration from Spotify's public embed/oembed/page.
pub async fn fetch_spotify_track(url: &str) -> Result<SpotifyTrackInfo, String> {
    let clean_url = url.split('?').next().unwrap_or(url);
    let track_id = clean_url
        .split("/track/")
        .nth(1)
        .and_then(|s| s.split('/').next())
        .ok_or_else(|| "Enlace de track de Spotify no válido".to_string())?;

    let embed_url = format!("https://open.spotify.com/embed/track/{}", track_id);
    let client = reqwest::Client::builder()
        .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36")
        .build()
        .map_err(|e| e.to_string())?;

    let html = client
        .get(&embed_url)
        .send()
        .await
        .map_err(|e| e.to_string())?
        .text()
        .await
        .map_err(|e| e.to_string())?;

    // Spotify embed includes __NEXT_DATA__ JSON with track name, artists, and duration_ms
    if let Some(val) = extract_spotify_next_data(&html) {
        let entity = &val["props"]["pageProps"]["state"]["data"]["entity"];
        let title = entity["name"]
            .as_str()
            .or_else(|| entity["title"].as_str())
            .unwrap_or("")
            .to_string();
        let artist = entity["artists"]
            .as_array()
            .and_then(|a| a.first())
            .and_then(|a| a["name"].as_str())
            .unwrap_or("")
            .to_string();
        let duration_secs = entity["duration"].as_f64().map(|ms| ms / 1000.0);

        if !title.is_empty() {
            return Ok(SpotifyTrackInfo {
                title,
                artist,
                duration_secs,
            });
        }
    }

    // Fallback to Spotify oEmbed API
    let oembed_url = format!("https://open.spotify.com/oembed?url={}", clean_url);
    let oembed: serde_json::Value = client
        .get(&oembed_url)
        .send()
        .await
        .map_err(|e| e.to_string())?
        .json()
        .await
        .map_err(|e| e.to_string())?;

    let title = oembed["title"]
        .as_str()
        .ok_or_else(|| "No se pudo obtener información del track de Spotify".to_string())?
        .to_string();

    Ok(SpotifyTrackInfo {
        title,
        artist: String::new(),
        duration_secs: None,
    })
}

/// Scores YouTube candidates deterministically to avoid covers, live versions, and slowed/reverb edits.
fn score_candidate(cand: &YtCandidate, track: &SpotifyTrackInfo) -> i32 {
    let mut score = 0;
    let cand_title = cand.title.as_deref().unwrap_or("").to_lowercase();
    let track_title = track.title.to_lowercase();
    let artist = track.artist.to_lowercase();
    let channel = cand
        .channel
        .as_deref()
        .or(cand.uploader.as_deref())
        .unwrap_or("")
        .to_lowercase();

    // Boost official topic/VEVO/artist channels
    if channel.ends_with("- topic") {
        score += 45;
    } else if channel.contains("vevo") {
        score += 35;
    }
    if !artist.is_empty() && (channel.contains(&artist) || cand_title.contains(&artist)) {
        score += 25;
    }
    if cand_title.contains(&track_title) {
        score += 20;
    }

    // Penalize unwanted variants unless the Spotify track itself has them
    let noisy_terms = [
        "live",
        "cover",
        "remix",
        "slowed",
        "reverb",
        "karaoke",
        "instrumental",
        "reaction",
        "nightcore",
        "8d audio",
        "sped up",
    ];
    for term in noisy_terms {
        if cand_title.contains(term) && !track_title.contains(term) {
            score -= 40;
        }
    }

    // Duration proximity bonus
    if let (Some(target), Some(actual)) = (track.duration_secs, cand.duration) {
        let diff = (target - actual).abs();
        if diff <= 3.0 {
            score += 30;
        } else if diff <= 8.0 {
            score += 15;
        } else if diff > 30.0 {
            score -= 25;
        }
    }

    score
}

pub async fn resolve_spotify_to_youtube(
    ytdlp_path: &Path,
    track: &SpotifyTrackInfo,
) -> Result<String, String> {
    let query = if track.artist.is_empty() {
        format!("ytsearch5:{} official audio", track.title)
    } else {
        format!("ytsearch5:{} - {} official audio", track.artist, track.title)
    };

    let mut cmd = Command::new(ytdlp_path);
    cmd.args([
        "--dump-json",
        "--flat-playlist",
        "--no-warnings",
        "--socket-timeout",
        "10",
        &query,
    ]);
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let output = cmd.output().await.map_err(|e| e.to_string())?;
    if !output.status.success() {
        return Err("Error buscando el audio en YouTube".to_string());
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let mut best_url: Option<String> = None;
    let mut best_score = i32::MIN;

    for line in stdout.lines() {
        if let Ok(cand) = serde_json::from_str::<YtCandidate>(line) {
            let url = cand.webpage_url.clone().or_else(|| cand.url.clone());
            if let Some(u) = url {
                let s = score_candidate(&cand, track);
                if s > best_score {
                    best_score = s;
                    best_url = Some(u);
                }
            }
        }
    }

    best_url.ok_or_else(|| "No se encontró coincidencia en YouTube para este track".to_string())
}
