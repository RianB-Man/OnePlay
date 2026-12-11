use std::time::{SystemTime, UNIX_EPOCH};

use crate::ytmusic::TrackInfo;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepeatMode {
    Off = 0,
    All = 1,
    One = 2,
}

impl RepeatMode {
    pub fn from_u8(v: u8) -> Self {
        match v {
            1 => Self::All,
            2 => Self::One,
            _ => Self::Off,
        }
    }

    pub fn next(self) -> Self {
        match self {
            Self::Off => Self::All,
            Self::All => Self::One,
            Self::One => Self::Off,
        }
    }

    pub fn label(self) -> &'static str {
        match self {
            Self::Off => "Off",
            Self::All => "All",
            Self::One => "One",
        }
    }
}

pub enum PrevAction {
    RestartCurrent,
    Switch(TrackInfo),
    None,
}

pub struct PlayQueue {
    pub items: Vec<TrackInfo>,
    pub current_index: Option<usize>,
    pub shuffle: bool,
    pub repeat: RepeatMode,
    rng_state: u64,
}

impl PlayQueue {
    pub fn new(shuffle: bool, repeat_mode: u8) -> Self {
        let seed = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map(|d| d.as_nanos() as u64)
            .unwrap_or(0x9E37_79B9_7F4A_7C15)
            | 1;
        Self {
            items: Vec::new(),
            current_index: None,
            shuffle,
            repeat: RepeatMode::from_u8(repeat_mode),
            rng_state: seed,
        }
    }

    pub fn current(&self) -> Option<&TrackInfo> {
        self.current_index.and_then(|i| self.items.get(i))
    }

    pub fn play_now(&mut self, track: TrackInfo) -> TrackInfo {
        if let Some(pos) = self.items.iter().position(|t| t.video_id == track.video_id) {
            self.current_index = Some(pos);
            return self.items[pos].clone();
        }
        let insert_idx = self
            .current_index
            .map(|i| (i + 1).min(self.items.len()))
            .unwrap_or(self.items.len());
        self.items.insert(insert_idx, track.clone());
        self.current_index = Some(insert_idx);
        track
    }

    pub fn enqueue(&mut self, track: TrackInfo) -> bool {
        if self.items.iter().any(|t| t.video_id == track.video_id) {
            return false;
        }
        self.items.push(track);
        true
    }

    pub fn select(&mut self, idx: usize) -> Option<TrackInfo> {
        if idx < self.items.len() {
            self.current_index = Some(idx);
            Some(self.items[idx].clone())
        } else {
            None
        }
    }

    pub fn remove(&mut self, idx: usize) {
        if idx >= self.items.len() {
            return;
        }
        self.items.remove(idx);
        if self.items.is_empty() {
            self.current_index = None;
            return;
        }
        if let Some(cur) = self.current_index {
            if idx < cur {
                self.current_index = Some(cur - 1);
            } else if idx == cur {
                self.current_index = Some(cur.min(self.items.len() - 1));
            }
        }
    }

    pub fn move_up(&mut self, idx: usize) {
        if idx == 0 || idx >= self.items.len() {
            return;
        }
        self.items.swap(idx, idx - 1);
        if let Some(cur) = self.current_index {
            if cur == idx {
                self.current_index = Some(idx - 1);
            } else if cur == idx - 1 {
                self.current_index = Some(idx);
            }
        }
    }

    pub fn move_down(&mut self, idx: usize) {
        if idx + 1 >= self.items.len() {
            return;
        }
        self.items.swap(idx, idx + 1);
        if let Some(cur) = self.current_index {
            if cur == idx {
                self.current_index = Some(idx + 1);
            } else if cur == idx + 1 {
                self.current_index = Some(idx);
            }
        }
    }

    pub fn advance_next(&mut self, auto_ended: bool) -> Option<TrackInfo> {
        if self.items.is_empty() {
            self.current_index = None;
            return None;
        }
        if auto_ended && self.repeat == RepeatMode::One {
            return self.current().cloned();
        }
        let len = self.items.len();
        let next_idx = if self.shuffle && len > 1 {
            let cur = self.current_index.unwrap_or(0);
            let mut pick = (self.next_rand() as usize) % len;
            if pick == cur {
                pick = (pick + 1) % len;
            }
            Some(pick)
        } else {
            match self.current_index {
                None => Some(0),
                Some(i) if i + 1 < len => Some(i + 1),
                Some(_) if self.repeat == RepeatMode::All => Some(0),
                Some(_) => None,
            }
        };

        if let Some(i) = next_idx {
            self.current_index = Some(i);
            Some(self.items[i].clone())
        } else {
            None
        }
    }

    pub fn go_previous(&mut self, current_pos_ms: u64) -> PrevAction {
        if current_pos_ms > 3000 && self.current().is_some() {
            return PrevAction::RestartCurrent;
        }
        if self.items.is_empty() {
            return PrevAction::None;
        }
        let prev_idx = match self.current_index {
            None => 0,
            Some(0) => {
                if self.repeat == RepeatMode::All {
                    self.items.len() - 1
                } else {
                    0
                }
            }
            Some(i) => i - 1,
        };
        self.current_index = Some(prev_idx);
        PrevAction::Switch(self.items[prev_idx].clone())
    }

    fn next_rand(&mut self) -> u64 {
        let mut x = self.rng_state;
        x ^= x << 13;
        x ^= x >> 7;
        x ^= x << 17;
        self.rng_state = x;
        x
    }
}
