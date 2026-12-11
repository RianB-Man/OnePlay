use std::collections::HashMap;
use std::ffi::c_void;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::mpsc::{self, Receiver, Sender};
use std::sync::Arc;
use std::thread;

use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

use crate::config::AppConfig;
use crate::local;
use crate::lyrics::cache::{LyricsCache, SavedPlaylistMeta};
use crate::lyrics::lrc::LyricsContent;
use crate::lyrics::LyricsClient;
use crate::spotify::{self, SpotifyTarget, SpotifyTokens};
use crate::ui::theme::{prepare_cover_image, PreparedCover};
use crate::ytmusic::ytdlp;
use crate::ytmusic::{PlaylistInfo, SearchItem, TrackInfo, YtmClient};

pub const WM_APP_WORKER_EVENT: u32 = WM_APP + 10;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaylistLoadAction {
    PlayNow,
    Enqueue,
    InspectSearch,
    InspectSaved,
    SavePlaylist,
}

pub enum WorkerCmd {
    Search {
        request_id: u64,
        query: String,
        cookie: Option<String>,
    },
    LoadLiked {
        request_id: u64,
        cookie: String,
    },
    LoadUserPlaylists {
        request_id: u64,
        cookie: String,
    },
    LoadPlaylist {
        request_id: u64,
        browse_id: String,
        cookie: Option<String>,
        action: PlaylistLoadAction,
    },
    StartSpotifyOAuth {
        client_id: String,
    },
    LoadSpotifyUserPlaylists {
        request_id: u64,
        client_id: String,
        tokens: SpotifyTokens,
    },
    LoadSpotifyLiked {
        request_id: u64,
        client_id: String,
        tokens: SpotifyTokens,
    },
    LoadSpotify {
        request_id: u64,
        target: SpotifyTarget,
        client_id: String,
        tokens: Option<SpotifyTokens>,
        action: PlaylistLoadAction,
    },
    ScanLocal {
        request_id: u64,
        folders: Vec<String>,
    },
    LoadTrack {
        request_id: u64,
        track: TrackInfo,
        resume_ms: u64,
        cookie: Option<String>,
    },
    RefreshStreamUrl {
        request_id: u64,
        video_id: String,
        resume_ms: u64,
    },
    SaveOffset {
        video_id: String,
        offset_ms: i32,
    },
    SaveQueue(Vec<TrackInfo>),
    SavePlaylist {
        name: String,
        tracks: Vec<TrackInfo>,
    },
    CreatePlaylist(String),
    AddFavorite(TrackInfo),
    AddTrackToPlaylist {
        playlist_id: i64,
        playlist_name: String,
        track: TrackInfo,
    },
    LoadSavedPlaylists,
    LoadSavedPlaylistTracks {
        request_id: u64,
        playlist_id: i64,
        action: PlaylistLoadAction,
    },
    RemoveTrackFromSavedPlaylist {
        request_id: u64,
        playlist_id: i64,
        video_id: String,
    },
    DeleteSavedPlaylist(i64),
    UpdateYtdlp,
    Shutdown,
}

pub enum WorkerEvent {
    SearchFinished {
        request_id: u64,
        results: Result<Vec<SearchItem>, String>,
    },
    PlaylistTracksLoaded {
        request_id: u64,
        playlist_id: Option<i64>,
        playlist_title: String,
        tracks: Result<Vec<TrackInfo>, String>,
        action: PlaylistLoadAction,
    },
    SpotifyAuthFinished(Result<SpotifyTokens, String>),
    SpotifyTokensUpdated(SpotifyTokens),
    LocalScanFinished {
        request_id: u64,
        tracks: Vec<TrackInfo>,
    },
    StreamReady {
        request_id: u64,
        video_id: String,
        stream_url: Result<String, String>,
        resume_ms: u64,
        is_refresh: bool,
    },
    LyricsReady {
        request_id: u64,
        video_id: String,
        lyrics: LyricsContent,
        offset_ms: i32,
    },
    CoverReady {
        request_id: u64,
        video_id: String,
        cover: PreparedCover,
    },
    SavedPlaylistsUpdated {
        playlists: Vec<SavedPlaylistMeta>,
        notice: Option<String>,
        selected_playlist_id: Option<i64>,
    },
    YtdlpUpdated(Result<String, String>),
}

pub struct BackgroundWorker {
    tx: Sender<WorkerCmd>,
    pub rx: Receiver<WorkerEvent>,
}

impl BackgroundWorker {
    pub fn spawn(hwnd: HWND) -> Self {
        let (cmd_tx, cmd_rx) = mpsc::channel::<WorkerCmd>();
        let (evt_tx, evt_rx) = mpsc::channel::<WorkerEvent>();
        let hwnd_raw = hwnd.0 as usize;

        thread::Builder::new()
            .name("oneplay-worker".to_string())
            .stack_size(512 * 1024)
            .spawn(move || {
                worker_loop(cmd_rx, evt_tx, hwnd_raw);
            })
            .ok();

        Self {
            tx: cmd_tx,
            rx: evt_rx,
        }
    }

    pub fn send(&self, cmd: WorkerCmd) {
        let _ = self.tx.send(cmd);
    }
}

impl Drop for BackgroundWorker {
    fn drop(&mut self) {
        let _ = self.tx.send(WorkerCmd::Shutdown);
    }
}

fn notify_ui(hwnd_raw: usize) {
    unsafe {
        let hwnd = HWND(hwnd_raw as *mut c_void);
        let _ = PostMessageW(Some(hwnd), WM_APP_WORKER_EVENT, WPARAM(0), LPARAM(0));
    }
}

fn resolve_spotify_token(
    client_id: &str,
    tokens: &mut SpotifyTokens,
    evt_tx: &Sender<WorkerEvent>,
    hwnd_raw: usize,
) -> anyhow::Result<String> {
    let refreshed = spotify::ensure_valid_token(client_id, tokens)?;
    if refreshed {
        let _ = evt_tx.send(WorkerEvent::SpotifyTokensUpdated(tokens.clone()));
        notify_ui(hwnd_raw);
    }
    Ok(tokens.access_token.clone())
}

fn worker_loop(cmd_rx: Receiver<WorkerCmd>, evt_tx: Sender<WorkerEvent>, hwnd_raw: usize) {
    let ytm = YtmClient::new().ok();
    let lyrics_client = LyricsClient::new().ok();
    let mut cache = AppConfig::db_path()
        .ok()
        .and_then(|p| LyricsCache::open(&p).ok());
    let mut sp_resolved_ids: HashMap<String, String> = HashMap::new();
    let mut oauth_cancel: Option<Arc<AtomicBool>> = None;

    while let Ok(cmd) = cmd_rx.recv() {
        match cmd {
            WorkerCmd::Shutdown => {
                if let Some(flag) = &oauth_cancel {
                    flag.store(true, Ordering::Relaxed);
                }
                break;
            }
                WorkerCmd::Search {
                    request_id,
                    query,
                    cookie,
                } => {
                    let res = match &ytm {
                        Some(client) => client
                            .search_items(&query, cookie.as_deref())
                            .map_err(|e| format!("{e:#}")),
                        None => Err("HTTP client YouTube Music gagal diinisialisasi".to_string()),
                    };
                    let _ = evt_tx.send(WorkerEvent::SearchFinished {
                        request_id,
                        results: res,
                    });
                    notify_ui(hwnd_raw);
                }
                WorkerCmd::LoadLiked { request_id, cookie } => {
                    let res = match &ytm {
                        Some(client) => client
                            .fetch_liked_songs(&cookie)
                            .map_err(|e| format!("{e:#}")),
                        None => Err("HTTP client YouTube Music gagal diinisialisasi".to_string()),
                    };
                    let _ = evt_tx.send(WorkerEvent::SearchFinished {
                        request_id,
                        results: res,
                    });
                    notify_ui(hwnd_raw);
                }
                WorkerCmd::LoadUserPlaylists { request_id, cookie } => {
                    let res = match &ytm {
                        Some(client) => client
                            .fetch_user_playlists(&cookie)
                            .map_err(|e| format!("{e:#}")),
                        None => Err("HTTP client YouTube Music gagal diinisialisasi".to_string()),
                    };
                    let _ = evt_tx.send(WorkerEvent::SearchFinished {
                        request_id,
                        results: res,
                    });
                    notify_ui(hwnd_raw);
                }
                WorkerCmd::LoadPlaylist {
                    request_id,
                    browse_id,
                    cookie,
                    action,
                } => {
                    let (playlist_title, mut tracks) = match &ytm {
                        Some(client) => {
                            match client.fetch_playlist_tracks(&browse_id, cookie.as_deref()) {
                                Ok((title, list)) => (title, Ok(list)),
                                Err(e) => ("Playlist".to_string(), Err(format!("{e:#}"))),
                            }
                        }
                        None => (
                            "Playlist".to_string(),
                            Err("HTTP client YouTube Music gagal diinisialisasi".to_string()),
                        ),
                    };
                    if action == PlaylistLoadAction::SavePlaylist {
                        if let Ok(list) = &tracks {
                            if !list.is_empty() {
                                if let Some(c) = &mut cache {
                                    let (notice, saved_id) = match c.save_playlist(&playlist_title, list) {
                                        Ok(pid) => (
                                            Some(format!(
                                                "Playlist '{}' ({} lagu) tersimpan",
                                                playlist_title,
                                                list.len()
                                            )),
                                            Some(pid),
                                        ),
                                        Err(e) => (Some(format!("Gagal simpan: {e}")), None),
                                    };
                                    let playlists = c.list_playlists().unwrap_or_default();
                                    let _ = evt_tx.send(WorkerEvent::SavedPlaylistsUpdated {
                                        playlists,
                                        notice,
                                        selected_playlist_id: saved_id,
                                    });
                                } else {
                                    tracks = Err("Penyimpanan lokal tidak tersedia".to_string());
                                }
                            }
                        }
                    }
                    let _ = evt_tx.send(WorkerEvent::PlaylistTracksLoaded {
                        request_id,
                        playlist_id: None,
                        playlist_title,
                        tracks,
                        action,
                    });
                    notify_ui(hwnd_raw);
                }
                WorkerCmd::StartSpotifyOAuth { client_id } => {
                    if let Some(prev) = &oauth_cancel {
                        prev.store(true, Ordering::Relaxed);
                    }
                    let cancel = Arc::new(AtomicBool::new(false));
                    oauth_cancel = Some(Arc::clone(&cancel));
                    let tx = evt_tx.clone();
                    thread::Builder::new()
                        .name("oneplay-spotify-oauth".to_string())
                        .stack_size(256 * 1024)
                        .spawn(move || {
                            let res = spotify::run_pkce_oauth(&client_id, &cancel)
                                .map_err(|e| format!("{e:#}"));
                            let _ = tx.send(WorkerEvent::SpotifyAuthFinished(res));
                            notify_ui(hwnd_raw);
                        })
                        .ok();
                }
                WorkerCmd::LoadSpotifyUserPlaylists {
                    request_id,
                    client_id,
                    mut tokens,
                } => {
                    let results = match resolve_spotify_token(&client_id, &mut tokens, &evt_tx, hwnd_raw) {
                        Ok(tok) => spotify::fetch_user_playlists(&tok)
                            .map(|list| {
                                list.into_iter()
                                    .map(|pl| {
                                        SearchItem::Playlist(PlaylistInfo {
                                            browse_id: format!("SPPL:{}", pl.id),
                                            title: pl.name,
                                            subtitle: format!(
                                                "Spotify · {} lagu · {}",
                                                pl.track_count, pl.owner
                                            ),
                                            is_album: false,
                                        })
                                    })
                                    .collect()
                            })
                            .map_err(|e| format!("{e:#}")),
                        Err(e) => Err(format!("{e:#}")),
                    };
                    let _ = evt_tx.send(WorkerEvent::SearchFinished {
                        request_id,
                        results,
                    });
                    notify_ui(hwnd_raw);
                }
                WorkerCmd::LoadSpotifyLiked {
                    request_id,
                    client_id,
                    mut tokens,
                } => {
                    let results = match resolve_spotify_token(&client_id, &mut tokens, &evt_tx, hwnd_raw) {
                        Ok(tok) => spotify::fetch_liked_tracks_api(&tok)
                            .map(|seeds| {
                                seeds
                                    .iter()
                                    .map(|s| SearchItem::Track(spotify::seed_to_track(s)))
                                    .collect()
                            })
                            .map_err(|e| format!("{e:#}")),
                        Err(e) => Err(format!("{e:#}")),
                    };
                    let _ = evt_tx.send(WorkerEvent::SearchFinished {
                        request_id,
                        results,
                    });
                    notify_ui(hwnd_raw);
                }
                WorkerCmd::LoadSpotify {
                    request_id,
                    target,
                    client_id,
                    mut tokens,
                    action,
                } => {
                    let tok_opt = tokens.as_mut().and_then(|t| {
                        resolve_spotify_token(&client_id, t, &evt_tx, hwnd_raw).ok()
                    });
                    match spotify::fetch_spotify_target(&target, tok_opt.as_deref()) {
                        Ok((pl_name, seeds)) => {
                            let tracks: Vec<TrackInfo> =
                                seeds.iter().map(spotify::seed_to_track).collect();
                            let playlist_title = format!("Spotify: {pl_name}");
                            let mut tracks_res = Ok(tracks);
                            if action == PlaylistLoadAction::SavePlaylist {
                                if let Ok(list) = &tracks_res {
                                    if !list.is_empty() {
                                        if let Some(c) = &mut cache {
                                            let (notice, saved_id) =
                                                match c.save_playlist(&playlist_title, list) {
                                                    Ok(pid) => (
                                                        Some(format!(
                                                            "Playlist '{}' ({} lagu) tersimpan",
                                                            playlist_title,
                                                            list.len()
                                                        )),
                                                        Some(pid),
                                                    ),
                                                    Err(e) => {
                                                        (Some(format!("Gagal simpan: {e}")), None)
                                                    }
                                                };
                                            let playlists = c.list_playlists().unwrap_or_default();
                                            let _ = evt_tx.send(WorkerEvent::SavedPlaylistsUpdated {
                                                playlists,
                                                notice,
                                                selected_playlist_id: saved_id,
                                            });
                                        } else {
                                            tracks_res =
                                                Err("Penyimpanan lokal tidak tersedia".to_string());
                                        }
                                    }
                                }
                            }
                            let _ = evt_tx.send(WorkerEvent::PlaylistTracksLoaded {
                                request_id,
                                playlist_id: None,
                                playlist_title,
                                tracks: tracks_res,
                                action,
                            });
                        }
                        Err(err) => {
                            let _ = evt_tx.send(WorkerEvent::PlaylistTracksLoaded {
                                request_id,
                                playlist_id: None,
                                playlist_title: "Spotify".to_string(),
                                tracks: Err(format!("{err:#}")),
                                action,
                            });
                        }
                    }
                    notify_ui(hwnd_raw);
                }
                WorkerCmd::ScanLocal {
                    request_id,
                    folders,
                } => {
                    let tracks = local::scan_local_folders(&folders);
                    let _ = evt_tx.send(WorkerEvent::LocalScanFinished { request_id, tracks });
                    notify_ui(hwnd_raw);
                }
                WorkerCmd::LoadTrack {
                    request_id,
                    track,
                    resume_ms,
                    cookie,
                } => {
                    let mut cover_url = track.thumbnail_url.clone();
                    let stream_url = if let Some(path) = &track.local_path {
                        if std::path::Path::new(path).is_file() {
                            Ok(local::local_path_to_file_uri(path))
                        } else {
                            Err("File audio lokal tidak ditemukan di disk".to_string())
                        }
                    } else if track.video_id.starts_with("spmatch:") {
                        let resolved = if let Some(cached_vid) = sp_resolved_ids.get(&track.video_id) {
                            Ok(cached_vid.clone())
                        } else if let Some(client) = &ytm {
                            match client.find_best_match(
                                &track.title,
                                &track.artist,
                                track.duration_ms,
                                cookie.as_deref(),
                            ) {
                                Some(matched) => {
                                    sp_resolved_ids.insert(
                                        track.video_id.clone(),
                                        matched.video_id.clone(),
                                    );
                                    if cover_url.is_empty() && !matched.thumbnail_url.is_empty() {
                                        cover_url = matched.thumbnail_url;
                                    }
                                    Ok(matched.video_id)
                                }
                                None => Err("Lagu Spotify tidak ditemukan padanannya di YouTube Music".to_string()),
                            }
                        } else {
                            Err("HTTP client YouTube Music gagal diinisialisasi".to_string())
                        };
                        match resolved {
                            Ok(vid) => ytdlp::resolve_audio_stream_url(&vid).map_err(|e| e.to_string()),
                            Err(err) => Err(err),
                        }
                    } else {
                        ytdlp::resolve_audio_stream_url(&track.video_id).map_err(|e| e.to_string())
                    };
                    let _ = evt_tx.send(WorkerEvent::StreamReady {
                        request_id,
                        video_id: track.video_id.clone(),
                        stream_url,
                        resume_ms,
                        is_refresh: false,
                    });
                    notify_ui(hwnd_raw);

                    let offset_ms = cache
                        .as_ref()
                        .and_then(|c| c.get_offset_ms(&track.video_id).ok())
                        .unwrap_or(0);
                    let sidecar = track
                        .local_path
                        .as_deref()
                        .and_then(local::read_sidecar_lrc);
                    let lyrics = if let Some(raw_lrc) = sidecar {
                        LyricsContent::from_raw(Some(&raw_lrc), None)
                    } else {
                        match &lyrics_client {
                            Some(lc) => lc.get_or_fetch(cache.as_ref(), &track),
                            None => LyricsContent::NotFound,
                        }
                    };
                    let _ = evt_tx.send(WorkerEvent::LyricsReady {
                        request_id,
                        video_id: track.video_id.clone(),
                        lyrics,
                        offset_ms,
                    });
                    notify_ui(hwnd_raw);

                    let cover_opt = if let Some(path) = &track.local_path {
                        local::read_id3v2_cover_bytes(path).and_then(|b| prepare_cover_image(&b))
                    } else if !cover_url.is_empty() {
                        ytm.as_ref()
                            .and_then(|client| client.download_bytes(&cover_url).ok())
                            .and_then(|bytes| prepare_cover_image(&bytes))
                    } else {
                        None
                    };
                    if let Some(cover) = cover_opt {
                        let _ = evt_tx.send(WorkerEvent::CoverReady {
                            request_id,
                            video_id: track.video_id.clone(),
                            cover,
                        });
                        notify_ui(hwnd_raw);
                    }
                }
                WorkerCmd::RefreshStreamUrl {
                    request_id,
                    video_id,
                    resume_ms,
                } => {
                    let lookup_id = sp_resolved_ids
                        .get(&video_id)
                        .map(String::as_str)
                        .unwrap_or(&video_id);
                    let stream_url =
                        ytdlp::resolve_audio_stream_url(lookup_id).map_err(|e| e.to_string());
                    let _ = evt_tx.send(WorkerEvent::StreamReady {
                        request_id,
                        video_id,
                        stream_url,
                        resume_ms,
                        is_refresh: true,
                    });
                    notify_ui(hwnd_raw);
                }
                WorkerCmd::SaveOffset {
                    video_id,
                    offset_ms,
                } => {
                    if let Some(c) = &cache {
                        let _ = c.set_offset_ms(&video_id, offset_ms);
                    }
                }
                WorkerCmd::SaveQueue(tracks) => {
                    if let Some(c) = &mut cache {
                        let _ = c.save_queue(&tracks);
                    }
                }
                WorkerCmd::SavePlaylist { name, tracks } => {
                    if let Some(c) = &mut cache {
                        let (notice, saved_id) = match c.save_playlist(&name, &tracks) {
                            Ok(pid) => (Some(format!("Playlist '{}' tersimpan", name)), Some(pid)),
                            Err(e) => (Some(format!("Gagal simpan: {e}")), None),
                        };
                        let playlists = c.list_playlists().unwrap_or_default();
                        let _ = evt_tx.send(WorkerEvent::SavedPlaylistsUpdated {
                            playlists,
                            notice,
                            selected_playlist_id: saved_id,
                        });
                        notify_ui(hwnd_raw);
                    }
                }
                WorkerCmd::CreatePlaylist(name) => {
                    if let Some(c) = &mut cache {
                        let clean_name = if name.trim().is_empty() {
                            "Playlist Baru".to_string()
                        } else {
                            name.trim().to_string()
                        };
                        let (notice, selected_id) = match c.create_playlist(&clean_name) {
                            Ok(pid) => (
                                Some(format!("Playlist '{}' siap (tujuan ♥)", clean_name)),
                                Some(pid),
                            ),
                            Err(e) => (Some(format!("Gagal buat playlist: {e}")), None),
                        };
                        let playlists = c.list_playlists().unwrap_or_default();
                        let _ = evt_tx.send(WorkerEvent::SavedPlaylistsUpdated {
                            playlists,
                            notice,
                            selected_playlist_id: selected_id,
                        });
                        notify_ui(hwnd_raw);
                    }
                }
                WorkerCmd::AddFavorite(track) => {
                    if let Some(c) = &mut cache {
                        let notice = match c.add_to_favorites(&track) {
                            Ok(true) => Some(format!("'{}' disimpan ke Lagu Favorit", track.title)),
                            Ok(false) => Some("Lagu sudah ada di Lagu Favorit".to_string()),
                            Err(e) => Some(format!("Gagal simpan: {e}")),
                        };
                        let playlists = c.list_playlists().unwrap_or_default();
                        let _ = evt_tx.send(WorkerEvent::SavedPlaylistsUpdated {
                            playlists,
                            notice,
                            selected_playlist_id: None,
                        });
                        notify_ui(hwnd_raw);
                    }
                }
                WorkerCmd::AddTrackToPlaylist {
                    playlist_id,
                    playlist_name,
                    track,
                } => {
                    if let Some(c) = &mut cache {
                        let notice = match c.add_track_to_playlist(playlist_id, &track) {
                            Ok(true) => Some(format!("'{}' disimpan ke '{}'", track.title, playlist_name)),
                            Ok(false) => Some(format!("'{}' sudah ada di '{}'", track.title, playlist_name)),
                            Err(e) => Some(format!("Gagal simpan: {e}")),
                        };
                        let playlists = c.list_playlists().unwrap_or_default();
                        let _ = evt_tx.send(WorkerEvent::SavedPlaylistsUpdated {
                            playlists,
                            notice,
                            selected_playlist_id: None,
                        });
                        notify_ui(hwnd_raw);
                    }
                }
                WorkerCmd::LoadSavedPlaylists => {
                    if let Some(c) = &cache {
                        let playlists = c.list_playlists().unwrap_or_default();
                        let _ = evt_tx.send(WorkerEvent::SavedPlaylistsUpdated {
                            playlists,
                            notice: None,
                            selected_playlist_id: None,
                        });
                        notify_ui(hwnd_raw);
                    }
                }
                WorkerCmd::LoadSavedPlaylistTracks {
                    request_id,
                    playlist_id,
                    action,
                } => {
                    if let Some(c) = &cache {
                        let res = c.load_playlist_tracks(playlist_id);
                        match res {
                            Ok((playlist_title, tracks)) => {
                                let _ = evt_tx.send(WorkerEvent::PlaylistTracksLoaded {
                                    request_id,
                                    playlist_id: Some(playlist_id),
                                    playlist_title,
                                    tracks: Ok(tracks),
                                    action,
                                });
                            }
                            Err(err) => {
                                let _ = evt_tx.send(WorkerEvent::PlaylistTracksLoaded {
                                    request_id,
                                    playlist_id: Some(playlist_id),
                                    playlist_title: "Tersimpan".to_string(),
                                    tracks: Err(format!("{err:#}")),
                                    action,
                                });
                            }
                        }
                        notify_ui(hwnd_raw);
                    }
                }
                WorkerCmd::RemoveTrackFromSavedPlaylist {
                    request_id,
                    playlist_id,
                    video_id,
                } => {
                    if let Some(c) = &mut cache {
                        let notice = match c.remove_track_from_playlist(playlist_id, &video_id) {
                            Ok(()) => Some("Lagu dihapus dari playlist".to_string()),
                            Err(e) => Some(format!("Gagal hapus lagu: {e}")),
                        };
                        let playlists = c.list_playlists().unwrap_or_default();
                        let _ = evt_tx.send(WorkerEvent::SavedPlaylistsUpdated {
                            playlists,
                            notice,
                            selected_playlist_id: None,
                        });
                        match c.load_playlist_tracks(playlist_id) {
                            Ok((playlist_title, tracks)) => {
                                let _ = evt_tx.send(WorkerEvent::PlaylistTracksLoaded {
                                    request_id,
                                    playlist_id: Some(playlist_id),
                                    playlist_title,
                                    tracks: Ok(tracks),
                                    action: PlaylistLoadAction::InspectSaved,
                                });
                            }
                            Err(err) => {
                                let _ = evt_tx.send(WorkerEvent::PlaylistTracksLoaded {
                                    request_id,
                                    playlist_id: Some(playlist_id),
                                    playlist_title: "Tersimpan".to_string(),
                                    tracks: Err(format!("{err:#}")),
                                    action: PlaylistLoadAction::InspectSaved,
                                });
                            }
                        }
                        notify_ui(hwnd_raw);
                    }
                }
                WorkerCmd::DeleteSavedPlaylist(playlist_id) => {
                    if let Some(c) = &mut cache {
                        let _ = c.delete_playlist(playlist_id);
                        let playlists = c.list_playlists().unwrap_or_default();
                        let _ = evt_tx.send(WorkerEvent::SavedPlaylistsUpdated {
                            playlists,
                            notice: Some("Playlist tersimpan dihapus".to_string()),
                            selected_playlist_id: None,
                        });
                        notify_ui(hwnd_raw);
                    }
                }
                WorkerCmd::UpdateYtdlp => {
                    let res = ytdlp::update_ytdlp().map_err(|e| e.to_string());
                    let _ = evt_tx.send(WorkerEvent::YtdlpUpdated(res));
                    notify_ui(hwnd_raw);
                }
        }
    }
}
