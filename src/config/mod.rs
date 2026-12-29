pub mod dpapi;

use std::fs;
use std::path::PathBuf;

use anyhow::{Context, Result};
use serde::{Deserialize, Serialize};
use windows::core::w;

use crate::spotify::SpotifyTokens;
use windows::Win32::System::Com::CoTaskMemFree;
use windows::Win32::System::Registry::{
    RegCloseKey, RegDeleteValueW, RegGetValueW, RegOpenKeyExW, RegSetValueExW, HKEY,
    HKEY_CURRENT_USER, KEY_SET_VALUE, REG_SZ, RRF_RT_REG_DWORD,
};
use windows::Win32::UI::Shell::{
    FOLDERID_LocalAppData, FOLDERID_Music, KNOWN_FOLDER_FLAG, SHGetKnownFolderPath,
};

const AUTOSTART_SUBKEY: windows::core::PCWSTR =
    w!(r"Software\Microsoft\Windows\CurrentVersion\Run");
const AUTOSTART_VALUE_NAME: windows::core::PCWSTR = w!("OnePlay");
const OLD_AUTOSTART_VALUE_NAME: windows::core::PCWSTR = w!("YtmLyricPlayer");

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum ThemePreset {
    Auto,
    GlassDark,
    GlassLight,
    Minimal,
    LiquidGlass,
}

impl Default for ThemePreset {
    fn default() -> Self {
        Self::LiquidGlass
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SavedTrack {
    pub video_id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_ms: u64,
    pub thumbnail_url: String,
    #[serde(default)]
    pub local_path: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(default)]
pub struct AppConfig {
    pub x: i32,
    pub y: i32,
    pub width: i32,
    pub height: i32,
    pub opacity: f32,
    pub always_on_top: bool,
    pub click_through: bool,
    pub compact_mode: bool,
    pub theme: ThemePreset,
    pub volume: f32,
    pub autostart: bool,
    pub shuffle: bool,
    pub repeat_mode: u8, // 0 = Off, 1 = All, 2 = One
    pub encrypted_cookie_hex: String,
    #[serde(default = "default_music_folders")]
    pub local_folders: Vec<String>,
    pub last_track: Option<SavedTrack>,
    pub last_position_ms: u64,
    pub saved_queue_index: Option<usize>,
    pub last_playlist_name: String,
    #[serde(default)]
    pub config_version: u8,
    #[serde(default = "default_one")]
    pub playback_rate: f32,
    #[serde(default = "default_one")]
    pub lyric_font_scale: f32,
    #[serde(default)]
    pub spotify_client_id: String,
    #[serde(default)]
    pub encrypted_spotify_tokens_hex: String,
}

fn default_one() -> f32 {
    1.0
}

impl Default for AppConfig {
    fn default() -> Self {
        Self {
            x: 120,
            y: 120,
            width: 920,
            height: 600,
            opacity: 0.92,
            always_on_top: false,
            click_through: false,
            compact_mode: false,
            theme: ThemePreset::GlassDark,
            volume: 0.75,
            autostart: false,
            shuffle: false,
            repeat_mode: 0,
            encrypted_cookie_hex: String::new(),
            local_folders: default_music_folders(),
            last_track: None,
            last_position_ms: 0,
            saved_queue_index: None,
            last_playlist_name: String::new(),
            config_version: 3,
            playback_rate: 1.0,
            lyric_font_scale: 1.0,
            spotify_client_id: String::new(),
            encrypted_spotify_tokens_hex: String::new(),
        }
    }
}

impl AppConfig {
    pub fn app_data_dir() -> Result<PathBuf> {
        let base = unsafe {
            let pwstr = SHGetKnownFolderPath(&FOLDERID_LocalAppData, KNOWN_FOLDER_FLAG(0), None)
                .context("Gagal mendapatkan folder LocalAppData")?;
            let path_str = pwstr.to_string().unwrap_or_default();
            CoTaskMemFree(Some(pwstr.0 as *const _));
            PathBuf::from(path_str)
        };
        let dir = base.join("OnePlay");
        if !dir.exists() {
            fs::create_dir_all(&dir)
                .with_context(|| format!("Gagal membuat direktori {:?}", dir))?;
            let old_dir = base.join("ytm-lyric-player");
            if old_dir.is_dir() {
                for fname in ["config.json", "cache.db"] {
                    let src = old_dir.join(fname);
                    let dst = dir.join(fname);
                    if src.is_file() && !dst.exists() {
                        let _ = fs::copy(&src, &dst);
                    }
                }
            }
        }
        Ok(dir)
    }

    pub fn config_path() -> Result<PathBuf> {
        Ok(Self::app_data_dir()?.join("config.json"))
    }

    pub fn db_path() -> Result<PathBuf> {
        Ok(Self::app_data_dir()?.join("cache.db"))
    }

    pub fn load_or_default() -> Self {
        match Self::config_path() {
            Ok(path) if path.exists() => match fs::read_to_string(&path) {
                Ok(raw) => serde_json::from_str::<Self>(&raw)
                    .map(|mut cfg| {
                        if cfg.config_version == 0 {
                            cfg.always_on_top = false;
                        }
                        if cfg.config_version < 2 {
                            cfg.theme = ThemePreset::LiquidGlass;
                        }
                        if cfg.config_version < 3 {
                            cfg.theme = ThemePreset::GlassDark;
                            if cfg.width < 760 {
                                cfg.width = 920;
                            }
                            if cfg.height < 540 {
                                cfg.height = 600;
                            }
                            cfg.config_version = 3;
                            let _ = cfg.save();
                        }
                        cfg.clamp_values();
                        cfg
                    })
                    .unwrap_or_else(|err| {
                        tracing::warn!("Config rusak, memakai default: {err}");
                        Self::default()
                    }),
                Err(err) => {
                    tracing::warn!("Gagal membaca config, memakai default: {err}");
                    Self::default()
                }
            },
            _ => Self::default(),
        }
    }

    pub fn save(&self) -> Result<()> {
        let path = Self::config_path()?;
        let json = serde_json::to_string_pretty(self)?;
        fs::write(&path, json).with_context(|| format!("Gagal menyimpan config ke {:?}", path))?;
        Ok(())
    }

    pub fn clamp_values(&mut self) {
        self.width = self.width.clamp(300, 2560);
        self.height = self.height.clamp(110, 1440);
        self.opacity = self.opacity.clamp(0.30, 1.0);
        self.volume = self.volume.clamp(0.0, 1.0);
        self.playback_rate = if self.playback_rate.is_finite() {
            self.playback_rate.clamp(0.5, 2.0)
        } else {
            1.0
        };
        self.lyric_font_scale = if self.lyric_font_scale.is_finite() {
            self.lyric_font_scale.clamp(0.85, 1.25)
        } else {
            1.0
        };
        if self.repeat_mode > 2 {
            self.repeat_mode = 0;
        }
    }

    pub fn set_cookie(&mut self, raw_cookie: &str) -> Result<()> {
        let trimmed = raw_cookie.trim();
        if trimmed.is_empty() {
            self.encrypted_cookie_hex.clear();
        } else {
            self.encrypted_cookie_hex = dpapi::protect_string(trimmed)?;
        }
        Ok(())
    }

    pub fn get_cookie(&self) -> Option<String> {
        if self.encrypted_cookie_hex.trim().is_empty() {
            return None;
        }
        match dpapi::unprotect_string(&self.encrypted_cookie_hex) {
            Ok(s) if !s.trim().is_empty() => Some(s),
            Ok(_) => None,
            Err(err) => {
                tracing::warn!("Gagal mendekripsi cookie DPAPI: {err:#}");
                None
            }
        }
    }

    pub fn set_spotify_client_id(&mut self, raw: &str) {
        self.spotify_client_id = raw.trim().to_string();
    }

    pub fn set_spotify_tokens(&mut self, tokens: Option<&SpotifyTokens>) -> Result<()> {
        match tokens {
            None => self.encrypted_spotify_tokens_hex.clear(),
            Some(tok) => {
                let json = serde_json::to_string(tok)
                    .context("Gagal serialisasi token Spotify")?;
                self.encrypted_spotify_tokens_hex = dpapi::protect_string(&json)?;
            }
        }
        Ok(())
    }

    pub fn get_spotify_tokens(&self) -> Option<SpotifyTokens> {
        if self.encrypted_spotify_tokens_hex.trim().is_empty() {
            return None;
        }
        match dpapi::unprotect_string(&self.encrypted_spotify_tokens_hex) {
            Ok(json) if !json.trim().is_empty() => {
                match serde_json::from_str::<SpotifyTokens>(&json) {
                    Ok(t) => Some(t),
                    Err(err) => {
                        tracing::warn!("Gagal parsing token Spotify DPAPI: {err:#}");
                        None
                    }
                }
            }
            Ok(_) => None,
            Err(err) => {
                tracing::warn!("Gagal mendekripsi token Spotify DPAPI: {err:#}");
                None
            }
        }
    }
}

/// Mengembalikan folder Musik default Windows (`%USERPROFILE%\Music`) jika tersedia.
pub fn default_music_folders() -> Vec<String> {
    let path = unsafe {
        SHGetKnownFolderPath(&FOLDERID_Music, KNOWN_FOLDER_FLAG(0), None).ok().map(|pwstr| {
            let s = pwstr.to_string().unwrap_or_default();
            CoTaskMemFree(Some(pwstr.0 as *const _));
            s
        })
    };
    match path {
        Some(p) if !p.trim().is_empty() => vec![p],
        _ => Vec::new(),
    }
}

/// Membaca preferensi tema Windows 11 dari Registry.
pub fn detect_windows_light_theme() -> bool {
    let mut value: u32 = 0;
    let mut size: u32 = std::mem::size_of::<u32>() as u32;
    let err = unsafe {
        RegGetValueW(
            HKEY_CURRENT_USER,
            w!(r"Software\Microsoft\Windows\CurrentVersion\Themes\Personalize"),
            w!("AppsUseLightTheme"),
            RRF_RT_REG_DWORD,
            None,
            Some(&mut value as *mut u32 as *mut core::ffi::c_void),
            Some(&mut size),
        )
    };
    err.0 == 0 && value != 0
}

/// Mengaktifkan atau menonaktifkan autostart aplikasi saat Windows login.
pub fn set_autostart(enabled: bool) -> Result<()> {
    let mut hkey = HKEY::default();
    let err = unsafe {
        RegOpenKeyExW(
            HKEY_CURRENT_USER,
            AUTOSTART_SUBKEY,
            None,
            KEY_SET_VALUE,
            &mut hkey,
        )
    };
    if err.0 != 0 {
        anyhow::bail!("RegOpenKeyExW gagal dengan kode {}", err.0);
    }

    let result = if enabled {
        let _ = unsafe { RegDeleteValueW(hkey, OLD_AUTOSTART_VALUE_NAME) };
        let exe_path = std::env::current_exe().context("Gagal mendapatkan path executable")?;
        let quoted = format!("\"{}\"", exe_path.display());
        let wide: Vec<u16> = quoted.encode_utf16().chain(std::iter::once(0)).collect();
        let bytes: &[u8] =
            unsafe { std::slice::from_raw_parts(wide.as_ptr() as *const u8, wide.len() * 2) };
        let set_err =
            unsafe { RegSetValueExW(hkey, AUTOSTART_VALUE_NAME, None, REG_SZ, Some(bytes)) };
        if set_err.0 != 0 {
            Err(anyhow::anyhow!("RegSetValueExW gagal dengan kode {}", set_err.0))
        } else {
            Ok(())
        }
    } else {
        let _ = unsafe { RegDeleteValueW(hkey, OLD_AUTOSTART_VALUE_NAME) };
        let del_err = unsafe { RegDeleteValueW(hkey, AUTOSTART_VALUE_NAME) };
        // ERROR_FILE_NOT_FOUND (2) dianggap sukses saat disable
        if del_err.0 != 0 && del_err.0 != 2 {
            Err(anyhow::anyhow!(
                "RegDeleteValueW gagal dengan kode {}",
                del_err.0
            ))
        } else {
            Ok(())
        }
    };

    unsafe {
        let _ = RegCloseKey(hkey);
    }
    result
}
