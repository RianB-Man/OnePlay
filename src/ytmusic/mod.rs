pub mod ytdlp;

use std::time::{Duration, SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};
use reqwest::blocking::Client;
use reqwest::header::{HeaderMap, HeaderValue, AUTHORIZATION, COOKIE, ORIGIN, REFERER, USER_AGENT};
use serde_json::{json, Value};
use sha1::{Digest, Sha1};

const YTM_ORIGIN: &str = "https://music.youtube.com";
const YTM_SEARCH_URL: &str = "https://music.youtube.com/youtubei/v1/search?prettyPrint=false";
const YTM_BROWSE_URL: &str = "https://music.youtube.com/youtubei/v1/browse?prettyPrint=false";
const YT_WEB_ORIGIN: &str = "https://www.youtube.com";
const YT_WEB_BROWSE_URL: &str = "https://www.youtube.com/youtubei/v1/browse?prettyPrint=false";

#[derive(Debug, Clone)]
pub struct TrackInfo {
    pub video_id: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub duration_ms: u64,
    pub thumbnail_url: String,
    pub local_path: Option<String>,
}

impl TrackInfo {
    pub fn is_local(&self) -> bool {
        self.local_path.is_some()
    }
}

#[derive(Debug, Clone)]
pub struct PlaylistInfo {
    pub browse_id: String,
    pub title: String,
    pub subtitle: String,
    pub is_album: bool,
}

#[derive(Debug, Clone)]
pub enum SearchItem {
    Track(TrackInfo),
    Playlist(PlaylistInfo),
}

#[derive(Debug, Clone)]
pub enum ParsedQuery {
    PlaylistBrowseId(String),
    SingleVideoId(String),
    TextSearch(String),
}

/// Mendeteksi apakah input kotak pencarian berupa link/ID playlist YTM, link video, atau teks pencarian biasa.
pub fn parse_search_input(input: &str) -> ParsedQuery {
    let trimmed = input.trim();
    if trimmed.is_empty() {
        return ParsedQuery::TextSearch(String::new());
    }

    // 1. Cek query parameter `list=...` pada URL YouTube / YouTube Music
    if let Some(list_id) = extract_url_param(trimmed, "list") {
        let clean = list_id.trim();
        if !clean.is_empty() {
            let browse_id = if clean.starts_with("VL") || clean.starts_with("MPRE") {
                clean.to_string()
            } else {
                format!("VL{clean}")
            };
            return ParsedQuery::PlaylistBrowseId(browse_id);
        }
    }

    // 2. Cek URL browse langsung seperti https://music.youtube.com/browse/MPRE... atau /VL...
    if let Some(idx) = trimmed.find("/browse/") {
        let after = &trimmed[idx + 8..];
        let id = after.split(['?', '&', '/', '#']).next().unwrap_or("").trim();
        if id.starts_with("VL") || id.starts_with("MPRE") {
            return ParsedQuery::PlaylistBrowseId(id.to_string());
        }
    }

    // 3. Cek raw browseId / playlistId tanpa spasi
    if !trimmed.contains(' ') && !trimmed.contains("://") {
        let is_id_chars = trimmed
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b == b'-' || b == b'_');
        if is_id_chars && trimmed.len() >= 10 && (trimmed.starts_with("VL") || trimmed.starts_with("MPRE")) {
            return ParsedQuery::PlaylistBrowseId(trimmed.to_string());
        }
        if is_id_chars
            && trimmed.len() >= 12
            && (trimmed.starts_with("PL")
                || trimmed.starts_with("UU")
                || trimmed.starts_with("RD")
                || trimmed.starts_with("RDCLAK5uy_")
                || trimmed.starts_with("OLAK5uy_"))
        {
            return ParsedQuery::PlaylistBrowseId(format!("VL{trimmed}"));
        }
    }

    // 4. Cek link video satuan (watch?v=... atau youtu.be/...)
    if let Some(vid) = extract_url_param(trimmed, "v") {
        if vid.len() == 11 {
            return ParsedQuery::SingleVideoId(vid);
        }
    }
    if let Some(idx) = trimmed.find("youtu.be/") {
        let after = &trimmed[idx + 9..];
        let vid = after.split(['?', '&', '/', '#']).next().unwrap_or("").trim();
        if vid.len() == 11 {
            return ParsedQuery::SingleVideoId(vid.to_string());
        }
    }

    ParsedQuery::TextSearch(trimmed.to_string())
}

fn extract_url_param(url: &str, key: &str) -> Option<String> {
    let (_, query) = url.split_once('?')?;
    for pair in query.split('&') {
        if let Some((k, v)) = pair.split_once('=') {
            if k == key {
                let val = v.split('#').next().unwrap_or(v).trim();
                if !val.is_empty() {
                    return Some(val.to_string());
                }
            }
        }
    }
    None
}

#[derive(Clone)]
pub struct YtmClient {
    http: Client,
}

impl YtmClient {
    pub fn new() -> Result<Self> {
        let http = Client::builder()
            .timeout(Duration::from_secs(15))
            .http1_only()
            .pool_max_idle_per_host(0)
            .pool_idle_timeout(Some(Duration::from_secs(1)))
            .user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36")
            .build()
            .context("Gagal membuat HTTP client YTM")?;
        Ok(Self { http })
    }

    pub fn search_items(&self, query: &str, cookie: Option<&str>) -> Result<Vec<SearchItem>> {
        let trimmed = query.trim();
        if trimmed.is_empty() {
            return Ok(Vec::new());
        }

        let body = json!({
            "context": innertube_context(),
            "query": trimmed
        });
        let headers = build_ytm_headers(cookie)?;
        let resp: Value = self
            .http
            .post(YTM_SEARCH_URL)
            .headers(headers)
            .json(&body)
            .send()
            .context("Request pencarian YouTube Music gagal")?
            .error_for_status()
            .context("Status HTTP error dari YouTube Music")?
            .json()
            .context("Gagal parsing JSON pencarian YouTube Music")?;

        let mut tracks = Vec::new();
        let mut playlists = Vec::new();
        collect_search_items(&resp, &mut tracks, &mut playlists);
        dedup_tracks(&mut tracks);
        dedup_playlists(&mut playlists);

        let mut combined = Vec::with_capacity(tracks.len().min(20) + playlists.len().min(8));
        for p in playlists.into_iter().take(6) {
            combined.push(SearchItem::Playlist(p));
        }
        for t in tracks.into_iter().take(20) {
            combined.push(SearchItem::Track(t));
        }
        Ok(combined)
    }

    pub fn find_best_match(
        &self,
        title: &str,
        artist: &str,
        target_duration_ms: u64,
        cookie: Option<&str>,
    ) -> Option<TrackInfo> {
        let primary_artist = artist.split(',').next().unwrap_or(artist).trim();
        let query = if primary_artist.is_empty() {
            title.to_string()
        } else {
            format!("{primary_artist} {title}")
        };
        let items = self.search_items(&query, cookie).ok()?;
        let tracks: Vec<TrackInfo> = items
            .into_iter()
            .filter_map(|item| match item {
                SearchItem::Track(t) => Some(t),
                SearchItem::Playlist(_) => None,
            })
            .collect();
        if tracks.is_empty() {
            return None;
        }
        if target_duration_ms == 0 {
            return tracks.into_iter().next();
        }
        tracks.into_iter().min_by_key(|t| {
            if t.duration_ms == 0 {
                30_000
            } else {
                t.duration_ms.abs_diff(target_duration_ms)
            }
        })
    }

    pub fn fetch_playlist_tracks(
        &self,
        browse_id: &str,
        cookie: Option<&str>,
    ) -> Result<(String, Vec<TrackInfo>)> {
        let primary = self.fetch_ytm_playlist_tracks(browse_id, cookie);
        let need_web_fallback = match &primary {
            Ok((_, list)) => list.is_empty(),
            Err(_) => true,
        };
        if need_web_fallback {
            if let Ok((web_title, web_tracks)) = self.fetch_youtube_web_playlist_tracks(browse_id, cookie) {
                if !web_tracks.is_empty() {
                    return Ok((web_title, web_tracks));
                }
            }
        }
        primary
    }

    fn fetch_ytm_playlist_tracks(
        &self,
        browse_id: &str,
        cookie: Option<&str>,
    ) -> Result<(String, Vec<TrackInfo>)> {
        let body = json!({
            "context": innertube_context(),
            "browseId": browse_id
        });
        let headers = build_ytm_headers(cookie)?;
        let resp: Value = self
            .http
            .post(YTM_BROWSE_URL)
            .headers(headers)
            .json(&body)
            .send()
            .context("Request playlist YouTube Music gagal")?
            .error_for_status()
            .context("Status HTTP error saat memuat playlist YTM")?
            .json()
            .context("Gagal parsing JSON playlist YTM")?;

        let playlist_title = extract_browse_title(&resp).unwrap_or_else(|| "Playlist YTM".to_string());
        let mut tracks = Vec::new();
        collect_tracks_from_value(&resp, &mut tracks);
        dedup_tracks(&mut tracks);
        tracks.truncate(100);
        Ok((playlist_title, tracks))
    }

    fn fetch_youtube_web_playlist_tracks(
        &self,
        browse_id: &str,
        cookie: Option<&str>,
    ) -> Result<(String, Vec<TrackInfo>)> {
        let web_browse_id = if browse_id.starts_with("VL")
            || browse_id.starts_with("MPRE")
            || browse_id.starts_with("FE")
        {
            browse_id.to_string()
        } else {
            format!("VL{browse_id}")
        };
        let body = json!({
            "context": {
                "client": {
                    "clientName": "WEB",
                    "clientVersion": "2.20260101.00.00",
                    "hl": "en",
                    "gl": "US"
                }
            },
            "browseId": web_browse_id
        });
        let headers = build_yt_web_headers(cookie)?;
        let resp: Value = self
            .http
            .post(YT_WEB_BROWSE_URL)
            .headers(headers)
            .json(&body)
            .send()
            .context("Request playlist YouTube gagal")?
            .error_for_status()
            .context("Status HTTP error saat memuat playlist YouTube")?
            .json()
            .context("Gagal parsing JSON playlist YouTube")?;

        let playlist_title =
            extract_yt_web_playlist_title(&resp).unwrap_or_else(|| "Playlist YouTube".to_string());
        let mut tracks = Vec::new();
        collect_yt_web_playlist_tracks(&resp, &mut tracks);
        dedup_tracks(&mut tracks);
        tracks.truncate(100);
        Ok((playlist_title, tracks))
    }

    pub fn fetch_liked_songs(&self, cookie: &str) -> Result<Vec<SearchItem>> {
        let body = json!({
            "context": innertube_context(),
            "browseId": "FEmusic_liked_videos"
        });
        let headers = build_ytm_headers(Some(cookie))?;
        let resp: Value = self
            .http
            .post(YTM_BROWSE_URL)
            .headers(headers)
            .json(&body)
            .send()
            .context("Request library YouTube Music gagal")?
            .error_for_status()
            .context("Status HTTP error saat memuat library (cek cookie)")?
            .json()
            .context("Gagal parsing JSON library YouTube Music")?;

        let mut results = Vec::new();
        collect_tracks_from_value(&resp, &mut results);
        dedup_tracks(&mut results);
        results.truncate(60);
        Ok(results.into_iter().map(SearchItem::Track).collect())
    }

    pub fn fetch_user_playlists(&self, cookie: &str) -> Result<Vec<SearchItem>> {
        let body = json!({
            "context": innertube_context(),
            "browseId": "FEmusic_liked_playlists"
        });
        let headers = build_ytm_headers(Some(cookie))?;
        let resp: Value = self
            .http
            .post(YTM_BROWSE_URL)
            .headers(headers)
            .json(&body)
            .send()
            .context("Request daftar playlist YouTube Music gagal")?
            .error_for_status()
            .context("Status HTTP error saat memuat playlist akun (cek cookie)")?
            .json()
            .context("Gagal parsing JSON playlist akun YouTube Music")?;

        let mut playlists = Vec::new();
        collect_playlists_from_value(&resp, &mut playlists);
        dedup_playlists(&mut playlists);
        playlists.truncate(50);
        Ok(playlists.into_iter().map(SearchItem::Playlist).collect())
    }

    pub fn download_bytes(&self, url: &str) -> Result<Vec<u8>> {
        let resp = self
            .http
            .get(url)
            .header(USER_AGENT, "Mozilla/5.0 (Windows NT 10.0; Win64; x64)")
            .send()
            .context("Gagal mengunduh thumbnail")?
            .error_for_status()
            .context("Status HTTP error saat mengunduh thumbnail")?;
        let bytes = resp.bytes().context("Gagal membaca body thumbnail")?;
        Ok(bytes.to_vec())
    }
}

fn innertube_context() -> Value {
    json!({
        "client": {
            "clientName": "WEB_REMIX",
            "clientVersion": "1.20260101.01.00",
            "hl": "en",
            "gl": "US"
        }
    })
}

fn build_origin_headers(origin: &'static str, referer: &'static str, cookie: Option<&str>) -> HeaderMap {
    let mut headers = HeaderMap::new();
    headers.insert(ORIGIN, HeaderValue::from_static(origin));
    headers.insert(REFERER, HeaderValue::from_static(referer));
    headers.insert("X-Origin", HeaderValue::from_static(origin));

    if let Some(raw) = cookie.map(str::trim).filter(|s| !s.is_empty()) {
        if let Ok(val) = HeaderValue::from_str(raw) {
            headers.insert(COOKIE, val);
        }
        if let Some(sapisid) = extract_cookie_field(raw, "__Secure-3PAPISID")
            .or_else(|| extract_cookie_field(raw, "SAPISID"))
        {
            let ts = SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map(|d| d.as_secs())
                .unwrap_or(0);
            let input = format!("{ts} {sapisid} {origin}");
            let mut hasher = Sha1::new();
            hasher.update(input.as_bytes());
            let hash_hex = hex::encode(hasher.finalize());
            let auth = format!("SAPISIDHASH {ts}_{hash_hex}");
            if let Ok(val) = HeaderValue::from_str(&auth) {
                headers.insert(AUTHORIZATION, val);
            }
        }
    }
    headers
}

fn build_ytm_headers(cookie: Option<&str>) -> Result<HeaderMap> {
    Ok(build_origin_headers(YTM_ORIGIN, "https://music.youtube.com/", cookie))
}

fn build_yt_web_headers(cookie: Option<&str>) -> Result<HeaderMap> {
    let mut headers = build_origin_headers(YT_WEB_ORIGIN, "https://www.youtube.com/", cookie);
    headers.insert("X-YouTube-Client-Name", HeaderValue::from_static("1"));
    headers.insert(
        "X-YouTube-Client-Version",
        HeaderValue::from_static("2.20260101.00.00"),
    );
    Ok(headers)
}

fn extract_cookie_field<'a>(cookie: &'a str, key: &str) -> Option<&'a str> {
    for part in cookie.split(';') {
        let trimmed = part.trim();
        if let Some((k, v)) = trimmed.split_once('=') {
            if k.trim() == key {
                return Some(v.trim());
            }
        }
    }
    None
}

fn extract_browse_title(val: &Value) -> Option<String> {
    let hdr = val.pointer("/contents/twoColumnBrowseResultsRenderer/tabs/0/tabRenderer/content/sectionListRenderer/contents/0/musicResponsiveHeaderRenderer")
        .or_else(|| val.pointer("/header/musicDetailHeaderRenderer"));
    let runs = hdr?.pointer("/title/runs")?.as_array()?;
    let title: String = runs
        .iter()
        .filter_map(|r| r.get("text").and_then(Value::as_str))
        .collect();
    if title.trim().is_empty() {
        None
    } else {
        Some(title.trim().to_string())
    }
}

fn extract_yt_web_playlist_title(val: &Value) -> Option<String> {
    let direct_candidates = [
        val.pointer("/metadata/playlistMetadataRenderer/title"),
        val.pointer("/header/playlistHeaderRenderer/title/simpleText"),
        val.pointer("/header/playlistHeaderRenderer/title/runs/0/text"),
        val.pointer("/header/pageHeaderRenderer/pageTitle"),
        val.pointer("/microformat/microformatDataRenderer/title"),
    ];
    for cand in direct_candidates.into_iter().flatten() {
        if let Some(s) = cand.as_str().map(str::trim).filter(|s| !s.is_empty()) {
            return Some(s.to_string());
        }
    }
    extract_browse_title(val)
}

fn collect_yt_web_playlist_tracks(val: &Value, out: &mut Vec<TrackInfo>) {
    match val {
        Value::Object(map) => {
            if let Some(renderer) = map
                .get("playlistVideoRenderer")
                .or_else(|| map.get("playlistPanelVideoRenderer"))
            {
                if let Some(track) = parse_yt_playlist_video_renderer(renderer) {
                    out.push(track);
                }
            }
            for child in map.values() {
                collect_yt_web_playlist_tracks(child, out);
            }
        }
        Value::Array(arr) => {
            for item in arr {
                collect_yt_web_playlist_tracks(item, out);
            }
        }
        _ => {}
    }
}

fn value_runs_or_simple_text(val: Option<&Value>) -> String {
    let Some(v) = val else {
        return String::new();
    };
    if let Some(s) = v.get("simpleText").and_then(Value::as_str) {
        return s.trim().to_string();
    }
    if let Some(runs) = v.get("runs").and_then(Value::as_array) {
        return join_runs(runs);
    }
    String::new()
}

fn parse_yt_playlist_video_renderer(v: &Value) -> Option<TrackInfo> {
    let video_id = v
        .get("videoId")
        .and_then(Value::as_str)
        .map(str::trim)
        .filter(|id| !id.is_empty())?
        .to_string();

    let title = value_runs_or_simple_text(v.get("title"));
    if title.is_empty() || title == "[Deleted video]" || title == "[Private video]" {
        return None;
    }

    let artist = {
        let short_byline = value_runs_or_simple_text(v.get("shortBylineText"));
        if !short_byline.is_empty() {
            short_byline
        } else {
            let long_byline = value_runs_or_simple_text(v.get("longBylineText"));
            if !long_byline.is_empty() {
                long_byline
            } else {
                let owner = value_runs_or_simple_text(v.get("ownerText"));
                if !owner.is_empty() {
                    owner
                } else {
                    "YouTube".to_string()
                }
            }
        }
    };

    let duration_ms = v
        .get("lengthSeconds")
        .and_then(Value::as_str)
        .and_then(|s| s.trim().parse::<u64>().ok())
        .map(|s| s * 1000)
        .or_else(|| {
            let dur_str = value_runs_or_simple_text(v.get("lengthText"));
            parse_duration_text(&dur_str)
        })
        .unwrap_or(0);

    let thumbnail_url = v
        .pointer("/thumbnail/thumbnails")
        .and_then(Value::as_array)
        .and_then(|arr| arr.last().or_else(|| arr.first()))
        .and_then(|t| t.get("url"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string();

    Some(TrackInfo {
        video_id,
        title,
        artist,
        album: String::new(),
        duration_ms,
        thumbnail_url,
        local_path: None,
    })
}

fn collect_search_items(val: &Value, tracks: &mut Vec<TrackInfo>, playlists: &mut Vec<PlaylistInfo>) {
    match val {
        Value::Object(map) => {
            if let Some(renderer) = map.get("musicResponsiveListItemRenderer") {
                if let Some(track) = parse_responsive_item(renderer) {
                    tracks.push(track);
                } else if let Some(pl) = parse_responsive_playlist(renderer) {
                    playlists.push(pl);
                }
            }
            if let Some(card) = map.get("musicCardShelfRenderer") {
                if let Some(track) = parse_card_shelf(card) {
                    tracks.push(track);
                } else if let Some(pl) = parse_card_playlist(card) {
                    playlists.push(pl);
                }
            }
            for child in map.values() {
                collect_search_items(child, tracks, playlists);
            }
        }
        Value::Array(arr) => {
            for item in arr {
                collect_search_items(item, tracks, playlists);
            }
        }
        _ => {}
    }
}

fn collect_playlists_from_value(val: &Value, out: &mut Vec<PlaylistInfo>) {
    match val {
        Value::Object(map) => {
            if let Some(two_row) = map.get("musicTwoRowItemRenderer") {
                if let Some(pl) = parse_two_row_playlist(two_row) {
                    out.push(pl);
                }
            }
            if let Some(renderer) = map.get("musicResponsiveListItemRenderer") {
                if let Some(pl) = parse_responsive_playlist(renderer) {
                    out.push(pl);
                }
            }
            for child in map.values() {
                collect_playlists_from_value(child, out);
            }
        }
        Value::Array(arr) => {
            for item in arr {
                collect_playlists_from_value(item, out);
            }
        }
        _ => {}
    }
}

fn collect_tracks_from_value(val: &Value, out: &mut Vec<TrackInfo>) {
    match val {
        Value::Object(map) => {
            if let Some(renderer) = map.get("musicResponsiveListItemRenderer") {
                if let Some(track) = parse_responsive_item(renderer) {
                    out.push(track);
                }
            }
            if let Some(card) = map.get("musicCardShelfRenderer") {
                if let Some(track) = parse_card_shelf(card) {
                    out.push(track);
                }
            }
            for child in map.values() {
                collect_tracks_from_value(child, out);
            }
        }
        Value::Array(arr) => {
            for item in arr {
                collect_tracks_from_value(item, out);
            }
        }
        _ => {}
    }
}

fn is_playable_browse_id(id: &str) -> bool {
    (id.starts_with("VL") && id != "VLLM" && id != "VLSE") || id.starts_with("MPRE")
}

fn parse_responsive_playlist(renderer: &Value) -> Option<PlaylistInfo> {
    let browse_id = renderer
        .pointer("/navigationEndpoint/browseEndpoint/browseId")
        .and_then(Value::as_str)
        .or_else(|| {
            renderer
                .pointer("/flexColumns/0/musicResponsiveListItemFlexColumnRenderer/text/runs/0/navigationEndpoint/browseEndpoint/browseId")
                .and_then(Value::as_str)
        })?;
    if !is_playable_browse_id(browse_id) {
        return None;
    }

    let title = renderer
        .pointer("/flexColumns/0/musicResponsiveListItemFlexColumnRenderer/text/runs/0/text")
        .and_then(Value::as_str)
        .unwrap_or("Playlist")
        .to_string();

    let subtitle_runs = renderer
        .pointer("/flexColumns/1/musicResponsiveListItemFlexColumnRenderer/text/runs")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let subtitle = join_runs(subtitle_runs);
    let is_album = browse_id.starts_with("MPRE");

    Some(PlaylistInfo {
        browse_id: browse_id.to_string(),
        title,
        subtitle: if subtitle.is_empty() {
            if is_album {
                "Album YouTube Music".to_string()
            } else {
                "Playlist YouTube Music".to_string()
            }
        } else {
            subtitle
        },
        is_album,
    })
}

fn parse_card_playlist(card: &Value) -> Option<PlaylistInfo> {
    let browse_id = card
        .pointer("/title/runs/0/navigationEndpoint/browseEndpoint/browseId")
        .and_then(Value::as_str)
        .or_else(|| {
            card.pointer("/onTap/browseEndpoint/browseId")
                .and_then(Value::as_str)
        })?;
    if !is_playable_browse_id(browse_id) {
        return None;
    }
    let title = card
        .pointer("/title/runs/0/text")
        .and_then(Value::as_str)
        .unwrap_or("Playlist")
        .to_string();
    let subtitle_runs = card
        .pointer("/subtitle/runs")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let subtitle = join_runs(subtitle_runs);
    Some(PlaylistInfo {
        browse_id: browse_id.to_string(),
        title,
        subtitle,
        is_album: browse_id.starts_with("MPRE"),
    })
}

fn parse_two_row_playlist(two_row: &Value) -> Option<PlaylistInfo> {
    let browse_id = two_row
        .pointer("/navigationEndpoint/browseEndpoint/browseId")
        .and_then(Value::as_str)?;
    if !is_playable_browse_id(browse_id) {
        return None;
    }
    let title = two_row
        .pointer("/title/runs/0/text")
        .and_then(Value::as_str)
        .unwrap_or("Playlist")
        .to_string();
    let subtitle_runs = two_row
        .pointer("/subtitle/runs")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[]);
    let subtitle = join_runs(subtitle_runs);
    Some(PlaylistInfo {
        browse_id: browse_id.to_string(),
        title,
        subtitle: if subtitle.is_empty() {
            "Playlist Saya".to_string()
        } else {
            subtitle
        },
        is_album: browse_id.starts_with("MPRE"),
    })
}

fn join_runs(runs: &[Value]) -> String {
    let parts: Vec<&str> = runs
        .iter()
        .filter_map(|r| r.get("text").and_then(Value::as_str))
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .collect();
    parts.join(" ")
}

fn parse_card_shelf(card: &Value) -> Option<TrackInfo> {
    let video_id = card
        .pointer("/title/runs/0/navigationEndpoint/watchEndpoint/videoId")
        .and_then(Value::as_str)
        .or_else(|| {
            card.pointer("/onTap/watchEndpoint/videoId")
                .and_then(Value::as_str)
        })?
        .to_string();

    let title = card
        .pointer("/title/runs/0/text")
        .and_then(Value::as_str)
        .unwrap_or("Unknown Title")
        .to_string();

    let subtitle_runs = card
        .pointer("/subtitle/runs")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[]);

    let (artist, album, duration_ms) = parse_subtitle_runs(subtitle_runs);
    let thumbnail_url = extract_best_thumbnail(card.pointer("/thumbnail/musicThumbnailRenderer"));

    Some(TrackInfo {
        video_id,
        title,
        artist,
        album,
        duration_ms,
        thumbnail_url,
        local_path: None,
    })
}

fn parse_responsive_item(renderer: &Value) -> Option<TrackInfo> {
    let video_id = renderer
        .pointer("/playlistItemData/videoId")
        .and_then(Value::as_str)
        .or_else(|| {
            renderer
                .pointer("/overlay/musicItemThumbnailOverlayRenderer/content/musicPlayButtonRenderer/playNavigationEndpoint/watchEndpoint/videoId")
                .and_then(Value::as_str)
        })
        .or_else(|| {
            renderer
                .pointer("/flexColumns/0/musicResponsiveListItemFlexColumnRenderer/text/runs/0/navigationEndpoint/watchEndpoint/videoId")
                .and_then(Value::as_str)
        })?
        .to_string();

    let title = renderer
        .pointer("/flexColumns/0/musicResponsiveListItemFlexColumnRenderer/text/runs/0/text")
        .and_then(Value::as_str)
        .unwrap_or("Unknown Title")
        .to_string();

    let subtitle_runs = renderer
        .pointer("/flexColumns/1/musicResponsiveListItemFlexColumnRenderer/text/runs")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or(&[]);

    let (mut artist, album, mut duration_ms) = parse_subtitle_runs(subtitle_runs);
    if duration_ms == 0 {
        if let Some(dur_text) = renderer
            .pointer("/fixedColumns/0/musicResponsiveListItemFixedColumnRenderer/text/runs/0/text")
            .and_then(Value::as_str)
        {
            duration_ms = parse_duration_text(dur_text).unwrap_or(0);
        }
    }
    if artist.is_empty() {
        artist = "YouTube Music".to_string();
    }

    let thumbnail_url =
        extract_best_thumbnail(renderer.pointer("/thumbnail/musicThumbnailRenderer"));

    Some(TrackInfo {
        video_id,
        title,
        artist,
        album,
        duration_ms,
        thumbnail_url,
        local_path: None,
    })
}

fn parse_subtitle_runs(runs: &[Value]) -> (String, String, u64) {
    let mut parts: Vec<&str> = Vec::new();
    for run in runs {
        if let Some(txt) = run.get("text").and_then(Value::as_str) {
            let clean = txt.trim();
            if !clean.is_empty() && clean != "•" && clean != "·" && clean != "," && clean != "&" {
                parts.push(clean);
            }
        }
    }

    let mut duration_ms = 0u64;
    if let Some(last) = parts.last().copied() {
        if let Some(ms) = parse_duration_text(last) {
            duration_ms = ms;
            parts.pop();
        }
    }

    let filtered: Vec<&str> = parts
        .into_iter()
        .filter(|p| !matches!(*p, "Song" | "Video" | "Episode" | "Single" | "EP" | "Album"))
        .collect();

    let artist = filtered.first().copied().unwrap_or("").to_string();
    let album = filtered.get(1).copied().unwrap_or("").to_string();
    (artist, album, duration_ms)
}

fn parse_duration_text(text: &str) -> Option<u64> {
    let segments: Vec<&str> = text.trim().split(':').collect();
    if segments.len() == 2 {
        let m: u64 = segments[0].parse().ok()?;
        let s: u64 = segments[1].parse().ok()?;
        Some((m * 60 + s) * 1000)
    } else if segments.len() == 3 {
        let h: u64 = segments[0].parse().ok()?;
        let m: u64 = segments[1].parse().ok()?;
        let s: u64 = segments[2].parse().ok()?;
        Some((h * 3600 + m * 60 + s) * 1000)
    } else {
        None
    }
}

fn extract_best_thumbnail(renderer: Option<&Value>) -> String {
    let Some(arr) = renderer.and_then(|r| r.pointer("/thumbnail/thumbnails")).and_then(Value::as_array) else {
        return String::new();
    };
    arr.last()
        .and_then(|t| t.get("url"))
        .and_then(Value::as_str)
        .unwrap_or("")
        .to_string()
}

fn dedup_tracks(tracks: &mut Vec<TrackInfo>) {
    let mut seen = Vec::with_capacity(tracks.len());
    tracks.retain(|t| {
        if seen.iter().any(|id: &String| id == &t.video_id) {
            false
        } else {
            seen.push(t.video_id.clone());
            true
        }
    });
}

fn dedup_playlists(playlists: &mut Vec<PlaylistInfo>) {
    let mut seen = Vec::with_capacity(playlists.len());
    playlists.retain(|p| {
        if seen.iter().any(|id: &String| id == &p.browse_id) {
            false
        } else {
            seen.push(p.browse_id.clone());
            true
        }
    });
}
