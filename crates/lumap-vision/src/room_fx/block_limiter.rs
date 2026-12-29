//! Shared `8x6` coarse-block real-time brightness-rise limiter for room effects.
//!
//! Ensures no hand-sized (or larger) block of the wall rises faster than [`MAX_RISE_PER_SEC`]
//! in real seconds across scalar, planar RGB, interleaved RGB, and streaming accumulator layouts.
//! Performs zero heap allocations per frame.

/// Horizontal block count for coarse brightness-rise tracking.
pub(crate) const BLOCK_COLS: usize = 8;
/// Vertical block count for coarse brightness-rise tracking.
pub(crate) const BLOCK_ROWS: usize = 6;
/// Total number of blocks in the `8x6` grid.
pub(crate) const BLOCK_COUNT: usize = BLOCK_COLS * BLOCK_ROWS;
/// Maximum allowed rise in a block's mean linear luminance per real second.
pub(crate) const MAX_RISE_PER_SEC: f32 = 0.25;
/// Maximum clamped real-time frame delta (seconds) so stalls never allow a sudden jump.
pub(crate) const MAX_DT: f32 = 0.25;

/// Rec.709 linear luminance of an RGB triple.
#[inline]
pub(crate) fn luma_rgb(r: f32, g: f32, b: f32) -> f32 {
    0.2126 * r + 0.7152 * g + 0.0722 * b
}

/// Maps a flat pixel index in a `w x h` buffer to its `8x6` block cell index.
#[inline]
pub(crate) fn block_cell(idx: usize, w: usize, h: usize) -> usize {
    let row = (idx / w * BLOCK_ROWS / h).min(BLOCK_ROWS - 1);
    let col = (idx % w * BLOCK_COLS / w).min(BLOCK_COLS - 1);
    row * BLOCK_COLS + col
}

/// Maps pixel coordinate `(x, y)` in a `w x h` buffer to its `8x6` block cell index.
#[inline]
pub(crate) fn block_cell_xy(x: u32, y: u32, w: u32, h: u32) -> usize {
    let bx = (x as usize * BLOCK_COLS / w as usize).min(BLOCK_COLS - 1);
    let by = (y as usize * BLOCK_ROWS / h as usize).min(BLOCK_ROWS - 1);
    by * BLOCK_COLS + bx
}

/// Clamps `real_dt` to `[0.0, MAX_DT]`, turning non-finite or negative values into `0.0`.
#[inline]
pub(crate) fn safe_dt(real_dt: f32) -> f32 {
    if real_dt.is_finite() {
        real_dt.clamp(0.0, MAX_DT)
    } else {
        0.0
    }
}

/// Fixed-size `8x6` coarse-block real-time brightness-rise limiter.
#[derive(Debug, Clone)]
pub(crate) struct BlockRiseLimiter {
    prev: [f32; BLOCK_COUNT],
    sum: [f32; BLOCK_COUNT],
    counts: [u32; BLOCK_COUNT],
    scales: [f32; BLOCK_COUNT],
}

impl Default for BlockRiseLimiter {
    fn default() -> Self {
        Self::new()
    }
}

impl BlockRiseLimiter {
    /// Creates a new limiter with zeroed block history so the first frame eases up gently.
    #[must_use]
    pub(crate) const fn new() -> Self {
        Self {
            prev: [0.0; BLOCK_COUNT],
            sum: [0.0; BLOCK_COUNT],
            counts: [0; BLOCK_COUNT],
            scales: [1.0; BLOCK_COUNT],
        }
    }

    /// Clears all block history and zeroes scales (used on blackout / reset).
    pub(crate) fn reset(&mut self) {
        self.prev = [0.0; BLOCK_COUNT];
        self.sum = [0.0; BLOCK_COUNT];
        self.counts = [0; BLOCK_COUNT];
        self.scales = [0.0; BLOCK_COUNT];
    }

    /// Begins a streaming accumulation pass over the current frame.
    pub(crate) fn begin(&mut self) {
        self.sum = [0.0; BLOCK_COUNT];
        self.counts = [0; BLOCK_COUNT];
    }

    /// Adds a single luminance/brightness sample to block `cell`.
    #[inline]
    pub(crate) fn add(&mut self, cell: usize, value: f32) {
        self.sum[cell] += value;
        self.counts[cell] += 1;
    }

    /// Computes per-block rise-limiting scales after a streaming accumulation pass.
    ///
    /// When `empty_decays` is `true`, blocks with zero samples reset their stored mean and scale
    /// to `0.0`; otherwise they keep their previous mean and report a scale of `1.0`.
    pub(crate) fn finish(&mut self, real_dt: f32, empty_decays: bool) -> &[f32; BLOCK_COUNT] {
        let max_step = MAX_RISE_PER_SEC * safe_dt(real_dt);
        for c in 0..BLOCK_COUNT {
            let count = self.counts[c];
            if count == 0 {
                if empty_decays {
                    self.prev[c] = 0.0;
                    self.scales[c] = 0.0;
                } else {
                    self.scales[c] = 1.0;
                }
                continue;
            }
            let mean = self.sum[c] / count as f32;
            let allowed = self.prev[c] + max_step;
            let scale = if mean > allowed && mean > 1e-6 {
                (allowed / mean).clamp(0.0, 1.0)
            } else {
                1.0
            };
            self.scales[c] = scale;
            self.prev[c] = mean * scale;
        }
        &self.scales
    }

    /// Returns the scale computed by the most recent pass for block `cell`.
    #[inline]
    pub(crate) fn scale_at(&self, cell: usize) -> f32 {
        self.scales[cell]
    }

    /// Returns the stored mean luminance for every block after the most recent pass.
    #[inline]
    pub(crate) const fn prev(&self) -> &[f32; BLOCK_COUNT] {
        &self.prev
    }

    /// Clamps and rise-limits a scalar grayscale buffer in place.
    pub(crate) fn apply_scalar(
        &mut self,
        buf: &mut [f32],
        w: usize,
        h: usize,
        cap: f32,
        real_dt: f32,
    ) {
        if w == 0 || h == 0 || buf.is_empty() {
            return;
        }
        self.begin();
        for (i, v) in buf.iter_mut().enumerate() {
            *v = v.clamp(0.0, cap);
            self.add(block_cell(i, w, h), *v);
        }
        self.finish(real_dt, false);
        for (i, v) in buf.iter_mut().enumerate() {
            *v *= self.scales[block_cell(i, w, h)];
        }
    }

    /// Clamps and rise-limits planar RGB buffers in place using Rec.709 luminance.
    pub(crate) fn apply_planar_rgb(
        &mut self,
        (r, g, b): (&mut [f32], &mut [f32], &mut [f32]),
        (w, h): (usize, usize),
        cap: f32,
        real_dt: f32,
    ) {
        let len = r.len();
        if w == 0 || h == 0 || len == 0 || g.len() != len || b.len() != len {
            return;
        }
        self.begin();
        for i in 0..len {
            r[i] = r[i].clamp(0.0, cap);
            g[i] = g[i].clamp(0.0, cap);
            b[i] = b[i].clamp(0.0, cap);
            self.add(block_cell(i, w, h), luma_rgb(r[i], g[i], b[i]));
        }
        self.finish(real_dt, false);
        for i in 0..len {
            let s = self.scales[block_cell(i, w, h)];
            r[i] *= s;
            g[i] *= s;
            b[i] *= s;
        }
    }

    /// Clamps and rise-limits interleaved RGB pixels in place using Rec.709 luminance.
    pub(crate) fn apply_interleaved_rgb(
        &mut self,
        buf: &mut [[f32; 3]],
        w: u32,
        h: u32,
        cap: f32,
        real_dt: f32,
    ) {
        if w == 0 || h == 0 || buf.is_empty() {
            return;
        }
        let (wu, hu) = (w as usize, h as usize);
        self.begin();
        for (idx, rgb) in buf.iter_mut().enumerate() {
            rgb[0] = rgb[0].clamp(0.0, cap);
            rgb[1] = rgb[1].clamp(0.0, cap);
            rgb[2] = rgb[2].clamp(0.0, cap);
            self.add(block_cell(idx, wu, hu), luma_rgb(rgb[0], rgb[1], rgb[2]));
        }
        self.finish(real_dt, false);
        for (idx, rgb) in buf.iter_mut().enumerate() {
            let s = self.scales[block_cell(idx, wu, hu)];
            rgb[0] *= s;
            rgb[1] *= s;
            rgb[2] *= s;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn scalar_limits_rise_and_clamps_dt() {
        let mut lim = BlockRiseLimiter::new();
        let mut buf = vec![1.0_f32; 16 * 12];
        lim.apply_scalar(&mut buf, 16, 12, 0.8, 10.0);
        // dt clamped to MAX_DT (0.25), so max allowed mean is 0.25 * 0.25 = 0.0625.
        let expected = MAX_RISE_PER_SEC * MAX_DT;
        assert!(buf.iter().all(|&v| (v - expected).abs() < 1e-5));

        let mut nan_buf = vec![1.0_f32; 16 * 12];
        lim.apply_scalar(&mut nan_buf, 16, 12, 0.8, f32::NAN);
        assert!(nan_buf.iter().all(|&v| (v - expected).abs() < 1e-5));

        // Negative dt behaves as 0.0 and holds the ceiling steady.
        let mut neg_buf = vec![1.0_f32; 16 * 12];
        lim.apply_scalar(&mut neg_buf, 16, 12, 0.8, -1.0);
        assert!(neg_buf.iter().all(|&v| (v - expected).abs() < 1e-5));

        // Drops are immediate.
        let mut dark = vec![0.0_f32; 16 * 12];
        lim.apply_scalar(&mut dark, 16, 12, 0.8, 0.1);
        assert!(dark.iter().all(|&v| v == 0.0));
        assert!(lim.prev().iter().all(|&v| v == 0.0));
    }

    #[test]
    fn planar_rgb_limits_rise_and_preserves_hue() {
        let (w, h) = (16usize, 12usize);
        let n = w * h;
        let mut r = vec![0.8_f32; n];
        let mut g = vec![0.4_f32; n];
        let mut b = vec![0.2_f32; n];
        let mut lim = BlockRiseLimiter::new();
        lim.apply_planar_rgb((&mut r, &mut g, &mut b), (w, h), 0.75, 0.2);
        let max_lum = MAX_RISE_PER_SEC * 0.2;
        let lum = luma_rgb(r[0], g[0], b[0]);
        assert!((lum - max_lum).abs() < 1e-5);
        assert!((r[0] / g[0] - 0.75 / 0.4).abs() < 1e-4);
        assert!((g[0] / b[0] - 2.0).abs() < 1e-4);
    }

    #[test]
    fn interleaved_rgb_respects_per_sec_cap_and_reset() {
        let (w, h) = (16u32, 12u32);
        let mut lim = BlockRiseLimiter::new();
        let mut buf = vec![[1.0_f32, 1.0, 1.0]; (w * h) as usize];
        lim.apply_interleaved_rgb(&mut buf, w, h, 2.0 / 3.0, 0.1);
        let step1 = MAX_RISE_PER_SEC * 0.1;
        assert!((luma_rgb(buf[0][0], buf[0][1], buf[0][2]) - step1).abs() < 1e-5);

        buf.fill([1.0, 1.0, 1.0]);
        lim.apply_interleaved_rgb(&mut buf, w, h, 2.0 / 3.0, 0.1);
        assert!((luma_rgb(buf[0][0], buf[0][1], buf[0][2]) - 2.0 * step1).abs() < 1e-5);

        lim.reset();
        assert!(lim.prev().iter().all(|&v| v == 0.0));
        assert!(lim.scale_at(0).abs() < 1e-6);
    }

    #[test]
    fn streaming_empty_decay_and_mismatched_lengths() {
        let mut lim = BlockRiseLimiter::new();
        lim.begin();
        lim.add(0, 0.5);
        lim.finish(0.2, true);
        assert!((lim.prev()[0] - MAX_RISE_PER_SEC * 0.2).abs() < 1e-5);
        assert!(lim.prev()[1].abs() < 1e-6);
        assert!(lim.scale_at(1).abs() < 1e-6);

        // Next frame with zero samples in cell 0 decays cell 0 to 0 when empty_decays = true.
        lim.begin();
        lim.finish(0.2, true);
        assert!(lim.prev()[0].abs() < 1e-6);
        assert!(lim.scale_at(0).abs() < 1e-6);

        // Mismatched planar RGB lengths are safely ignored without panicking.
        let mut r = vec![1.0; 4];
        let mut g = vec![1.0; 3];
        let mut b = vec![1.0; 4];
        lim.apply_planar_rgb((&mut r, &mut g, &mut b), (2, 2), 0.5, 0.1);
        assert!((r[0] - 1.0).abs() < 1e-6);
    }
}
