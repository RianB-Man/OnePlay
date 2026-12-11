use std::ffi::c_void;

use anyhow::{Context, Result};
use windows::core::HSTRING;
use windows::Foundation::{TypedEventHandler, Uri};
use windows::Media::{
    MediaPlaybackStatus, MediaPlaybackType, SystemMediaTransportControls,
    SystemMediaTransportControlsButton, SystemMediaTransportControlsButtonPressedEventArgs,
};
use windows::Storage::Streams::RandomAccessStreamReference;
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

use crate::ytmusic::TrackInfo;

pub const WM_APP_SMTC_CMD: u32 = WM_APP + 20;

pub const SMTC_CMD_PLAY: usize = 1;
pub const SMTC_CMD_PAUSE: usize = 2;
pub const SMTC_CMD_NEXT: usize = 3;
pub const SMTC_CMD_PREV: usize = 4;
pub const SMTC_CMD_STOP: usize = 5;

pub struct SmtcController {
    smtc: SystemMediaTransportControls,
    _button_token: i64,
}

impl SmtcController {
    pub fn attach(smtc: SystemMediaTransportControls, hwnd: HWND) -> Result<Self> {
        smtc.SetIsEnabled(true).context("SMTC SetIsEnabled gagal")?;
        smtc.SetIsPlayEnabled(true)?;
        smtc.SetIsPauseEnabled(true)?;
        smtc.SetIsNextEnabled(true)?;
        smtc.SetIsPreviousEnabled(true)?;
        smtc.SetPlaybackStatus(MediaPlaybackStatus::Closed)?;

        let hwnd_raw = hwnd.0 as usize;
        let handler = TypedEventHandler::<
            SystemMediaTransportControls,
            SystemMediaTransportControlsButtonPressedEventArgs,
        >::new(move |_, args| {
            let Some(arg) = args.as_ref() else {
                return Ok(());
            };
            let btn = arg.Button()?;
            let cmd = match btn {
                SystemMediaTransportControlsButton::Play => Some(SMTC_CMD_PLAY),
                SystemMediaTransportControlsButton::Pause => Some(SMTC_CMD_PAUSE),
                SystemMediaTransportControlsButton::Next => Some(SMTC_CMD_NEXT),
                SystemMediaTransportControlsButton::Previous => Some(SMTC_CMD_PREV),
                SystemMediaTransportControlsButton::Stop => Some(SMTC_CMD_STOP),
                _ => None,
            };
            if let Some(c) = cmd {
                unsafe {
                    let target = HWND(hwnd_raw as *mut c_void);
                    let _ = PostMessageW(Some(target), WM_APP_SMTC_CMD, WPARAM(c), LPARAM(0));
                }
            }
            Ok(())
        });

        let token = smtc
            .ButtonPressed(&handler)
            .context("SMTC ButtonPressed gagal")?;

        Ok(Self {
            smtc,
            _button_token: token,
        })
    }

    pub fn update_track(&self, track: &TrackInfo) {
        let Ok(updater) = self.smtc.DisplayUpdater() else {
            return;
        };
        let _ = updater.SetType(MediaPlaybackType::Music);
        if let Ok(props) = updater.MusicProperties() {
            let _ = props.SetTitle(&HSTRING::from(&track.title));
            let _ = props.SetArtist(&HSTRING::from(&track.artist));
            if !track.album.is_empty() {
                let _ = props.SetAlbumTitle(&HSTRING::from(&track.album));
            }
        }
        if !track.thumbnail_url.is_empty() {
            if let Ok(uri) = Uri::CreateUri(&HSTRING::from(&track.thumbnail_url)) {
                if let Ok(thumb) = RandomAccessStreamReference::CreateFromUri(&uri) {
                    let _ = updater.SetThumbnail(&thumb);
                }
            }
        }
        let _ = updater.Update();
    }

    pub fn set_status(&self, status: MediaPlaybackStatus) {
        let _ = self.smtc.SetPlaybackStatus(status);
    }
}
