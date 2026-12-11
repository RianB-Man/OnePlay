pub mod cache;
pub mod lrc;

use std::time::Duration;

use anyhow::{Context, Result};
use reqwest::blocking::Client;
use reqwest::header::USER_AGENT;
use serde::Deserialize;

use crate::lyrics::cache::LyricsCache;
use crate::lyrics::lrc::LyricsContent;
use crate::ytmusic::TrackInfo;

const LRCLIB_GET_URL: &str = "https://lrclib.net/api/get";
const LRCLIB_SEARCH_URL: &str = "https://lrclib.net/api/search";

#[derive(Debug, Deserialize)]
#[serde(rename_all = "camelCase")]
struct LrclibRecord {
    #[serde(default)]
    synced_lyrics: Option<String>,
    #[serde(default)]
    plain_lyrics: Option<String>,
    #[serde(default)]
    duration: Option<f64>,
}

pub struct LyricsClient {
    http: Client,
}

impl LyricsClient {
    pub fn new() -> Result<Self> {
        let http = Client::builder()
            .timeout(Duration::from_secs(12))
            .http1_only()
            .pool_max_idle_per_host(0)
            .pool_idle_timeout(Some(Duration::from_secs(1)))
            .build()
            .context("Gagal membuat HTTP client LRCLIB")?;
        Ok(Self { http })
    }

    pub fn get_or_fetch(&self, cache: Option<&LyricsCache>, track: &TrackInfo) -> LyricsContent {
        if let Some(c) = cache {
            if let Ok(Some(hit)) = c.get_lyrics(&track.video_id) {
                return LyricsContent::from_raw(
                    hit.synced_lrc.as_deref(),
                    hit.plain_text.as_deref(),
                );
            }
        }

        let fetched = self.fetch_from_lrclib(track);
        match fetched {
            Ok(Some((synced, plain))) => {
                if let Some(c) = cache {
                    let _ = c.put_lyrics(&track.video_id, synced.as_deref(), plain.as_deref());
                }
                LyricsContent::from_raw(synced.as_deref(), plain.as_deref())
            }
            Ok(None) => {
                if let Some(c) = cache {
                    let _ = c.put_lyrics(&track.video_id, None, None);
                }
                LyricsContent::NotFound
            }
            Err(err) => {
                tracing::warn!("Gagal mengambil lirik LRCLIB: {err:#}");
                LyricsContent::NotFound
            }
        }
    }

    fn fetch_from_lrclib(&self, track: &TrackInfo) -> Result<Option<(Option<String>, Option<String>)>> {
        let duration_sec = (track.duration_ms / 1000).to_string();
        let clean_title = clean_track_title(&track.title);
        let clean_artist = clean_artist_name(&track.artist);

        let mut query = vec![
            ("artist_name", clean_artist.as_str()),
            ("track_name", clean_title.as_str()),
        ];
        if !track.album.trim().is_empty() {
            query.push(("album_name", track.album.trim()));
        }
        if track.duration_ms > 0 {
            query.push(("duration", duration_sec.as_str()));
        }

        let get_url = build_query_url(LRCLIB_GET_URL, &query);
        let resp = self
            .http
            .get(&get_url)
            .header(USER_AGENT, "OnePlay/0.1.0 (Personal Windows Desktop)")
            .send()
            .context("Request LRCLIB /api/get gagal")?;

        if resp.status().is_success() {
            if let Ok(rec) = resp.json::<LrclibRecord>() {
                if has_any_lyrics(&rec) {
                    return Ok(Some((rec.synced_lyrics, rec.plain_lyrics)));
                }
            }
        }

        // Fallback ke /api/search
        let search_q = if clean_artist.is_empty() {
            clean_title.clone()
        } else {
            format!("{clean_artist} {clean_title}")
        };
        let search_url = build_query_url(LRCLIB_SEARCH_URL, &[("q", search_q.as_str())]);
        let search_resp = self
            .http
            .get(&search_url)
            .header(USER_AGENT, "OnePlay/0.1.0 (Personal Windows Desktop)")
            .send()
            .context("Request LRCLIB /api/search gagal")?;

        if !search_resp.status().is_success() {
            return Ok(None);
        }

        let list: Vec<LrclibRecord> = search_resp.json().unwrap_or_default();
        let target_sec = track.duration_ms as f64 / 1000.0;

        let best = list
            .into_iter()
            .filter(has_any_lyrics)
            .min_by(|a, b| {
                let a_synced = a
                    .synced_lyrics
                    .as_deref()
                    .is_some_and(|s| !s.trim().is_empty());
                let b_synced = b
                    .synced_lyrics
                    .as_deref()
                    .is_some_and(|s| !s.trim().is_empty());
                b_synced.cmp(&a_synced).then_with(|| {
                    let da = (a.duration.unwrap_or(target_sec) - target_sec).abs();
                    let db = (b.duration.unwrap_or(target_sec) - target_sec).abs();
                    da.partial_cmp(&db).unwrap_or(std::cmp::Ordering::Equal)
                })
            });

        Ok(best.map(|rec| (rec.synced_lyrics, rec.plain_lyrics)))
    }
}

fn has_any_lyrics(rec: &LrclibRecord) -> bool {
    rec.synced_lyrics
        .as_deref()
        .is_some_and(|s| !s.trim().is_empty())
        || rec
            .plain_lyrics
            .as_deref()
            .is_some_and(|s| !s.trim().is_empty())
}

fn clean_track_title(title: &str) -> String {
    let mut s = title.trim().to_string();
    for suffix in [
        "(Official Audio)",
        "(Official Video)",
        "(Official Music Video)",
        "(Lyrics)",
        "(Lyric Video)",
        "[Official Audio]",
        "[Official Video]",
    ] {
        if let Some(idx) = s.to_ascii_lowercase().find(&suffix.to_ascii_lowercase()) {
            s.truncate(idx);
            s = s.trim().to_string();
        }
    }
    s
}

fn clean_artist_name(artist: &str) -> String {
    artist
        .split([',', '&'])
        .next()
        .unwrap_or(artist)
        .trim()
        .to_string()
}

fn build_query_url(base: &str, params: &[(&str, &str)]) -> String {
    let mut url = String::from(base);
    for (idx, (k, v)) in params.iter().enumerate() {
        url.push(if idx == 0 { '?' } else { '&' });
        percent_encode_into(k, &mut url);
        url.push('=');
        percent_encode_into(v, &mut url);
    }
    url
}

fn percent_encode_into(input: &str, out: &mut String) {
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    for &b in input.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~') {
            out.push(b as char);
        } else if b == b' ' {
            out.push('+');
        } else {
            out.push('%');
            out.push(HEX[(b >> 4) as usize] as char);
            out.push(HEX[(b & 0x0F) as usize] as char);
        }
    }
}
