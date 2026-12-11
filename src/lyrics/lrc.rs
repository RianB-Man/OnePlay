#[derive(Debug, Clone)]
pub struct LyricLine {
    pub time_ms: u64,
    pub text: String,
}

#[derive(Debug, Clone)]
pub enum LyricsContent {
    Loading,
    Synced {
        lines: Vec<LyricLine>,
        embedded_offset_ms: i32,
    },
    Plain(Vec<String>),
    NotFound,
}

impl LyricsContent {
    pub fn from_raw(synced_lrc: Option<&str>, plain: Option<&str>) -> Self {
        if let Some(raw) = synced_lrc.map(str::trim).filter(|s| !s.is_empty()) {
            let (lines, embedded_offset_ms) = parse_lrc(raw);
            if !lines.is_empty() {
                return Self::Synced {
                    lines,
                    embedded_offset_ms,
                };
            }
        }
        if let Some(raw_plain) = plain.map(str::trim).filter(|s| !s.is_empty()) {
            let lines: Vec<String> = raw_plain
                .lines()
                .map(str::trim)
                .filter(|l| !l.is_empty())
                .map(ToString::to_string)
                .collect();
            if !lines.is_empty() {
                return Self::Plain(lines);
            }
        }
        Self::NotFound
    }

    pub fn active_line_index(&self, position_ms: u64, user_offset_ms: i32) -> Option<usize> {
        let Self::Synced {
            lines,
            embedded_offset_ms,
        } = self
        else {
            return None;
        };
        if lines.is_empty() {
            return None;
        }
        let effective = (position_ms as i64) + (*embedded_offset_ms as i64) + (user_offset_ms as i64);
        if effective < 0 {
            return None;
        }
        let effective_u64 = effective as u64;
        let idx = lines.partition_point(|line| line.time_ms <= effective_u64);
        if idx == 0 {
            None
        } else {
            Some(idx - 1)
        }
    }
}

pub fn parse_lrc(raw: &str) -> (Vec<LyricLine>, i32) {
    let mut lines = Vec::new();
    let mut embedded_offset_ms = 0i32;

    for raw_line in raw.lines() {
        let trimmed = raw_line.trim();
        if trimmed.is_empty() {
            continue;
        }

        let mut rest = trimmed;
        let mut timestamps = Vec::new();

        while rest.starts_with('[') {
            let Some(end) = rest.find(']') else {
                break;
            };
            let tag = &rest[1..end];
            if let Some(ms) = parse_timestamp_tag(tag) {
                timestamps.push(ms);
                rest = &rest[end + 1..];
            } else if let Some(off) = tag.strip_prefix("offset:") {
                if let Ok(parsed) = off.trim().parse::<i32>() {
                    embedded_offset_ms = parsed;
                }
                rest = "";
                break;
            } else {
                // Tag metadata lain seperti [ti:...], [ar:...], [al:...]
                rest = "";
                break;
            }
        }

        if timestamps.is_empty() {
            continue;
        }

        let lyric_text = rest.trim();
        let display_text = if lyric_text.is_empty() {
            "♪".to_string()
        } else {
            lyric_text.to_string()
        };

        for ts in timestamps {
            lines.push(LyricLine {
                time_ms: ts,
                text: display_text.clone(),
            });
        }
    }

    lines.sort_by_key(|l| l.time_ms);
    (lines, embedded_offset_ms)
}

fn parse_timestamp_tag(tag: &str) -> Option<u64> {
    let (min_str, sec_part) = tag.split_once(':')?;
    let mins: u64 = min_str.trim().parse().ok()?;

    let (sec_str, frac_ms) = if let Some((s, f)) = sec_part.split_once('.') {
        let f_trim = f.trim();
        let ms = match f_trim.len() {
            0 => 0,
            1 => f_trim.parse::<u64>().ok()? * 100,
            2 => f_trim.parse::<u64>().ok()? * 10,
            _ => f_trim[..3].parse::<u64>().ok()?,
        };
        (s, ms)
    } else {
        (sec_part, 0)
    };

    let secs: u64 = sec_str.trim().parse().ok()?;
    Some((mins * 60 + secs) * 1000 + frac_ms)
}
