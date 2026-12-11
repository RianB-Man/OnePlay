# OnePlay

Pemutar musik native Windows 11 yang dibangun dengan **Rust**, **Direct2D**, **DirectComposition**, **WinRT MediaPlayer**, dan **Windows SMTC**, dilengkapi lirik melayang tersinkronisasi, dukungan YouTube / YouTube Music, pustaka audio lokal, dan dukungan playlist Spotify.

## Fitur Utama

- **Pemutar Native Ringan**: UI dirender langsung ke GPU via Direct2D + DirectComposition, tanpa WebView atau Chromium.
- **Pencarian & Streaming YouTube / YouTube Music**: Cari lagu dan playlist langsung dari aplikasi, atau tempel URL YouTube, YouTube Music, maupun Spotify (`playlist`, `album`, `track`). Streaming audio diresolusi menggunakan `yt-dlp`.
- **Pustaka Audio Lokal (PC)**: Pindai folder musik lokal untuk format `MP3`, `M4A`, `FLAC`, `WAV`, `OGG`, dan `OPUS` (termasuk metadata ID3, cover album, dan file lirik `.lrc` lokal).
- **Lirik Tersinkronisasi**: Mengambil lirik dari LRCLIB dan menyimpannya ke SQLite (`cache.db`), dengan klik baris lirik untuk melompat ke waktu lagu, pengaturan offset waktu (`ms`), dan skala ukuran teks lirik.
- **Multi-Playlist & Impor Playlist**: Buat playlist kustom di SQLite (`Tersimpan`), tentukan playlist tujuan tombol favorit (`★` / `♥`), kelola isi playlist, dan impor playlist langsung dari link YouTube, YouTube Music, atau playlist publik Spotify.
- **Integrasi Spotify**: Mendukung impor link/URI playlist, album, dan track publik Spotify, serta autentikasi opsional Spotify Web API (OAuth 2.0 PKCE di `http://127.0.0.1:28941/callback`).
- **Tampilan & Kontrol Windows 11**:
  - Preset tema: **Liquid Glass**, **Auto**, **Warm Dark**, **Warm Light**, dan **Minimal** dengan pengaturan transparansi dan aksen warna adaptif dari cover album.
  - Mode **Ringkas (Mini Player)** dengan kontrol prev/play/next, seek bar, dan pengatur volume.
  - Menu **System Tray**, dukungan tombol media Windows (**SMTC**), mode **Always on Top**, **Click-Through** (`Ctrl+Alt+T`), **Kecepatan Putar** (`0.75x` sampai `1.5x`), **Sleep Timer**, dan pintasan keyboard (`Spasi`, panah, `M`, `S`, `R`, `Ctrl+F`, `Tab`, `Esc`).
- **Keamanan Kredensial Lokal**: Cookie YouTube Music opsional dan token sesi Spotify dienkripsi menggunakan **Windows DPAPI** dan disimpan di `%LOCALAPPDATA%\OnePlay\`.

## Prasyarat Build

- **OS**: Windows 10 / Windows 11 (`x86_64-pc-windows-msvc`)
- **Rust**: `1.85` atau lebih baru
- **Visual Studio Build Tools** (komponen *Desktop development with C++* dan *Windows 10/11 SDK* agar `rc.exe` dan linker MSVC tersedia)
- **Runtime Eksternal (Opsional untuk streaming YouTube)**: [`yt-dlp`](https://github.com/yt-dlp/yt-dlp) tersedia di `PATH`

## Cara Build

Jalankan di PowerShell atau Developer Command Prompt (dengan toolchain MSVC x64 aktif):

```powershell
cargo build --release
```

Hasil executable berada di:

```text
target\x86_64-pc-windows-msvc\release\OnePlay.exe
```

## Struktur Proyek

```text
.
├── .cargo/          # Konfigurasi target build Windows MSVC x64
├── assets/          # Ikon aplikasi (.ico) & resource script (.rc)
├── src/
│   ├── app.rs       # Background worker & koordinasi state asinkron
│   ├── config/      # AppConfig JSON & enkripsi Windows DPAPI
│   ├── local/       # Pemindai folder musik lokal, tag ID3v2, & sidecar LRC
│   ├── lyrics/      # Klien LRCLIB, parser LRC, & SQLite cache/playlist
│   ├── player/      # WinRT MediaPlayer, integrasi SMTC, & antrean putar
│   ├── spotify/     # Parser link Spotify, embed publik, & OAuth 2.0 PKCE
│   ├── tray/        # Ikon & menu konteks System Tray Win32
│   ├── ui/          # Jendela Win32, Direct2D renderer, tema, & animasi
│   └── ytmusic/     # Klien InnerTube YouTube/YTM & wrapper yt-dlp
├── build.rs         # Kompilasi resource ikon Windows lewat rc.exe
└── Cargo.toml
```
