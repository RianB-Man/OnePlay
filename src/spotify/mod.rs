use std::collections::hash_map::RandomState;
use std::hash::{BuildHasher, Hasher};
use std::io::{Read, Write};
use std::net::TcpListener;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{bail, Context, Result};
use reqwest::blocking::Client;
use reqwest::header::{AUTHORIZATION, CONTENT_TYPE, USER_AGENT};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use windows::core::{w, PCWSTR};
use windows::Win32::UI::Shell::ShellExecuteW;
use windows::Win32::UI::WindowsAndMessaging::SW_SHOWNORMAL;

use crate::ytmusic::TrackInfo;

pub const SPOTIFY_REDIRECT_URI: &str = "http://127.0.0.1:28941/callback";
pub const SPOTIFY_BIND_ADDR: &str = "127.0.0.1:28941";
const SPOTIFY_SCOPES: &str =
    "user-read-private playlist-read-private playlist-read-collaborative user-library-read";

#[derive(Debug, Clone)]
pub enum SpotifyTarget {
    Playlist(String),
    Album(String),
    Track(String),
}

#[derive(Debug, Clone)]
pub struct SpotifySeed {
    pub spotify_id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_ms: u64,
    pub thumbnail_url: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SpotifyTokens {
    pub access_token: String,
    pub refresh_token: String,
    pub expires_at_unix: u64,
    pub display_name: String,
}

#[derive(Debug, Clone)]
pub struct SpotifyPlaylistMeta {
    pub id: String,
    pub name: String,
    pub owner: String,
    pub track_count: usize,
}

pub fn seed_to_track(seed: &SpotifySeed) -> TrackInfo {
    let sp_id = seed.spotify_id.trim();
    let video_id = if !sp_id.is_empty() {
        format!("spmatch:{sp_id}")
    } else {
        let key = format!("{}|{}|{}", seed.title, seed.artist, seed.duration_ms);
        let digest = sha256(key.as_bytes());
        format!("spmatch:{}", hex::encode(&digest[..8]))
    };
    TrackInfo {
        video_id,
        title: seed.title.clone(),
        artist: seed.artist.clone(),
        album: seed.album.clone(),
        duration_ms: seed.duration_ms,
        thumbnail_url: seed.thumbnail_url.clone(),
        local_path: None,
    }
}

/// Mendeteksi link atau URI Spotify (`playlist`, `album`, atau `track`).
pub fn parse_spotify_input(input: &str) -> Option<SpotifyTarget> {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return None;
    }

    // Format URI: spotify:playlist:<id>
    if let Some(rest) = trimmed.strip_prefix("spotify:") {
        let mut parts = rest.split(':');
        let kind = parts.next()?;
        let id = parts.next()?.trim();
        if !id.is_empty() {
            return match kind {
                "playlist" => Some(SpotifyTarget::Playlist(id.to_string())),
                "album" => Some(SpotifyTarget::Album(id.to_string())),
                "track" => Some(SpotifyTarget::Track(id.to_string())),
                _ => None,
            };
        }
    }

    if !trimmed.contains("open.spotify.com/") {
        return None;
    }
    let after_host = trimmed.split("open.spotify.com/").nth(1)?;
    let path_only = after_host.split(['?', '#']).next().unwrap_or("");
    let segments: Vec<&str> = path_only
        .split('/')
        .filter(|s| !s.is_empty() && !s.starts_with("intl-") && *s != "embed")
        .collect();

    if segments.len() >= 2 {
        let kind = segments[0];
        let id = segments[1].trim();
        if !id.is_empty() {
            return match kind {
                "playlist" => Some(SpotifyTarget::Playlist(id.to_string())),
                "album" => Some(SpotifyTarget::Album(id.to_string())),
                "track" => Some(SpotifyTarget::Track(id.to_string())),
                _ => None,
            };
        }
    }
    None
}

/// Membuka browser default untuk login OAuth 2.0 PKCE Spotify dan menerima callback lokal.
pub fn run_pkce_oauth(client_id: &str, cancel: &AtomicBool) -> Result<SpotifyTokens> {
    let clean_id = client_id.trim();
    if clean_id.is_empty() {
        bail!("Client ID Spotify belum diisi");
    }

    let verifier_bytes = random_bytes_32();
    let code_verifier = base64url_no_pad(&verifier_bytes);
    let challenge_digest = sha256(code_verifier.as_bytes());
    let code_challenge = base64url_no_pad(&challenge_digest);
    let state_bytes = random_bytes_32();
    let expected_state = base64url_no_pad(&state_bytes[..16]);

    let listener = TcpListener::bind(SPOTIFY_BIND_ADDR).with_context(|| {
        format!("Port {SPOTIFY_BIND_ADDR} sedang dipakai aplikasi lain, tutup dulu lalu coba lagi")
    })?;
    listener
        .set_nonblocking(true)
        .context("Gagal mengonfigurasi listener OAuth Spotify")?;

    let auth_url = format!(
        "https://accounts.spotify.com/authorize?client_id={}&response_type=code&redirect_uri={}&code_challenge_method=S256&code_challenge={}&state={}&scope={}",
        url_encode(clean_id),
        url_encode(SPOTIFY_REDIRECT_URI),
        url_encode(&code_challenge),
        url_encode(&expected_state),
        url_encode(SPOTIFY_SCOPES)
    );
    open_browser_url(&auth_url)?;

    let deadline = std::time::Instant::now() + Duration::from_secs(180);
    let auth_code = loop {
        if cancel.load(Ordering::Relaxed) {
            bail!("Proses login Spotify dibatalkan");
        }
        if std::time::Instant::now() >= deadline {
            bail!("Waktu tunggu login Spotify habis (180 detik)");
        }
        match listener.accept() {
            Ok((mut stream, _)) => {
                let _ = stream.set_read_timeout(Some(Duration::from_secs(3)));
                let mut buf = [0u8; 4096];
                let n = stream.read(&mut buf).unwrap_or(0);
                if n == 0 {
                    continue;
                }
                let req_str = String::from_utf8_lossy(&buf[..n]);
                let first_line = req_str.lines().next().unwrap_or("");
                let target_path = first_line.split_whitespace().nth(1).unwrap_or("/");
                if !target_path.starts_with("/callback") {
                    let _ = stream.write_all(
                        b"HTTP/1.1 404 Not Found\r\nContent-Length: 0\r\nConnection: close\r\n\r\n",
                    );
                    continue;
                }

                let query = target_path.split_once('?').map(|(_, q)| q).unwrap_or("");
                let code = extract_query_param(query, "code");
                let recv_state = extract_query_param(query, "state");
                let err_param = extract_query_param(query, "error");

                if recv_state.as_deref() != Some(expected_state.as_str()) {
                    write_html_response(
                        &mut stream,
                        "400 Bad Request",
                        "OnePlay - Spotify",
                        "State OAuth tidak cocok. Silakan coba Hubungkan ulang dari OnePlay.",
                    );
                    bail!("State OAuth Spotify tidak cocok");
                }
                if let Some(err_name) = err_param {
                    write_html_response(
                        &mut stream,
                        "200 OK",
                        "OnePlay - Spotify",
                        "Login Spotify dibatalkan atau ditolak. Tab ini boleh ditutup.",
                    );
                    bail!("Otorisasi Spotify ditolak: {err_name}");
                }
                let Some(code_val) = code.filter(|c| !c.is_empty()) else {
                    write_html_response(
                        &mut stream,
                        "400 Bad Request",
                        "OnePlay - Spotify",
                        "Kode otorisasi Spotify tidak ditemukan.",
                    );
                    bail!("Kode otorisasi Spotify tidak ditemukan");
                };

                write_html_response(
                    &mut stream,
                    "200 OK",
                    "OnePlay - Spotify",
                    "OnePlay berhasil terhubung ke Spotify. Tab ini boleh ditutup.",
                );
                break code_val;
            }
            Err(e) if e.kind() == std::io::ErrorKind::WouldBlock => {
                std::thread::sleep(Duration::from_millis(80));
            }
            Err(e) => {
                return Err(e).context("Listener OAuth Spotify gagal");
            }
        }
    };
    drop(listener);

    let http = build_http_client()?;
    let form_body = format!(
        "grant_type=authorization_code&code={}&redirect_uri={}&client_id={}&code_verifier={}",
        url_encode(&auth_code),
        url_encode(SPOTIFY_REDIRECT_URI),
        url_encode(clean_id),
        url_encode(&code_verifier)
    );
    let resp = http
        .post("https://accounts.spotify.com/api/token")
        .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(form_body)
        .send()
        .context("Gagal menukar kode OAuth Spotify")?;

    let status = resp.status();
    let json: Value = resp
        .json()
        .context("Gagal membaca respons token Spotify")?;
    if !status.is_success() {
        let msg = json
            .get("error_description")
            .or_else(|| json.get("error"))
            .and_then(Value::as_str)
            .unwrap_or("Permintaan token ditolak Spotify");
        bail!("Spotify OAuth gagal ({status}): {msg}");
    }

    let access_token = json
        .get("access_token")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .context("Access token Spotify kosong")?
        .to_string();
    let refresh_token = json
        .get("refresh_token")
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();
    let expires_in = json.get("expires_in").and_then(Value::as_u64).unwrap_or(3600);
    let expires_at_unix = unix_now().saturating_add(expires_in.saturating_sub(30));
    let display_name = fetch_profile_display_name(&http, &access_token)
        .unwrap_or_else(|| "Akun Spotify".to_string());

    Ok(SpotifyTokens {
        access_token,
        refresh_token,
        expires_at_unix,
        display_name,
    })
}

/// Memastikan token Spotify masih berlaku; otomatis refresh jika mendekati kedaluwarsa.
/// Mengembalikan `Ok(true)` apabila token diperbarui.
pub fn ensure_valid_token(client_id: &str, tokens: &mut SpotifyTokens) -> Result<bool> {
    if !tokens.access_token.trim().is_empty() && unix_now().saturating_add(60) < tokens.expires_at_unix {
        return Ok(false);
    }
    let clean_id = client_id.trim();
    if clean_id.is_empty() {
        bail!("Client ID Spotify belum diisi di Pengaturan");
    }
    if tokens.refresh_token.trim().is_empty() {
        bail!("Sesi Spotify kedaluwarsa, silakan hubungkan ulang di Pengaturan");
    }

    let http = build_http_client()?;
    let form_body = format!(
        "grant_type=refresh_token&refresh_token={}&client_id={}",
        url_encode(tokens.refresh_token.trim()),
        url_encode(clean_id)
    );
    let resp = http
        .post("https://accounts.spotify.com/api/token")
        .header(CONTENT_TYPE, "application/x-www-form-urlencoded")
        .body(form_body)
        .send()
        .context("Gagal memperbarui token Spotify")?;

    let status = resp.status();
    let json: Value = resp
        .json()
        .context("Gagal membaca respons refresh token Spotify")?;
    if !status.is_success() {
        let msg = json
            .get("error_description")
            .or_else(|| json.get("error"))
            .and_then(Value::as_str)
            .unwrap_or("Refresh token ditolak");
        bail!("Sesi Spotify berakhir ({status}): {msg}");
    }

    let new_access = json
        .get("access_token")
        .and_then(Value::as_str)
        .filter(|s| !s.is_empty())
        .context("Access token baru Spotify kosong")?
        .to_string();
    let expires_in = json.get("expires_in").and_then(Value::as_u64).unwrap_or(3600);
    tokens.access_token = new_access;
    tokens.expires_at_unix = unix_now().saturating_add(expires_in.saturating_sub(30));
    if let Some(new_refresh) = json
        .get("refresh_token")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        tokens.refresh_token = new_refresh.to_string();
    }
    Ok(true)
}

pub fn fetch_user_playlists(access_token: &str) -> Result<Vec<SpotifyPlaylistMeta>> {
    let http = build_http_client()?;
    let mut out = Vec::new();
    let mut next_url = Some("https://api.spotify.com/v1/me/playlists?limit=50".to_string());

    while let Some(url) = next_url.take() {
        if out.len() >= 100 {
            break;
        }
        let json = spotify_get_json(&http, &url, access_token)?;
        if let Some(items) = json.get("items").and_then(Value::as_array) {
            for item in items {
                let Some(id) = item.get("id").and_then(Value::as_str).filter(|s| !s.is_empty()) else {
                    continue;
                };
                let name = item
                    .get("name")
                    .and_then(Value::as_str)
                    .unwrap_or("Spotify Playlist")
                    .trim()
                    .to_string();
                let owner = item
                    .pointer("/owner/display_name")
                    .or_else(|| item.pointer("/owner/id"))
                    .and_then(Value::as_str)
                    .unwrap_or("Spotify")
                    .trim()
                    .to_string();
                let track_count = item
                    .pointer("/tracks/total")
                    .and_then(Value::as_u64)
                    .unwrap_or(0) as usize;
                out.push(SpotifyPlaylistMeta {
                    id: id.to_string(),
                    name,
                    owner,
                    track_count,
                });
                if out.len() >= 100 {
                    break;
                }
            }
        }
        next_url = json
            .get("next")
            .and_then(Value::as_str)
            .map(|s| s.to_string());
    }
    Ok(out)
}

pub fn fetch_liked_tracks_api(access_token: &str) -> Result<Vec<SpotifySeed>> {
    let http = build_http_client()?;
    let mut out = Vec::new();
    let mut next_url = Some("https://api.spotify.com/v1/me/tracks?limit=50".to_string());

    while let Some(url) = next_url.take() {
        if out.len() >= 150 {
            break;
        }
        let json = spotify_get_json(&http, &url, access_token)?;
        if let Some(items) = json.get("items").and_then(Value::as_array) {
            for entry in items {
                if let Some(track_val) = entry.get("track") {
                    if let Some(seed) = parse_api_track_obj(track_val, None) {
                        out.push(seed);
                        if out.len() >= 150 {
                            break;
                        }
                    }
                }
            }
        }
        next_url = json
            .get("next")
            .and_then(Value::as_str)
            .map(|s| s.to_string());
    }
    Ok(out)
}

pub fn fetch_playlist_tracks_api(
    access_token: &str,
    playlist_id: &str,
) -> Result<(String, Vec<SpotifySeed>)> {
    let http = build_http_client()?;
    let url = format!(
        "https://api.spotify.com/v1/playlists/{}?fields=name,tracks(items(track(id,name,duration_ms,artists(name),album(name,images(url)))),next)",
        url_encode(playlist_id)
    );
    let first = spotify_get_json(&http, &url, access_token)?;
    let name = first
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or("Spotify Playlist")
        .trim()
        .to_string();

    let mut out = Vec::new();
    if let Some(items) = first.pointer("/tracks/items").and_then(Value::as_array) {
        for entry in items {
            if let Some(seed) = entry.get("track").and_then(|t| parse_api_track_obj(t, None)) {
                out.push(seed);
                if out.len() >= 250 {
                    break;
                }
            }
        }
    }

    let mut next_url = first
        .pointer("/tracks/next")
        .and_then(Value::as_str)
        .map(|s| s.to_string());
    while let Some(page_url) = next_url.take() {
        if out.len() >= 250 {
            break;
        }
        let page = spotify_get_json(&http, &page_url, access_token)?;
        if let Some(items) = page.get("items").and_then(Value::as_array) {
            for entry in items {
                if let Some(seed) = entry.get("track").and_then(|t| parse_api_track_obj(t, None)) {
                    out.push(seed);
                    if out.len() >= 250 {
                        break;
                    }
                }
            }
        }
        next_url = page
            .get("next")
            .and_then(Value::as_str)
            .map(|s| s.to_string());
    }
    Ok((name, out))
}

pub fn fetch_album_tracks_api(
    access_token: &str,
    album_id: &str,
) -> Result<(String, Vec<SpotifySeed>)> {
    let http = build_http_client()?;
    let url = format!("https://api.spotify.com/v1/albums/{}", url_encode(album_id));
    let album_json = spotify_get_json(&http, &url, access_token)?;
    let album_name = album_json
        .get("name")
        .and_then(Value::as_str)
        .unwrap_or("Spotify Album")
        .trim()
        .to_string();
    let cover_url = extract_spotify_image(album_json.get("images"));

    let mut out = Vec::new();
    if let Some(items) = album_json.pointer("/tracks/items").and_then(Value::as_array) {
        for item in items {
            if let Some(mut seed) = parse_api_track_obj(item, Some(&cover_url)) {
                if seed.album.is_empty() {
                    seed.album = album_name.clone();
                }
                out.push(seed);
                if out.len() >= 250 {
                    break;
                }
            }
        }
    }
    let mut next_url = album_json
        .pointer("/tracks/next")
        .and_then(Value::as_str)
        .map(|s| s.to_string());
    while let Some(page_url) = next_url.take() {
        if out.len() >= 250 {
            break;
        }
        let page = spotify_get_json(&http, &page_url, access_token)?;
        if let Some(items) = page.get("items").and_then(Value::as_array) {
            for item in items {
                if let Some(mut seed) = parse_api_track_obj(item, Some(&cover_url)) {
                    if seed.album.is_empty() {
                        seed.album = album_name.clone();
                    }
                    out.push(seed);
                    if out.len() >= 250 {
                        break;
                    }
                }
            }
        }
        next_url = page
            .get("next")
            .and_then(Value::as_str)
            .map(|s| s.to_string());
    }
    Ok((album_name, out))
}

pub fn fetch_track_api(access_token: &str, track_id: &str) -> Result<(String, Vec<SpotifySeed>)> {
    let http = build_http_client()?;
    let url = format!("https://api.spotify.com/v1/tracks/{}", url_encode(track_id));
    let track_json = spotify_get_json(&http, &url, access_token)?;
    let seed = parse_api_track_obj(&track_json, None)
        .context("Metadata lagu Spotify tidak ditemukan")?;
    let title = seed.title.clone();
    Ok((title, vec![seed]))
}

pub fn fetch_spotify_target(
    target: &SpotifyTarget,
    access_token: Option<&str>,
) -> Result<(String, Vec<SpotifySeed>)> {
    if let Some(tok) = access_token.map(str::trim).filter(|s| !s.is_empty()) {
        let api_res = match target {
            SpotifyTarget::Playlist(id) => fetch_playlist_tracks_api(tok, id),
            SpotifyTarget::Album(id) => fetch_album_tracks_api(tok, id),
            SpotifyTarget::Track(id) => fetch_track_api(tok, id),
        };
        if let Ok((name, seeds)) = &api_res {
            if !seeds.is_empty() {
                return Ok((name.clone(), seeds.clone()));
            }
        }
        if let Ok((name, seeds)) = fetch_spotify_embed(target) {
            if !seeds.is_empty() {
                return Ok((name, seeds));
            }
        }
        return api_res;
    }
    fetch_spotify_embed(target)
}

/// Mengambil daftar judul & artis dari halaman embed publik Spotify (tanpa API key).
pub fn fetch_spotify_embed(target: &SpotifyTarget) -> Result<(String, Vec<SpotifySeed>)> {
    let (kind, id) = match target {
        SpotifyTarget::Playlist(id) => ("playlist", id.as_str()),
        SpotifyTarget::Album(id) => ("album", id.as_str()),
        SpotifyTarget::Track(id) => ("track", id.as_str()),
    };
    let url = format!("https://open.spotify.com/embed/{kind}/{id}");
    let http = build_http_client()?;

    let html = http
        .get(&url)
        .header(
            USER_AGENT,
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36",
        )
        .send()
        .context("Gagal mengakses halaman publik Spotify")?
        .error_for_status()
        .context("Playlist/Album Spotify tidak ditemukan atau bersifat Private")?
        .text()
        .context("Gagal membaca HTML Spotify")?;

    let json_str = extract_next_data_json(&html)
        .context("Metadata playlist Spotify tidak ditemukan di halaman embed")?;
    let root: Value =
        serde_json::from_str(json_str).context("Gagal parsing JSON metadata Spotify")?;

    let entity = root
        .pointer("/props/pageProps/state/data/entity")
        .context("Struktur entity Spotify tidak ditemukan")?;

    let name = entity
        .get("name")
        .or_else(|| entity.get("title"))
        .and_then(Value::as_str)
        .unwrap_or("Spotify Playlist")
        .trim()
        .to_string();

    let cover_url = extract_spotify_image(entity.pointer("/coverArt/sources"));

    let mut seeds = Vec::new();
    if let Some(list) = entity.get("trackList").and_then(Value::as_array) {
        for item in list.iter().take(100) {
            let title = item
                .get("title")
                .and_then(Value::as_str)
                .unwrap_or("")
                .trim()
                .to_string();
            let artist_raw = item
                .get("subtitle")
                .and_then(Value::as_str)
                .unwrap_or("")
                .replace('\u{00A0}', " ");
            let artist = artist_raw.trim().to_string();
            let duration_ms = item.get("duration").and_then(Value::as_u64).unwrap_or(0);
            let spotify_id = item
                .get("uri")
                .and_then(Value::as_str)
                .and_then(|u| u.rsplit(':').next())
                .unwrap_or("")
                .trim()
                .to_string();
            if !title.is_empty() {
                seeds.push(SpotifySeed {
                    spotify_id,
                    title,
                    artist,
                    album: String::new(),
                    duration_ms,
                    thumbnail_url: cover_url.clone(),
                });
            }
        }
    } else if matches!(target, SpotifyTarget::Track(_)) {
        let title = entity
            .get("title")
            .or_else(|| entity.get("name"))
            .and_then(Value::as_str)
            .unwrap_or("")
            .trim()
            .to_string();
        let artist = entity
            .get("artists")
            .and_then(Value::as_array)
            .map(|arr| {
                arr.iter()
                    .filter_map(|a| a.get("name").and_then(Value::as_str))
                    .collect::<Vec<_>>()
                    .join(", ")
            })
            .unwrap_or_default();
        let duration_ms = entity.get("duration").and_then(Value::as_u64).unwrap_or(0);
        if !title.is_empty() {
            seeds.push(SpotifySeed {
                spotify_id: id.to_string(),
                title,
                artist,
                album: String::new(),
                duration_ms,
                thumbnail_url: cover_url,
            });
        }
    }

    Ok((name, seeds))
}

fn build_http_client() -> Result<Client> {
    Client::builder()
        .timeout(Duration::from_secs(15))
        .http1_only()
        .pool_max_idle_per_host(0)
        .pool_idle_timeout(Some(Duration::from_secs(1)))
        .build()
        .context("Gagal membuat HTTP client Spotify")
}

fn spotify_get_json(http: &Client, url: &str, access_token: &str) -> Result<Value> {
    let auth = format!("Bearer {access_token}");
    let resp = http
        .get(url)
        .header(AUTHORIZATION, auth)
        .header(
            USER_AGENT,
            "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36",
        )
        .send()
        .context("Request ke Spotify Web API gagal")?;

    let status = resp.status();
    let text = resp.text().unwrap_or_default();
    if !status.is_success() {
        let msg = serde_json::from_str::<Value>(&text)
            .ok()
            .and_then(|v| {
                v.pointer("/error/message")
                    .and_then(Value::as_str)
                    .map(|s| s.to_string())
            })
            .unwrap_or_else(|| format!("HTTP {status}"));
        bail!("Spotify API error ({status}): {msg}");
    }
    serde_json::from_str(&text).context("Gagal parsing respons JSON Spotify API")
}

fn fetch_profile_display_name(http: &Client, access_token: &str) -> Option<String> {
    let json = spotify_get_json(http, "https://api.spotify.com/v1/me", access_token).ok()?;
    json.get("display_name")
        .or_else(|| json.get("id"))
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
}

fn parse_api_track_obj(track: &Value, fallback_cover: Option<&str>) -> Option<SpotifySeed> {
    if track.is_null() {
        return None;
    }
    let title = track
        .get("name")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|s| !s.is_empty())?
        .to_string();

    let spotify_id = track
        .get("id")
        .and_then(Value::as_str)
        .map(str::trim)
        .unwrap_or("")
        .to_string();

    let artist = track
        .get("artists")
        .and_then(Value::as_array)
        .map(|arr| {
            arr.iter()
                .filter_map(|a| a.get("name").and_then(Value::as_str).map(str::trim))
                .filter(|s| !s.is_empty())
                .collect::<Vec<_>>()
                .join(", ")
        })
        .unwrap_or_default();

    let album = track
        .pointer("/album/name")
        .and_then(Value::as_str)
        .unwrap_or("")
        .trim()
        .to_string();

    let duration_ms = track.get("duration_ms").and_then(Value::as_u64).unwrap_or(0);
    let mut thumbnail_url = extract_spotify_image(track.pointer("/album/images"));
    if thumbnail_url.is_empty() {
        if let Some(fb) = fallback_cover {
            thumbnail_url = fb.to_string();
        }
    }

    Some(SpotifySeed {
        spotify_id,
        title,
        artist: if artist.is_empty() {
            "Spotify".to_string()
        } else {
            artist
        },
        album,
        duration_ms,
        thumbnail_url,
    })
}

fn extract_spotify_image(images: Option<&Value>) -> String {
    let Some(arr) = images.and_then(Value::as_array) else {
        return String::new();
    };
    arr.get(1)
        .or_else(|| arr.first())
        .and_then(|img| img.get("url"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

fn extract_next_data_json(html: &str) -> Option<&str> {
    let marker = "id=\"__NEXT_DATA__\"";
    let idx = html.find(marker)?;
    let after_marker = &html[idx..];
    let gt = after_marker.find('>')?;
    let json_start = &after_marker[gt + 1..];
    let end = json_start.find("</script>")?;
    Some(json_start[..end].trim())
}

fn open_browser_url(url: &str) -> Result<()> {
    let wide: Vec<u16> = url.encode_utf16().chain(std::iter::once(0)).collect();
    let res = unsafe {
        ShellExecuteW(
            None,
            w!("open"),
            PCWSTR(wide.as_ptr()),
            None,
            None,
            SW_SHOWNORMAL,
        )
    };
    if (res.0 as isize) <= 32 {
        bail!("Gagal membuka browser untuk login Spotify");
    }
    Ok(())
}

fn write_html_response(stream: &mut std::net::TcpStream, status: &str, title: &str, msg: &str) {
    let body = format!(
        "<!doctype html><html><head><meta charset='utf-8'><title>{title}</title>\
        <style>body{{font-family:'Segoe UI',sans-serif;background:#161311;color:#f3ece3;\
        display:flex;align-items:center;justify-content:center;min-height:100vh;margin:0}}\
        .card{{background:#221d1a;border:1px solid #3a312b;border-radius:14px;padding:28px 34px;\
        max-width:440px;text-align:center}}h2{{margin:0 0 10px;color:#e08a56}}p{{margin:0;line-height:1.5}}</style>\
        </head><body><div class='card'><h2>{title}</h2><p>{msg}</p></div></body></html>"
    );
    let resp = format!(
        "HTTP/1.1 {status}\r\nContent-Type: text/html; charset=utf-8\r\nContent-Length: {}\r\nConnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(resp.as_bytes());
    let _ = stream.flush();
}

fn extract_query_param(query: &str, key: &str) -> Option<String> {
    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            if k == key {
                return Some(url_decode(v));
            }
        }
    }
    None
}

fn url_encode(s: &str) -> String {
    let mut out = String::with_capacity(s.len());
    for &b in s.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else {
            out.push('%');
            let hi = (b >> 4) & 0x0F;
            let lo = b & 0x0F;
            out.push(char::from_digit(hi as u32, 16).unwrap_or('0').to_ascii_uppercase());
            out.push(char::from_digit(lo as u32, 16).unwrap_or('0').to_ascii_uppercase());
        }
    }
    out
}

fn url_decode(s: &str) -> String {
    let bytes = s.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut i = 0;
    while i < bytes.len() {
        if bytes[i] == b'+' {
            out.push(b' ');
            i += 1;
        } else if bytes[i] == b'%' && i + 2 < bytes.len() {
            let h1 = (bytes[i + 1] as char).to_digit(16);
            let h2 = (bytes[i + 2] as char).to_digit(16);
            if let (Some(a), Some(b)) = (h1, h2) {
                out.push(((a << 4) | b) as u8);
                i += 3;
                continue;
            }
            out.push(bytes[i]);
            i += 1;
        } else {
            out.push(bytes[i]);
            i += 1;
        }
    }
    String::from_utf8_lossy(&out).into_owned()
}

fn base64url_no_pad(data: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-_";
    let mut out = String::with_capacity((data.len() * 4).div_ceil(3));
    let mut i = 0;
    while i + 3 <= data.len() {
        let n = ((data[i] as u32) << 16) | ((data[i + 1] as u32) << 8) | (data[i + 2] as u32);
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(TABLE[((n >> 6) & 63) as usize] as char);
        out.push(TABLE[(n & 63) as usize] as char);
        i += 3;
    }
    let rem = data.len() - i;
    if rem == 1 {
        let n = (data[i] as u32) << 16;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
    } else if rem == 2 {
        let n = ((data[i] as u32) << 16) | ((data[i + 1] as u32) << 8);
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(TABLE[((n >> 6) & 63) as usize] as char);
    }
    out
}

fn random_bytes_32() -> [u8; 32] {
    let mut seed = [0u8; 48];
    for chunk in seed[..32].chunks_exact_mut(8) {
        let rs = RandomState::new();
        let mut h = rs.build_hasher();
        h.write_u64(unix_nanos());
        chunk.copy_from_slice(&h.finish().to_le_bytes());
    }
    seed[32..40].copy_from_slice(&unix_nanos().to_le_bytes());
    seed[40..44].copy_from_slice(&std::process::id().to_le_bytes());
    let ptr_val = (&seed as *const u8 as usize) as u32;
    seed[44..48].copy_from_slice(&ptr_val.to_le_bytes());
    sha256(&seed)
}

fn sha256(data: &[u8]) -> [u8; 32] {
    const K: [u32; 64] = [
        0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5,
        0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174,
        0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da,
        0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967,
        0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85,
        0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070,
        0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3,
        0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2,
    ];
    let mut h: [u32; 8] = [
        0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a,
        0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
    ];

    let bit_len = (data.len() as u64).wrapping_mul(8);
    let mut padded = Vec::with_capacity(data.len() + 72);
    padded.extend_from_slice(data);
    padded.push(0x80);
    while (padded.len() % 64) != 56 {
        padded.push(0);
    }
    padded.extend_from_slice(&bit_len.to_be_bytes());

    for block in padded.chunks_exact(64) {
        let mut w = [0u32; 64];
        for i in 0..16 {
            let j = i * 4;
            w[i] = u32::from_be_bytes([block[j], block[j + 1], block[j + 2], block[j + 3]]);
        }
        for i in 16..64 {
            let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3);
            let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10);
            w[i] = w[i - 16]
                .wrapping_add(s0)
                .wrapping_add(w[i - 7])
                .wrapping_add(s1);
        }

        let [mut a, mut b, mut c, mut d, mut e, mut f, mut g, mut hh] = h;
        for i in 0..64 {
            let big_s1 = e.rotate_right(6) ^ e.rotate_right(11) ^ e.rotate_right(25);
            let ch = (e & f) ^ ((!e) & g);
            let temp1 = hh
                .wrapping_add(big_s1)
                .wrapping_add(ch)
                .wrapping_add(K[i])
                .wrapping_add(w[i]);
            let big_s0 = a.rotate_right(2) ^ a.rotate_right(13) ^ a.rotate_right(22);
            let maj = (a & b) ^ (a & c) ^ (b & c);
            let temp2 = big_s0.wrapping_add(maj);

            hh = g;
            g = f;
            f = e;
            e = d.wrapping_add(temp1);
            d = c;
            c = b;
            b = a;
            a = temp1.wrapping_add(temp2);
        }
        h[0] = h[0].wrapping_add(a);
        h[1] = h[1].wrapping_add(b);
        h[2] = h[2].wrapping_add(c);
        h[3] = h[3].wrapping_add(d);
        h[4] = h[4].wrapping_add(e);
        h[5] = h[5].wrapping_add(f);
        h[6] = h[6].wrapping_add(g);
        h[7] = h[7].wrapping_add(hh);
    }

    let mut out = [0u8; 32];
    for (i, word) in h.iter().enumerate() {
        out[i * 4..i * 4 + 4].copy_from_slice(&word.to_be_bytes());
    }
    out
}

fn unix_now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs())
        .unwrap_or(0)
}

fn unix_nanos() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_nanos() as u64)
        .unwrap_or(0)
}
