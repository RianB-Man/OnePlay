use anyhow::{Context, Result};
use windows::core::{w, PCWSTR};
use windows::Win32::Foundation::{HWND, POINT};
use windows::Win32::System::LibraryLoader::GetModuleHandleW;
use windows::Win32::UI::Shell::{
    Shell_NotifyIconW, NIF_ICON, NIF_MESSAGE, NIF_TIP, NIM_ADD, NIM_DELETE, NIM_SETVERSION,
    NOTIFYICONDATAW, NOTIFYICON_VERSION_4,
};
use windows::Win32::UI::WindowsAndMessaging::{
    AppendMenuW, CreatePopupMenu, DestroyMenu, GetCursorPos, GetSystemMetrics, LoadIconW,
    LoadImageW, PostMessageW, SetForegroundWindow, TrackPopupMenuEx, HICON, IDI_APPLICATION,
    IMAGE_ICON, LR_SHARED, MF_CHECKED, MF_POPUP, MF_SEPARATOR, MF_STRING, MF_UNCHECKED,
    SM_CXSMICON, SM_CYSMICON, TPM_BOTTOMALIGN, TPM_LEFTALIGN, TPM_NONOTIFY, TPM_RETURNCMD,
    TPM_RIGHTBUTTON, WM_APP, WM_NULL,
};

use crate::config::{AppConfig, ThemePreset};

pub const WM_TRAY_ICON: u32 = WM_APP + 1;
const TRAY_ICON_ID: u32 = 1;

pub const IDM_PLAY_PAUSE: usize = 1000;
pub const IDM_NEXT_TRACK: usize = 1005;
pub const IDM_OPEN_SEARCH: usize = 1006;
pub const IDM_OPEN_LOCAL: usize = 1008;
pub const IDM_OPEN_SETTINGS: usize = 1007;
pub const IDM_TOGGLE_MAXIMIZE: usize = 1009;

pub const IDM_TOGGLE_VISIBLE: usize = 1001;
pub const IDM_TOGGLE_CLICK_THROUGH: usize = 1002;
pub const IDM_TOGGLE_TOP: usize = 1003;
pub const IDM_TOGGLE_COMPACT: usize = 1004;
pub const IDM_THEME_AUTO: usize = 1010;
pub const IDM_THEME_DARK: usize = 1011;
pub const IDM_THEME_LIGHT: usize = 1012;
pub const IDM_THEME_MINIMAL: usize = 1013;
pub const IDM_THEME_LIQUID: usize = 1014;
pub const IDM_OPACITY_100: usize = 1020;
pub const IDM_OPACITY_85: usize = 1021;
pub const IDM_OPACITY_70: usize = 1022;
pub const IDM_OPACITY_50: usize = 1023;
pub const IDM_EXIT: usize = 1099;

pub struct TrayIcon {
    hwnd: HWND,
    added: bool,
}

impl TrayIcon {
    pub fn new(hwnd: HWND) -> Result<Self> {
        let mut nid = build_notify_icon_data(hwnd)?;
        let ok = unsafe { Shell_NotifyIconW(NIM_ADD, &nid) };
        if !ok.as_bool() {
            anyhow::bail!("Shell_NotifyIconW(NIM_ADD) gagal");
        }
        nid.Anonymous.uVersion = NOTIFYICON_VERSION_4;
        let _ = unsafe { Shell_NotifyIconW(NIM_SETVERSION, &nid) };

        Ok(Self { hwnd, added: true })
    }

    pub fn show_context_menu(
        &self,
        cfg: &AppConfig,
        is_visible: bool,
        is_playing: bool,
    ) -> Option<usize> {
        unsafe {
            let menu = CreatePopupMenu().ok()?;
            let theme_menu = CreatePopupMenu().ok()?;
            let opacity_menu = CreatePopupMenu().ok()?;

            let check = |cond: bool| if cond { MF_CHECKED } else { MF_UNCHECKED };

            let _ = AppendMenuW(
                menu,
                MF_STRING,
                IDM_PLAY_PAUSE,
                if is_playing {
                    w!("Jeda (Pause)")
                } else {
                    w!("Putar (Play)")
                },
            );
            let _ = AppendMenuW(menu, MF_STRING, IDM_NEXT_TRACK, w!("Lagu Berikutnya"));
            let _ = AppendMenuW(menu, MF_STRING, IDM_OPEN_SEARCH, w!("Cari Lagu (YTM)..."));
            let _ = AppendMenuW(menu, MF_STRING, IDM_OPEN_LOCAL, w!("Lagu Lokal (PC)"));
            let _ = AppendMenuW(menu, MF_STRING, IDM_OPEN_SETTINGS, w!("Pengaturan"));
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);

            let _ = AppendMenuW(
                menu,
                MF_STRING | check(is_visible),
                IDM_TOGGLE_VISIBLE,
                w!("Tampilkan Widget"),
            );
            let _ = AppendMenuW(menu, MF_STRING, IDM_TOGGLE_MAXIMIZE, w!("Maximize / Pulihkan"));
            let _ = AppendMenuW(
                menu,
                MF_STRING | check(cfg.click_through),
                IDM_TOGGLE_CLICK_THROUGH,
                w!("Click-Through (Ctrl+Alt+T)"),
            );
            let _ = AppendMenuW(
                menu,
                MF_STRING | check(cfg.always_on_top),
                IDM_TOGGLE_TOP,
                w!("Always on Top"),
            );
            let _ = AppendMenuW(
                menu,
                MF_STRING | check(cfg.compact_mode),
                IDM_TOGGLE_COMPACT,
                w!("Mode Ringkas"),
            );
            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);

            let _ = AppendMenuW(
                theme_menu,
                MF_STRING | check(cfg.theme == ThemePreset::Auto),
                IDM_THEME_AUTO,
                w!("Otomatis (Ikuti Windows)"),
            );
            let _ = AppendMenuW(
                theme_menu,
                MF_STRING | check(cfg.theme == ThemePreset::GlassDark),
                IDM_THEME_DARK,
                w!("Warm Dark"),
            );
            let _ = AppendMenuW(
                theme_menu,
                MF_STRING | check(cfg.theme == ThemePreset::GlassLight),
                IDM_THEME_LIGHT,
                w!("Warm Light"),
            );
            let _ = AppendMenuW(
                theme_menu,
                MF_STRING | check(cfg.theme == ThemePreset::Minimal),
                IDM_THEME_MINIMAL,
                w!("Minimal"),
            );
            let _ = AppendMenuW(
                theme_menu,
                MF_STRING | check(cfg.theme == ThemePreset::LiquidGlass),
                IDM_THEME_LIQUID,
                w!("Liquid Glass"),
            );
            let _ = AppendMenuW(menu, MF_POPUP, theme_menu.0 as usize, w!("Tema"));

            let near = |v: f32| (cfg.opacity - v).abs() < 0.04;
            let _ = AppendMenuW(
                opacity_menu,
                MF_STRING | check(near(1.00)),
                IDM_OPACITY_100,
                w!("100%"),
            );
            let _ = AppendMenuW(
                opacity_menu,
                MF_STRING | check(near(0.85)),
                IDM_OPACITY_85,
                w!("85%"),
            );
            let _ = AppendMenuW(
                opacity_menu,
                MF_STRING | check(near(0.70)),
                IDM_OPACITY_70,
                w!("70%"),
            );
            let _ = AppendMenuW(
                opacity_menu,
                MF_STRING | check(near(0.50)),
                IDM_OPACITY_50,
                w!("50%"),
            );
            let _ = AppendMenuW(menu, MF_POPUP, opacity_menu.0 as usize, w!("Transparansi"));

            let _ = AppendMenuW(menu, MF_SEPARATOR, 0, None);
            let _ = AppendMenuW(menu, MF_STRING, IDM_EXIT, w!("Keluar"));

            let mut pt = POINT::default();
            let _ = GetCursorPos(&mut pt);
            let _ = SetForegroundWindow(self.hwnd);

            let flags =
                (TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON | TPM_LEFTALIGN | TPM_BOTTOMALIGN).0;
            let cmd = TrackPopupMenuEx(menu, flags, pt.x, pt.y, self.hwnd, None);
            let _ = PostMessageW(Some(self.hwnd), WM_NULL, Default::default(), Default::default());
            let _ = DestroyMenu(menu);

            if cmd.0 > 0 {
                Some(cmd.0 as usize)
            } else {
                None
            }
        }
    }
}

impl Drop for TrayIcon {
    fn drop(&mut self) {
        if self.added {
            if let Ok(nid) = build_notify_icon_data(self.hwnd) {
                let _ = unsafe { Shell_NotifyIconW(NIM_DELETE, &nid) };
            }
            self.added = false;
        }
    }
}

fn build_notify_icon_data(hwnd: HWND) -> Result<NOTIFYICONDATAW> {
    let icon = unsafe {
        let cx = GetSystemMetrics(SM_CXSMICON).max(16);
        let cy = GetSystemMetrics(SM_CYSMICON).max(16);
        GetModuleHandleW(None)
            .ok()
            .and_then(|hmod| {
                LoadImageW(
                    Some(hmod.into()),
                    PCWSTR(1 as *const u16),
                    IMAGE_ICON,
                    cx,
                    cy,
                    LR_SHARED,
                )
                .ok()
            })
            .map(|h| HICON(h.0))
            .or_else(|| LoadIconW(None, IDI_APPLICATION).ok())
    }
    .context("LoadIconW gagal")?;
    let mut tip = [0u16; 128];
    let text: Vec<u16> = "OnePlay".encode_utf16().collect();
    let len = text.len().min(tip.len() - 1);
    tip[..len].copy_from_slice(&text[..len]);

    let mut nid = NOTIFYICONDATAW {
        cbSize: std::mem::size_of::<NOTIFYICONDATAW>() as u32,
        hWnd: hwnd,
        uID: TRAY_ICON_ID,
        uFlags: NIF_MESSAGE | NIF_ICON | NIF_TIP,
        uCallbackMessage: WM_TRAY_ICON,
        hIcon: icon,
        szTip: tip,
        ..Default::default()
    };
    nid.Anonymous.uVersion = NOTIFYICON_VERSION_4;
    Ok(nid)
}
