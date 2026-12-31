use crate::models::BinaryStatus;
use futures_util::StreamExt;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};

#[cfg(windows)]
pub const CREATE_NO_WINDOW: u32 = 0x0800_0000;

fn find_in_path(exe_name: &str) -> Option<PathBuf> {
    let path_var = std::env::var_os("PATH")?;
    for dir in std::env::split_paths(&path_var) {
        let candidate = dir.join(exe_name);
        if candidate.is_file() {
            return Some(candidate);
        }
    }
    None
}

pub fn resolve_binary(bin_dir: &Path, name: &str) -> Option<PathBuf> {
    let local = bin_dir.join(name);
    if local.is_file() {
        return Some(local);
    }
    if let Ok(exe) = std::env::current_exe() {
        if let Some(parent) = exe.parent() {
            let sibling = parent.join(name);
            if sibling.is_file() {
                return Some(sibling);
            }
        }
    }
    find_in_path(name)
}

pub fn get_status(bin_dir: &Path) -> BinaryStatus {
    let ytdlp = resolve_binary(bin_dir, "yt-dlp.exe");
    let ffmpeg = resolve_binary(bin_dir, "ffmpeg.exe");
    BinaryStatus {
        ytdlp_installed: ytdlp.is_some(),
        ytdlp_path: ytdlp.map(|p| p.to_string_lossy().to_string()),
        ffmpeg_installed: ffmpeg.is_some(),
        ffmpeg_path: ffmpeg.map(|p| p.to_string_lossy().to_string()),
    }
}

async fn download_to_file(url: &str, dest: &Path) -> Result<(), String> {
    let client = reqwest::Client::builder()
        .user_agent("EasyDownloaderV2/0.1")
        .build()
        .map_err(|e| e.to_string())?;

    let resp = client.get(url).send().await.map_err(|e| e.to_string())?;
    if !resp.status().is_success() {
        return Err(format!("HTTP {} al descargar {}", resp.status(), url));
    }

    let tmp = dest.with_extension("tmp");
    let mut file = std::fs::File::create(&tmp).map_err(|e| e.to_string())?;
    let mut stream = resp.bytes_stream();
    while let Some(chunk) = stream.next().await {
        let data = chunk.map_err(|e| e.to_string())?;
        file.write_all(&data).map_err(|e| e.to_string())?;
    }
    file.flush().map_err(|e| e.to_string())?;
    drop(file);
    std::fs::rename(&tmp, dest).map_err(|e| e.to_string())?;
    Ok(())
}

pub async fn update_ytdlp(bin_dir: &Path) -> Result<String, String> {
    let ytdlp = resolve_binary(bin_dir, "yt-dlp.exe")
        .ok_or_else(|| "yt-dlp.exe no está instalado.".to_string())?;

    let mut cmd = tokio::process::Command::new(&ytdlp);
    cmd.arg("-U");
    #[cfg(windows)]
    cmd.creation_flags(CREATE_NO_WINDOW);

    let output = cmd.output().await.map_err(|e| e.to_string())?;
    let stdout = String::from_utf8_lossy(&output.stdout).trim().to_string();
    let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();

    if !output.status.success() {
        let msg = if !stderr.is_empty() {
            stderr
        } else if !stdout.is_empty() {
            stdout
        } else {
            format!("yt-dlp -U salió con código {:?}", output.status.code())
        };
        return Err(msg);
    }

    if stdout.is_empty() {
        Ok("yt-dlp está actualizado.".to_string())
    } else {
        // Return the last meaningful line
        Ok(stdout.lines().last().unwrap_or(&stdout).to_string())
    }
}

pub async fn install_missing(bin_dir: &Path) -> Result<BinaryStatus, String> {
    std::fs::create_dir_all(bin_dir).map_err(|e| e.to_string())?;

    if resolve_binary(bin_dir, "yt-dlp.exe").is_none() {
        let dest = bin_dir.join("yt-dlp.exe");
        download_to_file(
            "https://github.com/yt-dlp/yt-dlp/releases/latest/download/yt-dlp.exe",
            &dest,
        )
        .await?;
    }

    if resolve_binary(bin_dir, "ffmpeg.exe").is_none() {
        let zip_path = bin_dir.join("ffmpeg.zip");
        download_to_file(
            "https://www.gyan.dev/ffmpeg/builds/ffmpeg-release-essentials.zip",
            &zip_path,
        )
        .await?;

        let dest = bin_dir.join("ffmpeg.exe");
        let zip_file = std::fs::File::open(&zip_path).map_err(|e| e.to_string())?;
        let mut archive = zip::ZipArchive::new(zip_file).map_err(|e| e.to_string())?;
        let mut extracted = false;

        for i in 0..archive.len() {
            let mut entry = archive.by_index(i).map_err(|e| e.to_string())?;
            if entry.name().ends_with("/bin/ffmpeg.exe") || entry.name() == "ffmpeg.exe" {
                let mut out = std::fs::File::create(&dest).map_err(|e| e.to_string())?;
                let mut buf = Vec::new();
                entry.read_to_end(&mut buf).map_err(|e| e.to_string())?;
                out.write_all(&buf).map_err(|e| e.to_string())?;
                extracted = true;
                break;
            }
        }
        let _ = std::fs::remove_file(&zip_path);
        if !extracted {
            return Err("No se encontró ffmpeg.exe dentro del archivo descargado".to_string());
        }
    }

    Ok(get_status(bin_dir))
}
