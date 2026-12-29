use image::imageops::FilterType;
use windows::Win32::Graphics::Direct2D::Common::D2D1_COLOR_F;

use crate::config::ThemePreset;

#[derive(Debug, Clone, Copy)]
pub struct ThemeColors {
    pub scrim: D2D1_COLOR_F,
    pub surface_elevated: D2D1_COLOR_F,
    pub surface_hover: D2D1_COLOR_F,
    pub border: D2D1_COLOR_F,
    pub card_border: D2D1_COLOR_F,
    pub text_active: D2D1_COLOR_F,
    pub text_inactive: D2D1_COLOR_F,
    pub text_muted: D2D1_COLOR_F,
    pub text_shadow: D2D1_COLOR_F,
    pub accent: D2D1_COLOR_F,
    pub accent_fg: D2D1_COLOR_F,
    pub accent_tint: D2D1_COLOR_F,
    pub progress_track: D2D1_COLOR_F,
    pub grip: D2D1_COLOR_F,
    pub badge_bg: D2D1_COLOR_F,
    pub danger: D2D1_COLOR_F,
    pub corner_radius: f32,
    pub use_acrylic: bool,
    pub is_liquid_glass: bool,
    pub glass_highlight_top: D2D1_COLOR_F,
    pub glass_highlight_bottom: D2D1_COLOR_F,
    pub glass_sheen_top: D2D1_COLOR_F,
    pub glass_sheen_bottom: D2D1_COLOR_F,
    pub player_bar_bg: D2D1_COLOR_F,
    pub player_bar_is_dark: bool,
    pub ambient_opacity: f32,
}

const fn rgba(r: u8, g: u8, b: u8, a: f32) -> D2D1_COLOR_F {
    D2D1_COLOR_F {
        r: r as f32 / 255.0,
        g: g as f32 / 255.0,
        b: b as f32 / 255.0,
        a,
    }
}

pub fn resolve_theme(
    preset: ThemePreset,
    windows_is_light: bool,
    opacity: f32,
    accent_override: Option<D2D1_COLOR_F>,
) -> ThemeColors {
    let resolved = match preset {
        ThemePreset::Auto => {
            if windows_is_light {
                ThemePreset::GlassLight
            } else {
                ThemePreset::GlassDark
            }
        }
        other => other,
    };

    let op = opacity.clamp(0.30, 1.0);

    match resolved {
        ThemePreset::GlassDark | ThemePreset::Auto => {
            let accent = adapt_accent(
                accent_override.unwrap_or_else(|| rgba(255, 78, 32, 1.0)),
                false,
            );
            ThemeColors {
                scrim: rgba(16, 15, 14, 0.94 * op),
                surface_elevated: rgba(28, 26, 24, 0.90),
                surface_hover: rgba(255, 255, 255, 0.14),
                border: rgba(255, 255, 255, 0.14 * op),
                card_border: rgba(255, 255, 255, 0.12),
                text_active: rgba(255, 255, 255, 0.98),
                text_inactive: rgba(255, 255, 255, 0.56),
                text_muted: rgba(240, 236, 230, 0.84),
                text_shadow: rgba(0, 0, 0, 0.56),
                accent,
                accent_fg: contrast_fg_for(accent),
                accent_tint: D2D1_COLOR_F { a: 0.16, ..accent },
                progress_track: rgba(255, 255, 255, 0.22),
                grip: rgba(255, 255, 255, 0.30),
                badge_bg: rgba(255, 255, 255, 0.11),
                danger: rgba(214, 69, 69, 0.92),
                corner_radius: 14.0,
                use_acrylic: true,
                is_liquid_glass: false,
                glass_highlight_top: rgba(0, 0, 0, 0.0),
                glass_highlight_bottom: rgba(0, 0, 0, 0.0),
                glass_sheen_top: rgba(0, 0, 0, 0.0),
                glass_sheen_bottom: rgba(0, 0, 0, 0.0),
                player_bar_bg: rgba(11, 11, 13, 0.95),
                player_bar_is_dark: true,
                ambient_opacity: 0.94 * op,
            }
        }
        ThemePreset::GlassLight => {
            let accent = adapt_accent(
                accent_override.unwrap_or_else(|| rgba(189, 79, 24, 1.0)),
                true,
            );
            ThemeColors {
                scrim: rgba(244, 240, 232, 0.95 * op),
                surface_elevated: rgba(234, 228, 217, 0.97),
                surface_hover: rgba(223, 215, 202, 0.98),
                border: rgba(27, 25, 23, 0.14 * op),
                card_border: rgba(27, 25, 23, 0.10),
                text_active: rgba(27, 25, 23, 0.98),
                text_inactive: rgba(84, 78, 70, 0.72),
                text_muted: rgba(74, 68, 60, 0.92),
                text_shadow: rgba(255, 255, 255, 0.0),
                accent,
                accent_fg: contrast_fg_for(accent),
                accent_tint: D2D1_COLOR_F { a: 0.13, ..accent },
                progress_track: rgba(27, 25, 23, 0.16),
                grip: rgba(27, 25, 23, 0.24),
                badge_bg: rgba(27, 25, 23, 0.08),
                danger: rgba(214, 69, 69, 0.90),
                corner_radius: 14.0,
                use_acrylic: true,
                is_liquid_glass: false,
                glass_highlight_top: rgba(0, 0, 0, 0.0),
                glass_highlight_bottom: rgba(0, 0, 0, 0.0),
                glass_sheen_top: rgba(0, 0, 0, 0.0),
                glass_sheen_bottom: rgba(0, 0, 0, 0.0),
                player_bar_bg: rgba(232, 226, 216, 0.96),
                player_bar_is_dark: false,
                ambient_opacity: 0.24 * op,
            }
        }
        ThemePreset::Minimal => {
            let accent = adapt_accent(
                accent_override.unwrap_or_else(|| rgba(235, 134, 74, 1.0)),
                false,
            );
            ThemeColors {
                scrim: rgba(16, 15, 14, 0.44 * op),
                surface_elevated: rgba(26, 24, 22, 0.72),
                surface_hover: rgba(40, 37, 33, 0.82),
                border: rgba(247, 240, 230, 0.10 * op),
                card_border: rgba(247, 240, 230, 0.09),
                text_active: rgba(247, 243, 236, 0.98),
                text_inactive: rgba(214, 208, 198, 0.78),
                text_muted: rgba(226, 220, 211, 0.92),
                text_shadow: rgba(0, 0, 0, 0.72),
                accent,
                accent_fg: contrast_fg_for(accent),
                accent_tint: D2D1_COLOR_F { a: 0.18, ..accent },
                progress_track: rgba(247, 240, 230, 0.20),
                grip: rgba(247, 240, 230, 0.26),
                badge_bg: rgba(247, 240, 230, 0.12),
                danger: rgba(214, 69, 69, 0.90),
                corner_radius: 14.0,
                use_acrylic: false,
                is_liquid_glass: false,
                glass_highlight_top: rgba(0, 0, 0, 0.0),
                glass_highlight_bottom: rgba(0, 0, 0, 0.0),
                glass_sheen_top: rgba(0, 0, 0, 0.0),
                glass_sheen_bottom: rgba(0, 0, 0, 0.0),
                player_bar_bg: rgba(14, 14, 16, 0.86),
                player_bar_is_dark: true,
                ambient_opacity: 0.20 * op,
            }
        }
        ThemePreset::LiquidGlass => {
            let default_accent = if windows_is_light {
                rgba(48, 146, 245, 1.0)
            } else {
                rgba(110, 198, 255, 1.0)
            };
            let accent = adapt_accent(accent_override.unwrap_or(default_accent), false);
            ThemeColors {
                scrim: rgba(18, 24, 34, 0.22 * op),
                surface_elevated: rgba(18, 24, 34, 0.26),
                surface_hover: rgba(255, 255, 255, 0.22),
                border: rgba(255, 255, 255, 0.56),
                card_border: rgba(255, 255, 255, 0.32),
                text_active: rgba(255, 255, 255, 0.99),
                text_inactive: rgba(232, 240, 250, 0.72),
                text_muted: rgba(238, 244, 252, 0.92),
                text_shadow: rgba(0, 0, 0, 0.78),
                accent,
                accent_fg: contrast_fg_for(accent),
                accent_tint: D2D1_COLOR_F { a: 0.18, ..accent },
                progress_track: rgba(255, 255, 255, 0.26),
                grip: rgba(255, 255, 255, 0.55),
                badge_bg: rgba(255, 255, 255, 0.14),
                danger: rgba(220, 68, 68, 0.90),
                corner_radius: 20.0,
                use_acrylic: false,
                is_liquid_glass: true,
                glass_highlight_top: rgba(255, 255, 255, 0.76),
                glass_highlight_bottom: rgba(255, 255, 255, 0.36),
                glass_sheen_top: rgba(255, 255, 255, 0.22),
                glass_sheen_bottom: rgba(255, 255, 255, 0.04),
                player_bar_bg: rgba(12, 16, 22, 0.54),
                player_bar_is_dark: true,
                ambient_opacity: 0.48 * op,
            }
        }
    }
}

fn srgb_to_linear(c: f32) -> f32 {
    if c <= 0.04045 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

fn relative_luminance(c: D2D1_COLOR_F) -> f32 {
    0.2126 * srgb_to_linear(c.r.clamp(0.0, 1.0))
        + 0.7152 * srgb_to_linear(c.g.clamp(0.0, 1.0))
        + 0.0722 * srgb_to_linear(c.b.clamp(0.0, 1.0))
}

fn contrast_fg_for(bg: D2D1_COLOR_F) -> D2D1_COLOR_F {
    if relative_luminance(bg) > 0.34 {
        rgba(20, 18, 16, 1.0)
    } else {
        rgba(255, 255, 255, 1.0)
    }
}

fn adapt_accent(c: D2D1_COLOR_F, light_bg: bool) -> D2D1_COLOR_F {
    let mut r = c.r.clamp(0.0, 1.0);
    let mut g = c.g.clamp(0.0, 1.0);
    let mut b = c.b.clamp(0.0, 1.0);
    let lum = relative_luminance(D2D1_COLOR_F { r, g, b, a: 1.0 });
    if light_bg && lum > 0.26 {
        let scale = (0.24 / lum).sqrt().clamp(0.35, 0.85);
        r *= scale;
        g *= scale;
        b *= scale;
    } else if !light_bg && lum < 0.26 {
        let lift = (0.32 - lum).clamp(0.15, 0.50);
        r = (r + lift * (1.0 - r)).min(1.0);
        g = (g + lift * (1.0 - g)).min(1.0);
        b = (b + lift * (1.0 - b)).min(1.0);
    }
    D2D1_COLOR_F { r, g, b, a: 1.0 }
}

pub struct PreparedCover {
    pub width: u32,
    pub height: u32,
    pub bgra_premultiplied: Vec<u8>,
    pub ambient_width: u32,
    pub ambient_height: u32,
    pub ambient_bgra_premultiplied: Vec<u8>,
    pub accent: Option<D2D1_COLOR_F>,
}

/// Mendekode byte thumbnail cover album menjadi buffer BGRA premultiplied 256x256
/// dengan sudut membulat halus, ambient blur kecil 48x48 (~9 KB), serta warna aksen dominan.
pub fn prepare_cover_image(raw_bytes: &[u8]) -> Option<PreparedCover> {
    let img = image::load_from_memory(raw_bytes).ok()?;
    let size = 256u32;
    let amb_size = 48u32;
    let rgba_img = img.resize_to_fill(size, size, FilterType::Triangle).to_rgba8();
    let amb_rgba = img
        .resize_to_fill(amb_size, amb_size, FilterType::Triangle)
        .to_rgba8();
    drop(img);

    let raw = rgba_img.as_raw();
    let accent = extract_dominant_accent(raw);
    let radius = 14.0f32;
    let mut bgra = Vec::with_capacity((size * size * 4) as usize);

    for y in 0..size {
        for x in 0..size {
            let idx = ((y * size + x) * 4) as usize;
            let r = raw[idx] as f32;
            let g = raw[idx + 1] as f32;
            let b = raw[idx + 2] as f32;
            let base_a = raw[idx + 3] as f32 / 255.0;

            let mask = rounded_corner_alpha(x as f32 + 0.5, y as f32 + 0.5, size as f32, size as f32, radius);
            let a = (base_a * mask).clamp(0.0, 1.0);

            bgra.push((b * a).round() as u8);
            bgra.push((g * a).round() as u8);
            bgra.push((r * a).round() as u8);
            bgra.push((a * 255.0).round() as u8);
        }
    }

    let ambient_bgra_premultiplied = build_ambient_bgra(amb_rgba.as_raw(), amb_size as usize);

    Some(PreparedCover {
        width: size,
        height: size,
        bgra_premultiplied: bgra,
        ambient_width: amb_size,
        ambient_height: amb_size,
        ambient_bgra_premultiplied,
        accent,
    })
}

fn build_ambient_bgra(raw: &[u8], dim: usize) -> Vec<u8> {
    let mut buf_a = raw.to_vec();
    let mut buf_b = vec![0u8; raw.len()];

    // 4 pass box blur 3x3 membuat gradasi ambient lembut seperti layar penuh blur tanpa buffer besar
    for _ in 0..4 {
        for y in 0..dim {
            for x in 0..dim {
                let mut sr = 0u32;
                let mut sg = 0u32;
                let mut sb = 0u32;
                let mut cnt = 0u32;
                for dy in -2i32..=2 {
                    let ny = (y as i32 + dy).clamp(0, dim as i32 - 1) as usize;
                    for dx in -2i32..=2 {
                        let nx = (x as i32 + dx).clamp(0, dim as i32 - 1) as usize;
                        let idx = (ny * dim + nx) * 4;
                        sr += buf_a[idx] as u32;
                        sg += buf_a[idx + 1] as u32;
                        sb += buf_a[idx + 2] as u32;
                        cnt += 1;
                    }
                }
                let out_idx = (y * dim + x) * 4;
                buf_b[out_idx] = (sr / cnt) as u8;
                buf_b[out_idx + 1] = (sg / cnt) as u8;
                buf_b[out_idx + 2] = (sb / cnt) as u8;
                buf_b[out_idx + 3] = 255;
            }
        }
        std::mem::swap(&mut buf_a, &mut buf_b);
    }

    let mut out = Vec::with_capacity(dim * dim * 4);
    for chunk in buf_a.chunks_exact(4) {
        let r = chunk[0] as f32;
        let g = chunk[1] as f32;
        let b = chunk[2] as f32;
        let avg = (r + g + b) / 3.0;
        let sat = 1.28f32;
        let dark = 0.72f32;
        let fr = ((avg + (r - avg) * sat) * dark).clamp(0.0, 220.0) as u8;
        let fg = ((avg + (g - avg) * sat) * dark).clamp(0.0, 220.0) as u8;
        let fb = ((avg + (b - avg) * sat) * dark).clamp(0.0, 220.0) as u8;
        out.push(fb);
        out.push(fg);
        out.push(fr);
        out.push(255);
    }
    out
}

fn rounded_corner_alpha(x: f32, y: f32, w: f32, h: f32, r: f32) -> f32 {
    let cx = if x < r {
        r
    } else if x > w - r {
        w - r
    } else {
        return 1.0;
    };
    let cy = if y < r {
        r
    } else if y > h - r {
        h - r
    } else {
        return 1.0;
    };
    let dx = x - cx;
    let dy = y - cy;
    let dist = (dx * dx + dy * dy).sqrt();
    (r + 0.5 - dist).clamp(0.0, 1.0)
}

fn extract_dominant_accent(rgba: &[u8]) -> Option<D2D1_COLOR_F> {
    // 12 bucket hue + akumulasi RGB berbobot saturasi
    let mut weight_sum = [0.0f32; 12];
    let mut r_sum = [0.0f32; 12];
    let mut g_sum = [0.0f32; 12];
    let mut b_sum = [0.0f32; 12];

    for chunk in rgba.chunks_exact(4).step_by(7) {
        let r = chunk[0] as f32 / 255.0;
        let g = chunk[1] as f32 / 255.0;
        let b = chunk[2] as f32 / 255.0;

        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let delta = max - min;
        if max < 0.16 || min > 0.88 || delta < 0.12 {
            continue;
        }
        let sat = delta / max;
        let hue = if (max - r).abs() < f32::EPSILON {
            ((g - b) / delta).rem_euclid(6.0)
        } else if (max - g).abs() < f32::EPSILON {
            (b - r) / delta + 2.0
        } else {
            (r - g) / delta + 4.0
        };
        let bucket = ((hue * 2.0) as usize).min(11);
        let w = sat * max;
        weight_sum[bucket] += w;
        r_sum[bucket] += r * w;
        g_sum[bucket] += g * w;
        b_sum[bucket] += b * w;
    }

    let (best_idx, &best_w) = weight_sum
        .iter()
        .enumerate()
        .max_by(|a, b| a.1.partial_cmp(b.1).unwrap_or(std::cmp::Ordering::Equal))?;

    if best_w <= 0.01 {
        return None;
    }

    Some(D2D1_COLOR_F {
        r: (r_sum[best_idx] / best_w).clamp(0.0, 1.0),
        g: (g_sum[best_idx] / best_w).clamp(0.0, 1.0),
        b: (b_sum[best_idx] / best_w).clamp(0.0, 1.0),
        a: 1.0,
    })
}
