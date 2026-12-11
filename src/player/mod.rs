pub mod queue;
pub mod smtc;

use std::ffi::c_void;

use anyhow::{Context, Result};
use windows::core::{IInspectable, HSTRING};
use windows::Foundation::{TimeSpan, TypedEventHandler, Uri};
use windows::Media::Core::MediaSource;
use windows::Media::MediaPlaybackStatus;
use windows::Media::Playback::{
    MediaPlaybackSession, MediaPlaybackState, MediaPlayer, MediaPlayerFailedEventArgs,
};
use windows::Win32::Foundation::{HWND, LPARAM, WPARAM};
use windows::Win32::UI::WindowsAndMessaging::{PostMessageW, WM_APP};

use crate::player::smtc::SmtcController;
use crate::ytmusic::TrackInfo;

pub const WM_APP_MEDIA_ENDED: u32 = WM_APP + 21;
pub const WM_APP_MEDIA_FAILED: u32 = WM_APP + 22;
pub const WM_APP_PLAYBACK_STATE: u32 = WM_APP + 23;

pub struct AudioPlayer {
    player: MediaPlayer,
    pub smtc: SmtcController,
    pending_seek_ms: u64,
    playback_rate: f64,
    is_muted: bool,
    _ended_token: i64,
    _failed_token: i64,
    _state_token: i64,
}

impl AudioPlayer {
    pub fn new(hwnd: HWND, initial_volume: f32) -> Result<Self> {
        let player = MediaPlayer::new().context("Gagal membuat WinRT MediaPlayer")?;
        player
            .SetVolume(initial_volume.clamp(0.0, 1.0) as f64)
            .context("Gagal set volume awal")?;

        if let Ok(cmd_mgr) = player.CommandManager() {
            let _ = cmd_mgr.SetIsEnabled(false);
        }

        let smtc_raw = player
            .SystemMediaTransportControls()
            .context("Gagal mengambil SMTC dari MediaPlayer")?;
        let smtc = SmtcController::attach(smtc_raw, hwnd)?;

        let hwnd_raw = hwnd.0 as usize;
        let ended_token = player
            .MediaEnded(&TypedEventHandler::<MediaPlayer, IInspectable>::new(
                move |_, _| {
                    unsafe {
                        let target = HWND(hwnd_raw as *mut c_void);
                        let _ = PostMessageW(Some(target), WM_APP_MEDIA_ENDED, WPARAM(0), LPARAM(0));
                    }
                    Ok(())
                },
            ))
            .context("MediaEnded hook gagal")?;

        let hwnd_raw_fail = hwnd.0 as usize;
        let failed_token = player
            .MediaFailed(&TypedEventHandler::<MediaPlayer, MediaPlayerFailedEventArgs>::new(
                move |_, args| {
                    let code = args
                        .as_ref()
                        .and_then(|a| a.Error().ok())
                        .map(|e| e.0 as usize)
                        .unwrap_or(0);
                    unsafe {
                        let target = HWND(hwnd_raw_fail as *mut c_void);
                        let _ =
                            PostMessageW(Some(target), WM_APP_MEDIA_FAILED, WPARAM(code), LPARAM(0));
                    }
                    Ok(())
                },
            ))
            .context("MediaFailed hook gagal")?;

        let hwnd_raw_state = hwnd.0 as usize;
        let session = player
            .PlaybackSession()
            .context("PlaybackSession gagal")?;
        let state_token = session
            .PlaybackStateChanged(&TypedEventHandler::<MediaPlaybackSession, IInspectable>::new(
                move |sender, _| {
                    let st = sender
                        .as_ref()
                        .and_then(|s| s.PlaybackState().ok())
                        .map(|v| v.0 as usize)
                        .unwrap_or(0);
                    unsafe {
                        let target = HWND(hwnd_raw_state as *mut c_void);
                        let _ =
                            PostMessageW(Some(target), WM_APP_PLAYBACK_STATE, WPARAM(st), LPARAM(0));
                    }
                    Ok(())
                },
            ))
            .context("PlaybackStateChanged hook gagal")?;

        Ok(Self {
            player,
            smtc,
            pending_seek_ms: 0,
            playback_rate: 1.0,
            is_muted: false,
            _ended_token: ended_token,
            _failed_token: failed_token,
            _state_token: state_token,
        })
    }

    pub fn play_stream_url(&mut self, stream_url: &str, track: &TrackInfo, resume_ms: u64) -> Result<()> {
        let uri = Uri::CreateUri(&HSTRING::from(stream_url)).context("URI stream tidak valid")?;
        let source = MediaSource::CreateFromUri(&uri).context("MediaSource::CreateFromUri gagal")?;
        self.pending_seek_ms = resume_ms;
        self.smtc.update_track(track);
        self.smtc.set_status(MediaPlaybackStatus::Changing);
        self.player
            .SetSource(&source)
            .context("MediaPlayer SetSource gagal")?;
        let _ = self.player.SetIsMuted(self.is_muted);
        self.player.Play().context("MediaPlayer Play gagal")?;
        if (self.playback_rate - 1.0).abs() > 0.01 {
            let _ = self.player.SetPlaybackRate(self.playback_rate);
            if let Ok(session) = self.player.PlaybackSession() {
                let _ = session.SetPlaybackRate(self.playback_rate);
            }
        }
        if resume_ms > 0 {
            let _ = self.seek_ms(resume_ms);
        }
        Ok(())
    }

    pub fn apply_pending_seek_if_ready(&mut self) {
        if self.pending_seek_ms > 0 {
            let ms = self.pending_seek_ms;
            if self.seek_ms(ms).is_ok() {
                self.pending_seek_ms = 0;
            }
        }
    }

    pub fn play(&self) -> Result<()> {
        self.player.Play().context("Play gagal")?;
        self.smtc.set_status(MediaPlaybackStatus::Playing);
        Ok(())
    }

    pub fn pause(&self) -> Result<()> {
        self.player.Pause().context("Pause gagal")?;
        self.smtc.set_status(MediaPlaybackStatus::Paused);
        Ok(())
    }

    pub fn toggle_play_pause(&self) -> Result<bool> {
        if self.is_playing() {
            self.pause()?;
            Ok(false)
        } else {
            self.play()?;
            Ok(true)
        }
    }

    pub fn seek_ms(&self, ms: u64) -> Result<()> {
        let session = self.player.PlaybackSession()?;
        let ticks = (ms as i64).saturating_mul(10_000);
        session
            .SetPosition(TimeSpan { duration: ticks })
            .context("SetPosition gagal")?;
        Ok(())
    }

    pub fn set_volume(&self, vol: f32) -> Result<()> {
        self.player
            .SetVolume(vol.clamp(0.0, 1.0) as f64)
            .context("SetVolume gagal")?;
        Ok(())
    }

    pub fn set_muted(&mut self, muted: bool) -> Result<()> {
        self.player
            .SetIsMuted(muted)
            .context("SetIsMuted gagal")?;
        self.is_muted = muted;
        Ok(())
    }

    pub fn set_playback_rate(&mut self, rate: f32) -> Result<()> {
        let val = rate.clamp(0.5, 2.0) as f64;
        self.playback_rate = val;
        self.player
            .SetPlaybackRate(val)
            .context("SetPlaybackRate gagal")?;
        if let Ok(session) = self.player.PlaybackSession() {
            let _ = session.SetPlaybackRate(val);
        }
        Ok(())
    }

    pub fn is_playing(&self) -> bool {
        self.player
            .PlaybackSession()
            .and_then(|s| s.PlaybackState())
            .map(|st| st == MediaPlaybackState::Playing || st == MediaPlaybackState::Buffering)
            .unwrap_or(false)
    }

    pub fn sync_smtc_status(&self) {
        let status = match self
            .player
            .PlaybackSession()
            .and_then(|s| s.PlaybackState())
        {
            Ok(MediaPlaybackState::Playing) => MediaPlaybackStatus::Playing,
            Ok(MediaPlaybackState::Paused) => MediaPlaybackStatus::Paused,
            Ok(MediaPlaybackState::Opening) | Ok(MediaPlaybackState::Buffering) => {
                MediaPlaybackStatus::Changing
            }
            _ => MediaPlaybackStatus::Stopped,
        };
        self.smtc.set_status(status);
    }

    pub fn position_and_duration_ms(&self) -> (u64, u64) {
        let Ok(session) = self.player.PlaybackSession() else {
            return (0, 0);
        };
        let pos = session
            .Position()
            .map(|t| (t.duration.max(0) / 10_000) as u64)
            .unwrap_or(0);
        let dur = session
            .NaturalDuration()
            .map(|t| (t.duration.max(0) / 10_000) as u64)
            .unwrap_or(0);
        (pos, dur)
    }
}
