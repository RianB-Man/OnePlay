use anyhow::{Context, Result};
use windows::core::{w, Interface};
use windows::Foundation::Numerics::{Matrix3x2, Vector2};
use windows::Win32::Foundation::HWND;
use windows::Win32::Graphics::Direct2D::Common::{
    D2D1_ALPHA_MODE_PREMULTIPLIED, D2D1_BEZIER_SEGMENT, D2D1_COLOR_F, D2D1_FIGURE_BEGIN_FILLED,
    D2D1_FIGURE_END_CLOSED, D2D1_GRADIENT_STOP, D2D1_PIXEL_FORMAT, D2D_RECT_F, D2D_SIZE_U,
};
use windows::Win32::Graphics::Direct2D::{
    D2D1CreateFactory, ID2D1Bitmap, ID2D1Bitmap1, ID2D1Brush, ID2D1Device, ID2D1DeviceContext,
    ID2D1Factory1, ID2D1LinearGradientBrush, ID2D1RadialGradientBrush, ID2D1RenderTarget,
    ID2D1SolidColorBrush, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE, D2D1_BITMAP_BRUSH_PROPERTIES1,
    D2D1_BITMAP_OPTIONS_CANNOT_DRAW, D2D1_BITMAP_OPTIONS_NONE, D2D1_BITMAP_OPTIONS_TARGET,
    D2D1_BITMAP_PROPERTIES1, D2D1_BRUSH_PROPERTIES, D2D1_DEVICE_CONTEXT_OPTIONS_NONE,
    D2D1_DRAW_TEXT_OPTIONS_CLIP, D2D1_ELLIPSE, D2D1_EXTEND_MODE_CLAMP,
    D2D1_FACTORY_TYPE_SINGLE_THREADED, D2D1_GAMMA, D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC,
    D2D1_INTERPOLATION_MODE_LINEAR, D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES,
    D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES, D2D1_ROUNDED_RECT,
};
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE_HARDWARE, D3D_FEATURE_LEVEL_11_0, D3D_FEATURE_LEVEL_11_1,
};
use windows::Win32::Graphics::Direct3D11::{
    D3D11CreateDevice, ID3D11Device, D3D11_CREATE_DEVICE_BGRA_SUPPORT, D3D11_SDK_VERSION,
};
use windows::Win32::Graphics::DirectComposition::{
    DCompositionCreateDevice, IDCompositionDevice, IDCompositionTarget, IDCompositionVisual,
};
use windows::Win32::Graphics::DirectWrite::{
    DWriteCreateFactory, IDWriteFactory, IDWriteTextFormat, DWRITE_FACTORY_TYPE_SHARED,
    DWRITE_FONT_STRETCH_NORMAL, DWRITE_FONT_STYLE_NORMAL, DWRITE_FONT_WEIGHT_BOLD,
    DWRITE_FONT_WEIGHT_NORMAL, DWRITE_FONT_WEIGHT_SEMI_BOLD, DWRITE_PARAGRAPH_ALIGNMENT_CENTER,
    DWRITE_TEXT_ALIGNMENT, DWRITE_TEXT_ALIGNMENT_CENTER, DWRITE_TEXT_ALIGNMENT_LEADING,
    DWRITE_TEXT_ALIGNMENT_TRAILING, DWRITE_WORD_WRAPPING, DWRITE_WORD_WRAPPING_NO_WRAP,
    DWRITE_WORD_WRAPPING_WRAP,
};
use windows::Win32::Graphics::Dxgi::Common::{
    DXGI_ALPHA_MODE_PREMULTIPLIED, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_UNKNOWN,
    DXGI_SAMPLE_DESC,
};
use windows::Win32::Graphics::Dxgi::{
    IDXGIAdapter, IDXGIDevice, IDXGIFactory2, IDXGISurface, IDXGISwapChain1, DXGI_PRESENT,
    DXGI_SCALING_STRETCH, DXGI_SWAP_CHAIN_DESC1, DXGI_SWAP_CHAIN_FLAG,
    DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL, DXGI_USAGE_RENDER_TARGET_OUTPUT,
};

use crate::config::ThemePreset;
use crate::lyrics::cache::SavedPlaylistMeta;
use crate::lyrics::lrc::LyricsContent;
use crate::player::queue::RepeatMode;
use crate::ui::theme::{PreparedCover, ThemeColors};
use crate::ytmusic::{SearchItem, TrackInfo};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ActiveView {
    Lyrics,
    Search,
    Local,
    Queue,
    Settings,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlaylistInspectSource {
    Search,
    Saved,
}

#[derive(Debug, Clone)]
pub struct InspectedPlaylist {
    pub playlist_id: Option<i64>,
    pub title: String,
    pub tracks: Vec<TrackInfo>,
    pub scroll_y: f32,
}

#[derive(Debug, Clone)]
pub enum HitAction {
    SwitchView(ActiveView),
    ToggleNavMenu,
    ToggleCompact,
    ToggleMaximize,
    HideToTray,
    TogglePlayPause,
    PrevTrack,
    NextTrack,
    ToggleShuffle,
    CycleRepeat,
    ToggleMute,
    CyclePlaybackRate,
    SetPlaybackRate(f32),
    SetSleepTimer(u32),
    CancelSleepTimer,
    SetLyricScale(f32),
    SeekToMs(u64),
    OpenLocalFromEmpty,
    SeekBar(D2D_RECT_F),
    VolumeBar(D2D_RECT_F),
    OpacityBar(D2D_RECT_F),
    FocusSearchBox,
    RunSearch,
    LoadLikedSongs,
    LoadUserPlaylists,
    PlayAllSearchTracks,
    SaveAllSearchTracks,
    SaveSearchQueryPlaylist,
    LoadSpotifyPlaylists,
    LoadSpotifyLiked,
    PlaySearchResult(usize),
    EnqueueSearchResult(usize),
    SaveSearchResult(usize),
    InspectSearchResult(usize),
    CloseInspectedPlaylist(PlaylistInspectSource),
    PlayInspectedAll(PlaylistInspectSource),
    EnqueueInspectedAll(PlaylistInspectSource),
    SaveInspectedPlaylist(PlaylistInspectSource),
    PlayInspectedTrack(PlaylistInspectSource, usize),
    EnqueueInspectedTrack(PlaylistInspectSource, usize),
    SaveInspectedTrackFavorite(PlaylistInspectSource, usize),
    RemoveInspectedSavedTrack(i64, String),
    FocusLocalFilter,
    AddLocalFolder,
    RescanLocal,
    PlayLocalTrack(usize),
    EnqueueLocalTrack(usize),
    SaveLocalTrackFavorite(usize),
    PlayQueueItem(usize),
    MoveQueueUp(usize),
    MoveQueueDown(usize),
    RemoveQueueItem(usize),
    ClearQueue,
    SwitchQueueSavedTab(bool),
    FocusPlaylistInput,
    CreateNewPlaylist,
    ImportYoutubePlaylist,
    SelectTargetPlaylist(i64),
    SaveCurrentQueueAsPlaylist,
    SaveCurrentTrackFavorite,
    InspectSavedPlaylist(i64),
    PlaySavedPlaylist(i64),
    EnqueueSavedPlaylist(i64),
    DeleteSavedPlaylist(i64),
    AdjustOffset(i32),
    ResetOffset,
    SetTheme(ThemePreset),
    ToggleAlwaysOnTop,
    ToggleAutostart,
    PasteCookieClipboard,
    ClearCookie,
    PasteSpotifyClientId,
    CopySpotifyRedirectUri,
    ConnectSpotify,
    DisconnectSpotify,
    UpdateYtdlp,
}

pub struct RenderState<'a> {
    pub view: ActiveView,
    pub nav_menu_open: bool,
    pub compact_mode: bool,
    pub is_maximized: bool,
    pub click_through: bool,
    pub hover_pos: Option<(f32, f32)>,
    pub theme: ThemeColors,
    pub theme_preset: ThemePreset,
    pub opacity: f32,
    pub always_on_top: bool,
    pub autostart: bool,
    pub has_cookie: bool,
    pub spotify_client_id_hint: &'a str,
    pub spotify_connected: bool,
    pub spotify_user_name: &'a str,
    pub spotify_connecting: bool,
    pub current_track: Option<&'a TrackInfo>,
    pub status_line: &'a str,
    pub is_playing: bool,
    pub position_ms: u64,
    pub duration_ms: u64,
    pub volume: f32,
    pub is_muted: bool,
    pub playback_rate: f32,
    pub sleep_remaining_secs: Option<u64>,
    pub lyric_font_scale: f32,
    pub keyboard_focus_nav: bool,
    pub settings_scroll_y: f32,
    pub shuffle: bool,
    pub repeat: RepeatMode,
    pub lyrics: &'a LyricsContent,
    pub active_lyric_idx: Option<usize>,
    pub lyric_scroll_offset: f32,
    pub lyric_highlight_blend: f32,
    pub plain_scroll_y: f32,
    pub lyric_offset_ms: i32,
    pub search_query: &'a str,
    pub search_focused: bool,
    pub search_loading: bool,
    pub search_results: &'a [SearchItem],
    pub search_scroll_y: f32,
    pub local_filter: &'a str,
    pub local_filter_focused: bool,
    pub local_scanning: bool,
    pub local_folders_count: usize,
    pub local_filtered: &'a [(usize, &'a TrackInfo)],
    pub local_scroll_y: f32,
    pub queue_items: &'a [TrackInfo],
    pub queue_current_idx: Option<usize>,
    pub queue_scroll_y: f32,
    pub queue_show_saved: bool,
    pub playlist_input: &'a str,
    pub playlist_input_focused: bool,
    pub target_playlist_id: Option<i64>,
    pub saved_playlists: &'a [SavedPlaylistMeta],
    pub saved_scroll_y: f32,
    pub inspected_search_playlist: Option<&'a InspectedPlaylist>,
    pub inspected_saved_playlist: Option<&'a InspectedPlaylist>,
}

pub struct D2DRenderer {
    _d3d_device: ID3D11Device,
    swap_chain: IDXGISwapChain1,
    dcomp_device: IDCompositionDevice,
    _dcomp_target: IDCompositionTarget,
    _dcomp_visual: IDCompositionVisual,
    d2d_factory: ID2D1Factory1,
    d2d_device: ID2D1Device,
    d2d_context: ID2D1DeviceContext,
    dwrite: IDWriteFactory,
    cover_bitmap: Option<ID2D1Bitmap1>,
    ambient_bitmap: Option<ID2D1Bitmap1>,
    fmt_title: IDWriteTextFormat,
    fmt_title_left_lg: IDWriteTextFormat,
    fmt_sub: IDWriteTextFormat,
    fmt_sub_right: IDWriteTextFormat,
    fmt_lyric_active: IDWriteTextFormat,
    fmt_lyric_active_lg: IDWriteTextFormat,
    fmt_lyric_active_left: IDWriteTextFormat,
    fmt_lyric_inactive: IDWriteTextFormat,
    fmt_lyric_inactive_lg: IDWriteTextFormat,
    fmt_lyric_inactive_left: IDWriteTextFormat,
    fmt_small_center: IDWriteTextFormat,
    fmt_small_left: IDWriteTextFormat,
    width_px: u32,
    height_px: u32,
    dpi: f32,
    draw_text_shadow: bool,
    liquid_glass_active: bool,
    liquid_glass_border: D2D1_COLOR_F,
    pub hit_zones: Vec<(D2D_RECT_F, HitAction)>,
}

impl D2DRenderer {
    pub fn new(hwnd: HWND, width_px: u32, height_px: u32, dpi: f32) -> Result<Self> {
        let width_px = width_px.max(1);
        let height_px = height_px.max(1);

        let mut d3d_device: Option<ID3D11Device> = None;
        let feature_levels = [D3D_FEATURE_LEVEL_11_1, D3D_FEATURE_LEVEL_11_0];
        unsafe {
            D3D11CreateDevice(
                None,
                D3D_DRIVER_TYPE_HARDWARE,
                Default::default(),
                D3D11_CREATE_DEVICE_BGRA_SUPPORT,
                Some(&feature_levels),
                D3D11_SDK_VERSION,
                Some(&mut d3d_device),
                None,
                None,
            )
            .context("Gagal inisialisasi D3D11 device")?;
        }
        let d3d_device = d3d_device.context("D3D11 device kosong")?;
        let dxgi_device: IDXGIDevice = d3d_device.cast().context("Cast IDXGIDevice gagal")?;
        let dxgi_adapter: IDXGIAdapter =
            unsafe { dxgi_device.GetAdapter() }.context("GetAdapter gagal")?;
        let dxgi_factory: IDXGIFactory2 =
            unsafe { dxgi_adapter.GetParent() }.context("GetParent IDXGIFactory2 gagal")?;

        let swap_desc = DXGI_SWAP_CHAIN_DESC1 {
            Width: width_px,
            Height: height_px,
            Format: DXGI_FORMAT_B8G8R8A8_UNORM,
            Stereo: false.into(),
            SampleDesc: DXGI_SAMPLE_DESC {
                Count: 1,
                Quality: 0,
            },
            BufferUsage: DXGI_USAGE_RENDER_TARGET_OUTPUT,
            BufferCount: 2,
            Scaling: DXGI_SCALING_STRETCH,
            SwapEffect: DXGI_SWAP_EFFECT_FLIP_SEQUENTIAL,
            AlphaMode: DXGI_ALPHA_MODE_PREMULTIPLIED,
            Flags: 0,
        };

        let swap_chain =
            unsafe { dxgi_factory.CreateSwapChainForComposition(&dxgi_device, &swap_desc, None) }
                .context("CreateSwapChainForComposition gagal")?;

        let dcomp_device: IDCompositionDevice =
            unsafe { DCompositionCreateDevice(&dxgi_device) }
                .context("DCompositionCreateDevice gagal")?;
        let dcomp_target = unsafe { dcomp_device.CreateTargetForHwnd(hwnd, true) }
            .context("CreateTargetForHwnd gagal")?;
        let dcomp_visual = unsafe { dcomp_device.CreateVisual() }.context("CreateVisual gagal")?;
        unsafe {
            dcomp_visual.SetContent(&swap_chain)?;
            dcomp_target.SetRoot(&dcomp_visual)?;
            dcomp_device.Commit()?;
        }

        let d2d_factory: ID2D1Factory1 =
            unsafe { D2D1CreateFactory(D2D1_FACTORY_TYPE_SINGLE_THREADED, None) }
                .context("D2D1CreateFactory gagal")?;
        let d2d_device: ID2D1Device =
            unsafe { d2d_factory.CreateDevice(&dxgi_device) }.context("D2D CreateDevice gagal")?;
        let d2d_context =
            unsafe { d2d_device.CreateDeviceContext(D2D1_DEVICE_CONTEXT_OPTIONS_NONE) }
                .context("D2D CreateDeviceContext gagal")?;

        let dwrite: IDWriteFactory = unsafe { DWriteCreateFactory(DWRITE_FACTORY_TYPE_SHARED) }
            .context("DWriteCreateFactory gagal")?;

        let fmt_title = create_text_format(
            &dwrite,
            14.5,
            DWRITE_FONT_WEIGHT_SEMI_BOLD,
            DWRITE_TEXT_ALIGNMENT_LEADING,
            DWRITE_WORD_WRAPPING_NO_WRAP,
        )?;
        let fmt_title_left_lg = create_text_format(
            &dwrite,
            18.5,
            DWRITE_FONT_WEIGHT_BOLD,
            DWRITE_TEXT_ALIGNMENT_LEADING,
            DWRITE_WORD_WRAPPING_WRAP,
        )?;
        let fmt_sub = create_text_format(
            &dwrite,
            12.0,
            DWRITE_FONT_WEIGHT_NORMAL,
            DWRITE_TEXT_ALIGNMENT_LEADING,
            DWRITE_WORD_WRAPPING_NO_WRAP,
        )?;
        let fmt_sub_right = create_text_format(
            &dwrite,
            11.0,
            DWRITE_FONT_WEIGHT_NORMAL,
            DWRITE_TEXT_ALIGNMENT_TRAILING,
            DWRITE_WORD_WRAPPING_NO_WRAP,
        )?;
        let fmt_lyric_active = create_text_format(
            &dwrite,
            19.5,
            DWRITE_FONT_WEIGHT_BOLD,
            DWRITE_TEXT_ALIGNMENT_CENTER,
            DWRITE_WORD_WRAPPING_WRAP,
        )?;
        let fmt_lyric_active_lg = create_text_format(
            &dwrite,
            25.0,
            DWRITE_FONT_WEIGHT_BOLD,
            DWRITE_TEXT_ALIGNMENT_CENTER,
            DWRITE_WORD_WRAPPING_WRAP,
        )?;
        let fmt_lyric_active_left = create_text_format(
            &dwrite,
            25.0,
            DWRITE_FONT_WEIGHT_BOLD,
            DWRITE_TEXT_ALIGNMENT_LEADING,
            DWRITE_WORD_WRAPPING_WRAP,
        )?;
        let fmt_lyric_inactive = create_text_format(
            &dwrite,
            14.5,
            DWRITE_FONT_WEIGHT_NORMAL,
            DWRITE_TEXT_ALIGNMENT_CENTER,
            DWRITE_WORD_WRAPPING_WRAP,
        )?;
        let fmt_lyric_inactive_lg = create_text_format(
            &dwrite,
            17.0,
            DWRITE_FONT_WEIGHT_NORMAL,
            DWRITE_TEXT_ALIGNMENT_CENTER,
            DWRITE_WORD_WRAPPING_WRAP,
        )?;
        let fmt_lyric_inactive_left = create_text_format(
            &dwrite,
            20.0,
            DWRITE_FONT_WEIGHT_SEMI_BOLD,
            DWRITE_TEXT_ALIGNMENT_LEADING,
            DWRITE_WORD_WRAPPING_WRAP,
        )?;
        let fmt_small_center = create_text_format(
            &dwrite,
            11.5,
            DWRITE_FONT_WEIGHT_SEMI_BOLD,
            DWRITE_TEXT_ALIGNMENT_CENTER,
            DWRITE_WORD_WRAPPING_NO_WRAP,
        )?;
        let fmt_small_left = create_text_format(
            &dwrite,
            11.5,
            DWRITE_FONT_WEIGHT_SEMI_BOLD,
            DWRITE_TEXT_ALIGNMENT_LEADING,
            DWRITE_WORD_WRAPPING_NO_WRAP,
        )?;

        let mut renderer = Self {
            _d3d_device: d3d_device,
            swap_chain,
            dcomp_device,
            _dcomp_target: dcomp_target,
            _dcomp_visual: dcomp_visual,
            d2d_factory,
            d2d_device,
            d2d_context,
            dwrite,
            cover_bitmap: None,
            ambient_bitmap: None,
            fmt_title,
            fmt_title_left_lg,
            fmt_sub,
            fmt_sub_right,
            fmt_lyric_active,
            fmt_lyric_active_lg,
            fmt_lyric_active_left,
            fmt_lyric_inactive,
            fmt_lyric_inactive_lg,
            fmt_lyric_inactive_left,
            fmt_small_center,
            fmt_small_left,
            width_px,
            height_px,
            dpi,
            draw_text_shadow: false,
            liquid_glass_active: false,
            liquid_glass_border: D2D1_COLOR_F { r: 1.0, g: 1.0, b: 1.0, a: 0.0 },
            hit_zones: Vec::with_capacity(64),
        };
        renderer.bind_backbuffer()?;
        Ok(renderer)
    }

    pub fn set_lyric_scale(&mut self, scale: f32) -> Result<()> {
        let s = scale.clamp(0.85, 1.25);
        self.fmt_lyric_active = create_text_format(
            &self.dwrite,
            19.5 * s,
            DWRITE_FONT_WEIGHT_BOLD,
            DWRITE_TEXT_ALIGNMENT_CENTER,
            DWRITE_WORD_WRAPPING_WRAP,
        )?;
        self.fmt_lyric_active_lg = create_text_format(
            &self.dwrite,
            25.0 * s,
            DWRITE_FONT_WEIGHT_BOLD,
            DWRITE_TEXT_ALIGNMENT_CENTER,
            DWRITE_WORD_WRAPPING_WRAP,
        )?;
        self.fmt_lyric_active_left = create_text_format(
            &self.dwrite,
            25.0 * s,
            DWRITE_FONT_WEIGHT_BOLD,
            DWRITE_TEXT_ALIGNMENT_LEADING,
            DWRITE_WORD_WRAPPING_WRAP,
        )?;
        self.fmt_lyric_inactive = create_text_format(
            &self.dwrite,
            14.5 * s,
            DWRITE_FONT_WEIGHT_NORMAL,
            DWRITE_TEXT_ALIGNMENT_CENTER,
            DWRITE_WORD_WRAPPING_WRAP,
        )?;
        self.fmt_lyric_inactive_lg = create_text_format(
            &self.dwrite,
            17.0 * s,
            DWRITE_FONT_WEIGHT_NORMAL,
            DWRITE_TEXT_ALIGNMENT_CENTER,
            DWRITE_WORD_WRAPPING_WRAP,
        )?;
        self.fmt_lyric_inactive_left = create_text_format(
            &self.dwrite,
            20.0 * s,
            DWRITE_FONT_WEIGHT_SEMI_BOLD,
            DWRITE_TEXT_ALIGNMENT_LEADING,
            DWRITE_WORD_WRAPPING_WRAP,
        )?;
        Ok(())
    }

    pub fn trim_gpu_cache(&self) {
        unsafe {
            self.d2d_device.ClearResources(0);
        }
    }

    pub fn set_cover(&mut self, cover: Option<&PreparedCover>) {
        let Some(c) = cover else {
            self.cover_bitmap = None;
            self.ambient_bitmap = None;
            return;
        };
        let props = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: 96.0,
            dpiY: 96.0,
            bitmapOptions: D2D1_BITMAP_OPTIONS_NONE,
            ..Default::default()
        };
        let bmp = unsafe {
            self.d2d_context.CreateBitmap(
                D2D_SIZE_U {
                    width: c.width,
                    height: c.height,
                },
                Some(c.bgra_premultiplied.as_ptr() as *const _),
                c.width * 4,
                &props,
            )
        }
        .ok();
        self.cover_bitmap = bmp;

        let expected_ambient_len = (c.ambient_width as usize)
            .saturating_mul(c.ambient_height as usize)
            .saturating_mul(4);
        self.ambient_bitmap = if c.ambient_width > 0
            && c.ambient_height > 0
            && c.ambient_bgra_premultiplied.len() >= expected_ambient_len
        {
            unsafe {
                self.d2d_context.CreateBitmap(
                    D2D_SIZE_U {
                        width: c.ambient_width,
                        height: c.ambient_height,
                    },
                    Some(c.ambient_bgra_premultiplied.as_ptr() as *const _),
                    c.ambient_width * 4,
                    &props,
                )
            }
            .ok()
        } else {
            None
        };
    }

    pub fn resize(&mut self, width_px: u32, height_px: u32, dpi: f32) -> Result<()> {
        let width_px = width_px.max(1);
        let height_px = height_px.max(1);
        self.dpi = dpi;

        if self.width_px == width_px && self.height_px == height_px {
            unsafe {
                self.d2d_context.SetDpi(self.dpi, self.dpi);
            }
            return Ok(());
        }

        self.width_px = width_px;
        self.height_px = height_px;

        unsafe {
            self.d2d_context.SetTarget(None);
            self.swap_chain
                .ResizeBuffers(
                    0,
                    self.width_px,
                    self.height_px,
                    DXGI_FORMAT_UNKNOWN,
                    DXGI_SWAP_CHAIN_FLAG(0),
                )
                .context("SwapChain ResizeBuffers gagal")?;
        }
        self.bind_backbuffer()?;
        unsafe {
            self.dcomp_device.Commit()?;
        }
        Ok(())
    }

    fn bind_backbuffer(&mut self) -> Result<()> {
        let surface: IDXGISurface =
            unsafe { self.swap_chain.GetBuffer(0) }.context("SwapChain GetBuffer gagal")?;
        let bitmap_props = D2D1_BITMAP_PROPERTIES1 {
            pixelFormat: D2D1_PIXEL_FORMAT {
                format: DXGI_FORMAT_B8G8R8A8_UNORM,
                alphaMode: D2D1_ALPHA_MODE_PREMULTIPLIED,
            },
            dpiX: self.dpi,
            dpiY: self.dpi,
            bitmapOptions: D2D1_BITMAP_OPTIONS_TARGET | D2D1_BITMAP_OPTIONS_CANNOT_DRAW,
            ..Default::default()
        };
        let target: ID2D1Bitmap1 =
            unsafe { self.d2d_context.CreateBitmapFromDxgiSurface(&surface, Some(&bitmap_props)) }
                .context("CreateBitmapFromDxgiSurface gagal")?;
        unsafe {
            self.d2d_context.SetTarget(&target);
            self.d2d_context.SetDpi(self.dpi, self.dpi);
        }
        Ok(())
    }

    pub fn hit_test(&self, dip_x: f32, dip_y: f32) -> Option<&HitAction> {
        self.hit_zones.iter().rev().find_map(|(r, action)| {
            if dip_x >= r.left && dip_x <= r.right && dip_y >= r.top && dip_y <= r.bottom {
                Some(action)
            } else {
                None
            }
        })
    }

    pub fn render(&mut self, state: &RenderState<'_>) -> Result<()> {
        self.hit_zones.clear();
        let scale = 96.0 / self.dpi.max(96.0);
        let w = self.width_px as f32 * scale;
        let h = self.height_px as f32 * scale;
        let theme = &state.theme;
        self.draw_text_shadow = theme.text_shadow.a > 0.01;
        self.liquid_glass_active = theme.is_liquid_glass;
        self.liquid_glass_border = theme.card_border;
        let radius = if state.is_maximized {
            0.0
        } else {
            theme.corner_radius
        };

        unsafe {
            self.d2d_context.BeginDraw();
            self.d2d_context.Clear(Some(&D2D1_COLOR_F {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: 0.0,
            }));

            let inset = if state.is_maximized { 0.0 } else { 1.0 };
            let card_rect = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: inset,
                    top: inset,
                    right: (w - inset).max(2.0),
                    bottom: (h - inset).max(2.0),
                },
                radiusX: radius,
                radiusY: radius,
            };
            let scrim_brush = self.d2d_context.CreateSolidColorBrush(&theme.scrim, None)?;
            self.d2d_context.FillRoundedRectangle(&card_rect, &scrim_brush);
            if !state.compact_mode {
                self.draw_ambient_cover_backdrop(&card_rect, w, h, theme)?;
            }

            if theme.is_liquid_glass {
                self.draw_liquid_glass_window_chrome(
                    &card_rect,
                    w,
                    h,
                    radius,
                    state.is_maximized,
                    theme,
                )?;
            } else if !state.is_maximized {
                let bevel_brush = self
                    .d2d_context
                    .CreateSolidColorBrush(&theme.card_border, None)?;
                self.d2d_context.DrawLine(
                    Vector2 { x: radius, y: inset + 1.0 },
                    Vector2 { x: (w - radius).max(radius + 4.0), y: inset + 1.0 },
                    &bevel_brush,
                    1.0,
                    None,
                );

                let border_brush = self.d2d_context.CreateSolidColorBrush(&theme.border, None)?;
                self.d2d_context
                    .DrawRoundedRectangle(&card_rect, &border_brush, 1.0, None);
            }

            let active_brush = self.d2d_context.CreateSolidColorBrush(&theme.text_active, None)?;
            let muted_brush = self.d2d_context.CreateSolidColorBrush(&theme.text_muted, None)?;
            let shadow_brush = self.d2d_context.CreateSolidColorBrush(&theme.text_shadow, None)?;
            let accent_brush = self.d2d_context.CreateSolidColorBrush(&theme.accent, None)?;
            let elevated_brush = self
                .d2d_context
                .CreateSolidColorBrush(&theme.surface_elevated, None)?;
            let badge_brush = self.d2d_context.CreateSolidColorBrush(&theme.badge_bg, None)?;
            let track_brush = self
                .d2d_context
                .CreateSolidColorBrush(&theme.progress_track, None)?;

            if state.compact_mode {
                self.render_compact(
                    w,
                    h,
                    state,
                    &active_brush,
                    &muted_brush,
                    &shadow_brush,
                    &accent_brush,
                    &elevated_brush,
                    &badge_brush,
                    &track_brush,
                )?;
            } else {
                self.render_top_nav(
                    w,
                    inset,
                    radius,
                    state,
                    &active_brush,
                    &muted_brush,
                    &shadow_brush,
                    &accent_brush,
                    &badge_brush,
                )?;

                let show_tab_row = state.nav_menu_open || state.view != ActiveView::Lyrics;
                let content_top = if show_tab_row { 70.0 } else { 36.0 };
                let content_bottom = (h - 74.0).max(content_top + 40.0);

                match state.view {
                    ActiveView::Lyrics => {
                        self.render_lyrics_view(
                            w,
                            content_top,
                            content_bottom,
                            state,
                            &active_brush,
                            &muted_brush,
                            &shadow_brush,
                            &accent_brush,
                            &badge_brush,
                        )?;
                    }
                    ActiveView::Search => {
                        self.render_search_view(
                            w,
                            content_top,
                            content_bottom,
                            state,
                            &active_brush,
                            &muted_brush,
                            &shadow_brush,
                            &accent_brush,
                            &elevated_brush,
                            &badge_brush,
                        )?;
                    }
                    ActiveView::Local => {
                        self.render_local_view(
                            w,
                            content_top,
                            content_bottom,
                            state,
                            &active_brush,
                            &muted_brush,
                            &shadow_brush,
                            &accent_brush,
                            &elevated_brush,
                            &badge_brush,
                        )?;
                    }
                    ActiveView::Queue => {
                        self.render_queue_view(
                            w,
                            content_top,
                            content_bottom,
                            state,
                            &active_brush,
                            &muted_brush,
                            &shadow_brush,
                            &accent_brush,
                            &elevated_brush,
                            &badge_brush,
                        )?;
                    }
                    ActiveView::Settings => {
                        self.render_settings_view(
                            w,
                            content_top,
                            content_bottom,
                            state,
                            &active_brush,
                            &muted_brush,
                            &shadow_brush,
                            &accent_brush,
                            &badge_brush,
                            &track_brush,
                        )?;
                    }
                }

                self.render_bottom_controls(
                    w,
                    h,
                    state,
                    &active_brush,
                    &muted_brush,
                    &shadow_brush,
                    &accent_brush,
                    &elevated_brush,
                    &badge_brush,
                    &track_brush,
                )?;
            }

            self.d2d_context
                .EndDraw(None, None)
                .context("D2D EndDraw gagal")?;
            self.swap_chain
                .Present(1, DXGI_PRESENT(0))
                .ok()
                .context("SwapChain Present gagal")?;
        }

        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn render_compact(
        &mut self,
        w: f32,
        h: f32,
        state: &RenderState<'_>,
        active_brush: &ID2D1SolidColorBrush,
        muted_brush: &ID2D1SolidColorBrush,
        shadow_brush: &ID2D1SolidColorBrush,
        accent_brush: &ID2D1SolidColorBrush,
        elevated_brush: &ID2D1SolidColorBrush,
        badge_brush: &ID2D1SolidColorBrush,
        track_brush: &ID2D1SolidColorBrush,
    ) -> Result<()> {
        let pad = 14.0;
        let hover_brush = self.make_hover_brush(&state.theme)?;

        // Baris atas: info lagu ringkas + tombol Menu (kembali ke jendela penuh), Maximize, Sembunyi
        let hide_rect = D2D_RECT_F {
            left: w - 36.0,
            top: 10.0,
            right: w - 12.0,
            bottom: 32.0,
        };
        let max_rect = D2D_RECT_F {
            left: w - 64.0,
            top: 10.0,
            right: w - 40.0,
            bottom: 32.0,
        };
        let menu_rect = D2D_RECT_F {
            left: w - 114.0,
            top: 10.0,
            right: w - 68.0,
            bottom: 32.0,
        };

        let header_title = match state.current_track {
            Some(t) if !t.artist.is_empty() => format!("{} · {}", t.title, t.artist),
            Some(t) => t.title.clone(),
            None => "OnePlay · Belum ada lagu".to_string(),
        };
        self.draw_shadowed_text(
            &header_title,
            &self.fmt_sub,
            pad,
            11.0,
            (menu_rect.left - pad - 8.0).max(40.0),
            20.0,
            muted_brush,
            shadow_brush,
        )?;

        self.draw_pill_button(
            menu_rect,
            "Menu",
            if is_hovered(menu_rect, state.hover_pos) {
                &hover_brush
            } else {
                badge_brush
            },
            active_brush,
            shadow_brush,
            HitAction::ToggleCompact,
        )?;

        self.draw_pill_bg(
            max_rect,
            if is_hovered(max_rect, state.hover_pos) {
                &hover_brush
            } else {
                badge_brush
            },
            HitAction::ToggleMaximize,
        );
        self.draw_maximize_icon(max_rect, false, muted_brush);

        self.draw_pill_bg(
            hide_rect,
            if is_hovered(hide_rect, state.hover_pos) {
                &hover_brush
            } else {
                badge_brush
            },
            HitAction::HideToTray,
        );
        let hx = (hide_rect.left + hide_rect.right) * 0.5;
        let hy = (hide_rect.top + hide_rect.bottom) * 0.5;
        self.d2d_context.DrawLine(
            Vector2 { x: hx - 3.5, y: hy - 3.5 },
            Vector2 { x: hx + 3.5, y: hy + 3.5 },
            muted_brush,
            1.4,
            None,
        );
        self.d2d_context.DrawLine(
            Vector2 { x: hx + 3.5, y: hy - 3.5 },
            Vector2 { x: hx - 3.5, y: hy + 3.5 },
            muted_brush,
            1.4,
            None,
        );

        // Area lirik (2 baris) + mini cover di kiri bila ada lagu
        let text_w = (w - pad * 2.0).max(80.0);
        let has_mini_cover = self.cover_bitmap.is_some() || state.current_track.is_some();
        let (line1, line2) = match state.lyrics {
            LyricsContent::Synced { lines, .. } if !lines.is_empty() => {
                let idx = state.active_lyric_idx.unwrap_or(0).min(lines.len() - 1);
                let cur = lines[idx].text.as_str();
                let next = lines.get(idx + 1).map(|l| l.text.as_str()).unwrap_or("");
                (cur, next)
            }
            LyricsContent::Plain(lines) if !lines.is_empty() => (
                lines.first().map(String::as_str).unwrap_or(""),
                lines.get(1).map(String::as_str).unwrap_or(""),
            ),
            LyricsContent::Loading => ("Memuat lirik...", ""),
            _ => (
                state
                    .current_track
                    .map(|t| t.title.as_str())
                    .unwrap_or("Belum ada lagu diputar"),
                state
                    .current_track
                    .map(|t| t.artist.as_str())
                    .unwrap_or("Klik 'Menu' untuk cari atau pilih lagu"),
            ),
        };

        let lyric_mid = ((h - 46.0) * 0.52).max(48.0);
        let (lyric_x, lyric_w) = if has_mini_cover {
            let mini_rect = D2D_RECT_F {
                left: pad,
                top: lyric_mid - 19.0,
                right: pad + 38.0,
                bottom: lyric_mid + 19.0,
            };
            self.draw_vinyl_cover(
                mini_rect,
                8.0,
                0.0,
                false,
                state,
                accent_brush,
                badge_brush,
            )?;
            (pad + 48.0, (text_w - 48.0).max(60.0))
        } else {
            (pad, text_w)
        };
        self.draw_shadowed_text(
            line1,
            &self.fmt_lyric_active,
            lyric_x,
            lyric_mid - 20.0,
            lyric_w,
            30.0,
            active_brush,
            shadow_brush,
        )?;
        if !line2.is_empty() {
            let mut c2 = state.theme.text_inactive;
            c2.a *= 0.85;
            let b2 = self.d2d_context.CreateSolidColorBrush(&c2, None)?;
            self.draw_shadowed_text(
                line2,
                &self.fmt_lyric_inactive,
                lyric_x,
                lyric_mid + 12.0,
                lyric_w,
                24.0,
                &b2,
                shadow_brush,
            )?;
        }

        // Kontrol bawah ringkas: SeekBar + Prev / Play / Next + Volume
        let bar_y = (h - 46.0).max(84.0);
        let bar_w = (w - pad * 2.0).max(40.0);
        let seek_hit = D2D_RECT_F {
            left: pad,
            top: bar_y - 5.0,
            right: pad + bar_w,
            bottom: bar_y + 8.0,
        };
        self.hit_zones.push((seek_hit, HitAction::SeekBar(seek_hit)));
        let track_r = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: pad,
                top: bar_y,
                right: pad + bar_w,
                bottom: bar_y + 3.0,
            },
            radiusX: 1.5,
            radiusY: 1.5,
        };
        self.d2d_context.FillRoundedRectangle(&track_r, track_brush);
        let progress = if state.duration_ms > 0 {
            (state.position_ms as f32 / state.duration_ms as f32).clamp(0.0, 1.0)
        } else {
            0.0
        };
        if progress > 0.0 {
            let fill_x = pad + (bar_w * progress).max(4.0);
            let fill_r = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: pad,
                    top: bar_y,
                    right: fill_x,
                    bottom: bar_y + 3.0,
                },
                radiusX: 1.5,
                radiusY: 1.5,
            };
            self.d2d_context.FillRoundedRectangle(&fill_r, accent_brush);
            if is_hovered(seek_hit, state.hover_pos) {
                let knob = D2D1_ELLIPSE {
                    point: Vector2 {
                        x: fill_x,
                        y: bar_y + 1.5,
                    },
                    radiusX: 4.5,
                    radiusY: 4.5,
                };
                self.d2d_context.FillEllipse(&knob, active_brush);
            }
        }

        let ctrl_top = bar_y + 8.0;
        let ctrl_bot = ctrl_top + 28.0;
        let card_border_brush = self.make_card_border_brush(&state.theme)?;
        let accent_fg_brush = self
            .d2d_context
            .CreateSolidColorBrush(&state.theme.accent_fg, None)?;
        let deck_rr = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: pad,
                top: ctrl_top - 1.0,
                right: w - pad,
                bottom: ctrl_bot + 1.0,
            },
            radiusX: 10.0,
            radiusY: 10.0,
        };
        self.d2d_context.FillRoundedRectangle(&deck_rr, elevated_brush);
        self.d2d_context
            .DrawRoundedRectangle(&deck_rr, &card_border_brush, 1.0, None);

        let prev_r = D2D_RECT_F {
            left: pad + 6.0,
            top: ctrl_top + 2.0,
            right: pad + 34.0,
            bottom: ctrl_bot - 2.0,
        };
        self.draw_pill_bg(
            prev_r,
            if is_hovered(prev_r, state.hover_pos) {
                &hover_brush
            } else {
                badge_brush
            },
            HitAction::PrevTrack,
        );
        self.draw_skip_icon(prev_r, false, active_brush);

        let play_r = D2D_RECT_F {
            left: prev_r.right + 6.0,
            top: ctrl_top,
            right: prev_r.right + 36.0,
            bottom: ctrl_bot,
        };
        let play_e = D2D1_ELLIPSE {
            point: Vector2 {
                x: (play_r.left + play_r.right) * 0.5,
                y: (play_r.top + play_r.bottom) * 0.5,
            },
            radiusX: 13.5,
            radiusY: 13.5,
        };
        self.d2d_context.FillEllipse(&play_e, accent_brush);
        self.hit_zones.push((play_r, HitAction::TogglePlayPause));
        self.draw_play_pause_icon(play_r, state.is_playing, &accent_fg_brush);

        let next_r = D2D_RECT_F {
            left: play_r.right + 6.0,
            top: ctrl_top + 2.0,
            right: play_r.right + 34.0,
            bottom: ctrl_bot - 2.0,
        };
        self.draw_pill_bg(
            next_r,
            if is_hovered(next_r, state.hover_pos) {
                &hover_brush
            } else {
                badge_brush
            },
            HitAction::NextTrack,
        );
        self.draw_skip_icon(next_r, true, active_brush);

        // Waktu (opsional jika lebar cukup) + Ikon speaker klik-untuk-bisu + Volume slider
        let vol_right = w - pad - 10.0;
        let vol_w = (w * 0.24).clamp(62.0, 96.0);
        let vol_left = (vol_right - vol_w).max(next_r.right + 28.0);
        let spk_x = vol_left - 16.0;
        let spk_y = (ctrl_top + ctrl_bot) * 0.5;
        let spk_hit = D2D_RECT_F {
            left: spk_x - 10.0,
            top: ctrl_top + 2.0,
            right: spk_x + 10.0,
            bottom: ctrl_bot - 2.0,
        };
        if is_hovered(spk_hit, state.hover_pos) {
            let spk_rr = D2D1_ROUNDED_RECT {
                rect: spk_hit,
                radiusX: 5.0,
                radiusY: 5.0,
            };
            self.d2d_context.FillRoundedRectangle(&spk_rr, &hover_brush);
        }
        self.hit_zones.push((spk_hit, HitAction::ToggleMute));
        self.draw_speaker_icon(
            spk_x,
            spk_y,
            state.is_muted,
            if state.is_muted { accent_brush } else { muted_brush },
        );

        let vol_hit = D2D_RECT_F {
            left: vol_left,
            top: ctrl_top + 4.0,
            right: vol_right,
            bottom: ctrl_bot - 4.0,
        };
        self.hit_zones.push((vol_hit, HitAction::VolumeBar(vol_hit)));
        let v_track = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: vol_left,
                top: spk_y - 2.0,
                right: vol_right,
                bottom: spk_y + 2.0,
            },
            radiusX: 2.0,
            radiusY: 2.0,
        };
        self.d2d_context.FillRoundedRectangle(&v_track, track_brush);
        let vw = ((vol_right - vol_left) * state.volume.clamp(0.0, 1.0)).max(3.0);
        let v_fill = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: vol_left,
                top: spk_y - 2.0,
                right: vol_left + vw,
                bottom: spk_y + 2.0,
            },
            radiusX: 2.0,
            radiusY: 2.0,
        };
        self.d2d_context.FillRoundedRectangle(
            &v_fill,
            if state.is_muted { muted_brush } else { accent_brush },
        );
        if is_hovered(vol_hit, state.hover_pos) {
            let knob = D2D1_ELLIPSE {
                point: Vector2 {
                    x: vol_left + vw,
                    y: spk_y,
                },
                radiusX: 4.5,
                radiusY: 4.5,
            };
            self.d2d_context.FillEllipse(&knob, active_brush);
        }

        if spk_x - next_r.right >= 56.0 {
            self.draw_shadowed_text(
                &format_ms(state.position_ms),
                &self.fmt_sub_right,
                next_r.right + 6.0,
                ctrl_top + 5.0,
                spk_x - next_r.right - 14.0,
                18.0,
                muted_brush,
                shadow_brush,
            )?;
        }

        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn render_top_nav(
        &mut self,
        w: f32,
        inset: f32,
        radius: f32,
        state: &RenderState<'_>,
        active_brush: &ID2D1SolidColorBrush,
        muted_brush: &ID2D1SolidColorBrush,
        shadow_brush: &ID2D1SolidColorBrush,
        accent_brush: &ID2D1SolidColorBrush,
        badge_brush: &ID2D1SolidColorBrush,
    ) -> Result<()> {
        let top_bar_h = 30.0;
        let top_bar_brush = self
            .d2d_context
            .CreateSolidColorBrush(&state.theme.player_bar_bg, None)?;
        self.fill_top_rounded_strip(
            inset,
            inset,
            (w - inset).max(inset + 4.0),
            top_bar_h,
            radius,
            &top_bar_brush,
        );

        let top_sep_brush = self
            .d2d_context
            .CreateSolidColorBrush(&state.theme.border, None)?;
        self.d2d_context.DrawLine(
            Vector2 { x: inset + 1.0, y: top_bar_h },
            Vector2 { x: (w - inset - 1.0).max(inset + 4.0), y: top_bar_h },
            &top_sep_brush,
            0.8,
            None,
        );

        let header_title = match state.current_track {
            Some(t) if !t.artist.trim().is_empty() => format!("{} - {}", t.title, t.artist),
            Some(t) => t.title.clone(),
            None => "OnePlay".to_string(),
        };
        let title_area_w = (w - 92.0).max(80.0);
        let title_alpha_c = D2D1_COLOR_F {
            a: (state.theme.text_active.a * 0.90).clamp(0.0, 1.0),
            ..state.theme.text_active
        };
        let title_brush = self
            .d2d_context
            .CreateSolidColorBrush(&title_alpha_c, None)?;
        self.draw_shadowed_text(
            &header_title,
            &self.fmt_small_center,
            46.0,
            4.5,
            title_area_w,
            21.0,
            &title_brush,
            shadow_brush,
        )?;

        let accent_fg_brush = self
            .d2d_context
            .CreateSolidColorBrush(&state.theme.accent_fg, None)?;
        let hover_brush = self.make_hover_brush(&state.theme)?;

        // Tombol tutup ke tray di kanan atas title bar (selalu hadir, minimalis)
        let hide_rect = D2D_RECT_F {
            left: (w - 34.0).max(8.0),
            top: 4.0,
            right: (w - 8.0).max(16.0),
            bottom: 26.0,
        };
        let hide_hovered = is_hovered(hide_rect, state.hover_pos);
        if hide_hovered {
            let danger_b = self
                .d2d_context
                .CreateSolidColorBrush(&state.theme.danger, None)?;
            let rr = D2D1_ROUNDED_RECT {
                rect: hide_rect,
                radiusX: 5.0,
                radiusY: 5.0,
            };
            self.d2d_context.FillRoundedRectangle(&rr, &danger_b);
        }
        self.hit_zones.push((hide_rect, HitAction::HideToTray));
        let close_fg = if hide_hovered {
            &accent_fg_brush
        } else {
            muted_brush
        };
        let hx = (hide_rect.left + hide_rect.right) * 0.5;
        let hy = (hide_rect.top + hide_rect.bottom) * 0.5;
        self.d2d_context.DrawLine(
            Vector2 { x: hx - 3.8, y: hy - 3.8 },
            Vector2 { x: hx + 3.8, y: hy + 3.8 },
            close_fg,
            1.4,
            None,
        );
        self.d2d_context.DrawLine(
            Vector2 { x: hx + 3.8, y: hy - 3.8 },
            Vector2 { x: hx - 3.8, y: hy + 3.8 },
            close_fg,
            1.4,
            None,
        );

        let show_tab_row = state.nav_menu_open || state.view != ActiveView::Lyrics;
        if !show_tab_row {
            // Kontrol panggung minimalis: chevron mini mode di kiri, tombol '...' di kanan
            let mini_r = D2D_RECT_F {
                left: 16.0,
                top: 38.0,
                right: 44.0,
                bottom: 66.0,
            };
            if is_hovered(mini_r, state.hover_pos) {
                let rr = D2D1_ROUNDED_RECT {
                    rect: mini_r,
                    radiusX: 7.0,
                    radiusY: 7.0,
                };
                self.d2d_context.FillRoundedRectangle(&rr, &hover_brush);
            }
            self.hit_zones.push((mini_r, HitAction::ToggleCompact));
            self.draw_chevron_down_icon(
                mini_r,
                if is_hovered(mini_r, state.hover_pos) {
                    active_brush
                } else {
                    muted_brush
                },
            );

            let menu_r = D2D_RECT_F {
                left: (w - 46.0).max(52.0),
                top: 38.0,
                right: (w - 16.0).max(82.0),
                bottom: 68.0,
            };
            let menu_cx = (menu_r.left + menu_r.right) * 0.5;
            let menu_cy = (menu_r.top + menu_r.bottom) * 0.5;
            let menu_circle = D2D1_ELLIPSE {
                point: Vector2 { x: menu_cx, y: menu_cy },
                radiusX: 14.0,
                radiusY: 14.0,
            };
            let menu_bg_c = if is_hovered(menu_r, state.hover_pos) {
                state.theme.surface_hover
            } else {
                state.theme.badge_bg
            };
            let menu_bg_b = self.d2d_context.CreateSolidColorBrush(&menu_bg_c, None)?;
            self.d2d_context.FillEllipse(&menu_circle, &menu_bg_b);
            let card_border_brush = self.make_card_border_brush(&state.theme)?;
            self.d2d_context
                .DrawEllipse(&menu_circle, &card_border_brush, 0.9, None);
            self.hit_zones.push((menu_r, HitAction::ToggleNavMenu));
            self.draw_dots_icon(menu_r, false, active_brush);
            return Ok(());
        }

        // Bar tab penuh saat menu dibuka atau saat berada di Cari / Lokal / Antrean / Atur
        let y = 37.0;
        let btn_h = 26.0;
        let card_border_brush = self.make_card_border_brush(&state.theme)?;
        let elevated_brush = self
            .d2d_context
            .CreateSolidColorBrush(&state.theme.surface_elevated, None)?;

        let mut x = 16.0;
        if w >= 420.0 {
            let emblem_rr = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: x,
                    top: y,
                    right: x + 26.0,
                    bottom: y + btn_h,
                },
                radiusX: 6.0,
                radiusY: 6.0,
            };
            self.d2d_context.FillRoundedRectangle(&emblem_rr, badge_brush);
            self.d2d_context
                .DrawRoundedRectangle(&emblem_rr, &card_border_brush, 1.0, None);
            self.draw_cat_brand_mark(x + 13.0, y + 13.0, 14.0, accent_brush);
            x += 32.0;

            if w >= 580.0 {
                self.draw_shadowed_text(
                    "OnePlay",
                    &self.fmt_title,
                    x,
                    y + 3.0,
                    64.0,
                    20.0,
                    active_brush,
                    shadow_brush,
                )?;
                x += 68.0;
            }
        }

        let tabs = [
            ("Lirik", ActiveView::Lyrics, 46.0),
            ("Cari", ActiveView::Search, 44.0),
            ("Lokal", ActiveView::Local, 48.0),
            ("Antrean", ActiveView::Queue, 60.0),
            ("Atur", ActiveView::Settings, 44.0),
        ];

        let max_right = w - 108.0;
        let mut visible_tabs: Vec<(&str, ActiveView, f32)> = Vec::with_capacity(5);
        let mut cur_x = x + 3.0;
        for (label, view, bw) in tabs {
            if cur_x + bw + 3.0 > max_right {
                break;
            }
            visible_tabs.push((label, view, bw));
            cur_x += bw + 4.0;
        }

        if !visible_tabs.is_empty() {
            let cap_right = cur_x - 1.0;
            let cap_r = if state.theme.is_liquid_glass { 11.0 } else { 8.0 };
            let cap_rr = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: x,
                    top: y - 1.0,
                    right: cap_right,
                    bottom: y + btn_h + 1.0,
                },
                radiusX: cap_r,
                radiusY: cap_r,
            };
            if state.theme.is_liquid_glass {
                self.draw_liquid_glass_panel(&cap_rr, &elevated_brush, &state.theme, 1.0)?;
            } else {
                self.d2d_context
                    .FillRoundedRectangle(&cap_rr, &elevated_brush);
                self.d2d_context
                    .DrawRoundedRectangle(&cap_rr, &card_border_brush, 1.0, None);
            }

            let mut tx = x + 3.0;
            for (label, view, bw) in visible_tabs {
                let rect = D2D_RECT_F {
                    left: tx,
                    top: y + 1.5,
                    right: tx + bw,
                    bottom: y + btn_h - 1.5,
                };
                let is_active = state.view == view;
                let hovered = is_hovered(rect, state.hover_pos);
                let tab_r = if state.theme.is_liquid_glass { 8.0 } else { 6.0 };
                let rr = D2D1_ROUNDED_RECT {
                    rect,
                    radiusX: tab_r,
                    radiusY: tab_r,
                };
                if is_active {
                    self.d2d_context.FillRoundedRectangle(&rr, accent_brush);
                    if state.theme.is_liquid_glass {
                        let sheen = self.make_three_stop_gradient(
                            Vector2 { x: rect.left, y: rect.top },
                            Vector2 { x: rect.left, y: rect.bottom },
                            D2D1_COLOR_F { r: 1.0, g: 1.0, b: 1.0, a: 0.24 },
                            D2D1_COLOR_F { r: 1.0, g: 1.0, b: 1.0, a: 0.04 },
                            D2D1_COLOR_F { r: 1.0, g: 1.0, b: 1.0, a: 0.0 },
                        )?;
                        self.d2d_context.FillRoundedRectangle(&rr, &sheen);
                    }
                    if state.keyboard_focus_nav {
                        let focus_rr = D2D1_ROUNDED_RECT {
                            rect: D2D_RECT_F {
                                left: rect.left - 2.0,
                                top: rect.top - 2.0,
                                right: rect.right + 2.0,
                                bottom: rect.bottom + 2.0,
                            },
                            radiusX: 7.5,
                            radiusY: 7.5,
                        };
                        self.d2d_context
                            .DrawRoundedRectangle(&focus_rr, active_brush, 1.6, None);
                    }
                } else if hovered {
                    self.d2d_context.FillRoundedRectangle(&rr, &hover_brush);
                }
                self.draw_shadowed_text(
                    label,
                    &self.fmt_small_center,
                    rect.left + 2.0,
                    rect.top,
                    (rect.right - rect.left - 4.0).max(8.0),
                    (rect.bottom - rect.top).max(12.0),
                    if is_active {
                        &accent_fg_brush
                    } else if hovered {
                        active_brush
                    } else {
                        muted_brush
                    },
                    shadow_brush,
                )?;
                self.hit_zones.push((rect, HitAction::SwitchView(view)));
                tx += bw + 4.0;
            }
        }

        // Kontrol kanan tab row: Mode Ringkas, Maximize/Restore, & Tutup Menu ('...') saat di Lirik
        let mut right_edge = w - 16.0;
        if state.view == ActiveView::Lyrics {
            let toggle_r = D2D_RECT_F {
                left: right_edge - 26.0,
                top: y,
                right: right_edge,
                bottom: y + btn_h,
            };
            self.draw_pill_bg(toggle_r, accent_brush, HitAction::ToggleNavMenu);
            self.draw_dots_icon(toggle_r, false, &accent_fg_brush);
            right_edge -= 30.0;
        }

        let max_rect = D2D_RECT_F {
            left: right_edge - 26.0,
            top: y,
            right: right_edge,
            bottom: y + btn_h,
        };
        self.draw_pill_bg(
            max_rect,
            if is_hovered(max_rect, state.hover_pos) {
                &hover_brush
            } else {
                badge_brush
            },
            HitAction::ToggleMaximize,
        );
        self.draw_maximize_icon(max_rect, state.is_maximized, muted_brush);
        right_edge -= 30.0;

        let compact_rect = D2D_RECT_F {
            left: right_edge - 26.0,
            top: y,
            right: right_edge,
            bottom: y + btn_h,
        };
        self.draw_pill_bg(
            compact_rect,
            if is_hovered(compact_rect, state.hover_pos) {
                &hover_brush
            } else {
                badge_brush
            },
            HitAction::ToggleCompact,
        );
        self.draw_chevron_down_icon(compact_rect, muted_brush);

        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn render_lyrics_view(
        &mut self,
        w: f32,
        top: f32,
        bottom: f32,
        state: &RenderState<'_>,
        active_brush: &ID2D1SolidColorBrush,
        muted_brush: &ID2D1SolidColorBrush,
        shadow_brush: &ID2D1SolidColorBrush,
        accent_brush: &ID2D1SolidColorBrush,
        badge_brush: &ID2D1SolidColorBrush,
    ) -> Result<()> {
        let wide_studio = w >= 620.0 && (bottom - top) >= 220.0;
        if wide_studio {
            self.render_lyrics_studio(
                w,
                top,
                bottom,
                state,
                active_brush,
                muted_brush,
                shadow_brush,
                accent_brush,
                badge_brush,
            )
        } else {
            self.render_lyrics_compact_card(
                w,
                top,
                bottom,
                state,
                active_brush,
                muted_brush,
                shadow_brush,
                accent_brush,
                badge_brush,
            )
        }
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn render_lyrics_studio(
        &mut self,
        w: f32,
        top: f32,
        bottom: f32,
        state: &RenderState<'_>,
        active_brush: &ID2D1SolidColorBrush,
        muted_brush: &ID2D1SolidColorBrush,
        shadow_brush: &ID2D1SolidColorBrush,
        accent_brush: &ID2D1SolidColorBrush,
        badge_brush: &ID2D1SolidColorBrush,
    ) -> Result<()> {
        let view_h = (bottom - top).max(200.0);
        let cover_size = ((w * 0.31).min(view_h * 0.56)).clamp(150.0, 290.0);
        let cover_x = (w * 0.055).clamp(28.0, 74.0);
        let cover_top = top + ((view_h - (cover_size + 78.0)) * 0.44).max(16.0);
        let cover_rect = D2D_RECT_F {
            left: cover_x,
            top: cover_top,
            right: cover_x + cover_size,
            bottom: cover_top + cover_size,
        };

        // Bayangan lembut di belakang cover tanpa piringan vinyl
        let shadow_fill = self.d2d_context.CreateSolidColorBrush(
            &D2D1_COLOR_F {
                r: 0.0,
                g: 0.0,
                b: 0.0,
                a: if state.theme.player_bar_is_dark { 0.34 } else { 0.14 },
            },
            None,
        )?;
        let shadow_rr = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: cover_rect.left - 2.0,
                top: cover_rect.top + 5.0,
                right: cover_rect.right + 2.0,
                bottom: cover_rect.bottom + 9.0,
            },
            radiusX: 12.0,
            radiusY: 12.0,
        };
        self.d2d_context
            .FillRoundedRectangle(&shadow_rr, &shadow_fill);
        self.draw_vinyl_cover(
            cover_rect,
            10.0,
            0.0,
            false,
            state,
            accent_brush,
            badge_brush,
        )?;

        let title = state
            .current_track
            .map(|t| t.title.as_str())
            .unwrap_or("Belum ada lagu diputar");
        let artist = if !state.status_line.is_empty() {
            state.status_line
        } else {
            state
                .current_track
                .map(|t| t.artist.as_str())
                .unwrap_or("Pilih lagu dari Cari atau Lokal")
        };

        let lyrics_left = (cover_rect.right + (w * 0.065).clamp(38.0, 84.0)).max(w * 0.44);
        let meta_w = (lyrics_left - cover_x - 20.0).max(cover_size);
        let title_y = cover_rect.bottom + 16.0;
        let title_h = if title.len() > 24 { 46.0 } else { 26.0 };
        self.draw_shadowed_text(
            title,
            &self.fmt_title_left_lg,
            cover_x,
            title_y,
            meta_w,
            title_h,
            active_brush,
            shadow_brush,
        )?;
        let artist_y = title_y + title_h + 2.0;
        self.draw_shadowed_text(
            artist,
            &self.fmt_sub,
            cover_x,
            artist_y,
            meta_w,
            20.0,
            muted_brush,
            shadow_brush,
        )?;

        // Kontrol sinkronisasi & kecepatan ringkas di bawah info lagu
        let off_y = artist_y + 24.0;
        if off_y + 20.0 <= bottom - 6.0 {
            self.draw_offset_controls(
                cover_x,
                off_y,
                state,
                muted_brush,
                shadow_brush,
                badge_brush,
            )?;
            let mut next_x = cover_x + 154.0;
            let accent_fg_brush = self
                .d2d_context
                .CreateSolidColorBrush(&state.theme.accent_fg, None)?;
            let rate_lbl = format_rate(state.playback_rate);
            let rate_active = (state.playback_rate - 1.0).abs() > 0.02;
            if next_x + 44.0 <= cover_x + meta_w {
                self.draw_pill_button(
                    D2D_RECT_F {
                        left: next_x,
                        top: off_y,
                        right: next_x + 44.0,
                        bottom: off_y + 20.0,
                    },
                    &rate_lbl,
                    if rate_active { accent_brush } else { badge_brush },
                    if rate_active { &accent_fg_brush } else { muted_brush },
                    shadow_brush,
                    HitAction::CyclePlaybackRate,
                )?;
                next_x += 50.0;
            }
            if let Some(secs) = state.sleep_remaining_secs {
                if next_x + 74.0 <= cover_x + meta_w {
                    let sleep_lbl = format!("Tidur {}:{:02} ×", secs / 60, secs % 60);
                    self.draw_pill_button(
                        D2D_RECT_F {
                            left: next_x,
                            top: off_y,
                            right: next_x + 86.0,
                            bottom: off_y + 20.0,
                        },
                        &sleep_lbl,
                        accent_brush,
                        &accent_fg_brush,
                        shadow_brush,
                        HitAction::CancelSleepTimer,
                    )?;
                }
            }
        }

        let lyrics_right = (w - 28.0).max(lyrics_left + 120.0);
        let has_lyrics_or_track =
            state.current_track.is_some() || !matches!(state.lyrics, LyricsContent::NotFound);
        let note_headroom = if has_lyrics_or_track && view_h >= 270.0 {
            let note_y = top + (view_h * 0.14).clamp(24.0, 58.0);
            self.draw_note_icon(lyrics_left + 16.0, note_y, 16.0, active_brush);
            (view_h * 0.21).clamp(48.0, 88.0)
        } else {
            10.0
        };

        self.render_lyric_lines(
            lyrics_left,
            lyrics_right,
            top + note_headroom,
            bottom - 10.0,
            true,
            state,
            active_brush,
            muted_brush,
            shadow_brush,
        )
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn render_lyrics_compact_card(
        &mut self,
        w: f32,
        top: f32,
        bottom: f32,
        state: &RenderState<'_>,
        active_brush: &ID2D1SolidColorBrush,
        muted_brush: &ID2D1SolidColorBrush,
        shadow_brush: &ID2D1SolidColorBrush,
        accent_brush: &ID2D1SolidColorBrush,
        badge_brush: &ID2D1SolidColorBrush,
    ) -> Result<()> {
        let pad = 16.0;
        let elevated_brush = self
            .d2d_context
            .CreateSolidColorBrush(&state.theme.surface_elevated, None)?;
        let card_border_brush = self.make_card_border_brush(&state.theme)?;

        let hero_rr = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: pad,
                top: top + 2.0,
                right: w - pad,
                bottom: top + 76.0,
            },
            radiusX: 10.0,
            radiusY: 10.0,
        };
        self.d2d_context
            .FillRoundedRectangle(&hero_rr, &elevated_brush);
        self.d2d_context
            .DrawRoundedRectangle(&hero_rr, &card_border_brush, 1.0, None);

        let cover_size = 54.0;
        let cover_rect = D2D_RECT_F {
            left: pad + 10.0,
            top: top + 12.0,
            right: pad + 10.0 + cover_size,
            bottom: top + 12.0 + cover_size,
        };
        self.draw_vinyl_cover(cover_rect, 8.0, 0.0, false, state, accent_brush, badge_brush)?;

        let title = state
            .current_track
            .map(|t| t.title.as_str())
            .unwrap_or("Belum ada lagu diputar");
        let subtitle = if !state.status_line.is_empty() {
            state.status_line
        } else {
            state
                .current_track
                .map(|t| t.artist.as_str())
                .unwrap_or("Klik tab 'Cari' atau 'Lokal' untuk memutar")
        };

        let tx = cover_rect.right + 20.0;
        let tw = (w - tx - pad - 10.0).max(50.0);
        self.draw_shadowed_text(
            title,
            &self.fmt_title,
            tx,
            top + 15.0,
            tw,
            22.0,
            active_brush,
            shadow_brush,
        )?;
        if state.current_track.is_some() {
            self.draw_eq_bars(
                tx,
                top + 47.0,
                state.is_playing,
                state.position_ms,
                accent_brush,
            );
            self.draw_shadowed_text(
                subtitle,
                &self.fmt_sub,
                tx + 20.0,
                top + 38.0,
                (tw - 20.0).max(40.0),
                18.0,
                muted_brush,
                shadow_brush,
            )?;
        } else {
            self.draw_shadowed_text(
                subtitle,
                &self.fmt_sub,
                tx,
                top + 38.0,
                tw,
                18.0,
                muted_brush,
                shadow_brush,
            )?;
        }

        let off_y = top + 82.0;
        let accent_fg_brush = self
            .d2d_context
            .CreateSolidColorBrush(&state.theme.accent_fg, None)?;
        self.draw_offset_controls(pad, off_y, state, muted_brush, shadow_brush, badge_brush)?;
        let mut strip_right = pad + 150.0;
        if state.current_track.is_some() {
            let fav_r = D2D_RECT_F {
                left: pad + 154.0,
                top: off_y,
                right: pad + 216.0,
                bottom: off_y + 20.0,
            };
            self.draw_pill_button(
                fav_r,
                "♥ Simpan",
                badge_brush,
                accent_brush,
                shadow_brush,
                HitAction::SaveCurrentTrackFavorite,
            )?;
            strip_right = fav_r.right + 6.0;
        }

        if strip_right + 46.0 <= w - pad {
            let rate_lbl = format_rate(state.playback_rate);
            let rate_active = (state.playback_rate - 1.0).abs() > 0.02;
            let rate_r = D2D_RECT_F {
                left: strip_right,
                top: off_y,
                right: strip_right + 44.0,
                bottom: off_y + 20.0,
            };
            self.draw_pill_button(
                rate_r,
                &rate_lbl,
                if rate_active { accent_brush } else { badge_brush },
                if rate_active { &accent_fg_brush } else { muted_brush },
                shadow_brush,
                HitAction::CyclePlaybackRate,
            )?;
            strip_right = rate_r.right + 6.0;
        }

        if state.click_through {
            self.draw_shadowed_text(
                "Click-Through (Ctrl+Alt+T)",
                &self.fmt_sub_right,
                w - 190.0,
                off_y + 1.0,
                172.0,
                18.0,
                accent_brush,
                shadow_brush,
            )?;
        } else if let Some(secs) = state.sleep_remaining_secs {
            let sleep_lbl = format!("Tidur {}:{:02} ×", secs / 60, secs % 60);
            let sl_rect = D2D_RECT_F {
                left: (w - pad - 96.0).max(strip_right),
                top: off_y,
                right: w - pad,
                bottom: off_y + 20.0,
            };
            if sl_rect.right - sl_rect.left >= 76.0 {
                self.draw_pill_button(
                    sl_rect,
                    &sleep_lbl,
                    accent_brush,
                    &accent_fg_brush,
                    shadow_brush,
                    HitAction::CancelSleepTimer,
                )?;
            }
        } else if let Some(track) = state.current_track {
            let badge_txt = if track.is_local() { "Lokal" } else { "YTM" };
            let src_rect = D2D_RECT_F {
                left: w - pad - 48.0,
                top: off_y,
                right: w - pad,
                bottom: off_y + 20.0,
            };
            if src_rect.left >= strip_right {
                let src_rr = D2D1_ROUNDED_RECT {
                    rect: src_rect,
                    radiusX: 6.0,
                    radiusY: 6.0,
                };
                self.d2d_context.FillRoundedRectangle(&src_rr, badge_brush);
                self.draw_shadowed_text(
                    badge_txt,
                    &self.fmt_small_center,
                    src_rect.left + 2.0,
                    src_rect.top,
                    (src_rect.right - src_rect.left - 4.0).max(20.0),
                    20.0,
                    muted_brush,
                    shadow_brush,
                )?;
            }
        }

        let lyrics_top = off_y + 28.0;
        let lyrics_bottom = bottom - 4.0;
        if lyrics_bottom > lyrics_top + 20.0 {
            self.render_lyric_lines(
                pad,
                w - pad,
                lyrics_top,
                lyrics_bottom,
                false,
                state,
                active_brush,
                muted_brush,
                shadow_brush,
            )?;
        }
        Ok(())
    }

    unsafe fn draw_offset_controls(
        &mut self,
        x: f32,
        y: f32,
        state: &RenderState<'_>,
        muted_brush: &ID2D1SolidColorBrush,
        shadow_brush: &ID2D1SolidColorBrush,
        badge_brush: &ID2D1SolidColorBrush,
    ) -> Result<()> {
        let off_label = if state.lyric_offset_ms == 0 {
            "Offset 0ms".to_string()
        } else {
            format!("Offset {:+}ms", state.lyric_offset_ms)
        };
        self.draw_pill_button(
            D2D_RECT_F {
                left: x,
                top: y,
                right: x + 28.0,
                bottom: y + 20.0,
            },
            "-",
            badge_brush,
            muted_brush,
            shadow_brush,
            HitAction::AdjustOffset(-100),
        )?;
        self.draw_pill_button(
            D2D_RECT_F {
                left: x + 32.0,
                top: y,
                right: x + 116.0,
                bottom: y + 20.0,
            },
            &off_label,
            badge_brush,
            muted_brush,
            shadow_brush,
            HitAction::ResetOffset,
        )?;
        self.draw_pill_button(
            D2D_RECT_F {
                left: x + 120.0,
                top: y,
                right: x + 148.0,
                bottom: y + 20.0,
            },
            "+",
            badge_brush,
            muted_brush,
            shadow_brush,
            HitAction::AdjustOffset(100),
        )?;
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn render_lyric_lines(
        &mut self,
        left: f32,
        right: f32,
        top: f32,
        bottom: f32,
        large: bool,
        state: &RenderState<'_>,
        active_brush: &ID2D1SolidColorBrush,
        muted_brush: &ID2D1SolidColorBrush,
        shadow_brush: &ID2D1SolidColorBrush,
    ) -> Result<()> {
        let clip_rect = D2D_RECT_F {
            left,
            top,
            right,
            bottom,
        };
        let lw = (right - left).max(80.0);
        self.d2d_context
            .PushAxisAlignedClip(&clip_rect, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);

        match state.lyrics {
            LyricsContent::Synced { lines, .. } if !lines.is_empty() => {
                let line_step = if large { 64.0 } else { 44.0 };
                let row_h = if large { 58.0 } else { 42.0 };
                let anchor_y = if large {
                    top + ((bottom - top) * 0.20).clamp(18.0, 96.0)
                } else {
                    (top + bottom) * 0.5 - row_h * 0.5
                };
                let active_idx = state.active_lyric_idx;
                let fmt_active = if large {
                    self.fmt_lyric_active_left.clone()
                } else {
                    self.fmt_lyric_active.clone()
                };
                let fmt_inactive = if large {
                    self.fmt_lyric_inactive_left.clone()
                } else {
                    self.fmt_lyric_inactive.clone()
                };
                let hover_brush = self.make_hover_brush(&state.theme)?;

                for (i, line) in lines.iter().enumerate() {
                    let dy = (i as f32 - state.lyric_scroll_offset) * line_step;
                    let y = anchor_y + dy;
                    if y < top - 64.0 || y > bottom + 14.0 {
                        continue;
                    }

                    let line_rect = D2D_RECT_F {
                        left: left + (if large { 0.0 } else { 4.0 }),
                        top: y - 4.0,
                        right: right - 4.0,
                        bottom: y + row_h + 2.0,
                    };
                    if line_rect.bottom > top && line_rect.top < bottom {
                        self.hit_zones.push((line_rect, HitAction::SeekToMs(line.time_ms)));
                    }

                    let is_active = active_idx == Some(i);
                    let line_hovered = is_hovered(line_rect, state.hover_pos);
                    let dist = (i as f32 - state.lyric_scroll_offset).abs();
                    let base_alpha = if is_active {
                        0.66 + 0.34 * state.lyric_highlight_blend
                    } else if line_hovered {
                        0.92
                    } else if large {
                        if dist <= 1.25 {
                            0.46
                        } else {
                            (0.46 - (dist - 1.0) * 0.11).clamp(0.14, 0.42)
                        }
                    } else {
                        (0.84 - dist * 0.12).clamp(0.32, 0.78)
                    };

                    if line_hovered && !is_active {
                        let hover_rr = D2D1_ROUNDED_RECT {
                            rect: line_rect,
                            radiusX: 8.0,
                            radiusY: 8.0,
                        };
                        self.d2d_context.FillRoundedRectangle(&hover_rr, &hover_brush);
                    } else if !large && is_active {
                        let pill_rr = D2D1_ROUNDED_RECT {
                            rect: line_rect,
                            radiusX: 10.0,
                            radiusY: 10.0,
                        };
                        let tint_c = D2D1_COLOR_F {
                            a: state.theme.accent_tint.a * state.lyric_highlight_blend,
                            ..state.theme.accent_tint
                        };
                        let tint_b = self.d2d_context.CreateSolidColorBrush(&tint_c, None)?;
                        self.d2d_context.FillRoundedRectangle(&pill_rr, &tint_b);
                    }

                    let mut c = if is_active || line_hovered {
                        state.theme.text_active
                    } else if large {
                        state.theme.text_active
                    } else {
                        state.theme.text_inactive
                    };
                    c.a = (c.a * base_alpha).clamp(0.0, 1.0);
                    let brush = self.d2d_context.CreateSolidColorBrush(&c, None)?;
                    let pad_x = if large { 10.0 } else { 12.0 };
                    self.draw_shadowed_text(
                        &line.text,
                        if is_active { &fmt_active } else { &fmt_inactive },
                        left + pad_x,
                        y,
                        (lw - pad_x * 2.0).max(60.0),
                        row_h,
                        &brush,
                        shadow_brush,
                    )?;
                }
            }
            LyricsContent::Plain(lines) if !lines.is_empty() => {
                let line_step = if large { 36.0 } else { 30.0 };
                let fmt = if large {
                    &self.fmt_lyric_inactive_left
                } else {
                    &self.fmt_lyric_inactive
                };
                for (i, line) in lines.iter().enumerate() {
                    let y = top + 6.0 + (i as f32) * line_step - state.plain_scroll_y;
                    if y < top - 36.0 || y > bottom + 4.0 {
                        continue;
                    }
                    self.draw_shadowed_text(
                        line,
                        fmt,
                        left + if large { 10.0 } else { 0.0 },
                        y,
                        (lw - if large { 12.0 } else { 0.0 }).max(60.0),
                        line_step - 2.0,
                        active_brush,
                        shadow_brush,
                    )?;
                }
            }
            LyricsContent::Loading => {
                self.draw_shadowed_text(
                    "Mengambil lirik...",
                    if large { &self.fmt_lyric_inactive_left } else { &self.fmt_lyric_inactive },
                    left + if large { 10.0 } else { 0.0 },
                    (top + bottom) * 0.5 - 16.0,
                    lw,
                    32.0,
                    muted_brush,
                    shadow_brush,
                )?;
            }
            _ => {
                let mid_y = (top + bottom) * 0.5;
                if state.current_track.is_some() {
                    self.draw_shadowed_text(
                        "Lirik tidak tersedia untuk lagu ini",
                        if large { &self.fmt_lyric_inactive_left } else { &self.fmt_lyric_inactive },
                        left + if large { 10.0 } else { 0.0 },
                        mid_y - 20.0,
                        lw,
                        40.0,
                        muted_brush,
                        shadow_brush,
                    )?;
                } else {
                    let fmt_msg = self.fmt_lyric_inactive.clone();
                    self.draw_shadowed_text(
                        "Belum ada lagu dipilih. Mulai dari pencarian atau folder musik PC:",
                        &fmt_msg,
                        left,
                        mid_y - 44.0,
                        lw,
                        40.0,
                        muted_brush,
                        shadow_brush,
                    )?;
                    let accent_brush = self
                        .d2d_context
                        .CreateSolidColorBrush(&state.theme.accent, None)?;
                    let accent_fg_brush = self
                        .d2d_context
                        .CreateSolidColorBrush(&state.theme.accent_fg, None)?;
                    let badge_brush = self
                        .d2d_context
                        .CreateSolidColorBrush(&state.theme.badge_bg, None)?;
                    let cx = (left + right) * 0.5;
                    let btn_w = ((lw - 18.0) * 0.5).clamp(108.0, 142.0);
                    let total_w = btn_w * 2.0 + 10.0;
                    let start_x = cx - total_w * 0.5;
                    self.draw_pill_button(
                        D2D_RECT_F {
                            left: start_x,
                            top: mid_y + 4.0,
                            right: start_x + btn_w,
                            bottom: mid_y + 32.0,
                        },
                        "Cari Lagu (YTM)",
                        &accent_brush,
                        &accent_fg_brush,
                        shadow_brush,
                        HitAction::SwitchView(ActiveView::Search),
                    )?;
                    self.draw_pill_button(
                        D2D_RECT_F {
                            left: start_x + btn_w + 10.0,
                            top: mid_y + 4.0,
                            right: start_x + btn_w * 2.0 + 10.0,
                            bottom: mid_y + 32.0,
                        },
                        "Buka Musik Lokal",
                        &badge_brush,
                        active_brush,
                        shadow_brush,
                        HitAction::OpenLocalFromEmpty,
                    )?;
                }
            }
        }

        self.d2d_context.PopAxisAlignedClip();
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn render_search_view(
        &mut self,
        w: f32,
        top: f32,
        bottom: f32,
        state: &RenderState<'_>,
        active_brush: &ID2D1SolidColorBrush,
        muted_brush: &ID2D1SolidColorBrush,
        shadow_brush: &ID2D1SolidColorBrush,
        accent_brush: &ID2D1SolidColorBrush,
        elevated_brush: &ID2D1SolidColorBrush,
        badge_brush: &ID2D1SolidColorBrush,
    ) -> Result<()> {
        let pad = 16.0;
        let box_h = 34.0;
        let is_yt_playlist_url = matches!(
            crate::ytmusic::parse_search_input(state.search_query),
            crate::ytmusic::ParsedQuery::PlaylistBrowseId(_)
        );
        let is_sp_url = crate::spotify::parse_spotify_input(state.search_query).is_some();
        let has_save_url = is_yt_playlist_url || is_sp_url;
        let btn_save_w = if has_save_url { 74.0 } else { 0.0 };
        let save_gap = if has_save_url { 6.0 } else { 0.0 };
        let btn_cari_w = 50.0;
        let input_w = (w - pad * 2.0 - btn_cari_w - btn_save_w - save_gap - 6.0).max(90.0);

        let input_rect = D2D_RECT_F {
            left: pad,
            top,
            right: pad + input_w,
            bottom: top + box_h,
        };
        let card_border_brush = self.make_card_border_brush(&state.theme)?;
        let rr = D2D1_ROUNDED_RECT {
            rect: input_rect,
            radiusX: 10.0,
            radiusY: 10.0,
        };
        if state.search_focused {
            let halo_c = D2D1_COLOR_F { a: 0.16, ..state.theme.accent };
            let halo_b = self.d2d_context.CreateSolidColorBrush(&halo_c, None)?;
            let halo_rr = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: input_rect.left - 1.5,
                    top: input_rect.top - 1.5,
                    right: input_rect.right + 1.5,
                    bottom: input_rect.bottom + 1.5,
                },
                radiusX: 11.5,
                radiusY: 11.5,
            };
            self.d2d_context.DrawRoundedRectangle(&halo_rr, &halo_b, 2.0, None);
        }
        self.d2d_context.FillRoundedRectangle(&rr, elevated_brush);
        self.d2d_context.DrawRoundedRectangle(
            &rr,
            if state.search_focused {
                accent_brush
            } else {
                &card_border_brush
            },
            if state.search_focused { 1.4 } else { 1.0 },
            None,
        );
        self.hit_zones.push((input_rect, HitAction::FocusSearchBox));

        let query_display = if state.search_query.is_empty() {
            if state.search_focused {
                "Ketik lagu/playlist atau tempel link YouTube / YTM / Spotify..."
            } else {
                "Cari atau tempel link playlist YouTube / YTM / Spotify..."
            }
        } else {
            state.search_query
        };
        let display_with_cursor = if state.search_focused && !state.search_query.is_empty() {
            format!("{}|", state.search_query)
        } else {
            query_display.to_string()
        };
        self.draw_shadowed_text(
            &display_with_cursor,
            &self.fmt_sub,
            pad + 12.0,
            top + 6.0,
            (input_w - 24.0).max(40.0),
            22.0,
            if state.search_query.is_empty() {
                muted_brush
            } else {
                active_brush
            },
            shadow_brush,
        )?;

        let accent_fg_brush = self
            .d2d_context
            .CreateSolidColorBrush(&state.theme.accent_fg, None)?;
        let cari_rect = D2D_RECT_F {
            left: input_rect.right + 6.0,
            top,
            right: input_rect.right + 6.0 + btn_cari_w,
            bottom: top + box_h,
        };
        self.draw_pill_button(
            cari_rect,
            "Cari",
            accent_brush,
            &accent_fg_brush,
            shadow_brush,
            HitAction::RunSearch,
        )?;

        if has_save_url {
            let save_rect = D2D_RECT_F {
                left: cari_rect.right + 6.0,
                top,
                right: cari_rect.right + 6.0 + btn_save_w,
                bottom: top + box_h,
            };
            let lbl = if is_sp_url { "Simpan SP" } else { "Simpan YT" };
            self.draw_pill_button(
                save_rect,
                lbl,
                badge_brush,
                accent_brush,
                shadow_brush,
                HitAction::SaveSearchQueryPlaylist,
            )?;
        }

        let has_acc_bar = state.has_cookie || state.spotify_connected;
        let after_search_y = if has_acc_bar {
            let acc_y = top + box_h + 6.0;
            let mut ax = pad;
            let compact_btn = w < 360.0;
            if state.has_cookie {
                let lw = if compact_btn { 62.0 } else { 68.0 };
                let pw = if compact_btn { 72.0 } else { 80.0 };
                self.draw_pill_button(
                    D2D_RECT_F {
                        left: ax,
                        top: acc_y,
                        right: ax + lw,
                        bottom: acc_y + 24.0,
                    },
                    "YTM Liked",
                    badge_brush,
                    active_brush,
                    shadow_brush,
                    HitAction::LoadLikedSongs,
                )?;
                ax += lw + 6.0;
                self.draw_pill_button(
                    D2D_RECT_F {
                        left: ax,
                        top: acc_y,
                        right: ax + pw,
                        bottom: acc_y + 24.0,
                    },
                    "YTM Playlist",
                    badge_brush,
                    active_brush,
                    shadow_brush,
                    HitAction::LoadUserPlaylists,
                )?;
                ax += pw + 6.0;
            }
            if state.spotify_connected {
                let lw = if compact_btn { 60.0 } else { 66.0 };
                let pw = if compact_btn { 70.0 } else { 78.0 };
                self.draw_pill_button(
                    D2D_RECT_F {
                        left: ax,
                        top: acc_y,
                        right: ax + lw,
                        bottom: acc_y + 24.0,
                    },
                    "SP Liked",
                    badge_brush,
                    accent_brush,
                    shadow_brush,
                    HitAction::LoadSpotifyLiked,
                )?;
                ax += lw + 6.0;
                self.draw_pill_button(
                    D2D_RECT_F {
                        left: ax,
                        top: acc_y,
                        right: ax + pw,
                        bottom: acc_y + 24.0,
                    },
                    "SP Playlist",
                    badge_brush,
                    accent_brush,
                    shadow_brush,
                    HitAction::LoadSpotifyPlaylists,
                )?;
            }
            acc_y + 30.0
        } else {
            top + box_h + 6.0
        };

        if !state.search_loading {
            if let Some(pl) = state.inspected_search_playlist {
                return self.render_inspected_playlist(
                    w,
                    after_search_y,
                    bottom,
                    PlaylistInspectSource::Search,
                    pl,
                    true,
                    state,
                    active_brush,
                    muted_brush,
                    shadow_brush,
                    accent_brush,
                    elevated_brush,
                    badge_brush,
                );
            }
        }

        let has_tracks = state
            .search_results
            .iter()
            .any(|i| matches!(i, SearchItem::Track(_)));
        let list_top = if has_tracks {
            let bar_y = after_search_y;
            self.draw_pill_button(
                D2D_RECT_F {
                    left: pad,
                    top: bar_y,
                    right: pad + 106.0,
                    bottom: bar_y + 22.0,
                },
                "▶ Putar Semua",
                badge_brush,
                accent_brush,
                shadow_brush,
                HitAction::PlayAllSearchTracks,
            )?;
            self.draw_pill_button(
                D2D_RECT_F {
                    left: pad + 112.0,
                    top: bar_y,
                    right: pad + 224.0,
                    bottom: bar_y + 22.0,
                },
                "♥ Simpan Semua",
                badge_brush,
                accent_brush,
                shadow_brush,
                HitAction::SaveAllSearchTracks,
            )?;
            bar_y + 28.0
        } else {
            after_search_y + 4.0
        };

        let clip_rect = D2D_RECT_F {
            left: pad,
            top: list_top,
            right: w - pad,
            bottom,
        };
        self.d2d_context
            .PushAxisAlignedClip(&clip_rect, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);

        if state.search_loading {
            self.draw_shadowed_text(
                "Memuat dari YouTube Music...",
                &self.fmt_lyric_inactive,
                pad,
                list_top + 30.0,
                w - pad * 2.0,
                28.0,
                muted_brush,
                shadow_brush,
            )?;
        } else if state.search_results.is_empty() {
            let hint = if !state.status_line.is_empty() {
                state.status_line
            } else {
                "Ketik judul lagu/playlist atau tempel link YTM / Spotify (Ctrl+V)"
            };
            self.draw_shadowed_text(
                hint,
                &self.fmt_lyric_inactive,
                pad,
                list_top + 30.0,
                w - pad * 2.0,
                40.0,
                muted_brush,
                shadow_brush,
            )?;
        } else {
            let row_h = 46.0;
            let hover_brush = self.make_hover_brush(&state.theme)?;
            for (idx, item) in state.search_results.iter().enumerate() {
                let y = list_top + (idx as f32) * (row_h + 5.0) - state.search_scroll_y;
                if y + row_h < list_top || y > bottom {
                    continue;
                }
                let row_rect = D2D_RECT_F {
                    left: pad,
                    top: y,
                    right: w - pad,
                    bottom: y + row_h,
                };
                let rr = D2D1_ROUNDED_RECT {
                    rect: row_rect,
                    radiusX: 10.0,
                    radiusY: 10.0,
                };
                let hovered_row = is_hovered(row_rect, state.hover_pos);
                self.d2d_context.FillRoundedRectangle(
                    &rr,
                    if hovered_row {
                        &hover_brush
                    } else {
                        elevated_brush
                    },
                );
                if hovered_row {
                    let cb = self.make_card_border_brush(&state.theme)?;
                    self.d2d_context.DrawRoundedRectangle(&rr, &cb, 1.0, None);
                }

                let add_rect = D2D_RECT_F {
                    left: row_rect.right - 34.0,
                    top: y + 9.0,
                    right: row_rect.right - 6.0,
                    bottom: y + 37.0,
                };
                self.draw_pill_button(
                    add_rect,
                    "+",
                    badge_brush,
                    active_brush,
                    shadow_brush,
                    HitAction::EnqueueSearchResult(idx),
                )?;

                let text_right = match item {
                    SearchItem::Track(_) => {
                        let fav_rect = D2D_RECT_F {
                            left: add_rect.left - 32.0,
                            top: y + 9.0,
                            right: add_rect.left - 4.0,
                            bottom: y + 37.0,
                        };
                        let play_rect = D2D_RECT_F {
                            left: row_rect.left,
                            top: row_rect.top,
                            right: fav_rect.left - 4.0,
                            bottom: row_rect.bottom,
                        };
                        self.hit_zones
                            .push((play_rect, HitAction::PlaySearchResult(idx)));
                        self.draw_pill_button(
                            fav_rect,
                            "♥",
                            badge_brush,
                            accent_brush,
                            shadow_brush,
                            HitAction::SaveSearchResult(idx),
                        )?;
                        fav_rect.left
                    }
                    SearchItem::Playlist(_) => {
                        let play_btn_rect = D2D_RECT_F {
                            left: add_rect.left - 32.0,
                            top: y + 9.0,
                            right: add_rect.left - 4.0,
                            bottom: y + 37.0,
                        };
                        let fav_rect = D2D_RECT_F {
                            left: play_btn_rect.left - 32.0,
                            top: y + 9.0,
                            right: play_btn_rect.left - 4.0,
                            bottom: y + 37.0,
                        };
                        let inspect_rect = D2D_RECT_F {
                            left: row_rect.left,
                            top: row_rect.top,
                            right: fav_rect.left - 4.0,
                            bottom: row_rect.bottom,
                        };
                        self.hit_zones
                            .push((inspect_rect, HitAction::InspectSearchResult(idx)));
                        self.draw_pill_button(
                            fav_rect,
                            "♥",
                            badge_brush,
                            accent_brush,
                            shadow_brush,
                            HitAction::SaveSearchResult(idx),
                        )?;
                        self.draw_pill_button(
                            play_btn_rect,
                            "▶",
                            accent_brush,
                            &accent_fg_brush,
                            shadow_brush,
                            HitAction::PlaySearchResult(idx),
                        )?;
                        fav_rect.left
                    }
                };

                let text_w = (text_right - pad - 18.0).max(60.0);
                match item {
                    SearchItem::Track(t) => {
                        let dur_str = if t.duration_ms > 0 {
                            format_ms(t.duration_ms)
                        } else {
                            String::new()
                        };
                        self.draw_shadowed_text(
                            &t.title,
                            &self.fmt_title,
                            pad + 12.0,
                            y + 5.0,
                            text_w - 42.0,
                            20.0,
                            active_brush,
                            shadow_brush,
                        )?;
                        self.draw_shadowed_text(
                            &t.artist,
                            &self.fmt_sub,
                            pad + 12.0,
                            y + 24.0,
                            text_w - 42.0,
                            18.0,
                            muted_brush,
                            shadow_brush,
                        )?;
                        if !dur_str.is_empty() {
                            self.draw_shadowed_text(
                                &dur_str,
                                &self.fmt_sub_right,
                                text_right - 48.0,
                                y + 14.0,
                                42.0,
                                18.0,
                                muted_brush,
                                shadow_brush,
                            )?;
                        }
                    }
                    SearchItem::Playlist(pl) => {
                        let tag = if pl.is_album { "[Album]" } else { "[Playlist]" };
                        let title_disp = format!("{tag} {}", pl.title);
                        let sub_disp = if pl.subtitle.is_empty() {
                            "Klik untuk lihat daftar lagu".to_string()
                        } else {
                            format!("{} • Klik lihat daftar", pl.subtitle)
                        };
                        self.draw_shadowed_text(
                            &title_disp,
                            &self.fmt_title,
                            pad + 12.0,
                            y + 5.0,
                            text_w - 8.0,
                            20.0,
                            accent_brush,
                            shadow_brush,
                        )?;
                        self.draw_shadowed_text(
                            &sub_disp,
                            &self.fmt_sub,
                            pad + 12.0,
                            y + 24.0,
                            text_w - 8.0,
                            18.0,
                            muted_brush,
                            shadow_brush,
                        )?;
                    }
                }
            }
        }

        self.d2d_context.PopAxisAlignedClip();
        Ok(())
    }

    /// Render the track list and action bar when inspecting a playlist or album.
    #[allow(clippy::too_many_arguments)]
    unsafe fn render_inspected_playlist(
        &mut self,
        w: f32,
        top: f32,
        bottom: f32,
        source: PlaylistInspectSource,
        pl: &InspectedPlaylist,
        show_save: bool,
        state: &RenderState<'_>,
        active_brush: &ID2D1SolidColorBrush,
        muted_brush: &ID2D1SolidColorBrush,
        shadow_brush: &ID2D1SolidColorBrush,
        accent_brush: &ID2D1SolidColorBrush,
        elevated_brush: &ID2D1SolidColorBrush,
        badge_brush: &ID2D1SolidColorBrush,
    ) -> Result<()> {
        let pad = 16.0;
        let back_rect = D2D_RECT_F {
            left: pad,
            top,
            right: pad + 78.0,
            bottom: top + 24.0,
        };
        self.draw_pill_button(
            back_rect,
            "← Kembali",
            badge_brush,
            active_brush,
            shadow_brush,
            HitAction::CloseInspectedPlaylist(source),
        )?;

        let header_title = format!("{} ({} lagu)", pl.title, pl.tracks.len());
        self.draw_shadowed_text(
            &header_title,
            &self.fmt_title,
            back_rect.right + 10.0,
            top + 2.0,
            (w - pad - (back_rect.right + 10.0)).max(60.0),
            20.0,
            accent_brush,
            shadow_brush,
        )?;

        let accent_fg_brush = self
            .d2d_context
            .CreateSolidColorBrush(&state.theme.accent_fg, None)?;
        let bar_y = top + 28.0;
        let play_all_rect = D2D_RECT_F {
            left: pad,
            top: bar_y,
            right: pad + 106.0,
            bottom: bar_y + 22.0,
        };
        self.draw_pill_button(
            play_all_rect,
            "▶ Putar Semua",
            accent_brush,
            &accent_fg_brush,
            shadow_brush,
            HitAction::PlayInspectedAll(source),
        )?;

        let add_all_rect = D2D_RECT_F {
            left: play_all_rect.right + 6.0,
            top: bar_y,
            right: play_all_rect.right + 78.0,
            bottom: bar_y + 22.0,
        };
        self.draw_pill_button(
            add_all_rect,
            "+ Semua",
            badge_brush,
            active_brush,
            shadow_brush,
            HitAction::EnqueueInspectedAll(source),
        )?;

        if show_save {
            let save_rect = D2D_RECT_F {
                left: add_all_rect.right + 6.0,
                top: bar_y,
                right: add_all_rect.right + 68.0,
                bottom: bar_y + 22.0,
            };
            self.draw_pill_button(
                save_rect,
                "Simpan",
                badge_brush,
                accent_brush,
                shadow_brush,
                HitAction::SaveInspectedPlaylist(source),
            )?;
        }

        let list_top = bar_y + 28.0;
        let clip_rect = D2D_RECT_F {
            left: pad,
            top: list_top,
            right: w - pad,
            bottom,
        };
        self.d2d_context
            .PushAxisAlignedClip(&clip_rect, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);

        if pl.tracks.is_empty() {
            self.draw_shadowed_text(
                "Playlist ini tidak memiliki lagu.",
                &self.fmt_lyric_inactive,
                pad,
                list_top + 28.0,
                w - pad * 2.0,
                28.0,
                muted_brush,
                shadow_brush,
            )?;
        } else {
            let row_h = 46.0;
            let hover_brush = self.make_hover_brush(&state.theme)?;
            for (idx, t) in pl.tracks.iter().enumerate() {
                let y = list_top + (idx as f32) * (row_h + 5.0) - pl.scroll_y;
                if y + row_h < list_top || y > bottom {
                    continue;
                }
                let row_rect = D2D_RECT_F {
                    left: pad,
                    top: y,
                    right: w - pad,
                    bottom: y + row_h,
                };
                let rr = D2D1_ROUNDED_RECT {
                    rect: row_rect,
                    radiusX: 10.0,
                    radiusY: 10.0,
                };
                let hovered_row = is_hovered(row_rect, state.hover_pos);
                self.d2d_context.FillRoundedRectangle(
                    &rr,
                    if hovered_row {
                        &hover_brush
                    } else {
                        elevated_brush
                    },
                );
                if hovered_row {
                    let cb = self.make_card_border_brush(&state.theme)?;
                    self.d2d_context.DrawRoundedRectangle(&rr, &cb, 1.0, None);
                }

                let add_rect = D2D_RECT_F {
                    left: row_rect.right - 34.0,
                    top: y + 9.0,
                    right: row_rect.right - 6.0,
                    bottom: y + 37.0,
                };
                self.draw_pill_button(
                    add_rect,
                    "+",
                    badge_brush,
                    active_brush,
                    shadow_brush,
                    HitAction::EnqueueInspectedTrack(source, idx),
                )?;

                let action_left = if show_save {
                    let fav_rect = D2D_RECT_F {
                        left: add_rect.left - 32.0,
                        top: y + 9.0,
                        right: add_rect.left - 4.0,
                        bottom: y + 37.0,
                    };
                    self.draw_pill_button(
                        fav_rect,
                        "♥",
                        badge_brush,
                        accent_brush,
                        shadow_brush,
                        HitAction::SaveInspectedTrackFavorite(source, idx),
                    )?;
                    fav_rect.left
                } else if let Some(pid) = pl.playlist_id {
                    let rm_rect = D2D_RECT_F {
                        left: add_rect.left - 32.0,
                        top: y + 9.0,
                        right: add_rect.left - 4.0,
                        bottom: y + 37.0,
                    };
                    self.draw_pill_button(
                        rm_rect,
                        "✕",
                        badge_brush,
                        muted_brush,
                        shadow_brush,
                        HitAction::RemoveInspectedSavedTrack(pid, t.video_id.clone()),
                    )?;
                    rm_rect.left
                } else {
                    add_rect.left
                };

                let play_rect = D2D_RECT_F {
                    left: row_rect.left,
                    top: row_rect.top,
                    right: action_left - 4.0,
                    bottom: row_rect.bottom,
                };
                self.hit_zones
                    .push((play_rect, HitAction::PlayInspectedTrack(source, idx)));

                let text_w = (action_left - pad - 18.0).max(60.0);
                let numbered_title = format!("{}. {}", idx + 1, t.title);
                self.draw_shadowed_text(
                    &numbered_title,
                    &self.fmt_title,
                    pad + 12.0,
                    y + 5.0,
                    text_w - 42.0,
                    20.0,
                    active_brush,
                    shadow_brush,
                )?;
                self.draw_shadowed_text(
                    &t.artist,
                    &self.fmt_sub,
                    pad + 12.0,
                    y + 24.0,
                    text_w - 42.0,
                    18.0,
                    muted_brush,
                    shadow_brush,
                )?;
                if t.duration_ms > 0 {
                    let dur_str = format_ms(t.duration_ms);
                    self.draw_shadowed_text(
                        &dur_str,
                        &self.fmt_sub_right,
                        action_left - 48.0,
                        y + 14.0,
                        42.0,
                        18.0,
                        muted_brush,
                        shadow_brush,
                    )?;
                }
            }
        }

        self.d2d_context.PopAxisAlignedClip();
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn render_local_view(
        &mut self,
        w: f32,
        top: f32,
        bottom: f32,
        state: &RenderState<'_>,
        active_brush: &ID2D1SolidColorBrush,
        muted_brush: &ID2D1SolidColorBrush,
        shadow_brush: &ID2D1SolidColorBrush,
        accent_brush: &ID2D1SolidColorBrush,
        elevated_brush: &ID2D1SolidColorBrush,
        badge_brush: &ID2D1SolidColorBrush,
    ) -> Result<()> {
        let pad = 16.0;
        let box_h = 34.0;
        let btn_scan_w = 50.0;
        let btn_add_w = 72.0;
        let input_w = (w - pad * 2.0 - btn_add_w - btn_scan_w - 12.0).max(90.0);

        let input_rect = D2D_RECT_F {
            left: pad,
            top,
            right: pad + input_w,
            bottom: top + box_h,
        };
        let card_border_brush = self.make_card_border_brush(&state.theme)?;
        let rr = D2D1_ROUNDED_RECT {
            rect: input_rect,
            radiusX: 10.0,
            radiusY: 10.0,
        };
        if state.local_filter_focused {
            let halo_c = D2D1_COLOR_F { a: 0.16, ..state.theme.accent };
            let halo_b = self.d2d_context.CreateSolidColorBrush(&halo_c, None)?;
            let halo_rr = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: input_rect.left - 1.5,
                    top: input_rect.top - 1.5,
                    right: input_rect.right + 1.5,
                    bottom: input_rect.bottom + 1.5,
                },
                radiusX: 11.5,
                radiusY: 11.5,
            };
            self.d2d_context.DrawRoundedRectangle(&halo_rr, &halo_b, 2.0, None);
        }
        self.d2d_context.FillRoundedRectangle(&rr, elevated_brush);
        self.d2d_context.DrawRoundedRectangle(
            &rr,
            if state.local_filter_focused {
                accent_brush
            } else {
                &card_border_brush
            },
            if state.local_filter_focused { 1.4 } else { 1.0 },
            None,
        );
        self.hit_zones.push((input_rect, HitAction::FocusLocalFilter));

        let filter_display = if state.local_filter.is_empty() {
            if state.local_filter_focused {
                "Filter lagu di PC..."
            } else {
                "Filter lagu lokal di PC..."
            }
        } else if state.local_filter_focused {
            state.local_filter
        } else {
            state.local_filter
        };
        let filter_with_cursor = if state.local_filter_focused && !state.local_filter.is_empty() {
            format!("{}|", state.local_filter)
        } else {
            filter_display.to_string()
        };
        self.draw_shadowed_text(
            &filter_with_cursor,
            &self.fmt_sub,
            pad + 12.0,
            top + 6.0,
            (input_w - 24.0).max(40.0),
            22.0,
            if state.local_filter.is_empty() {
                muted_brush
            } else {
                active_brush
            },
            shadow_brush,
        )?;

        let accent_fg_brush = self
            .d2d_context
            .CreateSolidColorBrush(&state.theme.accent_fg, None)?;
        let add_folder_rect = D2D_RECT_F {
            left: input_rect.right + 6.0,
            top,
            right: input_rect.right + 6.0 + btn_add_w,
            bottom: top + box_h,
        };
        self.draw_pill_button(
            add_folder_rect,
            "+ Folder",
            accent_brush,
            &accent_fg_brush,
            shadow_brush,
            HitAction::AddLocalFolder,
        )?;

        let scan_rect = D2D_RECT_F {
            left: add_folder_rect.right + 6.0,
            top,
            right: add_folder_rect.right + 6.0 + btn_scan_w,
            bottom: top + box_h,
        };
        self.draw_pill_button(
            scan_rect,
            "Scan",
            badge_brush,
            active_brush,
            shadow_brush,
            HitAction::RescanLocal,
        )?;

        let info_y = top + box_h + 6.0;
        let info_txt = format!(
            "{} lagu lokal dari {} folder (MP3, M4A, FLAC, WAV, OGG, OPUS)",
            state.local_filtered.len(),
            state.local_folders_count
        );
        self.draw_shadowed_text(
            &info_txt,
            &self.fmt_sub,
            pad,
            info_y,
            (w - pad * 2.0).max(80.0),
            18.0,
            muted_brush,
            shadow_brush,
        )?;

        let list_top = info_y + 22.0;
        let clip_rect = D2D_RECT_F {
            left: pad,
            top: list_top,
            right: w - pad,
            bottom,
        };
        self.d2d_context
            .PushAxisAlignedClip(&clip_rect, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);

        if state.local_scanning {
            self.draw_shadowed_text(
                "Memindai folder musik di PC...",
                &self.fmt_lyric_inactive,
                pad,
                list_top + 30.0,
                w - pad * 2.0,
                28.0,
                muted_brush,
                shadow_brush,
            )?;
        } else if state.local_filtered.is_empty() {
            self.draw_shadowed_text(
                "Belum ada lagu lokal. Klik '+ Folder' untuk memilih folder musik.",
                &self.fmt_lyric_inactive,
                pad,
                list_top + 30.0,
                w - pad * 2.0,
                40.0,
                muted_brush,
                shadow_brush,
            )?;
        } else {
            let row_h = 46.0;
            let hover_brush = self.make_hover_brush(&state.theme)?;
            for (vis_idx, (orig_idx, item)) in state.local_filtered.iter().enumerate() {
                let y = list_top + (vis_idx as f32) * (row_h + 5.0) - state.local_scroll_y;
                if y + row_h < list_top || y > bottom {
                    continue;
                }
                let row_rect = D2D_RECT_F {
                    left: pad,
                    top: y,
                    right: w - pad,
                    bottom: y + row_h,
                };
                let rr = D2D1_ROUNDED_RECT {
                    rect: row_rect,
                    radiusX: 10.0,
                    radiusY: 10.0,
                };
                let hovered_row = is_hovered(row_rect, state.hover_pos);
                self.d2d_context.FillRoundedRectangle(
                    &rr,
                    if hovered_row {
                        &hover_brush
                    } else {
                        elevated_brush
                    },
                );
                if hovered_row {
                    let cb = self.make_card_border_brush(&state.theme)?;
                    self.d2d_context.DrawRoundedRectangle(&rr, &cb, 1.0, None);
                }

                let add_rect = D2D_RECT_F {
                    left: row_rect.right - 34.0,
                    top: y + 9.0,
                    right: row_rect.right - 6.0,
                    bottom: y + 37.0,
                };
                let fav_rect = D2D_RECT_F {
                    left: add_rect.left - 32.0,
                    top: y + 9.0,
                    right: add_rect.left - 4.0,
                    bottom: y + 37.0,
                };
                let play_rect = D2D_RECT_F {
                    left: row_rect.left,
                    top: row_rect.top,
                    right: fav_rect.left - 4.0,
                    bottom: row_rect.bottom,
                };
                self.hit_zones
                    .push((play_rect, HitAction::PlayLocalTrack(*orig_idx)));
                self.draw_pill_button(
                    fav_rect,
                    "♥",
                    badge_brush,
                    accent_brush,
                    shadow_brush,
                    HitAction::SaveLocalTrackFavorite(*orig_idx),
                )?;
                self.draw_pill_button(
                    add_rect,
                    "+",
                    badge_brush,
                    active_brush,
                    shadow_brush,
                    HitAction::EnqueueLocalTrack(*orig_idx),
                )?;

                let text_w = (fav_rect.left - pad - 18.0).max(60.0);
                self.draw_shadowed_text(
                    &item.title,
                    &self.fmt_title,
                    pad + 12.0,
                    y + 5.0,
                    text_w,
                    20.0,
                    active_brush,
                    shadow_brush,
                )?;
                self.draw_shadowed_text(
                    &item.artist,
                    &self.fmt_sub,
                    pad + 12.0,
                    y + 24.0,
                    text_w,
                    18.0,
                    muted_brush,
                    shadow_brush,
                )?;
            }
        }

        self.d2d_context.PopAxisAlignedClip();
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn render_queue_view(
        &mut self,
        w: f32,
        top: f32,
        bottom: f32,
        state: &RenderState<'_>,
        active_brush: &ID2D1SolidColorBrush,
        muted_brush: &ID2D1SolidColorBrush,
        shadow_brush: &ID2D1SolidColorBrush,
        accent_brush: &ID2D1SolidColorBrush,
        elevated_brush: &ID2D1SolidColorBrush,
        badge_brush: &ID2D1SolidColorBrush,
    ) -> Result<()> {
        let pad = 16.0;
        let accent_fg_brush = self
            .d2d_context
            .CreateSolidColorBrush(&state.theme.accent_fg, None)?;
        let q_label = format!("Antrean ({})", state.queue_items.len());
        let s_label = format!("Tersimpan ({})", state.saved_playlists.len());
        self.draw_pill_button(
            D2D_RECT_F {
                left: pad,
                top,
                right: pad + 88.0,
                bottom: top + 24.0,
            },
            &q_label,
            if !state.queue_show_saved {
                accent_brush
            } else {
                badge_brush
            },
            if !state.queue_show_saved {
                &accent_fg_brush
            } else {
                muted_brush
            },
            shadow_brush,
            HitAction::SwitchQueueSavedTab(false),
        )?;
        self.draw_pill_button(
            D2D_RECT_F {
                left: pad + 94.0,
                top,
                right: pad + 190.0,
                bottom: top + 24.0,
            },
            &s_label,
            if state.queue_show_saved {
                accent_brush
            } else {
                badge_brush
            },
            if state.queue_show_saved {
                &accent_fg_brush
            } else {
                muted_brush
            },
            shadow_brush,
            HitAction::SwitchQueueSavedTab(true),
        )?;

        if !state.queue_show_saved {
            let total_ms: u64 = state.queue_items.iter().map(|t| t.duration_ms).sum();
            if total_ms > 0 && w >= 420.0 {
                let dur_lbl = format!("Total {}", format_ms(total_ms));
                let dur_x = pad + 198.0;
                let dur_max_w = (w - pad - 142.0 - dur_x).max(0.0);
                if dur_max_w >= 64.0 {
                    self.draw_shadowed_text(
                        &dur_lbl,
                        &self.fmt_sub,
                        dur_x,
                        top + 3.0,
                        dur_max_w,
                        18.0,
                        muted_brush,
                        shadow_brush,
                    )?;
                }
            }
            if !state.queue_items.is_empty() {
                self.draw_pill_button(
                    D2D_RECT_F {
                        left: w - pad - 134.0,
                        top,
                        right: w - pad - 76.0,
                        bottom: top + 24.0,
                    },
                    "Simpan",
                    badge_brush,
                    accent_brush,
                    shadow_brush,
                    HitAction::SaveCurrentQueueAsPlaylist,
                )?;
            }
            self.draw_pill_button(
                D2D_RECT_F {
                    left: w - pad - 70.0,
                    top,
                    right: w - pad,
                    bottom: top + 24.0,
                },
                "Hapus",
                badge_brush,
                muted_brush,
                shadow_brush,
                HitAction::ClearQueue,
            )?;
        }

        if state.queue_show_saved {
            if let Some(pl) = state.inspected_saved_playlist {
                return self.render_inspected_playlist(
                    w,
                    top + 32.0,
                    bottom,
                    PlaylistInspectSource::Saved,
                    pl,
                    false,
                    state,
                    active_brush,
                    muted_brush,
                    shadow_brush,
                    accent_brush,
                    elevated_brush,
                    badge_brush,
                );
            }
        }

        let list_top = if state.queue_show_saved {
            let bar_y = top + 30.0;
            let box_h = 32.0;
            let btn_create_w = 60.0;
            let btn_import_w = 74.0;
            let input_w = (w - pad * 2.0 - btn_create_w - btn_import_w - 12.0).max(84.0);
            let input_rect = D2D_RECT_F {
                left: pad,
                top: bar_y,
                right: pad + input_w,
                bottom: bar_y + box_h,
            };
            let card_border_brush = self.make_card_border_brush(&state.theme)?;
            let rr = D2D1_ROUNDED_RECT {
                rect: input_rect,
                radiusX: 10.0,
                radiusY: 10.0,
            };
            if state.playlist_input_focused {
                let halo_c = D2D1_COLOR_F {
                    a: 0.16,
                    ..state.theme.accent
                };
                let halo_b = self.d2d_context.CreateSolidColorBrush(&halo_c, None)?;
                let halo_rr = D2D1_ROUNDED_RECT {
                    rect: D2D_RECT_F {
                        left: input_rect.left - 1.5,
                        top: input_rect.top - 1.5,
                        right: input_rect.right + 1.5,
                        bottom: input_rect.bottom + 1.5,
                    },
                    radiusX: 11.5,
                    radiusY: 11.5,
                };
                self.d2d_context.DrawRoundedRectangle(&halo_rr, &halo_b, 2.0, None);
            }
            self.d2d_context.FillRoundedRectangle(&rr, elevated_brush);
            self.d2d_context.DrawRoundedRectangle(
                &rr,
                if state.playlist_input_focused {
                    accent_brush
                } else {
                    &card_border_brush
                },
                if state.playlist_input_focused { 1.4 } else { 1.0 },
                None,
            );
            self.hit_zones.push((input_rect, HitAction::FocusPlaylistInput));

            let input_display = if state.playlist_input.is_empty() {
                if state.playlist_input_focused {
                    "Ketik nama playlist atau link YT / Spotify (Ctrl+V)..."
                } else {
                    "Nama playlist baru atau link YT / Spotify..."
                }
            } else {
                state.playlist_input
            };
            let input_with_cursor =
                if state.playlist_input_focused && !state.playlist_input.is_empty() {
                    format!("{}|", state.playlist_input)
                } else {
                    input_display.to_string()
                };
            self.draw_shadowed_text(
                &input_with_cursor,
                &self.fmt_sub,
                pad + 10.0,
                bar_y + 5.0,
                (input_w - 20.0).max(40.0),
                22.0,
                if state.playlist_input.is_empty() {
                    muted_brush
                } else {
                    active_brush
                },
                shadow_brush,
            )?;

            let create_rect = D2D_RECT_F {
                left: input_rect.right + 6.0,
                top: bar_y,
                right: input_rect.right + 6.0 + btn_create_w,
                bottom: bar_y + box_h,
            };
            self.draw_pill_button(
                create_rect,
                "+ Buat",
                accent_brush,
                &accent_fg_brush,
                shadow_brush,
                HitAction::CreateNewPlaylist,
            )?;

            let import_rect = D2D_RECT_F {
                left: create_rect.right + 6.0,
                top: bar_y,
                right: create_rect.right + 6.0 + btn_import_w,
                bottom: bar_y + box_h,
            };
            self.draw_pill_button(
                import_rect,
                "Impor Link",
                badge_brush,
                accent_brush,
                shadow_brush,
                HitAction::ImportYoutubePlaylist,
            )?;

            let target_name = state
                .target_playlist_id
                .and_then(|pid| {
                    state
                        .saved_playlists
                        .iter()
                        .find(|p| p.id == pid)
                        .map(|p| p.name.as_str())
                })
                .unwrap_or("Lagu Favorit");
            let info_y = bar_y + box_h + 5.0;
            let info_txt = format!(
                "Tujuan ♥: {} · Klik ★ ganti · Impor Link baca input/clipboard",
                target_name
            );
            self.draw_shadowed_text(
                &info_txt,
                &self.fmt_sub,
                pad,
                info_y,
                (w - pad * 2.0).max(80.0),
                18.0,
                muted_brush,
                shadow_brush,
            )?;

            info_y + 22.0
        } else {
            top + 32.0
        };

        let clip_rect = D2D_RECT_F {
            left: pad,
            top: list_top,
            right: w - pad,
            bottom,
        };
        self.d2d_context
            .PushAxisAlignedClip(&clip_rect, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);

        if state.queue_show_saved {
            if state.saved_playlists.is_empty() {
                self.draw_shadowed_text(
                    "Belum ada playlist. Ketik nama lalu '+ Buat', atau tempel link YouTube lalu 'Simpan YT'.",
                    &self.fmt_lyric_inactive,
                    pad,
                    list_top + 24.0,
                    w - pad * 2.0,
                    48.0,
                    muted_brush,
                    shadow_brush,
                )?;
            } else {
                let row_h = 46.0;
                let hover_brush = self.make_hover_brush(&state.theme)?;
                for (idx, pl) in state.saved_playlists.iter().enumerate() {
                    let y = list_top + (idx as f32) * (row_h + 5.0) - state.saved_scroll_y;
                    if y + row_h < list_top || y > bottom {
                        continue;
                    }
                    let is_target = state.target_playlist_id == Some(pl.id)
                        || (state.target_playlist_id.is_none() && pl.name == "Lagu Favorit");
                    let row_rect = D2D_RECT_F {
                        left: pad,
                        top: y,
                        right: w - pad,
                        bottom: y + row_h,
                    };
                    let rr = D2D1_ROUNDED_RECT {
                        rect: row_rect,
                        radiusX: 10.0,
                        radiusY: 10.0,
                    };
                    self.d2d_context.FillRoundedRectangle(
                        &rr,
                        if is_hovered(row_rect, state.hover_pos) {
                            &hover_brush
                        } else {
                            elevated_brush
                        },
                    );
                    let rm_rect = D2D_RECT_F {
                        left: row_rect.right - 30.0,
                        top: y + 11.0,
                        right: row_rect.right - 6.0,
                        bottom: y + 35.0,
                    };
                    let add_rect = D2D_RECT_F {
                        left: rm_rect.left - 30.0,
                        top: y + 11.0,
                        right: rm_rect.left - 6.0,
                        bottom: y + 35.0,
                    };
                    let play_btn_rect = D2D_RECT_F {
                        left: add_rect.left - 30.0,
                        top: y + 11.0,
                        right: add_rect.left - 6.0,
                        bottom: y + 35.0,
                    };
                    let star_rect = D2D_RECT_F {
                        left: play_btn_rect.left - 30.0,
                        top: y + 11.0,
                        right: play_btn_rect.left - 6.0,
                        bottom: y + 35.0,
                    };
                    let inspect_rect = D2D_RECT_F {
                        left: row_rect.left,
                        top: row_rect.top,
                        right: star_rect.left - 4.0,
                        bottom: row_rect.bottom,
                    };
                    self.hit_zones
                        .push((inspect_rect, HitAction::InspectSavedPlaylist(pl.id)));
                    self.draw_pill_button(
                        star_rect,
                        "★",
                        if is_target { accent_brush } else { badge_brush },
                        if is_target { &accent_fg_brush } else { muted_brush },
                        shadow_brush,
                        HitAction::SelectTargetPlaylist(pl.id),
                    )?;
                    self.draw_pill_button(
                        play_btn_rect,
                        "▶",
                        accent_brush,
                        &accent_fg_brush,
                        shadow_brush,
                        HitAction::PlaySavedPlaylist(pl.id),
                    )?;
                    self.draw_pill_button(
                        add_rect,
                        "+",
                        badge_brush,
                        active_brush,
                        shadow_brush,
                        HitAction::EnqueueSavedPlaylist(pl.id),
                    )?;
                    self.draw_pill_button(
                        rm_rect,
                        "✕",
                        badge_brush,
                        muted_brush,
                        shadow_brush,
                        HitAction::DeleteSavedPlaylist(pl.id),
                    )?;

                    let tw = (star_rect.left - pad - 14.0).max(50.0);
                    let sub = if is_target {
                        format!("{} lagu · Tujuan ♥ aktif", pl.track_count)
                    } else {
                        format!("{} lagu · Klik lihat daftar", pl.track_count)
                    };
                    self.draw_shadowed_text(
                        &pl.name,
                        &self.fmt_title,
                        pad + 12.0,
                        y + 5.0,
                        tw,
                        19.0,
                        active_brush,
                        shadow_brush,
                    )?;
                    self.draw_shadowed_text(
                        &sub,
                        &self.fmt_sub,
                        pad + 12.0,
                        y + 24.0,
                        tw,
                        17.0,
                        muted_brush,
                        shadow_brush,
                    )?;
                }
            }
        } else if state.queue_items.is_empty() {
            self.draw_shadowed_text(
                "Antrean kosong. Tambahkan lagu dari tab 'Cari' atau 'Lokal'.",
                &self.fmt_lyric_inactive,
                pad,
                list_top + 36.0,
                w - pad * 2.0,
                36.0,
                muted_brush,
                shadow_brush,
            )?;
        } else {
            let row_h = 44.0;
            let hover_brush = self.make_hover_brush(&state.theme)?;
            for (idx, item) in state.queue_items.iter().enumerate() {
                let y = list_top + (idx as f32) * (row_h + 5.0) - state.queue_scroll_y;
                if y + row_h < list_top || y > bottom {
                    continue;
                }
                let is_cur = state.queue_current_idx == Some(idx);
                let row_rect = D2D_RECT_F {
                    left: pad,
                    top: y,
                    right: w - pad,
                    bottom: y + row_h,
                };
                let rr = D2D1_ROUNDED_RECT {
                    rect: row_rect,
                    radiusX: 10.0,
                    radiusY: 10.0,
                };
                let hovered_row = is_hovered(row_rect, state.hover_pos);
                let bg = if is_cur {
                    badge_brush
                } else if hovered_row {
                    &hover_brush
                } else {
                    elevated_brush
                };
                self.d2d_context.FillRoundedRectangle(&rr, bg);
                if is_cur {
                    self.d2d_context.DrawRoundedRectangle(&rr, accent_brush, 1.0, None);
                    let ind_rr = D2D1_ROUNDED_RECT {
                        rect: D2D_RECT_F {
                            left: pad + 4.0,
                            top: y + 9.0,
                            right: pad + 7.5,
                            bottom: y + row_h - 9.0,
                        },
                        radiusX: 1.75,
                        radiusY: 1.75,
                    };
                    self.d2d_context.FillRoundedRectangle(&ind_rr, accent_brush);
                } else if hovered_row {
                    let cb = self.make_card_border_brush(&state.theme)?;
                    self.d2d_context.DrawRoundedRectangle(&rr, &cb, 1.0, None);
                }

                let rm_rect = D2D_RECT_F {
                    left: row_rect.right - 28.0,
                    top: y + 10.0,
                    right: row_rect.right - 6.0,
                    bottom: y + 34.0,
                };
                let dn_rect = D2D_RECT_F {
                    left: rm_rect.left - 26.0,
                    top: y + 10.0,
                    right: rm_rect.left - 4.0,
                    bottom: y + 34.0,
                };
                let up_rect = D2D_RECT_F {
                    left: dn_rect.left - 26.0,
                    top: y + 10.0,
                    right: dn_rect.left - 4.0,
                    bottom: y + 34.0,
                };
                let play_rect = D2D_RECT_F {
                    left: row_rect.left,
                    top: row_rect.top,
                    right: up_rect.left - 4.0,
                    bottom: row_rect.bottom,
                };

                self.hit_zones.push((play_rect, HitAction::PlayQueueItem(idx)));
                self.draw_pill_button(
                    up_rect,
                    "▲",
                    badge_brush,
                    muted_brush,
                    shadow_brush,
                    HitAction::MoveQueueUp(idx),
                )?;
                self.draw_pill_button(
                    dn_rect,
                    "▼",
                    badge_brush,
                    muted_brush,
                    shadow_brush,
                    HitAction::MoveQueueDown(idx),
                )?;
                self.draw_pill_button(
                    rm_rect,
                    "✕",
                    badge_brush,
                    muted_brush,
                    shadow_brush,
                    HitAction::RemoveQueueItem(idx),
                )?;

                let tw = (up_rect.left - pad - 14.0).max(50.0);
                self.draw_shadowed_text(
                    &item.title,
                    &self.fmt_title,
                    pad + 12.0,
                    y + 4.0,
                    tw,
                    18.0,
                    if is_cur { accent_brush } else { active_brush },
                    shadow_brush,
                )?;
                self.draw_shadowed_text(
                    &item.artist,
                    &self.fmt_sub,
                    pad + 12.0,
                    y + 22.0,
                    tw,
                    16.0,
                    muted_brush,
                    shadow_brush,
                )?;
            }
        }

        self.d2d_context.PopAxisAlignedClip();
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn render_settings_view(
        &mut self,
        w: f32,
        top: f32,
        bottom: f32,
        state: &RenderState<'_>,
        active_brush: &ID2D1SolidColorBrush,
        muted_brush: &ID2D1SolidColorBrush,
        shadow_brush: &ID2D1SolidColorBrush,
        accent_brush: &ID2D1SolidColorBrush,
        badge_brush: &ID2D1SolidColorBrush,
        track_brush: &ID2D1SolidColorBrush,
    ) -> Result<()> {
        let pad = 18.0;
        let clip_rect = D2D_RECT_F {
            left: pad,
            top,
            right: w - pad,
            bottom,
        };
        self.d2d_context
            .PushAxisAlignedClip(&clip_rect, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);

        let accent_fg_brush = self
            .d2d_context
            .CreateSolidColorBrush(&state.theme.accent_fg, None)?;
        let mut y = top + 4.0 - state.settings_scroll_y;
        let content_w = (w - pad * 2.0).max(160.0).min(520.0);

        let op_label = format!("Transparansi Jendela: {}%", (state.opacity * 100.0).round() as i32);
        self.draw_shadowed_text(
            &op_label,
            &self.fmt_small_left,
            pad,
            y,
            content_w,
            18.0,
            active_brush,
            shadow_brush,
        )?;
        y += 22.0;

        let slider_rect = D2D_RECT_F {
            left: pad,
            top: y,
            right: pad + content_w,
            bottom: y + 18.0,
        };
        self.hit_zones.push((slider_rect, HitAction::OpacityBar(slider_rect)));
        let bar_r = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: pad,
                top: y + 6.0,
                right: pad + content_w,
                bottom: y + 11.0,
            },
            radiusX: 2.5,
            radiusY: 2.5,
        };
        self.d2d_context.FillRoundedRectangle(&bar_r, track_brush);
        let ratio = ((state.opacity - 0.30) / 0.70).clamp(0.0, 1.0);
        let fill_right = pad + (content_w * ratio).max(6.0);
        let fill_r = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: pad,
                top: y + 6.0,
                right: fill_right,
                bottom: y + 11.0,
            },
            radiusX: 2.5,
            radiusY: 2.5,
        };
        self.d2d_context.FillRoundedRectangle(&fill_r, accent_brush);
        let thumb = D2D1_ELLIPSE {
            point: Vector2 {
                x: fill_right,
                y: y + 8.5,
            },
            radiusX: 6.0,
            radiusY: 6.0,
        };
        self.d2d_context.FillEllipse(&thumb, active_brush);
        y += 28.0;

        self.draw_shadowed_text(
            "Tema Tampilan",
            &self.fmt_small_left,
            pad,
            y,
            content_w,
            18.0,
            active_brush,
            shadow_brush,
        )?;
        y += 22.0;
        let themes = [
            ("Liquid Glass", ThemePreset::LiquidGlass, 88.0),
            ("Auto", ThemePreset::Auto, 52.0),
            ("Warm Dark", ThemePreset::GlassDark, 80.0),
            ("Warm Light", ThemePreset::GlassLight, 82.0),
            ("Minimal", ThemePreset::Minimal, 64.0),
        ];
        let mut tx = pad;
        for (lbl, preset, bw) in themes {
            if tx > pad && tx + bw > pad + content_w {
                tx = pad;
                y += 30.0;
            }
            let active = state.theme_preset == preset;
            self.draw_pill_button(
                D2D_RECT_F {
                    left: tx,
                    top: y,
                    right: tx + bw,
                    bottom: y + 24.0,
                },
                lbl,
                if active { accent_brush } else { badge_brush },
                if active { &accent_fg_brush } else { muted_brush },
                shadow_brush,
                HitAction::SetTheme(preset),
            )?;
            tx += bw + 6.0;
        }
        y += 34.0;

        let rate_title = format!("Kecepatan Putar Audio: {}", format_rate(state.playback_rate));
        self.draw_shadowed_text(
            &rate_title,
            &self.fmt_small_left,
            pad,
            y,
            content_w,
            18.0,
            active_brush,
            shadow_brush,
        )?;
        y += 22.0;
        let rates = [("0.75x", 0.75f32), ("1.0x", 1.0), ("1.25x", 1.25), ("1.5x", 1.5)];
        let mut rx = pad;
        for (lbl, val) in rates {
            let active = (state.playback_rate - val).abs() < 0.03;
            self.draw_pill_button(
                D2D_RECT_F {
                    left: rx,
                    top: y,
                    right: rx + 54.0,
                    bottom: y + 24.0,
                },
                lbl,
                if active { accent_brush } else { badge_brush },
                if active { &accent_fg_brush } else { muted_brush },
                shadow_brush,
                HitAction::SetPlaybackRate(val),
            )?;
            rx += 60.0;
        }
        y += 34.0;

        let sleep_title = match state.sleep_remaining_secs {
            Some(secs) => format!("Sleep Timer (Sisa {}:{:02})", secs / 60, secs % 60),
            None => "Sleep Timer (Jeda Otomatis)".to_string(),
        };
        self.draw_shadowed_text(
            &sleep_title,
            &self.fmt_small_left,
            pad,
            y,
            content_w,
            18.0,
            active_brush,
            shadow_brush,
        )?;
        y += 22.0;
        let sleeps = [("Mati", 0u32, 48.0), ("15m", 15, 48.0), ("30m", 30, 48.0), ("45m", 45, 48.0), ("60m", 60, 48.0)];
        let mut sx = pad;
        for (lbl, mins, bw) in sleeps {
            let is_off_active = mins == 0 && state.sleep_remaining_secs.is_none();
            self.draw_pill_button(
                D2D_RECT_F {
                    left: sx,
                    top: y,
                    right: sx + bw,
                    bottom: y + 24.0,
                },
                lbl,
                if is_off_active { accent_brush } else { badge_brush },
                if is_off_active { &accent_fg_brush } else { muted_brush },
                shadow_brush,
                HitAction::SetSleepTimer(mins),
            )?;
            sx += bw + 6.0;
        }
        y += 34.0;

        self.draw_shadowed_text(
            "Ukuran Teks Lirik",
            &self.fmt_small_left,
            pad,
            y,
            content_w,
            18.0,
            active_brush,
            shadow_brush,
        )?;
        y += 22.0;
        let scales = [("Kecil", 0.85f32, 56.0), ("Normal", 1.0, 64.0), ("Besar", 1.20, 58.0)];
        let mut scx = pad;
        for (lbl, sc, bw) in scales {
            let active = (state.lyric_font_scale - sc).abs() < 0.06;
            self.draw_pill_button(
                D2D_RECT_F {
                    left: scx,
                    top: y,
                    right: scx + bw,
                    bottom: y + 24.0,
                },
                lbl,
                if active { accent_brush } else { badge_brush },
                if active { &accent_fg_brush } else { muted_brush },
                shadow_brush,
                HitAction::SetLyricScale(sc),
            )?;
            scx += bw + 6.0;
        }
        y += 34.0;

        let off_title = format!("Sinkronisasi Lirik Lagu Ini: {:+} ms", state.lyric_offset_ms);
        self.draw_shadowed_text(
            &off_title,
            &self.fmt_small_left,
            pad,
            y,
            content_w,
            18.0,
            active_brush,
            shadow_brush,
        )?;
        y += 22.0;
        let offsets = [
            ("-250ms", HitAction::AdjustOffset(-250), 58.0),
            ("-50ms", HitAction::AdjustOffset(-50), 52.0),
            ("0ms", HitAction::ResetOffset, 44.0),
            ("+50ms", HitAction::AdjustOffset(50), 54.0),
            ("+250ms", HitAction::AdjustOffset(250), 60.0),
        ];
        let mut ox = pad;
        for (lbl, act, bw) in offsets {
            self.draw_pill_button(
                D2D_RECT_F {
                    left: ox,
                    top: y,
                    right: ox + bw,
                    bottom: y + 24.0,
                },
                lbl,
                badge_brush,
                active_brush,
                shadow_brush,
                act,
            )?;
            ox += bw + 6.0;
        }
        y += 34.0;

        self.draw_pill_button(
            D2D_RECT_F {
                left: pad,
                top: y,
                right: pad + 126.0,
                bottom: y + 26.0,
            },
            if state.always_on_top {
                "✓ Always on Top"
            } else {
                "Always on Top"
            },
            if state.always_on_top {
                accent_brush
            } else {
                badge_brush
            },
            if state.always_on_top {
                &accent_fg_brush
            } else {
                active_brush
            },
            shadow_brush,
            HitAction::ToggleAlwaysOnTop,
        )?;
        self.draw_pill_button(
            D2D_RECT_F {
                left: pad + 134.0,
                top: y,
                right: pad + 286.0,
                bottom: y + 26.0,
            },
            if state.autostart {
                "✓ Autostart Windows"
            } else {
                "Autostart Windows"
            },
            if state.autostart {
                accent_brush
            } else {
                badge_brush
            },
            if state.autostart {
                &accent_fg_brush
            } else {
                active_brush
            },
            shadow_brush,
            HitAction::ToggleAutostart,
        )?;
        y += 36.0;

        let cookie_lbl = if state.has_cookie {
            "Cookie YTM: Terpasang (DPAPI)"
        } else {
            "Cookie YTM (Opsional): Belum ada"
        };
        self.draw_shadowed_text(
            cookie_lbl,
            &self.fmt_small_left,
            pad,
            y,
            content_w,
            18.0,
            muted_brush,
            shadow_brush,
        )?;
        y += 22.0;

        self.draw_pill_button(
            D2D_RECT_F {
                left: pad,
                top: y,
                right: pad + 156.0,
                bottom: y + 26.0,
            },
            "Tempel Cookie Clipboard",
            badge_brush,
            active_brush,
            shadow_brush,
            HitAction::PasteCookieClipboard,
        )?;
        if state.has_cookie {
            self.draw_pill_button(
                D2D_RECT_F {
                    left: pad + 162.0,
                    top: y,
                    right: pad + 220.0,
                    bottom: y + 26.0,
                },
                "Hapus",
                badge_brush,
                muted_brush,
                shadow_brush,
                HitAction::ClearCookie,
            )?;
        }
        y += 34.0;

        let sp_lbl = if state.spotify_connecting {
            "Spotify: Menunggu login di browser...".to_string()
        } else if state.spotify_connected {
            format!("Spotify: Terhubung ({})", state.spotify_user_name)
        } else if !state.spotify_client_id_hint.is_empty() {
            format!(
                "Spotify: Client ID ({}) · Belum terhubung",
                state.spotify_client_id_hint
            )
        } else {
            "Spotify (OAuth PKCE): Belum dihubungkan".to_string()
        };
        self.draw_shadowed_text(
            &sp_lbl,
            &self.fmt_small_left,
            pad,
            y,
            content_w,
            18.0,
            if state.spotify_connected { accent_brush } else { active_brush },
            shadow_brush,
        )?;
        y += 20.0;
        self.draw_shadowed_text(
            "Redirect URI: http://127.0.0.1:28941/callback",
            &self.fmt_sub,
            pad,
            y,
            content_w,
            18.0,
            muted_brush,
            shadow_brush,
        )?;
        y += 22.0;

        self.draw_pill_button(
            D2D_RECT_F {
                left: pad,
                top: y,
                right: pad + 84.0,
                bottom: y + 26.0,
            },
            "Tempel ID",
            badge_brush,
            active_brush,
            shadow_brush,
            HitAction::PasteSpotifyClientId,
        )?;
        self.draw_pill_button(
            D2D_RECT_F {
                left: pad + 90.0,
                top: y,
                right: pad + 164.0,
                bottom: y + 26.0,
            },
            "Salin URI",
            badge_brush,
            active_brush,
            shadow_brush,
            HitAction::CopySpotifyRedirectUri,
        )?;
        if state.spotify_connected {
            self.draw_pill_button(
                D2D_RECT_F {
                    left: pad + 170.0,
                    top: y,
                    right: pad + 256.0,
                    bottom: y + 26.0,
                },
                "Putuskan",
                badge_brush,
                muted_brush,
                shadow_brush,
                HitAction::DisconnectSpotify,
            )?;
        } else {
            self.draw_pill_button(
                D2D_RECT_F {
                    left: pad + 170.0,
                    top: y,
                    right: pad + 256.0,
                    bottom: y + 26.0,
                },
                "Hubungkan",
                accent_brush,
                &accent_fg_brush,
                shadow_brush,
                HitAction::ConnectSpotify,
            )?;
        }
        y += 34.0;

        self.draw_pill_button(
            D2D_RECT_F {
                left: pad,
                top: y,
                right: pad + 126.0,
                bottom: y + 26.0,
            },
            "Update yt-dlp",
            badge_brush,
            active_brush,
            shadow_brush,
            HitAction::UpdateYtdlp,
        )?;
        if !state.status_line.is_empty() {
            self.draw_shadowed_text(
                state.status_line,
                &self.fmt_sub,
                pad + 134.0,
                y + 3.0,
                (w - pad * 2.0 - 134.0).max(40.0),
                20.0,
                muted_brush,
                shadow_brush,
            )?;
        }
        y += 34.0;

        self.draw_shadowed_text(
            "Pintasan: Spasi Play · ←/→ ±5d · ↑/↓ Vol · M Bisu · Ctrl+F Cari · Tab Pindah Tab",
            &self.fmt_sub,
            pad,
            y,
            (w - pad * 2.0).max(120.0),
            20.0,
            muted_brush,
            shadow_brush,
        )?;

        self.d2d_context.PopAxisAlignedClip();
        Ok(())
    }

    #[allow(clippy::too_many_arguments)]
    unsafe fn render_bottom_controls(
        &mut self,
        w: f32,
        h: f32,
        state: &RenderState<'_>,
        active_brush: &ID2D1SolidColorBrush,
        muted_brush: &ID2D1SolidColorBrush,
        shadow_brush: &ID2D1SolidColorBrush,
        accent_brush: &ID2D1SolidColorBrush,
        _elevated_brush: &ID2D1SolidColorBrush,
        badge_brush: &ID2D1SolidColorBrush,
        track_brush: &ID2D1SolidColorBrush,
    ) -> Result<()> {
        let inset = if state.is_maximized { 0.0 } else { 1.0 };
        let radius = if state.is_maximized {
            0.0
        } else {
            state.theme.corner_radius
        };
        let bar_top = h - 72.0;
        let bar_bottom = (h - inset).max(bar_top + 40.0);
        let bar_left = inset;
        let bar_right = (w - inset).max(inset + 60.0);

        let bar_brush = self
            .d2d_context
            .CreateSolidColorBrush(&state.theme.player_bar_bg, None)?;
        self.fill_bottom_rounded_strip(
            bar_left,
            bar_top,
            bar_right,
            bar_bottom,
            radius,
            &bar_brush,
        );

        let hover_brush = self.make_hover_brush(&state.theme)?;
        let accent_fg_brush = self
            .d2d_context
            .CreateSolidColorBrush(&state.theme.accent_fg, None)?;

        // Seek bar penuh sepanjang sisi atas player bar
        let bar_w = (bar_right - bar_left).max(40.0);
        let progress = if state.duration_ms > 0 {
            (state.position_ms as f32 / state.duration_ms as f32).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let seek_hit = D2D_RECT_F {
            left: bar_left,
            top: bar_top - 8.0,
            right: bar_right,
            bottom: bar_top + 10.0,
        };
        self.hit_zones.push((seek_hit, HitAction::SeekBar(seek_hit)));

        let track_rect = D2D_RECT_F {
            left: bar_left,
            top: bar_top - 0.5,
            right: bar_right,
            bottom: bar_top + 2.5,
        };
        self.d2d_context.FillRectangle(&track_rect, track_brush);
        let fill_x = bar_left + (bar_w * progress).clamp(0.0, bar_w);
        if fill_x > bar_left {
            let fill_rect = D2D_RECT_F {
                left: bar_left,
                top: bar_top - 0.5,
                right: fill_x,
                bottom: bar_top + 2.5,
            };
            self.d2d_context.FillRectangle(&fill_rect, accent_brush);
        }
        let seek_hovered = is_hovered(seek_hit, state.hover_pos);
        if progress > 0.0 || seek_hovered {
            let knob_halo = self.d2d_context.CreateSolidColorBrush(
                &D2D1_COLOR_F {
                    a: if seek_hovered { 0.34 } else { 0.22 },
                    ..state.theme.accent
                },
                None,
            )?;
            let halo_e = D2D1_ELLIPSE {
                point: Vector2 { x: fill_x, y: bar_top + 1.0 },
                radiusX: if seek_hovered { 9.5 } else { 8.0 },
                radiusY: if seek_hovered { 9.5 } else { 8.0 },
            };
            self.d2d_context.FillEllipse(&halo_e, &knob_halo);
            let knob = D2D1_ELLIPSE {
                point: Vector2 { x: fill_x, y: bar_top + 1.0 },
                radiusX: if seek_hovered { 5.8 } else { 4.2 },
                radiusY: if seek_hovered { 5.8 } else { 4.2 },
            };
            self.d2d_context.FillEllipse(&knob, accent_brush);
        }

        let row_cy = bar_top + 36.0;

        // 1. Zona Kanan: quick view icons + volume slider (dihitung duluan untuk batas aman tengah)
        let show_quick_views = w >= 720.0;
        let quick_views_w = if show_quick_views { 132.0 } else { 0.0 };
        let show_vol = w >= 430.0;
        let vol_slider_w = if w >= 600.0 { 72.0 } else { 48.0 };
        let vol_group_w = if show_vol { 24.0 + vol_slider_w + 8.0 } else { 0.0 };
        let right_margin = 16.0;
        let right_zone_left = w - right_margin - quick_views_w - vol_group_w;

        if show_vol {
            let vol_right = w - right_margin - quick_views_w - if show_quick_views { 10.0 } else { 0.0 };
            let vol_left = vol_right - vol_slider_w;
            let spk_x = vol_left - 14.0;
            let spk_hit = D2D_RECT_F {
                left: spk_x - 10.0,
                top: row_cy - 12.0,
                right: spk_x + 10.0,
                bottom: row_cy + 12.0,
            };
            if is_hovered(spk_hit, state.hover_pos) {
                let rr = D2D1_ROUNDED_RECT {
                    rect: spk_hit,
                    radiusX: 5.0,
                    radiusY: 5.0,
                };
                self.d2d_context.FillRoundedRectangle(&rr, &hover_brush);
            }
            self.hit_zones.push((spk_hit, HitAction::ToggleMute));
            self.draw_speaker_icon(
                spk_x,
                row_cy,
                state.is_muted,
                if state.is_muted { accent_brush } else { muted_brush },
            );

            let vol_hit = D2D_RECT_F {
                left: vol_left,
                top: row_cy - 10.0,
                right: vol_right,
                bottom: row_cy + 10.0,
            };
            self.hit_zones.push((vol_hit, HitAction::VolumeBar(vol_hit)));
            let v_track = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: vol_left,
                    top: row_cy - 1.5,
                    right: vol_right,
                    bottom: row_cy + 1.5,
                },
                radiusX: 1.5,
                radiusY: 1.5,
            };
            self.d2d_context.FillRoundedRectangle(&v_track, track_brush);
            let vw = ((vol_right - vol_left) * state.volume.clamp(0.0, 1.0)).max(3.0);
            let v_fill = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: vol_left,
                    top: row_cy - 1.5,
                    right: vol_left + vw,
                    bottom: row_cy + 1.5,
                },
                radiusX: 1.5,
                radiusY: 1.5,
            };
            self.d2d_context.FillRoundedRectangle(
                &v_fill,
                if state.is_muted { muted_brush } else { active_brush },
            );
            let vol_knob = D2D1_ELLIPSE {
                point: Vector2 { x: vol_left + vw, y: row_cy },
                radiusX: if is_hovered(vol_hit, state.hover_pos) { 5.0 } else { 3.5 },
                radiusY: if is_hovered(vol_hit, state.hover_pos) { 5.0 } else { 3.5 },
            };
            self.d2d_context.FillEllipse(&vol_knob, active_brush);
        }

        if show_quick_views {
            let views = [
                ActiveView::Lyrics,
                ActiveView::Search,
                ActiveView::Local,
                ActiveView::Queue,
                ActiveView::Settings,
            ];
            let mut vx = w - right_margin - quick_views_w + 4.0;
            for v in views {
                let icon_r = D2D_RECT_F {
                    left: vx,
                    top: row_cy - 13.0,
                    right: vx + 24.0,
                    bottom: row_cy + 13.0,
                };
                let hovered = is_hovered(icon_r, state.hover_pos);
                let active = state.view == v;
                if hovered || active {
                    let rr = D2D1_ROUNDED_RECT {
                        rect: icon_r,
                        radiusX: 6.0,
                        radiusY: 6.0,
                    };
                    self.d2d_context.FillRoundedRectangle(&rr, &hover_brush);
                }
                self.hit_zones.push((icon_r, HitAction::SwitchView(v)));
                self.draw_view_quick_icon(
                    icon_r,
                    v,
                    if active {
                        accent_brush
                    } else if hovered {
                        active_brush
                    } else {
                        muted_brush
                    },
                );
                if active {
                    let dot = D2D1_ELLIPSE {
                        point: Vector2 { x: vx + 12.0, y: row_cy + 10.5 },
                        radiusX: 1.8,
                        radiusY: 1.8,
                    };
                    self.d2d_context.FillEllipse(&dot, accent_brush);
                }
                vx += 26.0;
            }
        }

        // 2. Zona Kiri: mini cover + judul/artis + icon hati (simpan) + icon menu ⋮
        let mut left_zone_end = 16.0;
        if w >= 540.0 {
            let thumb_s = 38.0;
            let thumb_rect = D2D_RECT_F {
                left: 16.0,
                top: row_cy - thumb_s * 0.5,
                right: 16.0 + thumb_s,
                bottom: row_cy + thumb_s * 0.5,
            };
            self.draw_vinyl_cover(
                thumb_rect,
                5.0,
                0.0,
                false,
                state,
                accent_brush,
                badge_brush,
            )?;

            let text_x = thumb_rect.right + 10.0;
            let actions_w = if state.current_track.is_some() { 50.0 } else { 24.0 };
            let max_left_block = (w * 0.29).clamp(150.0, 250.0);
            let text_w = (max_left_block - (text_x - 16.0) - actions_w).clamp(58.0, 158.0);
            let t_title = state
                .current_track
                .map(|t| t.title.as_str())
                .unwrap_or("OnePlay");
            let t_artist = state
                .current_track
                .map(|t| t.artist.as_str())
                .unwrap_or("Siap memutar");
            self.draw_shadowed_text(
                t_title,
                &self.fmt_small_left,
                text_x,
                row_cy - 15.0,
                text_w,
                18.0,
                active_brush,
                shadow_brush,
            )?;
            self.draw_shadowed_text(
                t_artist,
                &self.fmt_sub,
                text_x,
                row_cy + 1.0,
                text_w,
                16.0,
                muted_brush,
                shadow_brush,
            )?;

            let mut ax = text_x + text_w + 6.0;
            if state.current_track.is_some() {
                let fav_r = D2D_RECT_F {
                    left: ax,
                    top: row_cy - 12.0,
                    right: ax + 24.0,
                    bottom: row_cy + 12.0,
                };
                if is_hovered(fav_r, state.hover_pos) {
                    let rr = D2D1_ROUNDED_RECT {
                        rect: fav_r,
                        radiusX: 6.0,
                        radiusY: 6.0,
                    };
                    self.d2d_context.FillRoundedRectangle(&rr, &hover_brush);
                }
                self.hit_zones
                    .push((fav_r, HitAction::SaveCurrentTrackFavorite));
                self.draw_heart_icon(
                    fav_r,
                    false,
                    if is_hovered(fav_r, state.hover_pos) {
                        accent_brush
                    } else {
                        muted_brush
                    },
                );
                ax += 26.0;
            }

            let more_r = D2D_RECT_F {
                left: ax,
                top: row_cy - 12.0,
                right: ax + 20.0,
                bottom: row_cy + 12.0,
            };
            if is_hovered(more_r, state.hover_pos) {
                let rr = D2D1_ROUNDED_RECT {
                    rect: more_r,
                    radiusX: 6.0,
                    radiusY: 6.0,
                };
                self.d2d_context.FillRoundedRectangle(&rr, &hover_brush);
            }
            self.hit_zones.push((more_r, HitAction::ToggleNavMenu));
            self.draw_dots_icon(
                more_r,
                true,
                if state.nav_menu_open || is_hovered(more_r, state.hover_pos) {
                    active_brush
                } else {
                    muted_brush
                },
            );
            left_zone_end = more_r.right + 10.0;
        }

        // 3. Zona Tengah: Shuffle · Prev · Play/Pause bulat kontras tinggi · Next · Repeat · 0:10 / 3:22
        let center_min = left_zone_end + 106.0;
        let center_max = (right_zone_left - 106.0).max(center_min);
        let center_x = (w * 0.5).clamp(center_min, center_max);
        let btn_step = if center_max - center_min < 60.0 && w < 520.0 {
            32.0
        } else {
            38.0
        };

        let shuf_r = D2D_RECT_F {
            left: center_x - btn_step * 2.0 - 14.0,
            top: row_cy - 13.0,
            right: center_x - btn_step * 2.0 + 14.0,
            bottom: row_cy + 13.0,
        };
        if state.shuffle || is_hovered(shuf_r, state.hover_pos) {
            let rr = D2D1_ROUNDED_RECT {
                rect: shuf_r,
                radiusX: 6.0,
                radiusY: 6.0,
            };
            self.d2d_context.FillRoundedRectangle(
                &rr,
                if state.shuffle { badge_brush } else { &hover_brush },
            );
        }
        self.hit_zones.push((shuf_r, HitAction::ToggleShuffle));
        self.draw_shuffle_icon(
            shuf_r,
            if state.shuffle {
                accent_brush
            } else if is_hovered(shuf_r, state.hover_pos) {
                active_brush
            } else {
                muted_brush
            },
        );

        let prev_r = D2D_RECT_F {
            left: center_x - btn_step - 15.0,
            top: row_cy - 14.0,
            right: center_x - btn_step + 15.0,
            bottom: row_cy + 14.0,
        };
        if is_hovered(prev_r, state.hover_pos) {
            let rr = D2D1_ROUNDED_RECT {
                rect: prev_r,
                radiusX: 7.0,
                radiusY: 7.0,
            };
            self.d2d_context.FillRoundedRectangle(&rr, &hover_brush);
        }
        self.hit_zones.push((prev_r, HitAction::PrevTrack));
        self.draw_skip_icon(prev_r, false, active_brush);

        // Tombol Play/Pause bulat kontras tinggi (lingkaran putih terang di tema gelap)
        let play_radius = 19.0;
        let play_r = D2D_RECT_F {
            left: center_x - play_radius,
            top: row_cy - play_radius,
            right: center_x + play_radius,
            bottom: row_cy + play_radius,
        };
        let play_center = Vector2 { x: center_x, y: row_cy };
        let play_hovered = is_hovered(play_r, state.hover_pos);
        let (play_bg_c, play_fg_c) = if state.theme.player_bar_is_dark {
            (
                D2D1_COLOR_F {
                    r: 0.96,
                    g: 0.96,
                    b: 0.98,
                    a: if play_hovered { 1.0 } else { 0.94 },
                },
                D2D1_COLOR_F {
                    r: 0.08,
                    g: 0.08,
                    b: 0.10,
                    a: 1.0,
                },
            )
        } else {
            (
                D2D1_COLOR_F {
                    r: 0.10,
                    g: 0.13,
                    b: 0.20,
                    a: if play_hovered { 1.0 } else { 0.92 },
                },
                D2D1_COLOR_F {
                    r: 0.98,
                    g: 0.99,
                    b: 1.0,
                    a: 1.0,
                },
            )
        };
        let play_bg_b = self.d2d_context.CreateSolidColorBrush(&play_bg_c, None)?;
        let play_fg_b = self.d2d_context.CreateSolidColorBrush(&play_fg_c, None)?;
        let play_e = D2D1_ELLIPSE {
            point: play_center,
            radiusX: play_radius,
            radiusY: play_radius,
        };
        self.d2d_context.FillEllipse(&play_e, &play_bg_b);
        self.hit_zones.push((play_r, HitAction::TogglePlayPause));
        self.draw_play_pause_icon(play_r, state.is_playing, &play_fg_b);

        let next_r = D2D_RECT_F {
            left: center_x + btn_step - 15.0,
            top: row_cy - 14.0,
            right: center_x + btn_step + 15.0,
            bottom: row_cy + 14.0,
        };
        if is_hovered(next_r, state.hover_pos) {
            let rr = D2D1_ROUNDED_RECT {
                rect: next_r,
                radiusX: 7.0,
                radiusY: 7.0,
            };
            self.d2d_context.FillRoundedRectangle(&rr, &hover_brush);
        }
        self.hit_zones.push((next_r, HitAction::NextTrack));
        self.draw_skip_icon(next_r, true, active_brush);

        let rep_r = D2D_RECT_F {
            left: center_x + btn_step * 2.0 - 14.0,
            top: row_cy - 13.0,
            right: center_x + btn_step * 2.0 + 14.0,
            bottom: row_cy + 13.0,
        };
        if state.repeat != RepeatMode::Off || is_hovered(rep_r, state.hover_pos) {
            let rr = D2D1_ROUNDED_RECT {
                rect: rep_r,
                radiusX: 6.0,
                radiusY: 6.0,
            };
            self.d2d_context.FillRoundedRectangle(
                &rr,
                if state.repeat != RepeatMode::Off {
                    badge_brush
                } else {
                    &hover_brush
                },
            );
        }
        self.hit_zones.push((rep_r, HitAction::CycleRepeat));
        self.draw_repeat_icon(
            rep_r,
            state.repeat,
            if state.repeat != RepeatMode::Off {
                accent_brush
            } else if is_hovered(rep_r, state.hover_pos) {
                active_brush
            } else {
                muted_brush
            },
        );

        let time_x = rep_r.right + 12.0;
        let time_avail = right_zone_left - time_x - 8.0;
        if time_avail >= 72.0 {
            let time_txt = format!("{} / {}", format_ms(state.position_ms), format_ms(state.duration_ms));
            self.draw_shadowed_text(
                &time_txt,
                &self.fmt_sub,
                time_x,
                row_cy - 8.0,
                time_avail.min(92.0),
                16.0,
                muted_brush,
                shadow_brush,
            )?;
        } else if w < 540.0 {
            let time_txt = format_ms(state.position_ms);
            self.draw_shadowed_text(
                &time_txt,
                &self.fmt_sub,
                14.0,
                bar_top + 6.0,
                48.0,
                16.0,
                muted_brush,
                shadow_brush,
            )?;
        }

        let _ = accent_fg_brush;
        Ok(())
    }

    unsafe fn make_three_stop_gradient(
        &self,
        start: Vector2,
        end: Vector2,
        c0: D2D1_COLOR_F,
        c_mid: D2D1_COLOR_F,
        c1: D2D1_COLOR_F,
    ) -> Result<ID2D1LinearGradientBrush> {
        let stops = [
            D2D1_GRADIENT_STOP { position: 0.0, color: c0 },
            D2D1_GRADIENT_STOP { position: 0.5, color: c_mid },
            D2D1_GRADIENT_STOP { position: 1.0, color: c1 },
        ];
        let coll = ID2D1RenderTarget::CreateGradientStopCollection(
            &self.d2d_context,
            &stops,
            D2D1_GAMMA(0),
            D2D1_EXTEND_MODE_CLAMP,
        )?;
        let props = D2D1_LINEAR_GRADIENT_BRUSH_PROPERTIES {
            startPoint: start,
            endPoint: end,
        };
        Ok(self.d2d_context.CreateLinearGradientBrush(&props, None, &coll)?)
    }

    unsafe fn make_radial_orb(
        &self,
        center: Vector2,
        rx: f32,
        ry: f32,
        inner: D2D1_COLOR_F,
    ) -> Result<ID2D1RadialGradientBrush> {
        let stops = [
            D2D1_GRADIENT_STOP { position: 0.0, color: inner },
            D2D1_GRADIENT_STOP {
                position: 1.0,
                color: D2D1_COLOR_F { a: 0.0, ..inner },
            },
        ];
        let coll = ID2D1RenderTarget::CreateGradientStopCollection(
            &self.d2d_context,
            &stops,
            D2D1_GAMMA(0),
            D2D1_EXTEND_MODE_CLAMP,
        )?;
        let props = D2D1_RADIAL_GRADIENT_BRUSH_PROPERTIES {
            center,
            gradientOriginOffset: Vector2 { x: 0.0, y: 0.0 },
            radiusX: rx.max(1.0),
            radiusY: ry.max(1.0),
        };
        Ok(self.d2d_context.CreateRadialGradientBrush(&props, None, &coll)?)
    }

    unsafe fn make_card_border_brush(
        &self,
        theme: &crate::ui::theme::ThemeColors,
    ) -> Result<ID2D1SolidColorBrush> {
        Ok(self
            .d2d_context
            .CreateSolidColorBrush(&theme.card_border, None)?)
    }

    unsafe fn draw_cat_brand_mark<P3>(
        &self,
        cx: f32,
        cy: f32,
        size: f32,
        brush: P3,
    ) where
        P3: windows::core::Param<ID2D1Brush>,
    {
        let r = size * 0.5;
        if let Ok(geo) = self.d2d_factory.CreatePathGeometry() {
            if let Ok(sink) = geo.Open() {
                sink.BeginFigure(
                    Vector2 { x: cx - r * 0.72, y: cy + r * 0.48 },
                    D2D1_FIGURE_BEGIN_FILLED,
                );
                sink.AddLine(Vector2 { x: cx - r * 0.85, y: cy - r * 0.15 });
                sink.AddLine(Vector2 { x: cx - r * 0.72, y: cy - r * 0.92 });
                sink.AddLine(Vector2 { x: cx - r * 0.25, y: cy - r * 0.45 });
                sink.AddLine(Vector2 { x: cx + r * 0.25, y: cy - r * 0.45 });
                sink.AddLine(Vector2 { x: cx + r * 0.72, y: cy - r * 0.92 });
                sink.AddLine(Vector2 { x: cx + r * 0.85, y: cy - r * 0.15 });
                sink.AddLine(Vector2 { x: cx + r * 0.72, y: cy + r * 0.48 });
                sink.AddLine(Vector2 { x: cx, y: cy + r * 0.74 });
                sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                if sink.Close().is_ok() {
                    self.d2d_context.FillGeometry(&geo, brush, None);
                }
            }
        }
    }

    unsafe fn draw_eq_bars<P4>(
        &self,
        x: f32,
        cy: f32,
        is_playing: bool,
        position_ms: u64,
        brush: P4,
    ) where
        P4: windows::core::Param<ID2D1Brush> + Copy,
    {
        let static_h = [3.5f32, 6.0, 4.5, 3.0];
        let t = position_ms as f32 * 0.0085;
        for (idx, &base_h) in static_h.iter().enumerate() {
            let bh = if is_playing {
                4.0 + 9.0 * (t + idx as f32 * 1.45).sin().abs()
            } else {
                base_h
            };
            let bx = x + idx as f32 * 4.2;
            let half = bh * 0.5;
            let bar = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: bx,
                    top: cy - half,
                    right: bx + 2.4,
                    bottom: cy + half,
                },
                radiusX: 1.2,
                radiusY: 1.2,
            };
            self.d2d_context.FillRoundedRectangle(&bar, brush);
        }
    }

    unsafe fn draw_shuffle_icon(
        &self,
        rect: D2D_RECT_F,
        brush: &ID2D1SolidColorBrush,
    ) {
        let cx = (rect.left + rect.right) * 0.5;
        let cy = (rect.top + rect.bottom) * 0.5;
        self.d2d_context.DrawLine(
            Vector2 { x: cx - 6.0, y: cy - 3.5 },
            Vector2 { x: cx - 2.0, y: cy - 3.5 },
            brush,
            1.4,
            None,
        );
        self.d2d_context.DrawLine(
            Vector2 { x: cx - 2.0, y: cy - 3.5 },
            Vector2 { x: cx + 2.0, y: cy + 3.5 },
            brush,
            1.4,
            None,
        );
        self.d2d_context.DrawLine(
            Vector2 { x: cx + 2.0, y: cy + 3.5 },
            Vector2 { x: cx + 5.5, y: cy + 3.5 },
            brush,
            1.4,
            None,
        );
        self.d2d_context.DrawLine(
            Vector2 { x: cx - 6.0, y: cy + 3.5 },
            Vector2 { x: cx - 2.0, y: cy + 3.5 },
            brush,
            1.4,
            None,
        );
        self.d2d_context.DrawLine(
            Vector2 { x: cx - 2.0, y: cy + 3.5 },
            Vector2 { x: cx + 2.0, y: cy - 3.5 },
            brush,
            1.4,
            None,
        );
        self.d2d_context.DrawLine(
            Vector2 { x: cx + 2.0, y: cy - 3.5 },
            Vector2 { x: cx + 5.5, y: cy - 3.5 },
            brush,
            1.4,
            None,
        );
        self.fill_triangle(
            Vector2 { x: cx + 4.5, y: cy - 5.5 },
            Vector2 { x: cx + 7.2, y: cy - 3.5 },
            Vector2 { x: cx + 4.5, y: cy - 1.5 },
            brush,
        );
        self.fill_triangle(
            Vector2 { x: cx + 4.5, y: cy + 1.5 },
            Vector2 { x: cx + 7.2, y: cy + 3.5 },
            Vector2 { x: cx + 4.5, y: cy + 5.5 },
            brush,
        );
    }

    unsafe fn draw_repeat_icon(
        &self,
        rect: D2D_RECT_F,
        mode: RepeatMode,
        brush: &ID2D1SolidColorBrush,
    ) {
        let cx = (rect.left + rect.right) * 0.5;
        let cy = (rect.top + rect.bottom) * 0.5;
        let loop_r = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left: cx - 5.5,
                top: cy - 3.5,
                right: cx + 5.5,
                bottom: cy + 3.5,
            },
            radiusX: 2.5,
            radiusY: 2.5,
        };
        self.d2d_context.DrawRoundedRectangle(&loop_r, brush, 1.4, None);
        self.fill_triangle(
            Vector2 { x: cx + 1.5, y: cy - 5.5 },
            Vector2 { x: cx + 4.5, y: cy - 3.5 },
            Vector2 { x: cx + 1.5, y: cy - 1.5 },
            brush,
        );
        if mode == RepeatMode::One {
            let dot = D2D1_ELLIPSE {
                point: Vector2 { x: cx, y: cy },
                radiusX: 1.6,
                radiusY: 1.6,
            };
            self.d2d_context.FillEllipse(&dot, brush);
        }
    }

    unsafe fn draw_vinyl_cover(
        &self,
        rect: D2D_RECT_F,
        radius: f32,
        vinyl_peek: f32,
        show_halo: bool,
        state: &RenderState<'_>,
        accent_brush: &ID2D1SolidColorBrush,
        badge_brush: &ID2D1SolidColorBrush,
    ) -> Result<()> {
        let size = (rect.bottom - rect.top).max(16.0);
        if show_halo {
            let halo_center = Vector2 {
                x: (rect.left + rect.right) * 0.5 + vinyl_peek * 0.25,
                y: (rect.top + rect.bottom) * 0.5,
            };
            let halo = self.make_radial_orb(
                halo_center,
                size * 0.72,
                size * 0.72,
                D2D1_COLOR_F {
                    a: 0.20,
                    ..state.theme.accent
                },
            )?;
            let halo_e = D2D1_ELLIPSE {
                point: halo_center,
                radiusX: size * 0.72,
                radiusY: size * 0.72,
            };
            self.d2d_context.FillEllipse(&halo_e, &halo);
        }

        if vinyl_peek > 1.0 && (state.current_track.is_some() || self.cover_bitmap.is_some()) {
            let disc_r = size * 0.46;
            let disc_cx = rect.right - disc_r + vinyl_peek;
            let disc_cy = (rect.top + rect.bottom) * 0.5;
            let disc_e = D2D1_ELLIPSE {
                point: Vector2 { x: disc_cx, y: disc_cy },
                radiusX: disc_r,
                radiusY: disc_r,
            };
            let onyx = self.d2d_context.CreateSolidColorBrush(
                &D2D1_COLOR_F {
                    r: 0.08,
                    g: 0.08,
                    b: 0.09,
                    a: 0.96,
                },
                None,
            )?;
            self.d2d_context.FillEllipse(&disc_e, &onyx);

            let rim_b = self.d2d_context.CreateSolidColorBrush(
                &D2D1_COLOR_F {
                    r: 1.0,
                    g: 1.0,
                    b: 1.0,
                    a: 0.14,
                },
                None,
            )?;
            self.d2d_context.DrawEllipse(&disc_e, &rim_b, 1.0, None);

            let groove_b = self.d2d_context.CreateSolidColorBrush(
                &D2D1_COLOR_F {
                    r: 1.0,
                    g: 1.0,
                    b: 1.0,
                    a: 0.07,
                },
                None,
            )?;
            for factor in [0.80f32, 0.62] {
                let g_e = D2D1_ELLIPSE {
                    point: Vector2 { x: disc_cx, y: disc_cy },
                    radiusX: disc_r * factor,
                    radiusY: disc_r * factor,
                };
                self.d2d_context.DrawEllipse(&g_e, &groove_b, 0.8, None);
            }

            let angle = if state.is_playing {
                state.position_ms as f32 * 0.0016
            } else {
                0.6
            };
            let (s, c) = angle.sin_cos();
            let sheen_b = self.d2d_context.CreateSolidColorBrush(
                &D2D1_COLOR_F {
                    r: 1.0,
                    g: 1.0,
                    b: 1.0,
                    a: 0.18,
                },
                None,
            )?;
            self.d2d_context.DrawLine(
                Vector2 {
                    x: disc_cx + c * (disc_r * 0.42),
                    y: disc_cy + s * (disc_r * 0.42),
                },
                Vector2 {
                    x: disc_cx + c * (disc_r * 0.90),
                    y: disc_cy + s * (disc_r * 0.90),
                },
                &sheen_b,
                1.2,
                None,
            );
            self.d2d_context.DrawLine(
                Vector2 {
                    x: disc_cx - c * (disc_r * 0.42),
                    y: disc_cy - s * (disc_r * 0.42),
                },
                Vector2 {
                    x: disc_cx - c * (disc_r * 0.90),
                    y: disc_cy - s * (disc_r * 0.90),
                },
                &sheen_b,
                1.2,
                None,
            );

            let label_r = (disc_r * 0.34).max(5.0);
            let label_e = D2D1_ELLIPSE {
                point: Vector2 { x: disc_cx, y: disc_cy },
                radiusX: label_r,
                radiusY: label_r,
            };
            self.d2d_context.FillEllipse(&label_e, accent_brush);

            let spindle_e = D2D1_ELLIPSE {
                point: Vector2 { x: disc_cx, y: disc_cy },
                radiusX: (disc_r * 0.08).clamp(1.8, 3.2),
                radiusY: (disc_r * 0.08).clamp(1.8, 3.2),
            };
            self.d2d_context.FillEllipse(&spindle_e, &onyx);
        }

        let rr = D2D1_ROUNDED_RECT {
            rect,
            radiusX: radius,
            radiusY: radius,
        };
        if let Some(bmp) = &self.cover_bitmap {
            self.d2d_context.DrawBitmap(
                bmp,
                Some(&rect),
                1.0,
                D2D1_INTERPOLATION_MODE_HIGH_QUALITY_CUBIC,
                None,
                None,
            );
            let frame_rim = self.d2d_context.CreateSolidColorBrush(
                &state.theme.card_border,
                None,
            )?;
            self.d2d_context.DrawRoundedRectangle(&rr, &frame_rim, 1.0, None);
        } else {
            let ph_tint = self.d2d_context.CreateSolidColorBrush(
                &state.theme.accent_tint,
                None,
            )?;
            self.d2d_context.FillRoundedRectangle(&rr, badge_brush);
            self.d2d_context.FillRoundedRectangle(&rr, &ph_tint);
            self.d2d_context
                .DrawRoundedRectangle(&rr, accent_brush, 1.1, None);

            let cx = (rect.left + rect.right) * 0.5;
            let cy = (rect.top + rect.bottom) * 0.5;
            let note_r = (size * 0.09).clamp(3.5, 10.0);
            let e = D2D1_ELLIPSE {
                point: Vector2 {
                    x: cx - note_r * 0.5,
                    y: cy + note_r * 0.7,
                },
                radiusX: note_r,
                radiusY: note_r * 0.75,
            };
            self.d2d_context.FillEllipse(&e, accent_brush);
            self.d2d_context.DrawLine(
                Vector2 {
                    x: cx + note_r * 0.4,
                    y: cy + note_r * 0.6,
                },
                Vector2 {
                    x: cx + note_r * 0.4,
                    y: cy - note_r * 1.9,
                },
                accent_brush,
                2.0,
                None,
            );
        }
        Ok(())
    }

    unsafe fn draw_play_pause_icon(
        &self,
        rect: D2D_RECT_F,
        is_playing: bool,
        brush: &ID2D1SolidColorBrush,
    ) {
        let cx = (rect.left + rect.right) * 0.5;
        let cy = (rect.top + rect.bottom) * 0.5;
        if is_playing {
            let b1 = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: cx - 5.0,
                    top: cy - 6.0,
                    right: cx - 1.5,
                    bottom: cy + 6.0,
                },
                radiusX: 1.0,
                radiusY: 1.0,
            };
            let b2 = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: cx + 1.5,
                    top: cy - 6.0,
                    right: cx + 5.0,
                    bottom: cy + 6.0,
                },
                radiusX: 1.0,
                radiusY: 1.0,
            };
            self.d2d_context.FillRoundedRectangle(&b1, brush);
            self.d2d_context.FillRoundedRectangle(&b2, brush);
        } else {
            self.fill_triangle(
                Vector2 { x: cx - 4.0, y: cy - 6.5 },
                Vector2 { x: cx + 6.5, y: cy },
                Vector2 { x: cx - 4.0, y: cy + 6.5 },
                brush,
            );
        }
    }

    unsafe fn draw_skip_icon(
        &self,
        rect: D2D_RECT_F,
        forward: bool,
        brush: &ID2D1SolidColorBrush,
    ) {
        let cx = (rect.left + rect.right) * 0.5;
        let cy = (rect.top + rect.bottom) * 0.5;
        if forward {
            self.fill_triangle(
                Vector2 { x: cx - 5.5, y: cy - 5.0 },
                Vector2 { x: cx + 2.5, y: cy },
                Vector2 { x: cx - 5.5, y: cy + 5.0 },
                brush,
            );
            self.d2d_context.DrawLine(
                Vector2 { x: cx + 4.0, y: cy - 5.0 },
                Vector2 { x: cx + 4.0, y: cy + 5.0 },
                brush,
                1.8,
                None,
            );
        } else {
            self.fill_triangle(
                Vector2 { x: cx + 5.5, y: cy - 5.0 },
                Vector2 { x: cx - 2.5, y: cy },
                Vector2 { x: cx + 5.5, y: cy + 5.0 },
                brush,
            );
            self.d2d_context.DrawLine(
                Vector2 { x: cx - 4.0, y: cy - 5.0 },
                Vector2 { x: cx - 4.0, y: cy + 5.0 },
                brush,
                1.8,
                None,
            );
        }
    }

    unsafe fn draw_maximize_icon(
        &self,
        rect: D2D_RECT_F,
        is_maximized: bool,
        brush: &ID2D1SolidColorBrush,
    ) {
        let cx = (rect.left + rect.right) * 0.5;
        let cy = (rect.top + rect.bottom) * 0.5;
        if is_maximized {
            let back = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: cx - 2.5,
                    top: cy - 4.5,
                    right: cx + 4.5,
                    bottom: cy + 2.5,
                },
                radiusX: 1.0,
                radiusY: 1.0,
            };
            let front = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: cx - 4.5,
                    top: cy - 2.5,
                    right: cx + 2.5,
                    bottom: cy + 4.5,
                },
                radiusX: 1.0,
                radiusY: 1.0,
            };
            self.d2d_context.DrawRoundedRectangle(&back, brush, 1.3, None);
            self.d2d_context.DrawRoundedRectangle(&front, brush, 1.3, None);
        } else {
            let box_r = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: cx - 4.5,
                    top: cy - 4.5,
                    right: cx + 4.5,
                    bottom: cy + 4.5,
                },
                radiusX: 1.5,
                radiusY: 1.5,
            };
            self.d2d_context.DrawRoundedRectangle(&box_r, brush, 1.4, None);
        }
    }

    unsafe fn draw_speaker_icon(
        &self,
        cx: f32,
        cy: f32,
        is_muted: bool,
        brush: &ID2D1SolidColorBrush,
    ) {
        if let Ok(geo) = self.d2d_factory.CreatePathGeometry() {
            if let Ok(sink) = geo.Open() {
                sink.BeginFigure(Vector2 { x: cx - 5.0, y: cy - 2.5 }, D2D1_FIGURE_BEGIN_FILLED);
                sink.AddLine(Vector2 { x: cx - 2.0, y: cy - 2.5 });
                sink.AddLine(Vector2 { x: cx + 2.0, y: cy - 5.5 });
                sink.AddLine(Vector2 { x: cx + 2.0, y: cy + 5.5 });
                sink.AddLine(Vector2 { x: cx - 2.0, y: cy + 2.5 });
                sink.AddLine(Vector2 { x: cx - 5.0, y: cy + 2.5 });
                sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                if sink.Close().is_ok() {
                    self.d2d_context.FillGeometry(&geo, brush, None);
                }
            }
        }
        if is_muted {
            self.d2d_context.DrawLine(
                Vector2 { x: cx + 4.0, y: cy - 2.5 },
                Vector2 { x: cx + 7.5, y: cy + 2.5 },
                brush,
                1.4,
                None,
            );
            self.d2d_context.DrawLine(
                Vector2 { x: cx + 7.5, y: cy - 2.5 },
                Vector2 { x: cx + 4.0, y: cy + 2.5 },
                brush,
                1.4,
                None,
            );
        } else {
            self.d2d_context.DrawLine(
                Vector2 { x: cx + 4.5, y: cy - 2.5 },
                Vector2 { x: cx + 4.5, y: cy + 2.5 },
                brush,
                1.3,
                None,
            );
        }
    }

    unsafe fn fill_triangle(
        &self,
        p0: Vector2,
        p1: Vector2,
        p2: Vector2,
        brush: &ID2D1SolidColorBrush,
    ) {
        if let Ok(geo) = self.d2d_factory.CreatePathGeometry() {
            if let Ok(sink) = geo.Open() {
                sink.BeginFigure(p0, D2D1_FIGURE_BEGIN_FILLED);
                sink.AddLine(p1);
                sink.AddLine(p2);
                sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                if sink.Close().is_ok() {
                    self.d2d_context.FillGeometry(&geo, brush, None);
                }
            }
        }
    }

    unsafe fn make_hover_brush(
        &self,
        theme: &crate::ui::theme::ThemeColors,
    ) -> Result<ID2D1SolidColorBrush> {
        Ok(self
            .d2d_context
            .CreateSolidColorBrush(&theme.surface_hover, None)?)
    }

    unsafe fn draw_ambient_cover_backdrop(
        &self,
        card_rect: &D2D1_ROUNDED_RECT,
        w: f32,
        h: f32,
        theme: &ThemeColors,
    ) -> Result<()> {
        let Some(ambient) = &self.ambient_bitmap else {
            return Ok(());
        };
        if theme.ambient_opacity <= 0.01 {
            return Ok(());
        }
        let sz = ambient.GetSize();
        if sz.width <= 0.0 || sz.height <= 0.0 {
            return Ok(());
        }
        let target_w = (card_rect.rect.right - card_rect.rect.left).max(1.0);
        let target_h = (card_rect.rect.bottom - card_rect.rect.top).max(1.0);
        let bmp_props = D2D1_BITMAP_BRUSH_PROPERTIES1 {
            extendModeX: D2D1_EXTEND_MODE_CLAMP,
            extendModeY: D2D1_EXTEND_MODE_CLAMP,
            interpolationMode: D2D1_INTERPOLATION_MODE_LINEAR,
        };
        let brush_props = D2D1_BRUSH_PROPERTIES {
            opacity: theme.ambient_opacity.clamp(0.0, 1.0),
            transform: Matrix3x2 {
                m11: target_w / sz.width,
                m12: 0.0,
                m21: 0.0,
                m22: target_h / sz.height,
                m31: card_rect.rect.left,
                m32: card_rect.rect.top,
            },
        };
        let raw_bmp: &ID2D1Bitmap = ambient;
        let bmp_brush = self.d2d_context.CreateBitmapBrush(
            raw_bmp,
            Some(&bmp_props),
            Some(&brush_props),
        )?;
        self.d2d_context
            .FillRoundedRectangle(card_rect, &bmp_brush);

        // Skrim kontras adaptif agar teks lirik tetap tajam (WCAG AA) di atas cover terang
        let vignette = if theme.player_bar_is_dark {
            self.make_three_stop_gradient(
                Vector2 { x: 0.0, y: 0.0 },
                Vector2 { x: w * 0.15, y: h },
                D2D1_COLOR_F { r: 0.04, g: 0.04, b: 0.05, a: 0.28 },
                D2D1_COLOR_F { r: 0.04, g: 0.04, b: 0.06, a: 0.36 },
                D2D1_COLOR_F { r: 0.03, g: 0.03, b: 0.04, a: 0.54 },
            )?
        } else {
            self.make_three_stop_gradient(
                Vector2 { x: 0.0, y: 0.0 },
                Vector2 { x: 0.0, y: h },
                D2D1_COLOR_F { r: 0.97, g: 0.98, b: 1.0, a: 0.72 },
                D2D1_COLOR_F { r: 0.96, g: 0.97, b: 0.99, a: 0.68 },
                D2D1_COLOR_F { r: 0.94, g: 0.95, b: 0.98, a: 0.78 },
            )?
        };
        self.d2d_context.FillRoundedRectangle(card_rect, &vignette);
        Ok(())
    }

    unsafe fn fill_top_rounded_strip(
        &self,
        left: f32,
        top: f32,
        right: f32,
        bottom: f32,
        radius: f32,
        brush: &ID2D1SolidColorBrush,
    ) {
        let clip = D2D_RECT_F {
            left,
            top,
            right,
            bottom,
        };
        self.d2d_context
            .PushAxisAlignedClip(&clip, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
        let rr = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left,
                top,
                right,
                bottom: bottom + radius,
            },
            radiusX: radius,
            radiusY: radius,
        };
        self.d2d_context.FillRoundedRectangle(&rr, brush);
        self.d2d_context.PopAxisAlignedClip();
    }

    unsafe fn fill_bottom_rounded_strip(
        &self,
        left: f32,
        top: f32,
        right: f32,
        bottom: f32,
        radius: f32,
        brush: &ID2D1SolidColorBrush,
    ) {
        let clip = D2D_RECT_F {
            left,
            top,
            right,
            bottom,
        };
        self.d2d_context
            .PushAxisAlignedClip(&clip, D2D1_ANTIALIAS_MODE_PER_PRIMITIVE);
        let rr = D2D1_ROUNDED_RECT {
            rect: D2D_RECT_F {
                left,
                top: top - radius,
                right,
                bottom,
            },
            radiusX: radius,
            radiusY: radius,
        };
        self.d2d_context.FillRoundedRectangle(&rr, brush);
        self.d2d_context.PopAxisAlignedClip();
    }

    unsafe fn draw_chevron_down_icon(&self, rect: D2D_RECT_F, brush: &ID2D1SolidColorBrush) {
        let cx = (rect.left + rect.right) * 0.5;
        let cy = (rect.top + rect.bottom) * 0.5;
        self.d2d_context.DrawLine(
            Vector2 { x: cx - 4.5, y: cy - 2.0 },
            Vector2 { x: cx, y: cy + 2.5 },
            brush,
            1.5,
            None,
        );
        self.d2d_context.DrawLine(
            Vector2 { x: cx, y: cy + 2.5 },
            Vector2 { x: cx + 4.5, y: cy - 2.0 },
            brush,
            1.5,
            None,
        );
    }

    unsafe fn draw_dots_icon(&self, rect: D2D_RECT_F, vertical: bool, brush: &ID2D1SolidColorBrush) {
        let cx = (rect.left + rect.right) * 0.5;
        let cy = (rect.top + rect.bottom) * 0.5;
        for d in [-4.5f32, 0.0, 4.5] {
            let e = D2D1_ELLIPSE {
                point: if vertical {
                    Vector2 { x: cx, y: cy + d }
                } else {
                    Vector2 { x: cx + d, y: cy }
                },
                radiusX: 1.35,
                radiusY: 1.35,
            };
            self.d2d_context.FillEllipse(&e, brush);
        }
    }

    unsafe fn draw_heart_icon(
        &self,
        rect: D2D_RECT_F,
        filled: bool,
        brush: &ID2D1SolidColorBrush,
    ) {
        let cx = (rect.left + rect.right) * 0.5;
        let cy = (rect.top + rect.bottom) * 0.5 + 0.5;
        let s = 6.2;
        if let Ok(geo) = self.d2d_factory.CreatePathGeometry() {
            if let Ok(sink) = geo.Open() {
                sink.BeginFigure(
                    Vector2 { x: cx, y: cy + s * 0.72 },
                    D2D1_FIGURE_BEGIN_FILLED,
                );
                sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                    point1: Vector2 { x: cx - s * 1.15, y: cy + s * 0.05 },
                    point2: Vector2 { x: cx - s * 1.05, y: cy - s * 0.92 },
                    point3: Vector2 { x: cx, y: cy - s * 0.32 },
                });
                sink.AddBezier(&D2D1_BEZIER_SEGMENT {
                    point1: Vector2 { x: cx + s * 1.05, y: cy - s * 0.92 },
                    point2: Vector2 { x: cx + s * 1.15, y: cy + s * 0.05 },
                    point3: Vector2 { x: cx, y: cy + s * 0.72 },
                });
                sink.EndFigure(D2D1_FIGURE_END_CLOSED);
                if sink.Close().is_ok() {
                    if filled {
                        self.d2d_context.FillGeometry(&geo, brush, None);
                    } else {
                        self.d2d_context.DrawGeometry(&geo, brush, 1.35, None);
                    }
                }
            }
        }
    }

    unsafe fn draw_note_icon(&self, cx: f32, cy: f32, size: f32, brush: &ID2D1SolidColorBrush) {
        let r = size * 0.20;
        let head = D2D1_ELLIPSE {
            point: Vector2 { x: cx - r * 0.6, y: cy + r * 1.8 },
            radiusX: r * 1.15,
            radiusY: r * 0.85,
        };
        self.d2d_context.FillEllipse(&head, brush);
        let stem_x = cx + r * 0.45;
        let stem_top = cy - size * 0.48;
        self.d2d_context.DrawLine(
            Vector2 { x: stem_x, y: cy + r * 1.7 },
            Vector2 { x: stem_x, y: stem_top },
            brush,
            2.0,
            None,
        );
        self.d2d_context.DrawLine(
            Vector2 { x: stem_x - 0.3, y: stem_top },
            Vector2 { x: stem_x + size * 0.34, y: stem_top + size * 0.24 },
            brush,
            2.4,
            None,
        );
    }

    unsafe fn draw_view_quick_icon(
        &self,
        rect: D2D_RECT_F,
        view: ActiveView,
        brush: &ID2D1SolidColorBrush,
    ) {
        let cx = (rect.left + rect.right) * 0.5;
        let cy = (rect.top + rect.bottom) * 0.5;
        match view {
            ActiveView::Lyrics => {
                for (dy, w_half) in [(-4.0f32, 5.5f32), (-0.5, 4.0), (3.0, 5.0)] {
                    self.d2d_context.DrawLine(
                        Vector2 { x: cx - 5.5, y: cy + dy },
                        Vector2 { x: cx - 5.5 + w_half * 2.0, y: cy + dy },
                        brush,
                        1.4,
                        None,
                    );
                }
            }
            ActiveView::Search => {
                let lens = D2D1_ELLIPSE {
                    point: Vector2 { x: cx - 1.5, y: cy - 1.5 },
                    radiusX: 4.2,
                    radiusY: 4.2,
                };
                self.d2d_context.DrawEllipse(&lens, brush, 1.4, None);
                self.d2d_context.DrawLine(
                    Vector2 { x: cx + 1.8, y: cy + 1.8 },
                    Vector2 { x: cx + 5.5, y: cy + 5.5 },
                    brush,
                    1.6,
                    None,
                );
            }
            ActiveView::Local => {
                let box_r = D2D1_ROUNDED_RECT {
                    rect: D2D_RECT_F {
                        left: cx - 6.0,
                        top: cy - 3.5,
                        right: cx + 6.0,
                        bottom: cy + 4.5,
                    },
                    radiusX: 1.5,
                    radiusY: 1.5,
                };
                self.d2d_context.DrawRoundedRectangle(&box_r, brush, 1.35, None);
                self.d2d_context.DrawLine(
                    Vector2 { x: cx - 5.5, y: cy - 5.2 },
                    Vector2 { x: cx - 0.5, y: cy - 5.2 },
                    brush,
                    1.4,
                    None,
                );
            }
            ActiveView::Queue => {
                for dy in [-4.0f32, 0.0, 4.0] {
                    self.d2d_context.DrawLine(
                        Vector2 { x: cx - 5.5, y: cy + dy },
                        Vector2 { x: cx + 5.5, y: cy + dy },
                        brush,
                        1.4,
                        None,
                    );
                }
            }
            ActiveView::Settings => {
                let outer = D2D1_ELLIPSE {
                    point: Vector2 { x: cx, y: cy },
                    radiusX: 4.5,
                    radiusY: 4.5,
                };
                let inner = D2D1_ELLIPSE {
                    point: Vector2 { x: cx, y: cy },
                    radiusX: 1.7,
                    radiusY: 1.7,
                };
                self.d2d_context.DrawEllipse(&outer, brush, 1.4, None);
                self.d2d_context.FillEllipse(&inner, brush);
            }
        }
    }

    unsafe fn draw_liquid_glass_window_chrome(
        &self,
        card_rect: &D2D1_ROUNDED_RECT,
        w: f32,
        h: f32,
        radius: f32,
        is_maximized: bool,
        theme: &ThemeColors,
    ) -> Result<()> {
        let wash = self.make_three_stop_gradient(
            Vector2 { x: 0.0, y: 0.0 },
            Vector2 { x: w * 0.9, y: h * 0.85 },
            theme.glass_sheen_top,
            D2D1_COLOR_F {
                a: 0.015,
                ..theme.glass_sheen_bottom
            },
            D2D1_COLOR_F {
                a: 0.08,
                ..theme.accent
            },
        )?;
        self.d2d_context.FillRoundedRectangle(card_rect, &wash);

        let top_gleam = self.make_three_stop_gradient(
            Vector2 { x: 0.0, y: 0.0 },
            Vector2 { x: 0.0, y: (h * 0.35).max(40.0) },
            D2D1_COLOR_F {
                r: 1.0,
                g: 1.0,
                b: 1.0,
                a: 0.14,
            },
            D2D1_COLOR_F {
                r: 1.0,
                g: 1.0,
                b: 1.0,
                a: 0.02,
            },
            D2D1_COLOR_F {
                r: 1.0,
                g: 1.0,
                b: 1.0,
                a: 0.0,
            },
        )?;
        self.d2d_context.FillRoundedRectangle(card_rect, &top_gleam);

        if !is_maximized {
            let rim = self.make_three_stop_gradient(
                Vector2 { x: 0.0, y: 0.0 },
                Vector2 { x: w, y: h },
                theme.glass_highlight_top,
                D2D1_COLOR_F {
                    r: 1.0,
                    g: 1.0,
                    b: 1.0,
                    a: 0.18,
                },
                theme.glass_highlight_bottom,
            )?;
            self.d2d_context
                .DrawRoundedRectangle(card_rect, &rim, 1.5, None);

            let inner_r = (radius - 1.5).max(1.0);
            let inner_rect = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: card_rect.rect.left + 1.5,
                    top: card_rect.rect.top + 1.5,
                    right: (card_rect.rect.right - 1.5).max(card_rect.rect.left + 3.0),
                    bottom: (card_rect.rect.bottom - 1.5).max(card_rect.rect.top + 3.0),
                },
                radiusX: inner_r,
                radiusY: inner_r,
            };
            let inner_rim = self.make_three_stop_gradient(
                Vector2 { x: 0.0, y: 0.0 },
                Vector2 { x: w, y: h },
                D2D1_COLOR_F {
                    r: 1.0,
                    g: 1.0,
                    b: 1.0,
                    a: 0.16,
                },
                D2D1_COLOR_F {
                    r: 1.0,
                    g: 1.0,
                    b: 1.0,
                    a: 0.0,
                },
                D2D1_COLOR_F {
                    r: 0.0,
                    g: 0.0,
                    b: 0.0,
                    a: 0.16,
                },
            )?;
            self.d2d_context
                .DrawRoundedRectangle(&inner_rect, &inner_rim, 1.0, None);

            let top_bevel = self.d2d_context.CreateSolidColorBrush(
                &D2D1_COLOR_F {
                    r: 1.0,
                    g: 1.0,
                    b: 1.0,
                    a: 0.78,
                },
                None,
            )?;
            let bevel_l = radius.max(12.0);
            let bevel_r = (w - radius).max(bevel_l + 6.0);
            self.d2d_context.DrawLine(
                Vector2 {
                    x: bevel_l,
                    y: card_rect.rect.top + 1.1,
                },
                Vector2 {
                    x: bevel_r,
                    y: card_rect.rect.top + 1.1,
                },
                &top_bevel,
                1.2,
                None,
            );

            let grip_brush = self.d2d_context.CreateSolidColorBrush(&theme.grip, None)?;
            let grip_w = 36.0;
            let grip_rect = D2D1_ROUNDED_RECT {
                rect: D2D_RECT_F {
                    left: (w - grip_w) * 0.5,
                    top: 6.5,
                    right: (w + grip_w) * 0.5,
                    bottom: 9.5,
                },
                radiusX: 1.5,
                radiusY: 1.5,
            };
            self.d2d_context.FillRoundedRectangle(&grip_rect, &grip_brush);
        }
        Ok(())
    }

    unsafe fn draw_liquid_glass_panel(
        &self,
        rr: &D2D1_ROUNDED_RECT,
        base_fill: &ID2D1SolidColorBrush,
        theme: &ThemeColors,
        rim_width: f32,
    ) -> Result<()> {
        self.d2d_context.FillRoundedRectangle(rr, base_fill);

        let sheen = self.make_three_stop_gradient(
            Vector2 {
                x: rr.rect.left,
                y: rr.rect.top,
            },
            Vector2 {
                x: rr.rect.left,
                y: rr.rect.bottom,
            },
            theme.glass_sheen_top,
            D2D1_COLOR_F {
                a: 0.02,
                ..theme.glass_sheen_top
            },
            theme.glass_sheen_bottom,
        )?;
        self.d2d_context.FillRoundedRectangle(rr, &sheen);

        let rim = self.make_three_stop_gradient(
            Vector2 {
                x: rr.rect.left,
                y: rr.rect.top,
            },
            Vector2 {
                x: rr.rect.right,
                y: rr.rect.bottom,
            },
            D2D1_COLOR_F {
                a: theme.glass_highlight_top.a * 0.85,
                ..theme.glass_highlight_top
            },
            D2D1_COLOR_F {
                r: 1.0,
                g: 1.0,
                b: 1.0,
                a: 0.15,
            },
            D2D1_COLOR_F {
                a: theme.glass_highlight_bottom.a * 0.85,
                ..theme.glass_highlight_bottom
            },
        )?;
        self.d2d_context
            .DrawRoundedRectangle(rr, &rim, rim_width.max(1.2), None);

        let inset_x = rr.radiusX.min((rr.rect.right - rr.rect.left) * 0.25);
        if rr.rect.right - rr.rect.left > inset_x * 2.0 + 8.0 {
            let spec = self.d2d_context.CreateSolidColorBrush(
                &D2D1_COLOR_F {
                    a: (theme.glass_highlight_top.a * 0.90).min(1.0),
                    ..theme.glass_highlight_top
                },
                None,
            )?;
            self.d2d_context.DrawLine(
                Vector2 {
                    x: rr.rect.left + inset_x,
                    y: rr.rect.top + 0.9,
                },
                Vector2 {
                    x: rr.rect.right - inset_x,
                    y: rr.rect.top + 0.9,
                },
                &spec,
                1.0,
                None,
            );
        }
        Ok(())
    }

    unsafe fn draw_pill_bg(
        &mut self,
        rect: D2D_RECT_F,
        bg_brush: &ID2D1SolidColorBrush,
        action: HitAction,
    ) {
        let cap = if self.liquid_glass_active { 8.0 } else { 6.0 };
        let r = ((rect.bottom - rect.top) * 0.5).min(cap);
        let rr = D2D1_ROUNDED_RECT {
            rect,
            radiusX: r,
            radiusY: r,
        };
        self.d2d_context.FillRoundedRectangle(&rr, bg_brush);
        if self.liquid_glass_active {
            if let Ok(rim) = self
                .d2d_context
                .CreateSolidColorBrush(&self.liquid_glass_border, None)
            {
                self.d2d_context.DrawRoundedRectangle(&rr, &rim, 0.9, None);
            }
        }
        self.hit_zones.push((rect, action));
    }

    unsafe fn draw_pill_button(
        &mut self,
        rect: D2D_RECT_F,
        label: &str,
        bg_brush: &ID2D1SolidColorBrush,
        fg_brush: &ID2D1SolidColorBrush,
        shadow_brush: &ID2D1SolidColorBrush,
        action: HitAction,
    ) -> Result<()> {
        let cap = if self.liquid_glass_active { 8.0 } else { 6.0 };
        let r = ((rect.bottom - rect.top) * 0.5).min(cap);
        let rr = D2D1_ROUNDED_RECT {
            rect,
            radiusX: r,
            radiusY: r,
        };
        self.d2d_context.FillRoundedRectangle(&rr, bg_brush);
        if self.liquid_glass_active {
            let rim = self
                .d2d_context
                .CreateSolidColorBrush(&self.liquid_glass_border, None)?;
            self.d2d_context.DrawRoundedRectangle(&rr, &rim, 0.9, None);
        }
        self.draw_shadowed_text(
            label,
            &self.fmt_small_center,
            rect.left + 2.0,
            rect.top,
            (rect.right - rect.left - 4.0).max(8.0),
            (rect.bottom - rect.top).max(12.0),
            fg_brush,
            shadow_brush,
        )?;
        self.hit_zones.push((rect, action));
        Ok(())
    }

    unsafe fn draw_shadowed_text(
        &self,
        text: &str,
        format: &IDWriteTextFormat,
        x: f32,
        y: f32,
        max_w: f32,
        max_h: f32,
        fg_brush: &ID2D1SolidColorBrush,
        shadow_brush: &ID2D1SolidColorBrush,
    ) -> Result<()> {
        let wide: Vec<u16> = text.encode_utf16().collect();
        let layout = self
            .dwrite
            .CreateTextLayout(&wide, format, max_w, max_h)
            .context("CreateTextLayout gagal")?;
        if self.draw_text_shadow {
            self.d2d_context.DrawTextLayout(
                Vector2 { x, y: y + 1.0 },
                &layout,
                shadow_brush,
                D2D1_DRAW_TEXT_OPTIONS_CLIP,
            );
        }
        self.d2d_context.DrawTextLayout(
            Vector2 { x, y },
            &layout,
            fg_brush,
            D2D1_DRAW_TEXT_OPTIONS_CLIP,
        );
        Ok(())
    }
}

fn is_hovered(rect: D2D_RECT_F, hover_pos: Option<(f32, f32)>) -> bool {
    let Some((hx, hy)) = hover_pos else {
        return false;
    };
    hx >= rect.left && hx <= rect.right && hy >= rect.top && hy <= rect.bottom
}

fn create_text_format(
    dwrite: &IDWriteFactory,
    size: f32,
    weight: windows::Win32::Graphics::DirectWrite::DWRITE_FONT_WEIGHT,
    align: DWRITE_TEXT_ALIGNMENT,
    wrap: DWRITE_WORD_WRAPPING,
) -> Result<IDWriteTextFormat> {
    let fmt = unsafe {
        dwrite.CreateTextFormat(
            w!("Segoe UI Variable Display"),
            None,
            weight,
            DWRITE_FONT_STYLE_NORMAL,
            DWRITE_FONT_STRETCH_NORMAL,
            size,
            w!("en-US"),
        )
    }
    .context("CreateTextFormat gagal")?;

    unsafe {
        fmt.SetWordWrapping(wrap)?;
        fmt.SetTextAlignment(align)?;
        fmt.SetParagraphAlignment(DWRITE_PARAGRAPH_ALIGNMENT_CENTER)?;
    }
    Ok(fmt)
}

fn format_ms(ms: u64) -> String {
    let total_secs = ms / 1000;
    let mins = total_secs / 60;
    let secs = total_secs % 60;
    format!("{mins:02}:{secs:02}")
}

fn format_rate(rate: f32) -> String {
    if (rate - 0.75).abs() < 0.03 {
        "0.75x".to_string()
    } else if (rate - 1.25).abs() < 0.03 {
        "1.25x".to_string()
    } else if (rate - 1.5).abs() < 0.03 {
        "1.5x".to_string()
    } else {
        "1.0x".to_string()
    }
}
