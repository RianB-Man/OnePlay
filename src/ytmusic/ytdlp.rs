use std::os::windows::process::CommandExt;
use std::path::PathBuf;
use std::process::Command;

use thiserror::Error;
use windows::Win32::System::Threading::CREATE_NO_WINDOW;

#[derive(Debug, Error)]
pub enum YtdlpError {
    #[error("yt-dlp.exe tidak ditemukan di folder aplikasi maupun PATH")]
    NotFound,
    #[error("Gagal menjalankan yt-dlp.exe: {0}")]
    SpawnFailed(#[from] std::io::Error),
    #[error("yt-dlp gagal (kode {code}): {stderr}")]
    Failed { code: i32, stderr: String },
    #[error("yt-dlp tidak mengembalikan URL stream audio")]
    EmptyOutput,
}

fn find_ytdlp_binary() -> PathBuf {
    if let Ok(exe) = std::env::current_exe() {
        if let Some(dir) = exe.parent() {
            let local = dir.join("yt-dlp.exe");
            if local.exists() {
                return local;
            }
        }
    }
    if let Ok(local_app_data) = std::env::var("LOCALAPPDATA") {
        let base = PathBuf::from(local_app_data).join("Microsoft").join("WinGet");
        let link = base.join("Links").join("yt-dlp.exe");
        if link.exists() {
            return link;
        }
        let pkg = base
            .join("Packages")
            .join("yt-dlp.yt-dlp_Microsoft.Winget.Source_8wekyb3d8bbwe")
            .join("yt-dlp.exe");
        if pkg.exists() {
            return pkg;
        }
    }
    PathBuf::from("yt-dlp.exe")
}

/// Mengambil URL stream audio-only (prioritas WebM/Opus HTTPS untuk MediaPlayer Windows 11, fallback M4A/HTTPS).
/// Subproses langsung berakhir setelah URL dibaca sehingga tidak memakan RAM.
pub fn resolve_audio_stream_url(video_id: &str) -> Result<String, YtdlpError> {
    let bin = find_ytdlp_binary();
    let watch_url = format!("https://music.youtube.com/watch?v={video_id}");

    let output = Command::new(&bin)
        .args([
            "-f",
            "bestaudio[ext=webm][protocol^=https]/bestaudio[ext=m4a][protocol^=https]/bestaudio[protocol^=https]/bestaudio",
            "--no-playlist",
            "--no-warnings",
            "-g",
            &watch_url,
        ])
        .creation_flags(CREATE_NO_WINDOW.0)
        .output()
        .map_err(|err| {
            if err.kind() == std::io::ErrorKind::NotFound {
                YtdlpError::NotFound
            } else {
                YtdlpError::SpawnFailed(err)
            }
        })?;

    if !output.status.success() {
        let stderr = String::from_utf8_lossy(&output.stderr).trim().to_string();
        return Err(YtdlpError::Failed {
            code: output.status.code().unwrap_or(-1),
            stderr,
        });
    }

    let stdout = String::from_utf8_lossy(&output.stdout);
    let url = stdout
        .lines()
        .map(str::trim)
        .find(|line| line.starts_with("http://") || line.starts_with("https://"))
        .ok_or(YtdlpError::EmptyOutput)?;

    Ok(url.to_string())
}

/// Memperbarui `yt-dlp.exe` menggunakan perintah `yt-dlp -U`.
pub fn update_ytdlp() -> Result<String, YtdlpError> {
    let bin = find_ytdlp_binary();
    let output = Command::new(&bin)
        .arg("-U")
        .creation_flags(CREATE_NO_WINDOW.0)
        .output()
        .map_err(|err| {
            if err.kind() == std::io::ErrorKind::NotFound {
                YtdlpError::NotFound
            } else {
                YtdlpError::SpawnFailed(err)
            }
        })?;

    let msg = format!(
        "{} {}",
        String::from_utf8_lossy(&output.stdout).trim(),
        String::from_utf8_lossy(&output.stderr).trim()
    )
    .trim()
    .to_string();

    if !output.status.success() {
        return Err(YtdlpError::Failed {
            code: output.status.code().unwrap_or(-1),
            stderr: msg,
        });
    }

    Ok(if msg.is_empty() {
        "yt-dlp sudah versi terbaru".to_string()
    } else {
        msg
    })
}
