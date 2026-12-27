//! Per-block real-time brightness-rise limiter and wall-albedo peak cap for Glass Lagoon.
//!
//! Ensures no hand-sized (or larger) block of the wall rises faster than `MAX_RISE_PER_SEC` in
//! real seconds, keeps peaks under two thirds of full light (half on pale walls), and lets tiny
//! specular bubble glints stay crisp while preventing flashes even under hammered beats or
//! flickering people masks.

/// Grid columns and rows for hand-sized (or larger) block luminance tracking.
pub(super) const BLOCK_COLS: usize = 8;
pub(super) const BLOCK_ROWS: usize = 6;
/// Maximum allowed rise in a block's mean linear luminance per real second.
pub(super) const MAX_RISE_PER_SEC: f32 = 0.25;
/// Maximum peak channel brightness on a dark or mid-tone wall (two thirds of full light).
pub(super) const MAX_PEAK_DARK: f32 = 2.0 / 3.0;
/// Maximum peak channel brightness on a pale wall (half of full light).
pub(super) const MAX_PEAK_PALE: f32 = 0.50;
/// Mean wall albedo luminance above which the wall counts as pale.
const PALE_WALL_LUMA: f32 = 0.62;

/// Coarse-block real-time rise limiter owned exclusively by Glass Lagoon.
#[derive(Debug, Clone)]
pub(super) struct BlockLimiter {
    prev_mean: [f32; BLOCK_COLS * BLOCK_ROWS],
    cur_mean: [f32; BLOCK_COLS * BLOCK_ROWS],
    counts: [u32; BLOCK_COLS * BLOCK_ROWS],
    scales: [f32; BLOCK_COLS * BLOCK_ROWS],
    initialized: bool,
}

impl Default for BlockLimiter {
    fn default() -> Self {
        Self::new()
    }
}

impl BlockLimiter {
    /// Starts with zeroed block histories so the very first frame eases up gently.
    pub(super) fn new() -> Self {
        Self {
            prev_mean: [0.0; BLOCK_COLS * BLOCK_ROWS],
            cur_mean: [0.0; BLOCK_COLS * BLOCK_ROWS],
            counts: [0; BLOCK_COLS * BLOCK_ROWS],
            scales: [1.0; BLOCK_COLS * BLOCK_ROWS],
            initialized: false,
        }
    }

    /// Computes the per-channel ceiling (`[0.50, 0.667]`) from the wall's mean albedo.
    pub(super) fn peak_cap(wall_mean_luma: f32) -> f32 {
        if wall_mean_luma.is_finite() && wall_mean_luma >= PALE_WALL_LUMA {
            MAX_PEAK_PALE
        } else {
            MAX_PEAK_DARK
        }
    }

    /// Caps per-pixel brightness, computes block mean luminance, limits each block's upward jump
    /// over `real_dt` seconds, and scales pixels smoothly without allocating.
    pub(super) fn apply(&mut self, buf: &mut [[f32; 3]], w: u32, h: u32, cap: f32, real_dt: f32) {
        if w == 0 || h == 0 || buf.is_empty() {
            return;
        }
        let dt = if real_dt.is_finite() {
            real_dt.clamp(0.0, 0.25)
        } else {
            0.0
        };
        let max_step = MAX_RISE_PER_SEC * dt;
        self.cur_mean = [0.0; BLOCK_COLS * BLOCK_ROWS];
        self.counts = [0; BLOCK_COLS * BLOCK_ROWS];

        let (wu, hu) = (w as usize, h as usize);
        for (idx, rgb) in buf.iter_mut().enumerate() {
            rgb[0] = rgb[0].clamp(0.0, cap);
            rgb[1] = rgb[1].clamp(0.0, cap);
            rgb[2] = rgb[2].clamp(0.0, cap);
            let lum = 0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2];
            let x = idx % wu;
            let y = idx / wu;
            let bx = (x * BLOCK_COLS / wu).min(BLOCK_COLS - 1);
            let by = (y * BLOCK_ROWS / hu).min(BLOCK_ROWS - 1);
            let cell = by * BLOCK_COLS + bx;
            self.cur_mean[cell] += lum;
            self.counts[cell] += 1;
        }

        for cell in 0..(BLOCK_COLS * BLOCK_ROWS) {
            let count = self.counts[cell];
            if count == 0 {
                self.scales[cell] = 1.0;
                continue;
            }
            let mean = self.cur_mean[cell] / count as f32;
            let prev = if self.initialized {
                self.prev_mean[cell]
            } else {
                0.0
            };
            let allowed = prev + max_step;
            let scale = if mean > allowed && mean > 1e-6 {
                (allowed / mean).clamp(0.0, 1.0)
            } else {
                1.0
            };
            self.scales[cell] = scale;
            self.prev_mean[cell] = mean * scale;
        }
        self.initialized = true;

        for (idx, rgb) in buf.iter_mut().enumerate() {
            let x = idx % wu;
            let y = idx / wu;
            let bx = (x * BLOCK_COLS / wu).min(BLOCK_COLS - 1);
            let by = (y * BLOCK_ROWS / hu).min(BLOCK_ROWS - 1);
            let s = self.scales[by * BLOCK_COLS + bx];
            rgb[0] *= s;
            rgb[1] *= s;
            rgb[2] *= s;
        }
    }
}
