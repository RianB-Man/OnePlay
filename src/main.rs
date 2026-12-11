#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod config;
mod local;
mod lyrics;
mod player;
mod spotify;
mod tray;
mod ui;
mod ytmusic;

use anyhow::{Context, Result};
use tracing_subscriber::EnvFilter;
use windows::Win32::System::WinRT::{RoInitialize, RoUninitialize, RO_INIT_SINGLETHREADED};
use windows::Win32::UI::HiDpi::{
    SetProcessDpiAwarenessContext, DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2,
};

fn main() {
    init_logging();

    if let Err(err) = run_app() {
        tracing::error!("Aplikasi berhenti dengan error: {err:#}");
    }
}

fn run_app() -> Result<()> {
    #[allow(deprecated)]
    let _ = rustls::crypto::ring::default_provider().install_default();

    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        RoInitialize(RO_INIT_SINGLETHREADED).context("RoInitialize gagal")?;
    }

    let cfg = config::AppConfig::load_or_default();
    let res = ui::run(cfg);

    unsafe {
        RoUninitialize();
    }
    res
}

fn init_logging() {
    if !cfg!(debug_assertions) && std::env::var_os("RUST_LOG").is_none() {
        return;
    }
    let default_level = if cfg!(debug_assertions) {
        "info"
    } else {
        "off"
    };
    let filter =
        EnvFilter::try_from_default_env().unwrap_or_else(|_| EnvFilter::new(default_level));
    let _ = tracing_subscriber::fmt()
        .with_env_filter(filter)
        .with_target(false)
        .try_init();
}
