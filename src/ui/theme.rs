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
                accent_override.unwrap_or_else(|| rgba(229, 120, 58, 1.0)),
                false,
            );
            ThemeColors {
                scrim: rgba(23, 21, 19, 0.92 * op),
                surface_elevated: rgba(34, 31, 28, 0.94),
                surface_hover: rgba(46, 42, 37, 0.96),
                border: rgba(247, 240, 230, 0.14 * op),
                card_border: rgba(247, 240, 230, 0.09),
                text_active: rgba(247, 243, 236, 0.98),
                text_inactive: rgba(146, 138, 127, 0.94),
                text_muted: rgba(186, 178, 166, 0.96),
                text_shadow: rgba(0, 0, 0, 0.0),
                accent,
                accent_fg: contrast_fg_for(accent),
                accent_tint: D2D1_COLOR_F { a: 0.14, ..accent },
                progress_track: rgba(247, 240, 230, 0.14),
                grip: rgba(247, 240, 230, 0.28),
                badge_bg: rgba(247, 240, 230, 0.08),
                danger: rgba(214, 69, 69, 0.90),
                corner_radius: 16.0,
                use_acrylic: true,
                is_liquid_glass: false,
                glass_highlight_top: rgba(0, 0, 0, 0.0),
                glass_highlight_bottom: rgba(0, 0, 0, 0.0),
                glass_sheen_top: rgba(0, 0, 0, 0.0),
                glass_sheen_bottom: rgba(0, 0, 0, 0.0),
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
                text_inactive: rgba(107, 99, 89, 0.94),
                text_muted: rgba(84, 78, 70, 0.96),
                text_shadow: rgba(255, 255, 255, 0.0),
                accent,
                accent_fg: contrast_fg_for(accent),
                accent_tint: D2D1_COLOR_F { a: 0.13, ..accent },
                progress_track: rgba(27, 25, 23, 0.13),
                grip: rgba(27, 25, 23, 0.24),
                badge_bg: rgba(27, 25, 23, 0.07),
                danger: rgba(214, 69, 69, 0.90),
                corner_radius: 16.0,
                use_acrylic: true,
                is_liquid_glass: false,
                glass_highlight_top: rgba(0, 0, 0, 0.0),
                glass_highlight_bottom: rgba(0, 0, 0, 0.0),
                glass_sheen_top: rgba(0, 0, 0, 0.0),
                glass_sheen_bottom: rgba(0, 0, 0, 0.0),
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
                text_inactive: rgba(214, 208, 198, 0.88),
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
                text_inactive: rgba(232, 240, 250, 0.86),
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
    pub accent: Option<D2D1_COLOR_F>,
}

/// Mendekode byte thumbnail cover album menjadi buffer BGRA premultiplied 128x128
/// dengan sudut membulat halus serta mengekstrak warna aksen dominan.
pub fn prepare_cover_image(raw_bytes: &[u8]) -> Option<PreparedCover> {
    let img = image::load_from_memory(raw_bytes).ok()?;
    let size = 128u32;
    let rgba_img = img.resize_to_fill(size, size, FilterType::Triangle).to_rgba8();
    drop(img);
    let raw = rgba_img.as_raw();

    let accent = extract_dominant_accent(raw);
    let radius = 20.0f32;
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

    Some(PreparedCover {
        width: size,
        height: size,
        bgra_premultiplied: bgra,
        accent,
    })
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
