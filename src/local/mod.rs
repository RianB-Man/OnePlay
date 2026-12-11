use std::fs::{self, File};
use std::io::Read;
use std::path::{Path, PathBuf};

use crate::ytmusic::TrackInfo;

const AUDIO_EXTENSIONS: &[&str] = &["mp3", "m4a", "aac", "flac", "wav", "ogg", "opus", "wma"];
const MAX_SCAN_DEPTH: usize = 4;
const MAX_LOCAL_TRACKS: usize = 2000;

/// Memindai daftar folder lokal untuk mencari berkas audio yang didukung Windows MediaPlayer.
pub fn scan_local_folders(folders: &[String]) -> Vec<TrackInfo> {
    let mut tracks = Vec::new();
    let mut seen_paths = Vec::new();

    for folder in folders {
        let root = Path::new(folder);
        if root.is_dir() {
            scan_dir_recursive(root, 0, &mut tracks, &mut seen_paths);
        }
        if tracks.len() >= MAX_LOCAL_TRACKS {
            break;
        }
    }

    tracks.sort_by(|a, b| {
        a.artist
            .to_lowercase()
            .cmp(&b.artist.to_lowercase())
            .then_with(|| a.title.to_lowercase().cmp(&b.title.to_lowercase()))
    });
    tracks
}

fn scan_dir_recursive(
    dir: &Path,
    depth: usize,
    out: &mut Vec<TrackInfo>,
    seen_paths: &mut Vec<String>,
) {
    if depth > MAX_SCAN_DEPTH || out.len() >= MAX_LOCAL_TRACKS {
        return;
    }
    let Ok(entries) = fs::read_dir(dir) else {
        return;
    };

    for entry in entries.flatten() {
        if out.len() >= MAX_LOCAL_TRACKS {
            break;
        }
        let path = entry.path();
        if path.is_dir() {
            scan_dir_recursive(&path, depth + 1, out, seen_paths);
        } else if is_supported_audio(&path) {
            let norm = path.to_string_lossy().to_string();
            let key = norm.to_lowercase();
            if !seen_paths.contains(&key) {
                seen_paths.push(key);
                out.push(build_track_from_path(&path, norm));
            }
        }
    }
}

fn is_supported_audio(path: &Path) -> bool {
    path.extension()
        .and_then(|e| e.to_str())
        .map(|ext| AUDIO_EXTENSIONS.iter().any(|&a| a.eq_ignore_ascii_case(ext)))
        .unwrap_or(false)
}

fn build_track_from_path(path: &Path, full_path: String) -> TrackInfo {
    let id = format!("local:{:016x}", fnv1a_64(full_path.to_lowercase().as_bytes()));
    let (mut title, mut artist, mut album) = parse_filename_metadata(path);

    if path
        .extension()
        .and_then(|e| e.to_str())
        .is_some_and(|e| e.eq_ignore_ascii_case("mp3"))
    {
        if let Some(tags) = read_id3v2_text_tags(path) {
            if let Some(t) = tags.title {
                title = t;
            }
            if let Some(a) = tags.artist {
                artist = a;
            }
            if let Some(al) = tags.album {
                album = al;
            }
        }
    }

    TrackInfo {
        video_id: id,
        title,
        artist,
        album,
        duration_ms: 0,
        thumbnail_url: String::new(),
        local_path: Some(full_path),
    }
}

fn parse_filename_metadata(path: &Path) -> (String, String, String) {
    let stem = path
        .file_stem()
        .and_then(|s| s.to_str())
        .unwrap_or("Unknown Track")
        .trim();

    if let Some((left, right)) = stem.split_once(" - ") {
        let a = left.trim();
        let t = right.trim();
        if !a.is_empty() && !t.is_empty() {
            return (t.to_string(), a.to_string(), String::new());
        }
    }

    let folder_artist = path
        .parent()
        .and_then(|p| p.file_name())
        .and_then(|s| s.to_str())
        .map(str::trim)
        .filter(|s| !s.is_empty() && !s.eq_ignore_ascii_case("Music"))
        .unwrap_or("Lagu Lokal");

    (stem.to_string(), folder_artist.to_string(), String::new())
}

/// Membaca lirik sidecar `.lrc` jika ada berkas bernama sama di sebelah file audio lokal.
pub fn read_sidecar_lrc(audio_path: &str) -> Option<String> {
    let lrc_path: PathBuf = Path::new(audio_path).with_extension("lrc");
    if lrc_path.is_file() {
        fs::read_to_string(lrc_path).ok()
    } else {
        None
    }
}

/// Mengubah path Windows lokal (`C:\Music\lagu.mp3`) menjadi URI `file:///C:/Music/lagu.mp3` ter-encode.
pub fn local_path_to_file_uri(path: &str) -> String {
    let normalized = path.replace('\\', "/");
    let trimmed = normalized.trim_start_matches('/');
    let mut uri = String::from("file:///");
    const HEX: &[u8; 16] = b"0123456789ABCDEF";
    for &b in trimmed.as_bytes() {
        if b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.' | b'~' | b'/' | b':') {
            uri.push(b as char);
        } else {
            uri.push('%');
            uri.push(HEX[(b >> 4) as usize] as char);
            uri.push(HEX[(b & 0x0F) as usize] as char);
        }
    }
    uri
}

/// Mengekstrak byte cover album (frame `APIC`) dari header ID3v2 MP3 jika tersedia.
pub fn read_id3v2_cover_bytes(audio_path: &str) -> Option<Vec<u8>> {
    let path = Path::new(audio_path);
    let mut file = File::open(path).ok()?;
    let mut header = [0u8; 10];
    file.read_exact(&mut header).ok()?;
    if &header[0..3] != b"ID3" {
        return None;
    }
    let version = header[3];
    if version < 3 || version > 4 {
        return None;
    }
    let tag_size = syncsafe_to_u32(&header[6..10]).min(4 * 1024 * 1024) as usize;
    let mut buf = vec![0u8; tag_size];
    file.read_exact(&mut buf).ok()?;

    let mut pos = 0usize;
    while pos + 10 <= buf.len() {
        let frame_id = &buf[pos..pos + 4];
        if frame_id[0] == 0 {
            break;
        }
        let frame_size = if version == 4 {
            syncsafe_to_u32(&buf[pos + 4..pos + 8]) as usize
        } else {
            u32::from_be_bytes([buf[pos + 4], buf[pos + 5], buf[pos + 6], buf[pos + 7]]) as usize
        };
        pos += 10;
        if frame_size == 0 || pos + frame_size > buf.len() {
            break;
        }
        if frame_id == b"APIC" {
            let payload = &buf[pos..pos + frame_size];
            return extract_apic_image(payload);
        }
        pos += frame_size;
    }
    None
}

struct Id3TextTags {
    title: Option<String>,
    artist: Option<String>,
    album: Option<String>,
}

fn read_id3v2_text_tags(path: &Path) -> Option<Id3TextTags> {
    let mut file = File::open(path).ok()?;
    let mut header = [0u8; 10];
    file.read_exact(&mut header).ok()?;
    if &header[0..3] != b"ID3" {
        return None;
    }
    let version = header[3];
    if version < 3 || version > 4 {
        return None;
    }
    // Batasi baca header teks ke 128 KB agar scan folder tetap sangat cepat
    let tag_size = syncsafe_to_u32(&header[6..10]).min(128 * 1024) as usize;
    let mut buf = vec![0u8; tag_size];
    let n = file.read(&mut buf).ok()?;
    buf.truncate(n);

    let mut tags = Id3TextTags {
        title: None,
        artist: None,
        album: None,
    };
    let mut pos = 0usize;
    while pos + 10 <= buf.len() {
        let frame_id = &buf[pos..pos + 4];
        if frame_id[0] == 0 {
            break;
        }
        let frame_size = if version == 4 {
            syncsafe_to_u32(&buf[pos + 4..pos + 8]) as usize
        } else {
            u32::from_be_bytes([buf[pos + 4], buf[pos + 5], buf[pos + 6], buf[pos + 7]]) as usize
        };
        pos += 10;
        if frame_size == 0 || pos + frame_size > buf.len() {
            break;
        }
        let payload = &buf[pos..pos + frame_size];
        if frame_id == b"TIT2" {
            tags.title = decode_id3_text(payload);
        } else if frame_id == b"TPE1" {
            tags.artist = decode_id3_text(payload);
        } else if frame_id == b"TALB" {
            tags.album = decode_id3_text(payload);
        }
        pos += frame_size;
    }
    Some(tags)
}

fn decode_id3_text(payload: &[u8]) -> Option<String> {
    if payload.len() < 2 {
        return None;
    }
    let encoding = payload[0];
    let data = &payload[1..];
    let s = match encoding {
        0 => data.iter().map(|&b| b as char).collect::<String>(),
        3 => String::from_utf8_lossy(data).to_string(),
        1 | 2 => decode_utf16_bytes(data, encoding == 1),
        _ => return None,
    };
    let clean = s.trim_matches('\0').trim().to_string();
    if clean.is_empty() {
        None
    } else {
        Some(clean)
    }
}

fn decode_utf16_bytes(data: &[u8], has_bom: bool) -> String {
    let (little_endian, slice) = if has_bom && data.len() >= 2 {
        if data[0] == 0xFF && data[1] == 0xFE {
            (true, &data[2..])
        } else if data[0] == 0xFE && data[1] == 0xFF {
            (false, &data[2..])
        } else {
            (true, data)
        }
    } else {
        (false, data)
    };
    let units: Vec<u16> = slice
        .chunks_exact(2)
        .map(|c| {
            if little_endian {
                u16::from_le_bytes([c[0], c[1]])
            } else {
                u16::from_be_bytes([c[0], c[1]])
            }
        })
        .collect();
    String::from_utf16_lossy(&units)
}

fn extract_apic_image(payload: &[u8]) -> Option<Vec<u8>> {
    if payload.len() < 4 {
        return None;
    }
    let enc = payload[0];
    let mut i = 1usize;
    // Skip MIME type (null-terminated ASCII)
    while i < payload.len() && payload[i] != 0 {
        i += 1;
    }
    i += 2; // Skip null + picture type byte
    if i >= payload.len() {
        return None;
    }
    // Skip description (null-terminated, 1 byte for latin1/utf8, 2 bytes for utf16)
    if enc == 1 || enc == 2 {
        while i + 1 < payload.len() && !(payload[i] == 0 && payload[i + 1] == 0) {
            i += 2;
        }
        i += 2;
    } else {
        while i < payload.len() && payload[i] != 0 {
            i += 1;
        }
        i += 1;
    }
    if i >= payload.len() {
        return None;
    }
    Some(payload[i..].to_vec())
}

fn syncsafe_to_u32(bytes: &[u8]) -> u32 {
    ((bytes[0] as u32 & 0x7F) << 21)
        | ((bytes[1] as u32 & 0x7F) << 14)
        | ((bytes[2] as u32 & 0x7F) << 7)
        | (bytes[3] as u32 & 0x7F)
}

fn fnv1a_64(bytes: &[u8]) -> u64 {
    let mut hash = 0xcbf2_9ce4_8422_2325u64;
    for &b in bytes {
        hash ^= b as u64;
        hash = hash.wrapping_mul(0x0100_0000_01b3);
    }
    hash
}
