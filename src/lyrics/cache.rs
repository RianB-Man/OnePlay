use std::path::Path;
use std::time::{SystemTime, UNIX_EPOCH};

use anyhow::{Context, Result};
use rusqlite::{params, Connection, OptionalExtension};

use crate::ytmusic::TrackInfo;

pub struct LyricsCache {
    conn: Connection,
}

#[derive(Debug, Clone)]
pub struct CachedLyrics {
    pub synced_lrc: Option<String>,
    pub plain_text: Option<String>,
}

#[derive(Debug, Clone)]
pub struct SavedPlaylistMeta {
    pub id: i64,
    pub name: String,
    pub track_count: usize,
}

impl LyricsCache {
    pub fn open(path: &Path) -> Result<Self> {
        let conn =
            Connection::open(path).with_context(|| format!("Gagal membuka SQLite {:?}", path))?;
        conn.execute_batch(
            "PRAGMA journal_mode = WAL;
             PRAGMA synchronous = NORMAL;
             PRAGMA cache_size = -256;
             PRAGMA mmap_size = 0;
             CREATE TABLE IF NOT EXISTS lyrics_cache (
                 video_id TEXT PRIMARY KEY,
                 synced_lrc TEXT,
                 plain_text TEXT,
                 updated_at INTEGER NOT NULL
             );
             CREATE TABLE IF NOT EXISTS track_offsets (
                 video_id TEXT PRIMARY KEY,
                 offset_ms INTEGER NOT NULL
             );
             CREATE TABLE IF NOT EXISTS saved_queue (
                 pos INTEGER PRIMARY KEY,
                 video_id TEXT NOT NULL,
                 title TEXT NOT NULL,
                 artist TEXT NOT NULL,
                 album TEXT NOT NULL,
                 duration_ms INTEGER NOT NULL,
                 thumbnail_url TEXT NOT NULL,
                 local_path TEXT
             );
             CREATE TABLE IF NOT EXISTS saved_playlists (
                 id INTEGER PRIMARY KEY AUTOINCREMENT,
                 name TEXT NOT NULL,
                 created_at INTEGER NOT NULL
             );
             CREATE TABLE IF NOT EXISTS saved_playlist_tracks (
                 playlist_id INTEGER NOT NULL,
                 pos INTEGER NOT NULL,
                 video_id TEXT NOT NULL,
                 title TEXT NOT NULL,
                 artist TEXT NOT NULL,
                 album TEXT NOT NULL,
                 duration_ms INTEGER NOT NULL,
                 thumbnail_url TEXT NOT NULL,
                 local_path TEXT,
                 PRIMARY KEY (playlist_id, pos)
             );",
        )
        .context("Gagal inisialisasi skema SQLite cache")?;
        Ok(Self { conn })
    }

    pub fn get_lyrics(&self, video_id: &str) -> Result<Option<CachedLyrics>> {
        let row = self
            .conn
            .query_row(
                "SELECT synced_lrc, plain_text FROM lyrics_cache WHERE video_id = ?1",
                params![video_id],
                |r| {
                    Ok(CachedLyrics {
                        synced_lrc: r.get(0)?,
                        plain_text: r.get(1)?,
                    })
                },
            )
            .optional()
            .context("Query lyrics_cache gagal")?;
        let _ = self.conn.execute_batch("PRAGMA shrink_memory;");
        Ok(row)
    }

    pub fn put_lyrics(
        &self,
        video_id: &str,
        synced_lrc: Option<&str>,
        plain_text: Option<&str>,
    ) -> Result<()> {
        let now = unix_now();
        self.conn
            .execute(
                "INSERT INTO lyrics_cache (video_id, synced_lrc, plain_text, updated_at)
                 VALUES (?1, ?2, ?3, ?4)
                 ON CONFLICT(video_id) DO UPDATE SET
                   synced_lrc = excluded.synced_lrc,
                   plain_text = excluded.plain_text,
                   updated_at = excluded.updated_at",
                params![video_id, synced_lrc, plain_text, now],
            )
            .context("Gagal menyimpan lirik ke SQLite")?;
        let _ = self.conn.execute_batch("PRAGMA shrink_memory;");
        Ok(())
    }

    pub fn get_offset_ms(&self, video_id: &str) -> Result<i32> {
        let val = self
            .conn
            .query_row(
                "SELECT offset_ms FROM track_offsets WHERE video_id = ?1",
                params![video_id],
                |r| r.get::<_, i32>(0),
            )
            .optional()
            .context("Query track_offsets gagal")?;
        Ok(val.unwrap_or(0))
    }

    pub fn set_offset_ms(&self, video_id: &str, offset_ms: i32) -> Result<()> {
        self.conn
            .execute(
                "INSERT INTO track_offsets (video_id, offset_ms)
                 VALUES (?1, ?2)
                 ON CONFLICT(video_id) DO UPDATE SET offset_ms = excluded.offset_ms",
                params![video_id, offset_ms],
            )
            .context("Gagal menyimpan offset lirik ke SQLite")?;
        Ok(())
    }

    pub fn load_queue(&self) -> Result<Vec<TrackInfo>> {
        let mut stmt = self.conn.prepare(
            "SELECT video_id, title, artist, album, duration_ms, thumbnail_url, local_path
             FROM saved_queue ORDER BY pos ASC",
        )?;
        let rows = stmt.query_map([], |r| {
            let dur_i64: i64 = r.get(4)?;
            Ok(TrackInfo {
                video_id: r.get(0)?,
                title: r.get(1)?,
                artist: r.get(2)?,
                album: r.get(3)?,
                duration_ms: dur_i64.max(0) as u64,
                thumbnail_url: r.get(5)?,
                local_path: r.get(6)?,
            })
        })?;
        let mut items = Vec::new();
        for item in rows.flatten() {
            items.push(item);
        }
        let _ = self.conn.execute_batch("PRAGMA shrink_memory;");
        Ok(items)
    }

    pub fn save_queue(&mut self, tracks: &[TrackInfo]) -> Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute("DELETE FROM saved_queue", [])?;
        {
            let mut stmt = tx.prepare(
                "INSERT INTO saved_queue (pos, video_id, title, artist, album, duration_ms, thumbnail_url, local_path)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            )?;
            for (idx, t) in tracks.iter().enumerate() {
                stmt.execute(params![
                    idx as i64,
                    t.video_id,
                    t.title,
                    t.artist,
                    t.album,
                    t.duration_ms as i64,
                    t.thumbnail_url,
                    t.local_path
                ])?;
            }
        }
        tx.commit()?;
        let _ = self.conn.execute_batch("PRAGMA shrink_memory;");
        Ok(())
    }

    pub fn list_playlists(&self) -> Result<Vec<SavedPlaylistMeta>> {
        let mut stmt = self.conn.prepare(
            "SELECT p.id, p.name, COUNT(t.video_id)
             FROM saved_playlists p
             LEFT JOIN saved_playlist_tracks t ON t.playlist_id = p.id
             GROUP BY p.id
             ORDER BY p.id DESC",
        )?;
        let rows = stmt.query_map([], |r| {
            let cnt: i64 = r.get(2)?;
            Ok(SavedPlaylistMeta {
                id: r.get(0)?,
                name: r.get(1)?,
                track_count: cnt.max(0) as usize,
            })
        })?;
        let mut list = Vec::new();
        for item in rows.flatten() {
            list.push(item);
        }
        let _ = self.conn.execute_batch("PRAGMA shrink_memory;");
        Ok(list)
    }

    pub fn save_playlist(&mut self, name: &str, tracks: &[TrackInfo]) -> Result<i64> {
        let clean_name = name.trim();
        let final_name = if clean_name.is_empty() {
            "Playlist Tersimpan"
        } else {
            clean_name
        };
        let tx = self.conn.transaction()?;
        tx.execute(
            "INSERT INTO saved_playlists (name, created_at) VALUES (?1, ?2)",
            params![final_name, unix_now()],
        )?;
        let pid = tx.last_insert_rowid();
        {
            let mut stmt = tx.prepare(
                "INSERT INTO saved_playlist_tracks
                 (playlist_id, pos, video_id, title, artist, album, duration_ms, thumbnail_url, local_path)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            )?;
            for (idx, t) in tracks.iter().enumerate() {
                stmt.execute(params![
                    pid,
                    idx as i64,
                    t.video_id,
                    t.title,
                    t.artist,
                    t.album,
                    t.duration_ms as i64,
                    t.thumbnail_url,
                    t.local_path
                ])?;
            }
        }
        tx.commit()?;
        let _ = self.conn.execute_batch("PRAGMA shrink_memory;");
        Ok(pid)
    }

    pub fn create_playlist(&mut self, name: &str) -> Result<i64> {
        let clean = name.trim();
        let final_name = if clean.is_empty() {
            "Playlist Baru"
        } else {
            clean
        };
        let existing_id: Option<i64> = self
            .conn
            .query_row(
                "SELECT id FROM saved_playlists WHERE name = ?1 ORDER BY id ASC LIMIT 1",
                params![final_name],
                |r| r.get(0),
            )
            .optional()?;
        if let Some(id) = existing_id {
            return Ok(id);
        }
        self.conn.execute(
            "INSERT INTO saved_playlists (name, created_at) VALUES (?1, ?2)",
            params![final_name, unix_now()],
        )?;
        let pid = self.conn.last_insert_rowid();
        let _ = self.conn.execute_batch("PRAGMA shrink_memory;");
        Ok(pid)
    }

    pub fn add_track_to_playlist(&mut self, playlist_id: i64, track: &TrackInfo) -> Result<bool> {
        let already: Option<i64> = self
            .conn
            .query_row(
                "SELECT pos FROM saved_playlist_tracks WHERE playlist_id = ?1 AND video_id = ?2 LIMIT 1",
                params![playlist_id, track.video_id],
                |r| r.get(0),
            )
            .optional()?;
        if already.is_some() {
            return Ok(false);
        }

        let next_pos: i64 = self
            .conn
            .query_row(
                "SELECT COALESCE(MAX(pos), -1) + 1 FROM saved_playlist_tracks WHERE playlist_id = ?1",
                params![playlist_id],
                |r| r.get(0),
            )
            .unwrap_or(0);

        self.conn.execute(
            "INSERT INTO saved_playlist_tracks
             (playlist_id, pos, video_id, title, artist, album, duration_ms, thumbnail_url, local_path)
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)",
            params![
                playlist_id,
                next_pos,
                track.video_id,
                track.title,
                track.artist,
                track.album,
                track.duration_ms as i64,
                track.thumbnail_url,
                track.local_path
            ],
        )?;
        let _ = self.conn.execute_batch("PRAGMA shrink_memory;");
        Ok(true)
    }

    pub fn remove_track_from_playlist(&mut self, playlist_id: i64, video_id: &str) -> Result<()> {
        self.conn.execute(
            "DELETE FROM saved_playlist_tracks WHERE playlist_id = ?1 AND video_id = ?2",
            params![playlist_id, video_id],
        )?;
        let _ = self.conn.execute_batch("PRAGMA shrink_memory;");
        Ok(())
    }

    pub fn add_to_favorites(&mut self, track: &TrackInfo) -> Result<bool> {
        let pid = self.create_playlist("Lagu Favorit")?;
        self.add_track_to_playlist(pid, track)
    }

    pub fn load_playlist_tracks(&self, playlist_id: i64) -> Result<(String, Vec<TrackInfo>)> {
        let name: String = self
            .conn
            .query_row(
                "SELECT name FROM saved_playlists WHERE id = ?1",
                params![playlist_id],
                |r| r.get(0),
            )
            .optional()?
            .unwrap_or_else(|| "Playlist Tersimpan".to_string());

        let mut stmt = self.conn.prepare(
            "SELECT video_id, title, artist, album, duration_ms, thumbnail_url, local_path
             FROM saved_playlist_tracks WHERE playlist_id = ?1 ORDER BY pos ASC",
        )?;
        let rows = stmt.query_map(params![playlist_id], |r| {
            let dur_i64: i64 = r.get(4)?;
            Ok(TrackInfo {
                video_id: r.get(0)?,
                title: r.get(1)?,
                artist: r.get(2)?,
                album: r.get(3)?,
                duration_ms: dur_i64.max(0) as u64,
                thumbnail_url: r.get(5)?,
                local_path: r.get(6)?,
            })
        })?;
        let mut tracks = Vec::new();
        for item in rows.flatten() {
            tracks.push(item);
        }
        let _ = self.conn.execute_batch("PRAGMA shrink_memory;");
        Ok((name, tracks))
    }

    pub fn delete_playlist(&mut self, playlist_id: i64) -> Result<()> {
        let tx = self.conn.transaction()?;
        tx.execute(
            "DELETE FROM saved_playlist_tracks WHERE playlist_id = ?1",
            params![playlist_id],
        )?;
        tx.execute(
            "DELETE FROM saved_playlists WHERE id = ?1",
            params![playlist_id],
        )?;
        tx.commit()?;
        let _ = self.conn.execute_batch("PRAGMA shrink_memory;");
        Ok(())
    }
}

fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map(|d| d.as_secs() as i64)
        .unwrap_or(0)
}
