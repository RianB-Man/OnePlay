use std::time::Instant;

#[derive(Debug, Clone)]
pub struct LyricScrollAnimator {
    start_line: f32,
    target_line: f32,
    current_line: f32,
    active_blend: f32,
    started_at: Instant,
    duration_ms: f32,
    animating: bool,
}

impl Default for LyricScrollAnimator {
    fn default() -> Self {
        Self {
            start_line: 0.0,
            target_line: 0.0,
            current_line: 0.0,
            active_blend: 1.0,
            started_at: Instant::now(),
            duration_ms: 280.0,
            animating: false,
        }
    }
}

impl LyricScrollAnimator {
    pub fn reset(&mut self, line: usize) {
        let v = line as f32;
        self.start_line = v;
        self.target_line = v;
        self.current_line = v;
        self.active_blend = 1.0;
        self.animating = false;
    }

    pub fn set_target(&mut self, line: usize) -> bool {
        let target = line as f32;
        if (target - self.target_line).abs() < 0.01 {
            return false;
        }
        self.start_line = self.current_line;
        self.target_line = target;
        self.active_blend = 0.0;
        self.started_at = Instant::now();
        self.animating = true;
        true
    }

    /// Memperbarui animasi ease-in-out. Mengembalikan `true` jika animasi masih berjalan.
    pub fn tick(&mut self) -> bool {
        if !self.animating {
            return false;
        }
        let elapsed = self.started_at.elapsed().as_secs_f32() * 1000.0;
        let t = (elapsed / self.duration_ms).clamp(0.0, 1.0);
        let eased = ease_in_out_cubic(t);
        self.current_line = self.start_line + (self.target_line - self.start_line) * eased;
        self.active_blend = eased;

        if t >= 1.0 {
            self.current_line = self.target_line;
            self.active_blend = 1.0;
            self.animating = false;
            false
        } else {
            true
        }
    }

    pub fn current_offset(&self) -> f32 {
        self.current_line
    }

    pub fn highlight_blend(&self) -> f32 {
        self.active_blend
    }

    pub fn is_animating(&self) -> bool {
        self.animating
    }
}

#[inline]
fn ease_in_out_cubic(t: f32) -> f32 {
    if t < 0.5 {
        4.0 * t * t * t
    } else {
        1.0 - (-2.0 * t + 2.0).powi(3) / 2.0
    }
}
