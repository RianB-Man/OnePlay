pub mod animations;
pub mod renderer;
pub mod theme;

use std::ffi::c_void;
use std::time::{Duration, Instant};

use anyhow::{Context, Result};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HANDLE, HGLOBAL, HWND, LPARAM, LRESULT, POINT, RECT, WPARAM};
use windows::Win32::Graphics::Direct2D::Common::{D2D1_COLOR_F, D2D_RECT_F};
use windows::Win32::Graphics::Dwm::{
    DwmExtendFrameIntoClientArea, DwmSetWindowAttribute, DWMSBT_NONE, DWMSBT_TRANSIENTWINDOW,
    DWMWA_BORDER_COLOR, DWMWA_SYSTEMBACKDROP_TYPE, DWMWA_WINDOW_CORNER_PREFERENCE,
    DWMWCP_DONOTROUND, DWMWCP_ROUND,
};
use windows::Win32::Graphics::Gdi::{
    GetMonitorInfoW, MonitorFromWindow, ScreenToClient, ValidateRect, MONITORINFO,
    MONITOR_DEFAULTTONEAREST,
};
use windows::Win32::System::Com::{CoCreateInstance, CoTaskMemFree, CLSCTX_INPROC_SERVER};
use windows::Win32::System::DataExchange::{
    CloseClipboard, EmptyClipboard, GetClipboardData, OpenClipboard, SetClipboardData,
};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::System::Memory::{
    GetProcessHeap, GlobalAlloc, GlobalLock, GlobalUnlock, HeapCompact, GMEM_MOVEABLE, HEAP_FLAGS,
};
use windows::Win32::UI::Controls::MARGINS;
use windows::Win32::UI::HiDpi::GetDpiForWindow;
use windows::Win32::UI::Input::KeyboardAndMouse::{
    GetKeyState, RegisterHotKey, ReleaseCapture, SetCapture, TrackMouseEvent, UnregisterHotKey,
    MOD_ALT, MOD_CONTROL, TME_LEAVE, TRACKMOUSEEVENT, VK_BACK, VK_CONTROL, VK_DOWN, VK_ESCAPE,
    VK_LEFT, VK_RETURN, VK_RIGHT, VK_SHIFT, VK_SPACE, VK_TAB, VK_UP,
};
use windows::Win32::UI::Shell::{
    FileOpenDialog, IFileOpenDialog, FOS_PICKFOLDERS, SIGDN_FILESYSPATH,
};
use windows::Win32::UI::WindowsAndMessaging::{
    CreateWindowExW, DefWindowProcW, DispatchMessageW, GetClientRect, GetMessageW,
    GetWindowLongPtrW, GetWindowRect, IsZoomed, KillTimer, LoadCursorW, LoadImageW,
    PostQuitMessage, RegisterClassExW, SetTimer, SetWindowLongPtrW, SetWindowPos, ShowWindow,
    TranslateMessage, GWLP_USERDATA, GWL_EXSTYLE, HICON, HTBOTTOM, HTBOTTOMLEFT, HTBOTTOMRIGHT,
    HTCAPTION, HTCLIENT, HTLEFT, HTRIGHT, HTTOP, HTTOPLEFT, HTTOPRIGHT, HTTRANSPARENT,
    HWND_NOTOPMOST, HWND_TOPMOST, IDC_ARROW, IDC_HAND, IMAGE_ICON, LR_DEFAULTSIZE, LR_SHARED,
    MINMAXINFO, MSG, SWP_FRAMECHANGED, SWP_NOACTIVATE, SWP_NOMOVE, SWP_NOSIZE, SW_HIDE,
    SW_MAXIMIZE, SW_RESTORE, SW_SHOW, SetCursor, WM_CHAR, WM_CONTEXTMENU, WM_DESTROY,
    WM_DPICHANGED, WM_EXITSIZEMOVE, WM_GETMINMAXINFO, WM_HOTKEY, WM_KEYDOWN, WM_LBUTTONDBLCLK,
    WM_LBUTTONDOWN, WM_LBUTTONUP, WM_MOUSEMOVE, WM_MOUSEWHEEL, WM_NCCALCSIZE, WM_NCHITTEST,
    WM_NCLBUTTONDBLCLK, WM_NCRBUTTONUP, WM_PAINT, WM_RBUTTONUP, WM_SETCURSOR, WM_SETTINGCHANGE,
    WM_SIZE, WM_TIMER, WNDCLASSEXW, WS_EX_APPWINDOW, WS_EX_NOREDIRECTIONBITMAP, WS_EX_TOPMOST,
    WS_EX_TRANSPARENT, WS_MAXIMIZEBOX, WS_MINIMIZEBOX, WS_POPUP, WS_THICKFRAME, WS_VISIBLE,
};

use crate::app::{BackgroundWorker, PlaylistLoadAction, WorkerCmd, WorkerEvent, WM_APP_WORKER_EVENT};
use crate::config::{detect_windows_light_theme, set_autostart, AppConfig, SavedTrack, ThemePreset};
use crate::lyrics::cache::{LyricsCache, SavedPlaylistMeta};
use crate::lyrics::lrc::LyricsContent;
use crate::player::queue::{PlayQueue, PrevAction};
use crate::player::smtc::{
    SMTC_CMD_NEXT, SMTC_CMD_PAUSE, SMTC_CMD_PLAY, SMTC_CMD_PREV, SMTC_CMD_STOP, WM_APP_SMTC_CMD,
};
use crate::player::{AudioPlayer, WM_APP_MEDIA_ENDED, WM_APP_MEDIA_FAILED, WM_APP_PLAYBACK_STATE};
use crate::spotify;
use crate::tray::{
    TrayIcon, IDM_EXIT, IDM_NEXT_TRACK, IDM_OPACITY_100, IDM_OPACITY_50, IDM_OPACITY_70,
    IDM_OPACITY_85, IDM_OPEN_LOCAL, IDM_OPEN_SEARCH, IDM_OPEN_SETTINGS, IDM_PLAY_PAUSE,
    IDM_THEME_AUTO, IDM_THEME_DARK, IDM_THEME_LIGHT, IDM_THEME_LIQUID, IDM_THEME_MINIMAL,
    IDM_TOGGLE_CLICK_THROUGH, IDM_TOGGLE_COMPACT, IDM_TOGGLE_MAXIMIZE, IDM_TOGGLE_TOP,
    IDM_TOGGLE_VISIBLE, WM_TRAY_ICON,
};
use crate::ui::animations::LyricScrollAnimator;
use crate::ui::renderer::{
    ActiveView, D2DRenderer, HitAction, InspectedPlaylist, PlaylistInspectSource, RenderState,
};
use crate::ui::theme::resolve_theme;
use crate::ytmusic::{parse_search_input, ParsedQuery, SearchItem, TrackInfo};

const HOTKEY_CLICK_THROUGH_ID: i32 = 1;
const TIMER_PLAYBACK_ID: usize = 101;
const TIMER_ANIM_ID: usize = 102;
const RESIZE_BORDER_PX: i32 = 8;
const DWMWA_COLOR_NONE: u32 = 0xFFFFFFFE;
const CF_UNICODETEXT_FMT: u32 = 13;
const WM_MOUSELEAVE_MSG: u32 = 0x02A3;

#[derive(Debug, Clone, Copy)]
enum DragTarget {
    Seek(D2D_RECT_F),
    Volume(D2D_RECT_F),
    Opacity(D2D_RECT_F),
}

struct AppWindowState {
    hwnd: HWND,
    config: AppConfig,
    windows_is_light: bool,
    visible: bool,
    view: ActiveView,
    nav_menu_open: bool,
    renderer: D2DRenderer,
    tray: Option<TrayIcon>,
    worker: BackgroundWorker,
    player: Option<AudioPlayer>,
    queue: PlayQueue,
    lyrics: LyricsContent,
    active_lyric_idx: Option<usize>,
    animator: LyricScrollAnimator,
    plain_scroll_y: f32,
    lyric_offset_ms: i32,
    accent_override: Option<D2D1_COLOR_F>,
    search_query: String,
    search_focused: bool,
    search_loading: bool,
    search_results: Vec<SearchItem>,
    search_scroll_y: f32,
    local_tracks: Vec<TrackInfo>,
    local_filter: String,
    local_filter_focused: bool,
    local_scanning: bool,
    local_scanned_once: bool,
    local_scroll_y: f32,
    queue_scroll_y: f32,
    queue_show_saved: bool,
    playlist_input: String,
    playlist_input_focused: bool,
    target_playlist_id: Option<i64>,
    saved_playlists: Vec<SavedPlaylistMeta>,
    saved_scroll_y: f32,
    inspected_search_playlist: Option<InspectedPlaylist>,
    inspected_saved_playlist: Option<InspectedPlaylist>,
    status_line: String,
    spotify_connecting: bool,
    is_playing: bool,
    is_muted: bool,
    sleep_deadline: Option<Instant>,
    settings_scroll_y: f32,
    keyboard_focus_nav: bool,
    position_ms: u64,
    duration_ms: u64,
    next_request_id: u64,
    active_track_req_id: u64,
    active_search_req_id: u64,
    active_local_req_id: u64,
    stream_loaded_for_current: bool,
    refresh_attempts: u8,
    drag_target: Option<DragTarget>,
    hover_pos: Option<(f32, f32)>,
    tracking_mouse_leave: bool,
    playback_timer_active: bool,
    anim_timer_active: bool,
}

impl AppWindowState {
    fn next_req_id(&mut self) -> u64 {
        self.next_request_id = self.next_request_id.wrapping_add(1).max(1);
        self.next_request_id
    }

    fn is_maximized(&self) -> bool {
        unsafe { IsZoomed(self.hwnd).as_bool() }
    }

    fn active_target_playlist(&self) -> Option<(i64, String)> {
        let pid = self.target_playlist_id?;
        self.saved_playlists
            .iter()
            .find(|p| p.id == pid)
            .map(|p| (p.id, p.name.clone()))
    }

    fn save_track_to_active_playlist(&mut self, track: TrackInfo) {
        if let Some((pid, pname)) = self.active_target_playlist() {
            self.status_line = format!("Menyimpan '{}' ke '{}'...", track.title, pname);
            self.worker.send(WorkerCmd::AddTrackToPlaylist {
                playlist_id: pid,
                playlist_name: pname,
                track,
            });
        } else {
            self.status_line = format!("Menyimpan '{}' ke Lagu Favorit...", track.title);
            self.worker.send(WorkerCmd::AddFavorite(track));
        }
    }

    fn dispatch_spotify_target(
        &mut self,
        target: spotify::SpotifyTarget,
        action: PlaylistLoadAction,
        status_msg: &str,
    ) {
        let req_id = self.next_req_id();
        self.active_search_req_id = req_id;
        self.search_loading = true;
        self.status_line = status_msg.to_string();
        self.worker.send(WorkerCmd::LoadSpotify {
            request_id: req_id,
            target,
            client_id: self.config.spotify_client_id.clone(),
            tokens: self.config.get_spotify_tokens(),
            action,
        });
    }

    fn import_youtube_playlist_from_text(&mut self, raw: &str) -> bool {
        let trimmed = raw.trim();
        if let Some(target) = spotify::parse_spotify_input(trimmed) {
            self.dispatch_spotify_target(
                target,
                PlaylistLoadAction::SavePlaylist,
                "Mengambil & menyimpan playlist Spotify...",
            );
            return true;
        }
        if let ParsedQuery::PlaylistBrowseId(browse_id) = parse_search_input(trimmed) {
            let req_id = self.next_req_id();
            self.active_search_req_id = req_id;
            self.search_loading = true;
            self.status_line = "Mengambil & menyimpan playlist YouTube...".to_string();
            let cookie = self.config.get_cookie();
            self.worker.send(WorkerCmd::LoadPlaylist {
                request_id: req_id,
                browse_id,
                cookie,
                action: PlaylistLoadAction::SavePlaylist,
            });
            true
        } else {
            self.status_line =
                "Tempel link playlist YouTube / YTM / Spotify yang valid".to_string();
            false
        }
    }

    fn submit_playlist_input(&mut self) {
        let raw = self.playlist_input.trim().to_string();
        if raw.is_empty() {
            self.status_line = "Ketik nama playlist baru atau tempel link YouTube / Spotify".to_string();
            return;
        }
        if spotify::parse_spotify_input(&raw).is_some()
            || matches!(parse_search_input(&raw), ParsedQuery::PlaylistBrowseId(_))
        {
            if self.import_youtube_playlist_from_text(&raw) {
                self.playlist_input.clear();
            }
        } else {
            self.playlist_input.clear();
            self.status_line = format!("Membuat playlist '{}'...", raw);
            self.worker.send(WorkerCmd::CreatePlaylist(raw));
        }
    }

    fn filtered_local_tracks(&self) -> Vec<(usize, &TrackInfo)> {
        let needle = self.local_filter.trim().to_lowercase();
        self.local_tracks
            .iter()
            .enumerate()
            .filter(|(_, t)| {
                if needle.is_empty() {
                    true
                } else {
                    t.title.to_lowercase().contains(&needle)
                        || t.artist.to_lowercase().contains(&needle)
                        || t.album.to_lowercase().contains(&needle)
                }
            })
            .collect()
    }

    fn render_now(&mut self) {
        let theme = resolve_theme(
            self.config.theme,
            self.windows_is_light,
            self.config.opacity,
            self.accent_override,
        );
        let has_cookie = self.config.get_cookie().is_some();
        let spotify_tokens = self.config.get_spotify_tokens();
        let spotify_connected = spotify_tokens.is_some();
        let spotify_user_name = spotify_tokens
            .as_ref()
            .map(|t| t.display_name.clone())
            .unwrap_or_default();
        let cid_trim = self.config.spotify_client_id.trim();
        let spotify_client_id_hint = if cid_trim.len() >= 10 {
            format!("{}...{}", &cid_trim[..4], &cid_trim[cid_trim.len() - 4..])
        } else {
            cid_trim.to_string()
        };
        let current_track = self.queue.current();
        let effective_duration = if self.duration_ms > 0 {
            self.duration_ms
        } else {
            current_track.map(|t| t.duration_ms).unwrap_or(0)
        };
        let is_maximized = self.is_maximized();
        let needle = self.local_filter.trim().to_lowercase();
        let local_filtered: Vec<(usize, &TrackInfo)> = self
            .local_tracks
            .iter()
            .enumerate()
            .filter(|(_, t)| {
                if needle.is_empty() {
                    true
                } else {
                    t.title.to_lowercase().contains(&needle)
                        || t.artist.to_lowercase().contains(&needle)
                        || t.album.to_lowercase().contains(&needle)
                }
            })
            .collect();

        let sleep_remaining_secs = self
            .sleep_deadline
            .map(|d| d.saturating_duration_since(Instant::now()).as_secs());

        let state = RenderState {
            view: self.view,
            nav_menu_open: self.nav_menu_open,
            compact_mode: self.config.compact_mode,
            is_maximized,
            click_through: self.config.click_through,
            hover_pos: self.hover_pos,
            theme,
            theme_preset: self.config.theme,
            opacity: self.config.opacity,
            always_on_top: self.config.always_on_top,
            autostart: self.config.autostart,
            has_cookie,
            spotify_client_id_hint: &spotify_client_id_hint,
            spotify_connected,
            spotify_user_name: &spotify_user_name,
            spotify_connecting: self.spotify_connecting,
            current_track,
            status_line: &self.status_line,
            is_playing: self.is_playing,
            position_ms: self.position_ms,
            duration_ms: effective_duration,
            volume: self.config.volume,
            is_muted: self.is_muted,
            playback_rate: self.config.playback_rate,
            sleep_remaining_secs,
            lyric_font_scale: self.config.lyric_font_scale,
            keyboard_focus_nav: self.keyboard_focus_nav,
            settings_scroll_y: self.settings_scroll_y,
            shuffle: self.queue.shuffle,
            repeat: self.queue.repeat,
            lyrics: &self.lyrics,
            active_lyric_idx: self.active_lyric_idx,
            lyric_scroll_offset: self.animator.current_offset(),
            lyric_highlight_blend: self.animator.highlight_blend(),
            plain_scroll_y: self.plain_scroll_y,
            lyric_offset_ms: self.lyric_offset_ms,
            search_query: &self.search_query,
            search_focused: self.search_focused,
            search_loading: self.search_loading,
            search_results: &self.search_results,
            search_scroll_y: self.search_scroll_y,
            local_filter: &self.local_filter,
            local_filter_focused: self.local_filter_focused,
            local_scanning: self.local_scanning,
            local_folders_count: self.config.local_folders.len(),
            local_filtered: &local_filtered,
            local_scroll_y: self.local_scroll_y,
            queue_items: &self.queue.items,
            queue_current_idx: self.queue.current_index,
            queue_scroll_y: self.queue_scroll_y,
            queue_show_saved: self.queue_show_saved,
            playlist_input: &self.playlist_input,
            playlist_input_focused: self.playlist_input_focused,
            target_playlist_id: self.target_playlist_id,
            saved_playlists: &self.saved_playlists,
            saved_scroll_y: self.saved_scroll_y,
            inspected_search_playlist: self.inspected_search_playlist.as_ref(),
            inspected_saved_playlist: self.inspected_saved_playlist.as_ref(),
        };

        if let Err(err) = self.renderer.render(&state) {
            tracing::error!("Render gagal: {err:#}");
        }
    }

    fn apply_dwm_attributes(&self) {
        let theme = resolve_theme(
            self.config.theme,
            self.windows_is_light,
            self.config.opacity,
            self.accent_override,
        );
        let maximized = self.is_maximized();
        unsafe {
            let margins = MARGINS {
                cxLeftWidth: -1,
                cxRightWidth: -1,
                cyTopHeight: -1,
                cyBottomHeight: -1,
            };
            let _ = DwmExtendFrameIntoClientArea(self.hwnd, &margins);

            let corner = if maximized || theme.is_liquid_glass {
                DWMWCP_DONOTROUND
            } else {
                DWMWCP_ROUND
            };
            let _ = DwmSetWindowAttribute(
                self.hwnd,
                DWMWA_WINDOW_CORNER_PREFERENCE,
                &corner as *const _ as *const c_void,
                std::mem::size_of_val(&corner) as u32,
            );

            let border_color = DWMWA_COLOR_NONE;
            let _ = DwmSetWindowAttribute(
                self.hwnd,
                DWMWA_BORDER_COLOR,
                &border_color as *const _ as *const c_void,
                std::mem::size_of_val(&border_color) as u32,
            );

            let backdrop = if theme.use_acrylic {
                DWMSBT_TRANSIENTWINDOW
            } else {
                DWMSBT_NONE
            };
            let _ = DwmSetWindowAttribute(
                self.hwnd,
                DWMWA_SYSTEMBACKDROP_TYPE,
                &backdrop as *const _ as *const c_void,
                std::mem::size_of_val(&backdrop) as u32,
            );
        }
    }

    fn apply_window_flags(&self) {
        unsafe {
            let mut ex_style = GetWindowLongPtrW(self.hwnd, GWL_EXSTYLE);
            if self.config.click_through {
                ex_style |= WS_EX_TRANSPARENT.0 as isize;
            } else {
                ex_style &= !(WS_EX_TRANSPARENT.0 as isize);
            }
            SetWindowLongPtrW(self.hwnd, GWL_EXSTYLE, ex_style);

            let insert_after = if self.config.always_on_top {
                HWND_TOPMOST
            } else {
                HWND_NOTOPMOST
            };
            let _ = SetWindowPos(
                self.hwnd,
                Some(insert_after),
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE | SWP_FRAMECHANGED,
            );
        }
    }

    fn sync_playback_timer(&mut self) {
        if self.is_playing && !self.playback_timer_active {
            unsafe {
                SetTimer(Some(self.hwnd), TIMER_PLAYBACK_ID, 250, None);
            }
            self.playback_timer_active = true;
        } else if !self.is_playing && self.playback_timer_active {
            unsafe {
                let _ = KillTimer(Some(self.hwnd), TIMER_PLAYBACK_ID);
            }
            self.playback_timer_active = false;
        }
    }

    fn ensure_anim_timer(&mut self) {
        if self.animator.is_animating() && !self.anim_timer_active {
            unsafe {
                SetTimer(Some(self.hwnd), TIMER_ANIM_ID, 16, None);
            }
            self.anim_timer_active = true;
        }
    }

    fn stop_anim_timer(&mut self) {
        if self.anim_timer_active {
            unsafe {
                let _ = KillTimer(Some(self.hwnd), TIMER_ANIM_ID);
            }
            self.anim_timer_active = false;
        }
    }

    fn sync_queue_storage(&mut self) {
        self.config.saved_queue_index = self.queue.current_index;
        self.worker.send(WorkerCmd::SaveQueue(self.queue.items.clone()));
        let _ = self.config.save();
    }

    fn start_track(&mut self, track: TrackInfo, resume_ms: u64) {
        let req_id = self.next_req_id();
        self.active_track_req_id = req_id;
        self.stream_loaded_for_current = false;
        self.refresh_attempts = 0;
        self.position_ms = resume_ms;
        self.duration_ms = track.duration_ms;
        self.lyrics = LyricsContent::Loading;
        self.active_lyric_idx = None;
        self.plain_scroll_y = 0.0;
        self.animator.reset(0);
        self.stop_anim_timer();
        self.renderer.set_cover(None);
        self.accent_override = None;
        self.status_line = if track.is_local() {
            "Membuka file lokal...".to_string()
        } else {
            "Memuat stream audio...".to_string()
        };

        self.config.last_track = Some(SavedTrack {
            video_id: track.video_id.clone(),
            title: track.title.clone(),
            artist: track.artist.clone(),
            album: track.album.clone(),
            duration_ms: track.duration_ms,
            thumbnail_url: track.thumbnail_url.clone(),
            local_path: track.local_path.clone(),
        });
        self.config.last_position_ms = resume_ms;
        self.config.saved_queue_index = self.queue.current_index;
        let _ = self.config.save();
        self.worker.send(WorkerCmd::SaveQueue(self.queue.items.clone()));

        self.worker.send(WorkerCmd::LoadTrack {
            request_id: req_id,
            track,
            resume_ms,
            cookie: self.config.get_cookie(),
        });
        self.render_now();
    }

    fn toggle_play_pause(&mut self) {
        if !self.stream_loaded_for_current {
            if let Some(track) = self.queue.current().cloned() {
                let resume = self.position_ms;
                self.start_track(track, resume);
                return;
            }
            self.view = ActiveView::Search;
            self.search_focused = true;
            self.render_now();
            return;
        }
        if let Some(player) = &self.player {
            if let Ok(playing) = player.toggle_play_pause() {
                self.is_playing = playing;
                self.sync_playback_timer();
                self.render_now();
            }
        }
    }

    fn play_next(&mut self, auto_ended: bool) {
        if let Some(next_track) = self.queue.advance_next(auto_ended) {
            self.start_track(next_track, 0);
        } else {
            self.is_playing = false;
            self.sync_playback_timer();
            self.render_now();
        }
    }

    fn play_previous(&mut self) {
        match self.queue.go_previous(self.position_ms) {
            PrevAction::RestartCurrent => {
                if let Some(player) = &self.player {
                    let _ = player.seek_ms(0);
                }
                self.position_ms = 0;
                self.update_active_lyric();
                self.render_now();
            }
            PrevAction::Switch(track) => self.start_track(track, 0),
            PrevAction::None => {}
        }
    }

    fn run_search(&mut self) {
        let query = self.search_query.trim().to_string();
        if query.is_empty() {
            return;
        }
        self.inspected_search_playlist = None;
        let cookie = self.config.get_cookie();
        if let Some(target) = spotify::parse_spotify_input(&query) {
            self.dispatch_spotify_target(
                target,
                PlaylistLoadAction::PlayNow,
                "Memuat playlist Spotify...",
            );
            self.render_now();
            return;
        }
        match parse_search_input(&query) {
            ParsedQuery::PlaylistBrowseId(browse_id) => {
                let req_id = self.next_req_id();
                self.active_search_req_id = req_id;
                self.search_loading = true;
                self.status_line = "Memuat playlist YouTube Music...".to_string();
                self.worker.send(WorkerCmd::LoadPlaylist {
                    request_id: req_id,
                    browse_id,
                    cookie,
                    action: PlaylistLoadAction::PlayNow,
                });
                self.render_now();
            }
            ParsedQuery::SingleVideoId(vid) => {
                let track = TrackInfo {
                    video_id: vid,
                    title: "Track YouTube Music".to_string(),
                    artist: "YouTube Music".to_string(),
                    album: String::new(),
                    duration_ms: 0,
                    thumbnail_url: String::new(),
                    local_path: None,
                };
                let chosen = self.queue.play_now(track);
                self.view = ActiveView::Lyrics;
                self.search_focused = false;
                self.start_track(chosen, 0);
            }
            ParsedQuery::TextSearch(clean_q) => {
                let req_id = self.next_req_id();
                self.active_search_req_id = req_id;
                self.search_loading = true;
                self.search_scroll_y = 0.0;
                self.status_line.clear();
                self.worker.send(WorkerCmd::Search {
                    request_id: req_id,
                    query: clean_q,
                    cookie,
                });
                self.render_now();
            }
        }
    }

    fn load_liked_songs(&mut self) {
        let Some(cookie) = self.config.get_cookie() else {
            self.status_line = "Cookie belum dipasang di Pengaturan".to_string();
            self.render_now();
            return;
        };
        self.inspected_search_playlist = None;
        let req_id = self.next_req_id();
        self.active_search_req_id = req_id;
        self.search_loading = true;
        self.search_scroll_y = 0.0;
        self.worker.send(WorkerCmd::LoadLiked {
            request_id: req_id,
            cookie,
        });
        self.render_now();
    }

    fn load_user_playlists(&mut self) {
        let Some(cookie) = self.config.get_cookie() else {
            self.status_line = "Cookie belum dipasang di Pengaturan".to_string();
            self.render_now();
            return;
        };
        self.inspected_search_playlist = None;
        let req_id = self.next_req_id();
        self.active_search_req_id = req_id;
        self.search_loading = true;
        self.search_scroll_y = 0.0;
        self.worker.send(WorkerCmd::LoadUserPlaylists {
            request_id: req_id,
            cookie,
        });
        self.render_now();
    }

    fn scan_local_library(&mut self) {
        let req_id = self.next_req_id();
        self.active_local_req_id = req_id;
        self.local_scanning = true;
        self.local_scanned_once = true;
        self.worker.send(WorkerCmd::ScanLocal {
            request_id: req_id,
            folders: self.config.local_folders.clone(),
        });
        self.render_now();
    }

    fn handle_worker_events(&mut self) {
        while let Ok(evt) = self.worker.rx.try_recv() {
            match evt {
                WorkerEvent::SearchFinished {
                    request_id,
                    results,
                } => {
                    if request_id != self.active_search_req_id {
                        continue;
                    }
                    self.search_loading = false;
                    match results {
                        Ok(list) => {
                            if list.is_empty() {
                                self.status_line = "Tidak ada hasil ditemukan".to_string();
                            } else {
                                self.status_line.clear();
                            }
                            self.search_results = list;
                        }
                        Err(err) => {
                            self.status_line = err;
                        }
                    }
                }
                WorkerEvent::PlaylistTracksLoaded {
                    request_id,
                    playlist_id,
                    playlist_title,
                    tracks,
                    action,
                } => {
                    if request_id != self.active_search_req_id {
                        continue;
                    }
                    self.search_loading = false;
                    match tracks {
                        Ok(list) if action == PlaylistLoadAction::InspectSaved => {
                            self.status_line.clear();
                            self.inspected_saved_playlist = Some(InspectedPlaylist {
                                playlist_id,
                                title: playlist_title,
                                tracks: list,
                                scroll_y: 0.0,
                            });
                        }
                        Ok(list) if !list.is_empty() => match action {
                            PlaylistLoadAction::PlayNow => {
                                self.queue.items = list;
                                self.queue.current_index = Some(0);
                                self.config.last_playlist_name = playlist_title.clone();
                                if let Some(first) = self.queue.current().cloned() {
                                    self.view = ActiveView::Lyrics;
                                    self.search_focused = false;
                                    self.start_track(first, 0);
                                    self.status_line = format!(
                                        "{} ({} lagu)",
                                        playlist_title,
                                        self.queue.items.len()
                                    );
                                }
                            }
                            PlaylistLoadAction::Enqueue => {
                                let mut added = 0usize;
                                for t in list {
                                    if self.queue.enqueue(t) {
                                        added += 1;
                                    }
                                }
                                self.sync_queue_storage();
                                self.status_line = format!(
                                    "+{} lagu dari '{}' ke antrean",
                                    added, playlist_title
                                );
                            }
                            PlaylistLoadAction::InspectSearch => {
                                self.status_line.clear();
                                self.inspected_search_playlist = Some(InspectedPlaylist {
                                    playlist_id: None,
                                    title: playlist_title,
                                    tracks: list,
                                    scroll_y: 0.0,
                                });
                            }
                            PlaylistLoadAction::InspectSaved | PlaylistLoadAction::SavePlaylist => {}
                        },
                        Ok(_) => {
                            self.status_line = "Playlist kosong atau tidak dapat diakses".to_string();
                        }
                        Err(err) => {
                            self.status_line = err;
                        }
                    }
                }
                WorkerEvent::SpotifyAuthFinished(res) => {
                    self.spotify_connecting = false;
                    match res {
                        Ok(tokens) => {
                            let display = tokens.display_name.clone();
                            match self.config.set_spotify_tokens(Some(&tokens)) {
                                Ok(()) => {
                                    let _ = self.config.save();
                                    self.status_line =
                                        format!("Spotify terhubung ({})", display);
                                }
                                Err(err) => {
                                    self.status_line =
                                        format!("Gagal simpan sesi Spotify: {err}");
                                }
                            }
                        }
                        Err(err) => {
                            self.status_line = format!("Login Spotify gagal: {err}");
                        }
                    }
                }
                WorkerEvent::SpotifyTokensUpdated(tokens) => {
                    if self.config.set_spotify_tokens(Some(&tokens)).is_ok() {
                        let _ = self.config.save();
                    }
                }
                WorkerEvent::LocalScanFinished { request_id, tracks } => {
                    if request_id != self.active_local_req_id {
                        continue;
                    }
                    self.local_scanning = false;
                    self.local_tracks = tracks;
                }
                WorkerEvent::StreamReady {
                    request_id,
                    video_id,
                    stream_url,
                    resume_ms,
                    is_refresh,
                } => {
                    if is_refresh {
                        tracing::info!("Stream URL berhasil disegarkan untuk {video_id}");
                    }
                    if request_id != self.active_track_req_id {
                        continue;
                    }
                    let Some(track) = self.queue.current().cloned() else {
                        continue;
                    };
                    if track.video_id != video_id {
                        continue;
                    }
                    match stream_url {
                        Ok(url) => {
                            if let Some(player) = &mut self.player {
                                match player.play_stream_url(&url, &track, resume_ms) {
                                    Ok(()) => {
                                        self.stream_loaded_for_current = true;
                                        self.is_playing = true;
                                        self.status_line.clear();
                                        self.sync_playback_timer();
                                    }
                                    Err(err) => {
                                        self.status_line = format!("Player gagal: {err}");
                                    }
                                }
                            } else {
                                self.status_line = "AudioPlayer tidak aktif di sistem ini".to_string();
                            }
                        }
                        Err(err) => {
                            self.is_playing = false;
                            self.sync_playback_timer();
                            self.status_line = err;
                        }
                    }
                }
                WorkerEvent::LyricsReady {
                    request_id,
                    video_id,
                    lyrics,
                    offset_ms,
                } => {
                    if request_id != self.active_track_req_id {
                        continue;
                    }
                    if self.queue.current().is_some_and(|t| t.video_id == video_id) {
                        self.lyrics = lyrics;
                        self.lyric_offset_ms = offset_ms;
                        self.active_lyric_idx =
                            self.lyrics.active_line_index(self.position_ms, offset_ms);
                        self.animator.reset(self.active_lyric_idx.unwrap_or(0));
                    }
                }
                WorkerEvent::CoverReady {
                    request_id,
                    video_id,
                    cover,
                } => {
                    if request_id != self.active_track_req_id {
                        continue;
                    }
                    if self.queue.current().is_some_and(|t| t.video_id == video_id) {
                        self.accent_override = cover.accent;
                        self.renderer.set_cover(Some(&cover));
                    }
                }
                WorkerEvent::SavedPlaylistsUpdated {
                    playlists,
                    notice,
                    selected_playlist_id,
                } => {
                    self.saved_playlists = playlists;
                    if let Some(pid) = selected_playlist_id {
                        self.target_playlist_id = Some(pid);
                    } else if let Some(cur_pid) = self.target_playlist_id {
                        if !self.saved_playlists.iter().any(|p| p.id == cur_pid) {
                            self.target_playlist_id = None;
                        }
                    }
                    if let Some(msg) = notice {
                        self.status_line = msg;
                    }
                }
                WorkerEvent::YtdlpUpdated(res) => {
                    self.status_line = match res {
                        Ok(msg) => msg,
                        Err(err) => err,
                    };
                }
            }
        }
        self.render_now();
    }

    fn update_active_lyric(&mut self) -> bool {
        let next_idx = self
            .lyrics
            .active_line_index(self.position_ms, self.lyric_offset_ms);
        if next_idx != self.active_lyric_idx {
            self.active_lyric_idx = next_idx;
            if let Some(i) = next_idx {
                if self.animator.set_target(i) {
                    self.ensure_anim_timer();
                }
            }
            true
        } else {
            false
        }
    }

    fn on_playback_tick(&mut self) {
        if let Some(deadline) = self.sleep_deadline {
            if Instant::now() >= deadline {
                if let Some(player) = &self.player {
                    let _ = player.pause();
                }
                self.is_playing = false;
                self.sleep_deadline = None;
                self.sync_playback_timer();
                self.status_line = "Sleep timer selesai, pemutaran dijeda".to_string();
                self.render_now();
                return;
            }
        }
        let Some(player) = &self.player else {
            return;
        };
        let (pos, dur) = player.position_and_duration_ms();
        let prev_sec = self.position_ms / 1000;
        self.position_ms = pos;
        if dur > 0 {
            self.duration_ms = dur;
        }
        self.config.last_position_ms = pos;

        let line_changed = self.update_active_lyric();
        let sec_changed = (pos / 1000) != prev_sec;
        if line_changed || sec_changed {
            self.render_now();
        }
    }

    fn toggle_mute(&mut self) {
        self.is_muted = !self.is_muted;
        if let Some(player) = &mut self.player {
            let _ = player.set_muted(self.is_muted);
        }
        self.status_line = if self.is_muted {
            "Suara dibisukan".to_string()
        } else {
            "Suara aktif".to_string()
        };
        self.render_now();
    }

    fn apply_playback_rate(&mut self, rate: f32) {
        let clamped = rate.clamp(0.5, 2.0);
        self.config.playback_rate = clamped;
        if let Some(player) = &mut self.player {
            let _ = player.set_playback_rate(clamped);
        }
        self.status_line = format!("Kecepatan putar: {:.2}x", clamped);
        let _ = self.config.save();
    }

    fn cycle_active_view(&mut self, forward: bool) {
        let order = [
            ActiveView::Lyrics,
            ActiveView::Search,
            ActiveView::Local,
            ActiveView::Queue,
            ActiveView::Settings,
        ];
        let idx = order.iter().position(|&v| v == self.view).unwrap_or(0);
        let next_idx = if forward {
            (idx + 1) % order.len()
        } else {
            (idx + order.len() - 1) % order.len()
        };
        let next = order[next_idx];
        self.view = next;
        self.nav_menu_open = true;
        self.keyboard_focus_nav = true;
        self.search_focused = false;
        self.local_filter_focused = false;
        self.playlist_input_focused = false;
        if next == ActiveView::Local && !self.local_scanned_once {
            self.scan_local_library();
            return;
        }
        self.render_now();
    }

    fn nudge_seek_ms(&mut self, delta_ms: i64) {
        let dur = if self.duration_ms > 0 {
            self.duration_ms
        } else {
            self.queue.current().map(|t| t.duration_ms).unwrap_or(0)
        };
        if dur == 0 {
            return;
        }
        let target = (self.position_ms as i64 + delta_ms).clamp(0, dur as i64) as u64;
        self.position_ms = target;
        if let Some(player) = &self.player {
            let _ = player.seek_ms(target);
        }
        self.update_active_lyric();
        self.render_now();
    }

    fn nudge_volume(&mut self, delta: f32) {
        let vol = (self.config.volume + delta).clamp(0.0, 1.0);
        self.config.volume = vol;
        if self.is_muted && delta > 0.0 {
            self.is_muted = false;
            if let Some(player) = &mut self.player {
                let _ = player.set_muted(false);
            }
        }
        if let Some(player) = &self.player {
            let _ = player.set_volume(vol);
        }
        let _ = self.config.save();
        self.render_now();
    }

    fn on_anim_tick(&mut self) {
        let still_running = self.animator.tick();
        if !still_running {
            self.stop_anim_timer();
        }
        self.render_now();
    }

    fn handle_media_failed(&mut self) {
        let Some(track) = self.queue.current().cloned() else {
            return;
        };
        if track.is_local() {
            self.is_playing = false;
            self.sync_playback_timer();
            self.status_line = "Gagal memutar file audio lokal".to_string();
            self.render_now();
            return;
        }
        if self.refresh_attempts >= 2 {
            self.is_playing = false;
            self.sync_playback_timer();
            self.status_line = "Stream gagal dimuat (kedaluwarsa/offline)".to_string();
            self.render_now();
            return;
        }
        self.refresh_attempts += 1;
        let resume_ms = self.position_ms;
        let req_id = self.active_track_req_id;
        self.status_line = "Menyegarkan URL stream audio...".to_string();
        self.worker.send(WorkerCmd::RefreshStreamUrl {
            request_id: req_id,
            video_id: track.video_id,
            resume_ms,
        });
        self.render_now();
    }

    fn sync_bounds_to_config(&mut self) {
        if self.is_maximized() || self.config.compact_mode {
            return;
        }
        let mut rect = RECT::default();
        if unsafe { GetWindowRect(self.hwnd, &mut rect) }.is_ok() {
            self.config.x = rect.left;
            self.config.y = rect.top;
            self.config.width = rect.right - rect.left;
            self.config.height = rect.bottom - rect.top;
            self.config.clamp_values();
        }
    }

    fn trim_memory(&self) {
        self.renderer.trim_gpu_cache();
        unsafe {
            if let Ok(heap) = GetProcessHeap() {
                let _ = HeapCompact(heap, HEAP_FLAGS(0));
            }
        }
    }

    fn toggle_visible(&mut self) {
        self.visible = !self.visible;
        unsafe {
            let _ = ShowWindow(self.hwnd, if self.visible { SW_SHOW } else { SW_HIDE });
        }
        if self.visible {
            self.render_now();
        } else {
            self.trim_memory();
        }
    }

    fn toggle_maximize(&mut self) {
        if self.config.compact_mode {
            self.config.compact_mode = false;
        }
        unsafe {
            let cmd = if self.is_maximized() {
                SW_RESTORE
            } else {
                SW_MAXIMIZE
            };
            let _ = ShowWindow(self.hwnd, cmd);
        }
        self.apply_dwm_attributes();
        self.render_now();
    }

    fn toggle_compact(&mut self) {
        if self.is_maximized() {
            unsafe {
                let _ = ShowWindow(self.hwnd, SW_RESTORE);
            }
        }
        self.config.compact_mode = !self.config.compact_mode;
        let target_h = if self.config.compact_mode {
            148
        } else {
            self.config.height.max(480)
        };
        if !self.config.compact_mode {
            self.config.height = target_h;
        }
        unsafe {
            let _ = SetWindowPos(
                self.hwnd,
                None,
                0,
                0,
                self.config.width,
                target_h,
                SWP_NOMOVE | SWP_NOACTIVATE,
            );
        }
        self.apply_dwm_attributes();
        self.render_now();
    }

    fn handle_ui_action(&mut self, action: HitAction, dip_x: f32) {
        self.keyboard_focus_nav = false;
        match action {
            HitAction::SwitchView(v) => {
                self.view = v;
                if v == ActiveView::Lyrics {
                    self.nav_menu_open = false;
                }
                self.search_focused = v == ActiveView::Search;
                self.local_filter_focused = v == ActiveView::Local;
                self.playlist_input_focused = false;
                self.status_line.clear();
                if v == ActiveView::Local && !self.local_scanned_once {
                    self.scan_local_library();
                    return;
                }
            }
            HitAction::ToggleNavMenu => {
                if self.view != ActiveView::Lyrics {
                    self.view = ActiveView::Lyrics;
                    self.nav_menu_open = true;
                } else {
                    self.nav_menu_open = !self.nav_menu_open;
                }
            }
            HitAction::OpenLocalFromEmpty => {
                self.view = ActiveView::Local;
                self.nav_menu_open = false;
                self.search_focused = false;
                self.local_filter_focused = false;
                self.playlist_input_focused = false;
                self.status_line.clear();
                if !self.local_scanned_once {
                    self.scan_local_library();
                    return;
                }
            }
            HitAction::ToggleCompact => self.toggle_compact(),
            HitAction::ToggleMaximize => self.toggle_maximize(),
            HitAction::HideToTray => self.toggle_visible(),
            HitAction::TogglePlayPause => self.toggle_play_pause(),
            HitAction::PrevTrack => self.play_previous(),
            HitAction::NextTrack => self.play_next(false),
            HitAction::ToggleMute => self.toggle_mute(),
            HitAction::CyclePlaybackRate => {
                let rates = [0.75f32, 1.0, 1.25, 1.5];
                let cur_idx = rates
                    .iter()
                    .position(|&r| (r - self.config.playback_rate).abs() < 0.03)
                    .unwrap_or(1);
                let next_rate = rates[(cur_idx + 1) % rates.len()];
                self.apply_playback_rate(next_rate);
            }
            HitAction::SetPlaybackRate(rate) => self.apply_playback_rate(rate),
            HitAction::SetSleepTimer(mins) => {
                if mins == 0 {
                    self.sleep_deadline = None;
                    self.status_line = "Sleep timer dimatikan".to_string();
                } else {
                    self.sleep_deadline = Some(Instant::now() + Duration::from_secs(mins as u64 * 60));
                    self.status_line = format!("Sleep timer aktif: {} menit", mins);
                }
            }
            HitAction::CancelSleepTimer => {
                self.sleep_deadline = None;
                self.status_line = "Sleep timer dibatalkan".to_string();
            }
            HitAction::SetLyricScale(scale) => {
                self.config.lyric_font_scale = scale.clamp(0.85, 1.25);
                let _ = self.renderer.set_lyric_scale(self.config.lyric_font_scale);
            }
            HitAction::SeekToMs(line_ms) => {
                let target = (line_ms as i64 + self.lyric_offset_ms as i64).max(0) as u64;
                self.position_ms = target;
                if let Some(player) = &self.player {
                    let _ = player.seek_ms(target);
                }
                self.update_active_lyric();
            }
            HitAction::ToggleShuffle => {
                self.queue.shuffle = !self.queue.shuffle;
                self.config.shuffle = self.queue.shuffle;
            }
            HitAction::CycleRepeat => {
                self.queue.repeat = self.queue.repeat.next();
                self.config.repeat_mode = self.queue.repeat as u8;
                self.status_line = format!("Repeat: {}", self.queue.repeat.label());
            }
            HitAction::SeekBar(rect) => {
                self.apply_seek_from_x(&rect, dip_x);
            }
            HitAction::VolumeBar(rect) => {
                self.apply_volume_from_x(&rect, dip_x);
            }
            HitAction::OpacityBar(rect) => {
                self.apply_opacity_from_x(&rect, dip_x);
            }
            HitAction::FocusSearchBox => {
                self.search_focused = true;
                self.local_filter_focused = false;
                self.playlist_input_focused = false;
            }
            HitAction::RunSearch => self.run_search(),
            HitAction::SaveSearchQueryPlaylist => {
                let q = self.search_query.trim().to_string();
                self.import_youtube_playlist_from_text(&q);
            }
            HitAction::LoadSpotifyPlaylists => {
                let Some(tokens) = self.config.get_spotify_tokens() else {
                    self.status_line = "Spotify belum dihubungkan di Pengaturan".to_string();
                    self.render_now();
                    return;
                };
                self.inspected_search_playlist = None;
                let req_id = self.next_req_id();
                self.active_search_req_id = req_id;
                self.search_loading = true;
                self.search_scroll_y = 0.0;
                self.status_line = "Memuat playlist Spotify Anda...".to_string();
                self.worker.send(WorkerCmd::LoadSpotifyUserPlaylists {
                    request_id: req_id,
                    client_id: self.config.spotify_client_id.clone(),
                    tokens,
                });
            }
            HitAction::LoadSpotifyLiked => {
                let Some(tokens) = self.config.get_spotify_tokens() else {
                    self.status_line = "Spotify belum dihubungkan di Pengaturan".to_string();
                    self.render_now();
                    return;
                };
                self.inspected_search_playlist = None;
                let req_id = self.next_req_id();
                self.active_search_req_id = req_id;
                self.search_loading = true;
                self.search_scroll_y = 0.0;
                self.status_line = "Memuat Liked Songs Spotify Anda...".to_string();
                self.worker.send(WorkerCmd::LoadSpotifyLiked {
                    request_id: req_id,
                    client_id: self.config.spotify_client_id.clone(),
                    tokens,
                });
            }
            HitAction::LoadLikedSongs => self.load_liked_songs(),
            HitAction::LoadUserPlaylists => self.load_user_playlists(),
            HitAction::PlayAllSearchTracks => {
                let tracks: Vec<TrackInfo> = self
                    .search_results
                    .iter()
                    .filter_map(|item| match item {
                        SearchItem::Track(t) => Some(t.clone()),
                        SearchItem::Playlist(_) => None,
                    })
                    .collect();
                if !tracks.is_empty() {
                    self.queue.items = tracks;
                    self.queue.current_index = Some(0);
                    self.config.last_playlist_name.clear();
                    if let Some(first) = self.queue.current().cloned() {
                        self.view = ActiveView::Lyrics;
                        self.search_focused = false;
                        self.start_track(first, 0);
                    }
                }
            }
            HitAction::SaveAllSearchTracks => {
                let tracks: Vec<TrackInfo> = self
                    .search_results
                    .iter()
                    .filter_map(|item| match item {
                        SearchItem::Track(t) => Some(t.clone()),
                        SearchItem::Playlist(_) => None,
                    })
                    .collect();
                if !tracks.is_empty() {
                    let q = self.search_query.trim();
                    let name = if q.is_empty() {
                        "Hasil Pencarian".to_string()
                    } else {
                        q.to_string()
                    };
                    self.worker.send(WorkerCmd::SavePlaylist { name, tracks });
                    self.status_line = "Menyimpan hasil pencarian ke playlist...".to_string();
                }
            }
            HitAction::PlaySearchResult(idx) => {
                if let Some(item) = self.search_results.get(idx).cloned() {
                    match item {
                        SearchItem::Track(track) => {
                            let chosen = self.queue.play_now(track);
                            self.config.last_playlist_name.clear();
                            self.view = ActiveView::Lyrics;
                            self.search_focused = false;
                            self.start_track(chosen, 0);
                        }
                        SearchItem::Playlist(pl) => {
                            if let Some(sp_id) = pl.browse_id.strip_prefix("SPPL:") {
                                self.dispatch_spotify_target(
                                    spotify::SpotifyTarget::Playlist(sp_id.to_string()),
                                    PlaylistLoadAction::PlayNow,
                                    &format!("Memuat {}...", pl.title),
                                );
                            } else {
                                let req_id = self.next_req_id();
                                self.active_search_req_id = req_id;
                                self.search_loading = true;
                                self.status_line = format!("Memuat {}...", pl.title);
                                let cookie = self.config.get_cookie();
                                self.worker.send(WorkerCmd::LoadPlaylist {
                                    request_id: req_id,
                                    browse_id: pl.browse_id,
                                    cookie,
                                    action: PlaylistLoadAction::PlayNow,
                                });
                            }
                        }
                    }
                }
            }
            HitAction::InspectSearchResult(idx) => {
                if let Some(SearchItem::Playlist(pl)) = self.search_results.get(idx).cloned() {
                    if let Some(sp_id) = pl.browse_id.strip_prefix("SPPL:") {
                        self.dispatch_spotify_target(
                            spotify::SpotifyTarget::Playlist(sp_id.to_string()),
                            PlaylistLoadAction::InspectSearch,
                            &format!("Membuka {}...", pl.title),
                        );
                    } else {
                        let req_id = self.next_req_id();
                        self.active_search_req_id = req_id;
                        self.search_loading = true;
                        self.status_line = format!("Membuka {}...", pl.title);
                        let cookie = self.config.get_cookie();
                        self.worker.send(WorkerCmd::LoadPlaylist {
                            request_id: req_id,
                            browse_id: pl.browse_id,
                            cookie,
                            action: PlaylistLoadAction::InspectSearch,
                        });
                    }
                }
            }
            HitAction::EnqueueSearchResult(idx) => {
                if let Some(item) = self.search_results.get(idx).cloned() {
                    match item {
                        SearchItem::Track(track) => {
                            let added = self.queue.enqueue(track);
                            if added {
                                self.sync_queue_storage();
                            }
                            self.status_line = if added {
                                "Ditambahkan ke antrean".to_string()
                            } else {
                                "Lagu sudah ada di antrean".to_string()
                            };
                        }
                        SearchItem::Playlist(pl) => {
                            if let Some(sp_id) = pl.browse_id.strip_prefix("SPPL:") {
                                self.dispatch_spotify_target(
                                    spotify::SpotifyTarget::Playlist(sp_id.to_string()),
                                    PlaylistLoadAction::Enqueue,
                                    &format!("Menambahkan {}...", pl.title),
                                );
                            } else {
                                let req_id = self.next_req_id();
                                self.active_search_req_id = req_id;
                                self.search_loading = true;
                                self.status_line = format!("Menambahkan {}...", pl.title);
                                let cookie = self.config.get_cookie();
                                self.worker.send(WorkerCmd::LoadPlaylist {
                                    request_id: req_id,
                                    browse_id: pl.browse_id,
                                    cookie,
                                    action: PlaylistLoadAction::Enqueue,
                                });
                            }
                        }
                    }
                }
            }
            HitAction::SaveSearchResult(idx) => {
                if let Some(item) = self.search_results.get(idx).cloned() {
                    match item {
                        SearchItem::Track(track) => {
                            self.save_track_to_active_playlist(track);
                        }
                        SearchItem::Playlist(pl) => {
                            if let Some(sp_id) = pl.browse_id.strip_prefix("SPPL:") {
                                self.dispatch_spotify_target(
                                    spotify::SpotifyTarget::Playlist(sp_id.to_string()),
                                    PlaylistLoadAction::SavePlaylist,
                                    &format!("Menyimpan {}...", pl.title),
                                );
                            } else {
                                let req_id = self.next_req_id();
                                self.active_search_req_id = req_id;
                                self.search_loading = true;
                                self.status_line = format!("Menyimpan {}...", pl.title);
                                let cookie = self.config.get_cookie();
                                self.worker.send(WorkerCmd::LoadPlaylist {
                                    request_id: req_id,
                                    browse_id: pl.browse_id,
                                    cookie,
                                    action: PlaylistLoadAction::SavePlaylist,
                                });
                            }
                        }
                    }
                }
            }
            HitAction::CloseInspectedPlaylist(src) => match src {
                PlaylistInspectSource::Search => self.inspected_search_playlist = None,
                PlaylistInspectSource::Saved => self.inspected_saved_playlist = None,
            },
            HitAction::PlayInspectedAll(src) => {
                let inspected = match src {
                    PlaylistInspectSource::Search => self.inspected_search_playlist.clone(),
                    PlaylistInspectSource::Saved => self.inspected_saved_playlist.clone(),
                };
                if let Some(pl) = inspected {
                    if !pl.tracks.is_empty() {
                        self.queue.items = pl.tracks;
                        self.queue.current_index = Some(0);
                        self.config.last_playlist_name = pl.title.clone();
                        if let Some(first) = self.queue.current().cloned() {
                            self.view = ActiveView::Lyrics;
                            self.search_focused = false;
                            self.start_track(first, 0);
                            self.status_line = format!(
                                "{} ({} lagu)",
                                pl.title,
                                self.queue.items.len()
                            );
                        }
                    }
                }
            }
            HitAction::EnqueueInspectedAll(src) => {
                let inspected = match src {
                    PlaylistInspectSource::Search => self.inspected_search_playlist.clone(),
                    PlaylistInspectSource::Saved => self.inspected_saved_playlist.clone(),
                };
                if let Some(pl) = inspected {
                    let mut added = 0usize;
                    for t in pl.tracks {
                        if self.queue.enqueue(t) {
                            added += 1;
                        }
                    }
                    self.sync_queue_storage();
                    self.status_line = format!("+{} lagu dari '{}' ke antrean", added, pl.title);
                }
            }
            HitAction::SaveInspectedPlaylist(src) => {
                let inspected = match src {
                    PlaylistInspectSource::Search => self.inspected_search_playlist.clone(),
                    PlaylistInspectSource::Saved => self.inspected_saved_playlist.clone(),
                };
                if let Some(pl) = inspected {
                    if !pl.tracks.is_empty() {
                        self.worker.send(WorkerCmd::SavePlaylist {
                            name: pl.title,
                            tracks: pl.tracks,
                        });
                        self.status_line = "Menyimpan playlist...".to_string();
                    }
                }
            }
            HitAction::PlayInspectedTrack(src, idx) => {
                let inspected = match src {
                    PlaylistInspectSource::Search => self.inspected_search_playlist.clone(),
                    PlaylistInspectSource::Saved => self.inspected_saved_playlist.clone(),
                };
                if let Some(pl) = inspected {
                    if idx < pl.tracks.len() {
                        self.queue.items = pl.tracks;
                        self.queue.current_index = Some(idx);
                        self.config.last_playlist_name = pl.title;
                        if let Some(chosen) = self.queue.current().cloned() {
                            self.view = ActiveView::Lyrics;
                            self.search_focused = false;
                            self.start_track(chosen, 0);
                        }
                    }
                }
            }
            HitAction::EnqueueInspectedTrack(src, idx) => {
                let track_opt = match src {
                    PlaylistInspectSource::Search => self
                        .inspected_search_playlist
                        .as_ref()
                        .and_then(|pl| pl.tracks.get(idx))
                        .cloned(),
                    PlaylistInspectSource::Saved => self
                        .inspected_saved_playlist
                        .as_ref()
                        .and_then(|pl| pl.tracks.get(idx))
                        .cloned(),
                };
                if let Some(track) = track_opt {
                    let added = self.queue.enqueue(track);
                    if added {
                        self.sync_queue_storage();
                    }
                    self.status_line = if added {
                        "Ditambahkan ke antrean".to_string()
                    } else {
                        "Lagu sudah ada di antrean".to_string()
                    };
                }
            }
            HitAction::SaveInspectedTrackFavorite(src, idx) => {
                let track_opt = match src {
                    PlaylistInspectSource::Search => self
                        .inspected_search_playlist
                        .as_ref()
                        .and_then(|pl| pl.tracks.get(idx))
                        .cloned(),
                    PlaylistInspectSource::Saved => self
                        .inspected_saved_playlist
                        .as_ref()
                        .and_then(|pl| pl.tracks.get(idx))
                        .cloned(),
                };
                if let Some(track) = track_opt {
                    self.save_track_to_active_playlist(track);
                }
            }
            HitAction::RemoveInspectedSavedTrack(pid, video_id) => {
                let req_id = self.next_req_id();
                self.active_search_req_id = req_id;
                self.status_line = "Menghapus lagu dari playlist...".to_string();
                self.worker.send(WorkerCmd::RemoveTrackFromSavedPlaylist {
                    request_id: req_id,
                    playlist_id: pid,
                    video_id,
                });
            }
            HitAction::FocusLocalFilter => {
                self.local_filter_focused = true;
                self.search_focused = false;
                self.playlist_input_focused = false;
            }
            HitAction::AddLocalFolder => {
                if let Some(folder) = pick_folder_dialog(self.hwnd) {
                    if !self
                        .config
                        .local_folders
                        .iter()
                        .any(|f| f.eq_ignore_ascii_case(&folder))
                    {
                        self.config.local_folders.push(folder);
                        let _ = self.config.save();
                    }
                    self.scan_local_library();
                    return;
                }
            }
            HitAction::RescanLocal => {
                self.scan_local_library();
                return;
            }
            HitAction::PlayLocalTrack(idx) => {
                if let Some(track) = self.local_tracks.get(idx).cloned() {
                    let chosen = self.queue.play_now(track);
                    self.config.last_playlist_name.clear();
                    self.view = ActiveView::Lyrics;
                    self.local_filter_focused = false;
                    self.start_track(chosen, 0);
                }
            }
            HitAction::EnqueueLocalTrack(idx) => {
                if let Some(track) = self.local_tracks.get(idx).cloned() {
                    let added = self.queue.enqueue(track);
                    if added {
                        self.sync_queue_storage();
                    }
                    self.status_line = if added {
                        "Ditambahkan ke antrean".to_string()
                    } else {
                        "Lagu sudah ada di antrean".to_string()
                    };
                }
            }
            HitAction::SaveLocalTrackFavorite(idx) => {
                if let Some(track) = self.local_tracks.get(idx).cloned() {
                    self.save_track_to_active_playlist(track);
                }
            }
            HitAction::PlayQueueItem(idx) => {
                if let Some(track) = self.queue.select(idx) {
                    self.view = ActiveView::Lyrics;
                    self.start_track(track, 0);
                }
            }
            HitAction::MoveQueueUp(idx) => {
                self.queue.move_up(idx);
                self.sync_queue_storage();
            }
            HitAction::MoveQueueDown(idx) => {
                self.queue.move_down(idx);
                self.sync_queue_storage();
            }
            HitAction::RemoveQueueItem(idx) => {
                self.queue.remove(idx);
                self.sync_queue_storage();
            }
            HitAction::ClearQueue => {
                self.queue.items.clear();
                self.queue.current_index = None;
                self.queue_scroll_y = 0.0;
                self.sync_queue_storage();
            }
            HitAction::SwitchQueueSavedTab(show_saved) => {
                self.queue_show_saved = show_saved;
                if show_saved {
                    self.worker.send(WorkerCmd::LoadSavedPlaylists);
                } else {
                    self.playlist_input_focused = false;
                }
            }
            HitAction::FocusPlaylistInput => {
                self.playlist_input_focused = true;
                self.search_focused = false;
                self.local_filter_focused = false;
            }
            HitAction::CreateNewPlaylist => {
                self.playlist_input_focused = false;
                self.submit_playlist_input();
            }
            HitAction::ImportYoutubePlaylist => {
                self.playlist_input_focused = false;
                let from_input = self.playlist_input.trim().to_string();
                let raw = if !from_input.is_empty() {
                    from_input.clone()
                } else {
                    read_clipboard_text(self.hwnd).unwrap_or_default()
                };
                if raw.trim().is_empty() {
                    self.status_line =
                        "Input & clipboard kosong. Salin link playlist YouTube dulu.".to_string();
                } else if self.import_youtube_playlist_from_text(&raw) && !from_input.is_empty() {
                    self.playlist_input.clear();
                }
            }
            HitAction::SelectTargetPlaylist(pid) => {
                self.target_playlist_id = Some(pid);
                if let Some(pl) = self.saved_playlists.iter().find(|p| p.id == pid) {
                    self.status_line = format!("Tujuan ♥: {}", pl.name);
                }
            }
            HitAction::SaveCurrentQueueAsPlaylist => {
                if !self.queue.items.is_empty() {
                    let custom_name = self.playlist_input.trim().to_string();
                    let name = if !custom_name.is_empty() {
                        self.playlist_input.clear();
                        custom_name
                    } else if !self.config.last_playlist_name.trim().is_empty() {
                        self.config.last_playlist_name.clone()
                    } else if let Some(first) = self.queue.items.first() {
                        format!("{} (+{})", first.title, self.queue.items.len().saturating_sub(1))
                    } else {
                        format!("Playlist #{}", self.saved_playlists.len() + 1)
                    };
                    self.worker.send(WorkerCmd::SavePlaylist {
                        name,
                        tracks: self.queue.items.clone(),
                    });
                }
            }
            HitAction::SaveCurrentTrackFavorite => {
                if let Some(track) = self.queue.current().cloned() {
                    self.save_track_to_active_playlist(track);
                }
            }
            HitAction::InspectSavedPlaylist(pid) => {
                let req_id = self.next_req_id();
                self.active_search_req_id = req_id;
                self.status_line = "Membuka daftar lagu playlist...".to_string();
                self.worker.send(WorkerCmd::LoadSavedPlaylistTracks {
                    request_id: req_id,
                    playlist_id: pid,
                    action: PlaylistLoadAction::InspectSaved,
                });
            }
            HitAction::PlaySavedPlaylist(pid) => {
                let req_id = self.next_req_id();
                self.active_search_req_id = req_id;
                self.status_line = "Memuat playlist tersimpan...".to_string();
                self.worker.send(WorkerCmd::LoadSavedPlaylistTracks {
                    request_id: req_id,
                    playlist_id: pid,
                    action: PlaylistLoadAction::PlayNow,
                });
            }
            HitAction::EnqueueSavedPlaylist(pid) => {
                let req_id = self.next_req_id();
                self.active_search_req_id = req_id;
                self.worker.send(WorkerCmd::LoadSavedPlaylistTracks {
                    request_id: req_id,
                    playlist_id: pid,
                    action: PlaylistLoadAction::Enqueue,
                });
            }
            HitAction::DeleteSavedPlaylist(pid) => {
                self.inspected_saved_playlist = None;
                if self.target_playlist_id == Some(pid) {
                    self.target_playlist_id = None;
                }
                self.worker.send(WorkerCmd::DeleteSavedPlaylist(pid));
            }
            HitAction::AdjustOffset(delta) => {
                self.lyric_offset_ms = (self.lyric_offset_ms + delta).clamp(-10_000, 10_000);
                if let Some(track) = self.queue.current() {
                    self.worker.send(WorkerCmd::SaveOffset {
                        video_id: track.video_id.clone(),
                        offset_ms: self.lyric_offset_ms,
                    });
                }
                self.update_active_lyric();
            }
            HitAction::ResetOffset => {
                self.lyric_offset_ms = 0;
                if let Some(track) = self.queue.current() {
                    self.worker.send(WorkerCmd::SaveOffset {
                        video_id: track.video_id.clone(),
                        offset_ms: 0,
                    });
                }
                self.update_active_lyric();
            }
            HitAction::SetTheme(preset) => {
                self.config.theme = preset;
                self.apply_dwm_attributes();
            }
            HitAction::ToggleAlwaysOnTop => {
                self.config.always_on_top = !self.config.always_on_top;
                self.apply_window_flags();
            }
            HitAction::ToggleAutostart => {
                let target = !self.config.autostart;
                match set_autostart(target) {
                    Ok(()) => {
                        self.config.autostart = target;
                        self.status_line = if target {
                            "Autostart diaktifkan".to_string()
                        } else {
                            "Autostart dimatikan".to_string()
                        };
                    }
                    Err(err) => {
                        self.status_line = format!("Autostart gagal: {err}");
                    }
                }
            }
            HitAction::PasteCookieClipboard => {
                if let Some(text) = read_clipboard_text(self.hwnd) {
                    match self.config.set_cookie(&text) {
                        Ok(()) => {
                            self.status_line = "Cookie tersimpan terenkripsi (DPAPI)".to_string();
                        }
                        Err(err) => {
                            self.status_line = format!("DPAPI gagal: {err}");
                        }
                    }
                } else {
                    self.status_line = "Clipboard kosong / bukan teks".to_string();
                }
            }
            HitAction::ClearCookie => {
                let _ = self.config.set_cookie("");
                self.status_line = "Cookie dihapus".to_string();
            }
            HitAction::PasteSpotifyClientId => {
                if let Some(text) = read_clipboard_text(self.hwnd) {
                    let clean: String = text.chars().filter(|c| !c.is_whitespace()).collect();
                    if clean.len() < 16 || !clean.chars().all(|c| c.is_ascii_alphanumeric()) {
                        self.status_line =
                            "Clipboard bukan Client ID Spotify yang valid".to_string();
                    } else {
                        self.config.set_spotify_client_id(&clean);
                        self.status_line =
                            "Client ID Spotify tersimpan. Klik 'Hubungkan'.".to_string();
                    }
                } else {
                    self.status_line = "Clipboard kosong / bukan teks".to_string();
                }
            }
            HitAction::CopySpotifyRedirectUri => {
                if write_clipboard_text(self.hwnd, spotify::SPOTIFY_REDIRECT_URI) {
                    self.status_line = "Redirect URI Spotify disalin ke clipboard".to_string();
                } else {
                    self.status_line = "Gagal menyalin ke clipboard".to_string();
                }
            }
            HitAction::ConnectSpotify => {
                if self.config.spotify_client_id.trim().is_empty() {
                    self.status_line =
                        "Tempel Client ID dari Spotify Developer Dashboard dulu".to_string();
                } else {
                    self.spotify_connecting = true;
                    self.status_line =
                        "Membuka browser untuk login Spotify...".to_string();
                    self.worker.send(WorkerCmd::StartSpotifyOAuth {
                        client_id: self.config.spotify_client_id.clone(),
                    });
                }
            }
            HitAction::DisconnectSpotify => {
                let _ = self.config.set_spotify_tokens(None);
                self.spotify_connecting = false;
                self.status_line = "Koneksi Spotify diputus".to_string();
            }
            HitAction::UpdateYtdlp => {
                self.status_line = "Memperbarui yt-dlp...".to_string();
                self.worker.send(WorkerCmd::UpdateYtdlp);
            }
        }
        let _ = self.config.save();
        self.render_now();
    }

    fn apply_seek_from_x(&mut self, rect: &D2D_RECT_F, dip_x: f32) {
        let dur = if self.duration_ms > 0 {
            self.duration_ms
        } else {
            self.queue.current().map(|t| t.duration_ms).unwrap_or(0)
        };
        if dur == 0 {
            return;
        }
        let w = (rect.right - rect.left).max(1.0);
        let ratio = ((dip_x - rect.left) / w).clamp(0.0, 1.0);
        let target_ms = (dur as f32 * ratio).round() as u64;
        self.position_ms = target_ms;
        if let Some(player) = &self.player {
            let _ = player.seek_ms(target_ms);
        }
        self.update_active_lyric();
    }

    fn apply_volume_from_x(&mut self, rect: &D2D_RECT_F, dip_x: f32) {
        let w = (rect.right - rect.left).max(1.0);
        let vol = ((dip_x - rect.left) / w).clamp(0.0, 1.0);
        self.config.volume = vol;
        if let Some(player) = &self.player {
            let _ = player.set_volume(vol);
        }
    }

    fn apply_opacity_from_x(&mut self, rect: &D2D_RECT_F, dip_x: f32) {
        let w = (rect.right - rect.left).max(1.0);
        let ratio = ((dip_x - rect.left) / w).clamp(0.0, 1.0);
        self.config.opacity = 0.30 + ratio * 0.70;
    }

    fn handle_menu_command(&mut self, cmd: usize) {
        match cmd {
            IDM_PLAY_PAUSE => self.toggle_play_pause(),
            IDM_NEXT_TRACK => self.play_next(false),
            IDM_OPEN_SEARCH => {
                if !self.visible {
                    self.toggle_visible();
                }
                if self.config.compact_mode {
                    self.toggle_compact();
                }
                self.view = ActiveView::Search;
                self.search_focused = true;
                self.local_filter_focused = false;
                self.render_now();
            }
            IDM_OPEN_LOCAL => {
                if !self.visible {
                    self.toggle_visible();
                }
                if self.config.compact_mode {
                    self.toggle_compact();
                }
                self.view = ActiveView::Local;
                self.local_filter_focused = true;
                self.search_focused = false;
                if !self.local_scanned_once {
                    self.scan_local_library();
                } else {
                    self.render_now();
                }
            }
            IDM_OPEN_SETTINGS => {
                if !self.visible {
                    self.toggle_visible();
                }
                if self.config.compact_mode {
                    self.toggle_compact();
                }
                self.view = ActiveView::Settings;
                self.render_now();
            }
            IDM_TOGGLE_VISIBLE => self.toggle_visible(),
            IDM_TOGGLE_MAXIMIZE => self.toggle_maximize(),
            IDM_TOGGLE_CLICK_THROUGH => {
                self.config.click_through = !self.config.click_through;
                self.apply_window_flags();
                self.render_now();
            }
            IDM_TOGGLE_TOP => {
                self.config.always_on_top = !self.config.always_on_top;
                self.apply_window_flags();
            }
            IDM_TOGGLE_COMPACT => self.toggle_compact(),
            IDM_THEME_AUTO => {
                self.config.theme = ThemePreset::Auto;
                self.apply_dwm_attributes();
                self.render_now();
            }
            IDM_THEME_DARK => {
                self.config.theme = ThemePreset::GlassDark;
                self.apply_dwm_attributes();
                self.render_now();
            }
            IDM_THEME_LIGHT => {
                self.config.theme = ThemePreset::GlassLight;
                self.apply_dwm_attributes();
                self.render_now();
            }
            IDM_THEME_MINIMAL => {
                self.config.theme = ThemePreset::Minimal;
                self.apply_dwm_attributes();
                self.render_now();
            }
            IDM_THEME_LIQUID => {
                self.config.theme = ThemePreset::LiquidGlass;
                self.apply_dwm_attributes();
                self.render_now();
            }
            IDM_OPACITY_100 => self.set_opacity(1.0),
            IDM_OPACITY_85 => self.set_opacity(0.85),
            IDM_OPACITY_70 => self.set_opacity(0.70),
            IDM_OPACITY_50 => self.set_opacity(0.50),
            IDM_EXIT => unsafe {
                PostQuitMessage(0);
            },
            _ => {}
        }
        let _ = self.config.save();
    }

    fn set_opacity(&mut self, opacity: f32) {
        self.config.opacity = opacity.clamp(0.30, 1.0);
        self.render_now();
    }

    fn handle_smtc_command(&mut self, cmd: usize) {
        match cmd {
            SMTC_CMD_PLAY => {
                if !self.stream_loaded_for_current {
                    self.toggle_play_pause();
                } else if let Some(player) = &self.player {
                    let _ = player.play();
                    self.is_playing = true;
                    self.sync_playback_timer();
                    self.render_now();
                }
            }
            SMTC_CMD_PAUSE | SMTC_CMD_STOP => {
                if let Some(player) = &self.player {
                    let _ = player.pause();
                    self.is_playing = false;
                    self.sync_playback_timer();
                    self.render_now();
                }
            }
            SMTC_CMD_NEXT => self.play_next(false),
            SMTC_CMD_PREV => self.play_previous(),
            _ => {}
        }
    }
}

pub fn run(mut config: AppConfig) -> Result<()> {
    config.clamp_values();
    let hinstance = unsafe { GetModuleHandleW(None) }.context("GetModuleHandleW gagal")?;
    let class_name = w!("OnePlayWnd");
    let app_icon = unsafe {
        LoadImageW(
            Some(hinstance.into()),
            PCWSTR(1 as *const u16),
            IMAGE_ICON,
            0,
            0,
            LR_DEFAULTSIZE | LR_SHARED,
        )
        .ok()
        .map(|h| HICON(h.0))
        .unwrap_or_default()
    };

    let wc = WNDCLASSEXW {
        cbSize: std::mem::size_of::<WNDCLASSEXW>() as u32,
        lpfnWndProc: Some(wnd_proc),
        hInstance: hinstance.into(),
        hIcon: app_icon,
        hIconSm: app_icon,
        hCursor: unsafe { LoadCursorW(None, IDC_ARROW) }.unwrap_or_default(),
        lpszClassName: class_name,
        ..Default::default()
    };

    if unsafe { RegisterClassExW(&wc) } == 0 {
        anyhow::bail!("RegisterClassExW gagal");
    }

    let mut ex_style = WS_EX_NOREDIRECTIONBITMAP | WS_EX_APPWINDOW;
    if config.always_on_top {
        ex_style |= WS_EX_TOPMOST;
    }
    if config.click_through {
        ex_style |= WS_EX_TRANSPARENT;
    }

    let hwnd = unsafe {
        CreateWindowExW(
            ex_style,
            class_name,
            w!("OnePlay"),
            WS_POPUP | WS_THICKFRAME | WS_MAXIMIZEBOX | WS_MINIMIZEBOX | WS_VISIBLE,
            config.x,
            config.y,
            config.width,
            if config.compact_mode { 148 } else { config.height },
            None,
            None,
            Some(hinstance.into()),
            None,
        )
    }
    .context("CreateWindowExW gagal")?;

    let dpi = unsafe { GetDpiForWindow(hwnd) }.max(96) as f32;
    let mut client = RECT::default();
    unsafe {
        let _ = GetClientRect(hwnd, &mut client);
    }
    let mut renderer = D2DRenderer::new(
        hwnd,
        (client.right - client.left).max(1) as u32,
        (client.bottom - client.top).max(1) as u32,
        dpi,
    )?;
    let _ = renderer.set_lyric_scale(config.lyric_font_scale);

    let tray = TrayIcon::new(hwnd).ok();
    let worker = BackgroundWorker::spawn(hwnd);
    let (player, player_err) = match AudioPlayer::new(hwnd, config.volume) {
        Ok(mut p) => {
            if (config.playback_rate - 1.0).abs() > 0.02 {
                let _ = p.set_playback_rate(config.playback_rate);
            }
            (Some(p), String::new())
        }
        Err(err) => {
            tracing::warn!("AudioPlayer gagal diinisialisasi: {err:#}");
            (None, format!("AudioPlayer gagal: {err}"))
        }
    };

    if unsafe {
        RegisterHotKey(
            Some(hwnd),
            HOTKEY_CLICK_THROUGH_ID,
            MOD_CONTROL | MOD_ALT,
            b'T' as u32,
        )
    }
    .is_err()
    {
        tracing::warn!("Gagal mendaftarkan hotkey Ctrl+Alt+T");
    }

    let mut queue = PlayQueue::new(config.shuffle, config.repeat_mode);
    let mut saved_playlists = Vec::new();
    let mut initial_pos = 0u64;
    let mut initial_dur = 0u64;

    if let Ok(db_path) = AppConfig::db_path() {
        if let Ok(cache) = LyricsCache::open(&db_path) {
            if let Ok(restored_items) = cache.load_queue() {
                if !restored_items.is_empty() {
                    queue.items = restored_items;
                    let idx = config
                        .saved_queue_index
                        .unwrap_or(0)
                        .min(queue.items.len() - 1);
                    queue.current_index = Some(idx);
                    initial_pos = config.last_position_ms;
                    initial_dur = queue.current().map(|t| t.duration_ms).unwrap_or(0);
                }
            }
            if let Ok(pls) = cache.list_playlists() {
                saved_playlists = pls;
            }
        }
    }

    if queue.items.is_empty() {
        if let Some(saved) = &config.last_track {
            let restored = TrackInfo {
                video_id: saved.video_id.clone(),
                title: saved.title.clone(),
                artist: saved.artist.clone(),
                album: saved.album.clone(),
                duration_ms: saved.duration_ms,
                thumbnail_url: saved.thumbnail_url.clone(),
                local_path: saved.local_path.clone(),
            };
            queue.enqueue(restored);
            queue.current_index = Some(0);
            initial_pos = config.last_position_ms;
            initial_dur = saved.duration_ms;
        }
    }

    let mut boxed_state = Box::new(AppWindowState {
        hwnd,
        config,
        windows_is_light: detect_windows_light_theme(),
        visible: true,
        view: ActiveView::Lyrics,
        nav_menu_open: false,
        renderer,
        tray,
        worker,
        player,
        queue,
        lyrics: LyricsContent::NotFound,
        active_lyric_idx: None,
        animator: LyricScrollAnimator::default(),
        plain_scroll_y: 0.0,
        lyric_offset_ms: 0,
        accent_override: None,
        search_query: String::new(),
        search_focused: false,
        search_loading: false,
        search_results: Vec::new(),
        search_scroll_y: 0.0,
        local_tracks: Vec::new(),
        local_filter: String::new(),
        local_filter_focused: false,
        local_scanning: false,
        local_scanned_once: false,
        local_scroll_y: 0.0,
        queue_scroll_y: 0.0,
        queue_show_saved: false,
        playlist_input: String::new(),
        playlist_input_focused: false,
        target_playlist_id: None,
        saved_playlists,
        saved_scroll_y: 0.0,
        inspected_search_playlist: None,
        inspected_saved_playlist: None,
        status_line: player_err,
        spotify_connecting: false,
        is_playing: false,
        is_muted: false,
        sleep_deadline: None,
        settings_scroll_y: 0.0,
        keyboard_focus_nav: false,
        position_ms: initial_pos,
        duration_ms: initial_dur,
        next_request_id: 1,
        active_track_req_id: 0,
        active_search_req_id: 0,
        active_local_req_id: 0,
        stream_loaded_for_current: false,
        refresh_attempts: 0,
        drag_target: None,
        hover_pos: None,
        tracking_mouse_leave: false,
        playback_timer_active: false,
        anim_timer_active: false,
    });
    boxed_state.apply_dwm_attributes();
    boxed_state.render_now();

    let state_ptr = Box::into_raw(boxed_state);
    unsafe {
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, state_ptr as isize);
    }

    let mut msg = MSG::default();
    unsafe {
        while GetMessageW(&mut msg, None, 0, 0).as_bool() {
            let _ = TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        let _ = UnregisterHotKey(Some(hwnd), HOTKEY_CLICK_THROUGH_ID);
        let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppWindowState;
        if !ptr.is_null() {
            SetWindowLongPtrW(hwnd, GWLP_USERDATA, 0);
            let mut state = Box::from_raw(ptr);
            state.sync_bounds_to_config();
            let _ = state.config.save();
        }
    }

    Ok(())
}

unsafe extern "system" fn wnd_proc(
    hwnd: HWND,
    msg: u32,
    wparam: WPARAM,
    lparam: LPARAM,
) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut AppWindowState;
    let state = ptr.as_mut();

    match msg {
        WM_NCCALCSIZE => {
            if wparam.0 != 0 {
                return LRESULT(0);
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_GETMINMAXINFO => {
            if lparam.0 != 0 {
                let info = &mut *(lparam.0 as *mut MINMAXINFO);
                let min_h = state
                    .as_ref()
                    .map(|s| if s.config.compact_mode { 136 } else { 320 })
                    .unwrap_or(136);
                info.ptMinTrackSize.x = 300;
                info.ptMinTrackSize.y = min_h;

                let hmon = MonitorFromWindow(hwnd, MONITOR_DEFAULTTONEAREST);
                let mut mi = MONITORINFO {
                    cbSize: std::mem::size_of::<MONITORINFO>() as u32,
                    ..Default::default()
                };
                if GetMonitorInfoW(hmon, &mut mi).as_bool() {
                    info.ptMaxPosition.x = mi.rcWork.left - mi.rcMonitor.left;
                    info.ptMaxPosition.y = mi.rcWork.top - mi.rcMonitor.top;
                    info.ptMaxSize.x = mi.rcWork.right - mi.rcWork.left;
                    info.ptMaxSize.y = mi.rcWork.bottom - mi.rcWork.top;
                }
            }
            LRESULT(0)
        }
        WM_NCHITTEST => {
            if let Some(s) = state.as_ref() {
                if s.config.click_through {
                    return LRESULT(HTTRANSPARENT as isize);
                }
            }
            let x = (lparam.0 & 0xFFFF) as i16 as i32;
            let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as i32;
            let mut pt = POINT { x, y };
            let _ = ScreenToClient(hwnd, &mut pt);
            let mut rc = RECT::default();
            let _ = GetClientRect(hwnd, &mut rc);

            let zoomed = IsZoomed(hwnd).as_bool();
            let (left, right, top, bottom) = if zoomed {
                (false, false, false, false)
            } else {
                (
                    pt.x < RESIZE_BORDER_PX,
                    pt.x >= rc.right - RESIZE_BORDER_PX,
                    pt.y < RESIZE_BORDER_PX,
                    pt.y >= rc.bottom - RESIZE_BORDER_PX,
                )
            };

            let hit = match (left, right, top, bottom) {
                (true, _, true, _) => HTTOPLEFT,
                (_, true, true, _) => HTTOPRIGHT,
                (true, _, _, true) => HTBOTTOMLEFT,
                (_, true, _, true) => HTBOTTOMRIGHT,
                (true, _, _, _) => HTLEFT,
                (_, true, _, _) => HTRIGHT,
                (_, _, true, _) => HTTOP,
                (_, _, _, true) => HTBOTTOM,
                _ => {
                    if let Some(s) = state.as_ref() {
                        let scale = 96.0 / (GetDpiForWindow(hwnd).max(96) as f32);
                        let dip_x = pt.x as f32 * scale;
                        let dip_y = pt.y as f32 * scale;
                        if s.renderer.hit_test(dip_x, dip_y).is_some() {
                            HTCLIENT
                        } else {
                            HTCAPTION
                        }
                    } else {
                        HTCAPTION
                    }
                }
            };
            LRESULT(hit as isize)
        }
        WM_NCLBUTTONDBLCLK => {
            if wparam.0 as u32 == HTCAPTION {
                if let Some(s) = state {
                    if s.config.compact_mode {
                        s.toggle_compact();
                    } else {
                        s.toggle_maximize();
                    }
                    return LRESULT(0);
                }
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_SETCURSOR => {
            if (lparam.0 & 0xFFFF) as u32 == HTCLIENT {
                if let Some(s) = state.as_ref() {
                    if let Some((hx, hy)) = s.hover_pos {
                        if s.renderer.hit_test(hx, hy).is_some() {
                            if let Ok(hand) = LoadCursorW(None, IDC_HAND) {
                                SetCursor(Some(hand));
                                return LRESULT(1);
                            }
                        }
                    }
                }
            }
            DefWindowProcW(hwnd, msg, wparam, lparam)
        }
        WM_LBUTTONDOWN => {
            if let Some(s) = state {
                s.keyboard_focus_nav = false;
                let (dip_x, dip_y) = lparam_to_dip(hwnd, lparam);
                if let Some(action) = s.renderer.hit_test(dip_x, dip_y).cloned() {
                    match action {
                        HitAction::SeekBar(r) => {
                            s.drag_target = Some(DragTarget::Seek(r));
                            let _ = SetCapture(hwnd);
                            s.apply_seek_from_x(&r, dip_x);
                            s.render_now();
                        }
                        HitAction::VolumeBar(r) => {
                            s.drag_target = Some(DragTarget::Volume(r));
                            let _ = SetCapture(hwnd);
                            s.apply_volume_from_x(&r, dip_x);
                            s.render_now();
                        }
                        HitAction::OpacityBar(r) => {
                            s.drag_target = Some(DragTarget::Opacity(r));
                            let _ = SetCapture(hwnd);
                            s.apply_opacity_from_x(&r, dip_x);
                            s.render_now();
                        }
                        other => s.handle_ui_action(other, dip_x),
                    }
                } else {
                    s.search_focused = false;
                    s.local_filter_focused = false;
                    s.playlist_input_focused = false;
                }
            }
            LRESULT(0)
        }
        WM_MOUSEMOVE => {
            if let Some(s) = state {
                let (dip_x, dip_y) = lparam_to_dip(hwnd, lparam);
                if let Some(target) = s.drag_target {
                    match target {
                        DragTarget::Seek(r) => s.apply_seek_from_x(&r, dip_x),
                        DragTarget::Volume(r) => s.apply_volume_from_x(&r, dip_x),
                        DragTarget::Opacity(r) => s.apply_opacity_from_x(&r, dip_x),
                    }
                    s.hover_pos = Some((dip_x, dip_y));
                    s.render_now();
                } else {
                    if !s.tracking_mouse_leave {
                        let mut tme = TRACKMOUSEEVENT {
                            cbSize: std::mem::size_of::<TRACKMOUSEEVENT>() as u32,
                            dwFlags: TME_LEAVE,
                            hwndTrack: hwnd,
                            dwHoverTime: 0,
                        };
                        let _ = TrackMouseEvent(&mut tme);
                        s.tracking_mouse_leave = true;
                    }
                    let prev_idx = s
                        .hover_pos
                        .and_then(|(hx, hy)| find_hit_idx(&s.renderer.hit_zones, hx, hy));
                    let next_idx = find_hit_idx(&s.renderer.hit_zones, dip_x, dip_y);
                    let prev_bar = prev_idx.is_some_and(|i| {
                        matches!(
                            s.renderer.hit_zones[i].1,
                            HitAction::SeekBar(_) | HitAction::VolumeBar(_)
                        )
                    });
                    s.hover_pos = Some((dip_x, dip_y));
                    if prev_idx != next_idx || prev_bar {
                        s.render_now();
                    }
                }
            }
            LRESULT(0)
        }
        WM_MOUSELEAVE_MSG => {
            if let Some(s) = state {
                s.tracking_mouse_leave = false;
                if s.hover_pos.take().is_some() {
                    s.render_now();
                }
            }
            LRESULT(0)
        }
        WM_LBUTTONUP => {
            if let Some(s) = state {
                if s.drag_target.take().is_some() {
                    let _ = ReleaseCapture();
                    let _ = s.config.save();
                }
            }
            LRESULT(0)
        }
        WM_CHAR => {
            if let Some(s) = state {
                let ch_u32 = wparam.0 as u32;
                if let Some(ch) = char::from_u32(ch_u32) {
                    if !ch.is_control() {
                        if s.view == ActiveView::Search && s.search_focused {
                            s.search_query.push(ch);
                            s.render_now();
                        } else if s.view == ActiveView::Local && s.local_filter_focused {
                            s.local_filter.push(ch);
                            s.local_scroll_y = 0.0;
                            s.render_now();
                        } else if s.view == ActiveView::Queue
                            && s.queue_show_saved
                            && s.inspected_saved_playlist.is_none()
                            && s.playlist_input_focused
                        {
                            s.playlist_input.push(ch);
                            s.render_now();
                        }
                    }
                }
            }
            LRESULT(0)
        }
        WM_KEYDOWN => {
            if let Some(s) = state {
                let vk = wparam.0 as u16;
                let ctrl = (GetKeyState(VK_CONTROL.0 as i32) as u16 & 0x8000) != 0;
                let shift = (GetKeyState(VK_SHIFT.0 as i32) as u16 & 0x8000) != 0;
                if ctrl && vk == b'F' as u16 {
                    s.view = ActiveView::Search;
                    s.search_focused = true;
                    s.local_filter_focused = false;
                    s.playlist_input_focused = false;
                    s.keyboard_focus_nav = false;
                    s.render_now();
                } else if vk == VK_TAB.0 {
                    s.cycle_active_view(!shift);
                } else if vk == VK_ESCAPE.0 {
                    if s.view == ActiveView::Search && s.inspected_search_playlist.is_some() {
                        s.inspected_search_playlist = None;
                    } else if s.view == ActiveView::Queue && s.inspected_saved_playlist.is_some() {
                        s.inspected_saved_playlist = None;
                    } else if s.search_focused || s.local_filter_focused || s.playlist_input_focused {
                        s.search_focused = false;
                        s.local_filter_focused = false;
                        s.playlist_input_focused = false;
                    } else if s.view == ActiveView::Lyrics && s.nav_menu_open {
                        s.nav_menu_open = false;
                    } else {
                        s.view = ActiveView::Lyrics;
                        s.nav_menu_open = false;
                    }
                    s.keyboard_focus_nav = false;
                    s.render_now();
                } else if s.view == ActiveView::Search && s.search_focused {
                    if vk == VK_BACK.0 {
                        if ctrl {
                            s.search_query.clear();
                        } else {
                            s.search_query.pop();
                        }
                        s.render_now();
                    } else if vk == VK_RETURN.0 {
                        s.run_search();
                    } else if ctrl && vk == b'V' as u16 {
                        if let Some(txt) = read_clipboard_text(hwnd) {
                            let clean = txt.replace(['\r', '\n'], " ");
                            s.search_query.push_str(clean.trim());
                            s.render_now();
                        }
                    } else if ctrl && vk == b'A' as u16 {
                        s.search_query.clear();
                        s.render_now();
                    }
                } else if s.view == ActiveView::Local && s.local_filter_focused {
                    if vk == VK_BACK.0 {
                        if ctrl {
                            s.local_filter.clear();
                        } else {
                            s.local_filter.pop();
                        }
                        s.local_scroll_y = 0.0;
                        s.render_now();
                    } else if ctrl && vk == b'A' as u16 {
                        s.local_filter.clear();
                        s.local_scroll_y = 0.0;
                        s.render_now();
                    }
                } else if s.view == ActiveView::Queue
                    && s.queue_show_saved
                    && s.inspected_saved_playlist.is_none()
                    && s.playlist_input_focused
                {
                    if vk == VK_BACK.0 {
                        if ctrl {
                            s.playlist_input.clear();
                        } else {
                            s.playlist_input.pop();
                        }
                        s.render_now();
                    } else if vk == VK_RETURN.0 {
                        s.submit_playlist_input();
                        s.render_now();
                    } else if ctrl && vk == b'V' as u16 {
                        if let Some(txt) = read_clipboard_text(hwnd) {
                            let clean = txt.replace(['\r', '\n'], " ");
                            s.playlist_input.push_str(clean.trim());
                            s.render_now();
                        }
                    } else if ctrl && vk == b'A' as u16 {
                        s.playlist_input.clear();
                        s.render_now();
                    }
                } else if vk == VK_SPACE.0 {
                    s.toggle_play_pause();
                } else if vk == VK_LEFT.0 {
                    if shift {
                        s.play_previous();
                    } else {
                        s.nudge_seek_ms(-5000);
                    }
                } else if vk == VK_RIGHT.0 {
                    if shift {
                        s.play_next(false);
                    } else {
                        s.nudge_seek_ms(5000);
                    }
                } else if vk == VK_UP.0 {
                    s.nudge_volume(0.05);
                } else if vk == VK_DOWN.0 {
                    s.nudge_volume(-0.05);
                } else if vk == b'M' as u16 {
                    s.toggle_mute();
                } else if vk == b'S' as u16 {
                    s.queue.shuffle = !s.queue.shuffle;
                    s.config.shuffle = s.queue.shuffle;
                    let _ = s.config.save();
                    s.render_now();
                } else if vk == b'R' as u16 {
                    s.queue.repeat = s.queue.repeat.next();
                    s.config.repeat_mode = s.queue.repeat as u8;
                    s.status_line = format!("Repeat: {}", s.queue.repeat.label());
                    let _ = s.config.save();
                    s.render_now();
                }
            }
            LRESULT(0)
        }
        WM_MOUSEWHEEL => {
            if let Some(s) = state {
                let keys = (wparam.0 & 0xFFFF) as u32;
                let delta = ((wparam.0 >> 16) as u16) as i16;
                if (keys & 0x0008) != 0 {
                    let step = if delta > 0 { 0.05 } else { -0.05 };
                    s.set_opacity(s.config.opacity + step);
                    let _ = s.config.save();
                } else {
                    let scroll_step = if delta > 0 { -38.0 } else { 38.0 };
                    match s.view {
                        ActiveView::Search => {
                            if let Some(pl) = &mut s.inspected_search_playlist {
                                let max_scroll = ((pl.tracks.len() as f32) * 51.0 - 200.0).max(0.0);
                                pl.scroll_y = (pl.scroll_y + scroll_step).clamp(0.0, max_scroll);
                            } else {
                                let max_scroll = ((s.search_results.len() as f32) * 51.0 - 220.0).max(0.0);
                                s.search_scroll_y = (s.search_scroll_y + scroll_step).clamp(0.0, max_scroll);
                            }
                            s.render_now();
                        }
                        ActiveView::Local => {
                            let count = s.filtered_local_tracks().len();
                            let max_scroll = ((count as f32) * 51.0 - 200.0).max(0.0);
                            s.local_scroll_y = (s.local_scroll_y + scroll_step).clamp(0.0, max_scroll);
                            s.render_now();
                        }
                        ActiveView::Queue => {
                            if s.queue_show_saved {
                                if let Some(pl) = &mut s.inspected_saved_playlist {
                                    let max_scroll = ((pl.tracks.len() as f32) * 51.0 - 200.0).max(0.0);
                                    pl.scroll_y = (pl.scroll_y + scroll_step).clamp(0.0, max_scroll);
                                } else {
                                    let max_scroll = ((s.saved_playlists.len() as f32) * 51.0 - 220.0).max(0.0);
                                    s.saved_scroll_y = (s.saved_scroll_y + scroll_step).clamp(0.0, max_scroll);
                                }
                            } else {
                                let max_scroll = ((s.queue.items.len() as f32) * 49.0 - 220.0).max(0.0);
                                s.queue_scroll_y = (s.queue_scroll_y + scroll_step).clamp(0.0, max_scroll);
                            }
                            s.render_now();
                        }
                        ActiveView::Lyrics => {
                            if let LyricsContent::Plain(lines) = &s.lyrics {
                                let max_scroll = ((lines.len() as f32) * 34.0 - 180.0).max(0.0);
                                s.plain_scroll_y = (s.plain_scroll_y + scroll_step).clamp(0.0, max_scroll);
                                s.render_now();
                            }
                        }
                        ActiveView::Settings => {
                            s.settings_scroll_y = (s.settings_scroll_y + scroll_step).clamp(0.0, 380.0);
                            s.render_now();
                        }
                    }
                }
            }
            LRESULT(0)
        }
        WM_TIMER => {
            if let Some(s) = state {
                match wparam.0 {
                    TIMER_PLAYBACK_ID => s.on_playback_tick(),
                    TIMER_ANIM_ID => s.on_anim_tick(),
                    _ => {}
                }
            }
            LRESULT(0)
        }
        WM_SIZE => {
            if let Some(s) = state {
                let w = (lparam.0 & 0xFFFF) as u32;
                let h = ((lparam.0 >> 16) & 0xFFFF) as u32;
                let dpi = GetDpiForWindow(hwnd).max(96) as f32;
                if w > 0 && h > 0 {
                    let _ = s.renderer.resize(w, h, dpi);
                    s.apply_dwm_attributes();
                    s.render_now();
                }
            }
            LRESULT(0)
        }
        WM_DPICHANGED => {
            if let Some(s) = state {
                let suggested = &*(lparam.0 as *const RECT);
                let _ = SetWindowPos(
                    hwnd,
                    None,
                    suggested.left,
                    suggested.top,
                    suggested.right - suggested.left,
                    suggested.bottom - suggested.top,
                    SWP_NOACTIVATE,
                );
                let dpi = (wparam.0 & 0xFFFF).max(96) as f32;
                let mut rc = RECT::default();
                let _ = GetClientRect(hwnd, &mut rc);
                let _ = s.renderer.resize(
                    (rc.right - rc.left).max(1) as u32,
                    (rc.bottom - rc.top).max(1) as u32,
                    dpi,
                );
                s.render_now();
            }
            LRESULT(0)
        }
        WM_EXITSIZEMOVE => {
            if let Some(s) = state {
                s.sync_bounds_to_config();
                let _ = s.config.save();
            }
            LRESULT(0)
        }
        WM_PAINT => {
            if let Some(s) = state {
                s.render_now();
            }
            let _ = ValidateRect(Some(hwnd), None);
            LRESULT(0)
        }
        WM_SETTINGCHANGE => {
            if let Some(s) = state {
                s.windows_is_light = detect_windows_light_theme();
                s.apply_dwm_attributes();
                s.render_now();
            }
            LRESULT(0)
        }
        WM_HOTKEY => {
            if wparam.0 as i32 == HOTKEY_CLICK_THROUGH_ID {
                if let Some(s) = state {
                    s.handle_menu_command(IDM_TOGGLE_CLICK_THROUGH);
                }
            }
            LRESULT(0)
        }
        WM_RBUTTONUP | WM_NCRBUTTONUP => {
            if let Some(s) = state {
                if let Some(tray) = &s.tray {
                    if let Some(cmd) = tray.show_context_menu(&s.config, s.visible, s.is_playing) {
                        s.handle_menu_command(cmd);
                    }
                }
            }
            LRESULT(0)
        }
        WM_TRAY_ICON => {
            if let Some(s) = state {
                let event = (lparam.0 & 0xFFFF) as u32;
                match event {
                    WM_LBUTTONUP | WM_LBUTTONDBLCLK => s.toggle_visible(),
                    WM_RBUTTONUP | WM_CONTEXTMENU => {
                        if let Some(tray) = &s.tray {
                            if let Some(cmd) =
                                tray.show_context_menu(&s.config, s.visible, s.is_playing)
                            {
                                s.handle_menu_command(cmd);
                            }
                        }
                    }
                    _ => {}
                }
            }
            LRESULT(0)
        }
        WM_APP_WORKER_EVENT => {
            if let Some(s) = state {
                s.handle_worker_events();
            }
            LRESULT(0)
        }
        WM_APP_SMTC_CMD => {
            if let Some(s) = state {
                s.handle_smtc_command(wparam.0);
            }
            LRESULT(0)
        }
        WM_APP_MEDIA_ENDED => {
            if let Some(s) = state {
                s.play_next(true);
            }
            LRESULT(0)
        }
        WM_APP_MEDIA_FAILED => {
            if let Some(s) = state {
                s.handle_media_failed();
            }
            LRESULT(0)
        }
        WM_APP_PLAYBACK_STATE => {
            if let Some(s) = state {
                if let Some(player) = &mut s.player {
                    player.apply_pending_seek_if_ready();
                    player.sync_smtc_status();
                    s.is_playing = player.is_playing();
                }
                s.sync_playback_timer();
                s.render_now();
            }
            LRESULT(0)
        }
        WM_DESTROY => {
            if let Some(s) = state {
                let _ = KillTimer(Some(hwnd), TIMER_PLAYBACK_ID);
                let _ = KillTimer(Some(hwnd), TIMER_ANIM_ID);
                s.sync_bounds_to_config();
                let _ = s.config.save();
                s.tray.take();
            }
            PostQuitMessage(0);
            LRESULT(0)
        }
        _ => DefWindowProcW(hwnd, msg, wparam, lparam),
    }
}

fn find_hit_idx(zones: &[(D2D_RECT_F, HitAction)], x: f32, y: f32) -> Option<usize> {
    zones.iter().enumerate().rev().find_map(|(i, (r, _))| {
        if x >= r.left && x <= r.right && y >= r.top && y <= r.bottom {
            Some(i)
        } else {
            None
        }
    })
}

unsafe fn lparam_to_dip(hwnd: HWND, lparam: LPARAM) -> (f32, f32) {
    let x = (lparam.0 & 0xFFFF) as i16 as f32;
    let y = ((lparam.0 >> 16) & 0xFFFF) as i16 as f32;
    let scale = 96.0 / (GetDpiForWindow(hwnd).max(96) as f32);
    (x * scale, y * scale)
}

fn pick_folder_dialog(hwnd: HWND) -> Option<String> {
    unsafe {
        let dialog: IFileOpenDialog =
            CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
        let opts = dialog.GetOptions().ok()?;
        dialog.SetOptions(opts | FOS_PICKFOLDERS).ok()?;
        dialog.SetTitle(w!("Pilih Folder Musik di PC")).ok()?;
        if dialog.Show(Some(hwnd)).is_err() {
            return None;
        }
        let item = dialog.GetResult().ok()?;
        let pwstr = item.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
        let path = pwstr.to_string().ok();
        CoTaskMemFree(Some(pwstr.0 as *const _));
        path.filter(|s| !s.trim().is_empty())
    }
}

fn read_clipboard_text(hwnd: HWND) -> Option<String> {
    unsafe {
        if OpenClipboard(Some(hwnd)).is_err() {
            return None;
        }
        let result = (|| -> Option<String> {
            let handle: HANDLE = GetClipboardData(CF_UNICODETEXT_FMT).ok()?;
            let hglobal = HGLOBAL(handle.0);
            let ptr = GlobalLock(hglobal) as *const u16;
            if ptr.is_null() {
                return None;
            }
            let mut len = 0usize;
            while *ptr.add(len) != 0 && len < 64 * 1024 {
                len += 1;
            }
            let slice = std::slice::from_raw_parts(ptr, len);
            let text = String::from_utf16_lossy(slice);
            let _ = GlobalUnlock(hglobal);
            Some(text)
        })();
        let _ = CloseClipboard();
        result
    }
}

fn write_clipboard_text(hwnd: HWND, text: &str) -> bool {
    unsafe {
        if OpenClipboard(Some(hwnd)).is_err() {
            return false;
        }
        let ok = (|| -> Option<()> {
            EmptyClipboard().ok()?;
            let wide: Vec<u16> = text.encode_utf16().chain(std::iter::once(0)).collect();
            let byte_len = wide.len() * std::mem::size_of::<u16>();
            let hmem = GlobalAlloc(GMEM_MOVEABLE, byte_len).ok()?;
            let ptr = GlobalLock(hmem) as *mut u16;
            if ptr.is_null() {
                return None;
            }
            std::ptr::copy_nonoverlapping(wide.as_ptr(), ptr, wide.len());
            let _ = GlobalUnlock(hmem);
            SetClipboardData(CF_UNICODETEXT_FMT, Some(HANDLE(hmem.0))).ok()?;
            Some(())
        })()
        .is_some();
        let _ = CloseClipboard();
        ok
    }
}
