//! Per-block real-time brightness-rise limiter and wall-albedo peak cap for Glass Lagoon.
//!
//! Ensures no hand-sized (or larger) block of the wall rises faster than `MAX_RISE_PER_SEC` in
//! real seconds, keeps peaks under two thirds of full light (half on pale walls), and lets tiny
//! specular bubble glints stay crisp while preventing flashes even under hammered beats or
//! flickering people masks.

use super::super::block_limiter::BlockRiseLimiter;
#[cfg(test)]
pub(super) use super::super::block_limiter::{BLOCK_COLS, BLOCK_ROWS};

/// Maximum peak channel brightness on a dark or mid-tone wall (two thirds of full light).
pub(super) const MAX_PEAK_DARK: f32 = 2.0 / 3.0;
/// Maximum peak channel brightness on a pale wall (half of full light).
pub(super) const MAX_PEAK_PALE: f32 = 0.50;
/// Mean wall albedo luminance above which the wall counts as pale.
const PALE_WALL_LUMA: f32 = 0.62;

/// Coarse-block real-time rise limiter owned by Glass Lagoon, backed by [`BlockRiseLimiter`].
#[derive(Debug, Clone, Default)]
pub(super) struct BlockLimiter {
    inner: BlockRiseLimiter,
}

impl BlockLimiter {
    /// Starts with zeroed block histories so the very first frame eases up gently.
    pub(super) fn new() -> Self {
        Self {
            inner: BlockRiseLimiter::new(),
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
        self.inner.apply_interleaved_rgb(buf, w, h, cap, real_dt);
    }
}
