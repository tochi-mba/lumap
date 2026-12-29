//! Luminance, whiteout, and transition guards for Dome over Your Mug.
//!
//! Ensures the dome never fills the wall with white:
//! - Missing target objects clear every pixel to `[0, 0, 0, 0]` and report
//!   [`MISSING_OBJECT_MESSAGE`].
//! - Pixels outside the glass dome silhouette (and the outer 1-pixel border) are forced strictly
//!   to `[0, 0, 0, 0]`.
//! - Pixels inside the dome are capped at [`MAX_DOME_BRIGHTNESS`] and rise-limited through an
//!   `8x6` block limiter (`MAX_RISE_PER_SEC = 0.25`) using pre-allocated buffers.
//! - Settled snow follows a curved floor profile inside the dome base (never a flat white bar).
//! - Scheduled particle changes around 16:30 stagger per flake across a smooth transition window
//!   so all flakes never swap in a single frame.

use crate::image::Rgba;
use lumap_core::snow_dome::DomeParticleKind;

/// Maximum allowed brightness inside the dome (`0.0..=1.0`, prevents full-white glare).
pub const MAX_DOME_BRIGHTNESS: f32 = 0.78;
/// Soft edge feathering inside the dome rim (pixels).
pub const DOME_RIM_FEATHER_PX: f32 = 2.5;
/// Maximum allowed brightness rise per second inside any `8x6` limiter block.
pub const MAX_RISE_PER_SEC: f32 = 0.25;
/// Horizontal block count for the per-block rise limiter.
pub const BLOCK_COLS: usize = 8;
/// Vertical block count for the per-block rise limiter.
pub const BLOCK_ROWS: usize = 6;
/// Seconds since midnight corresponding to 16:30.
pub const TRANSITION_1630_SECS: f32 = 16.5 * 3600.0;
/// Half-width of the staggered particle-kind transition window (seconds, 5 min each side).
pub const TRANSITION_HALF_WINDOW_S: f32 = 300.0;
/// Plain-English message shown when the dome's target object was removed from the show.
pub const MISSING_OBJECT_MESSAGE: &str =
    "The thing this dome sat on was removed. Put it on another thing, or take the dome off.";

/// Geometry of the virtual glass dome in frame pixel coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct DomeShape {
    /// Center x in pixels.
    pub center_x: f32,
    /// Base/center y in pixels.
    pub center_y: f32,
    /// Horizontal semi-axis in pixels.
    pub radius_x: f32,
    /// Vertical semi-axis in pixels.
    pub radius_y: f32,
    /// Whether the mapped target object still exists in the show.
    pub object_present: bool,
}

impl DomeShape {
    /// Signed normalized coverage (`0.0` outside, `1.0` strictly inside, feathered on the rim).
    #[must_use]
    pub fn coverage_at(self, x: f32, y: f32) -> f32 {
        if !self.object_present
            || !self.radius_x.is_finite()
            || !self.radius_y.is_finite()
            || self.radius_x <= 0.0
            || self.radius_y <= 0.0
            || !x.is_finite()
            || !y.is_finite()
        {
            return 0.0;
        }
        let nx = (x - self.center_x) / self.radius_x;
        let ny = (y - self.center_y) / self.radius_y;
        // Flat base just below center_y, rounded dome arch above.
        if ny > 0.35 {
            return 0.0;
        }
        let norm_d = nx.hypot(ny);
        if norm_d >= 1.0 {
            return 0.0;
        }
        let min_r = self.radius_x.min(self.radius_y).max(1.0);
        let feather = (DOME_RIM_FEATHER_PX / min_r).clamp(0.01, 0.25);
        let t = ((1.0 - norm_d) / feather).clamp(0.0, 1.0);
        let smooth = t * t * (3.0 - 2.0 * t);
        let base_t = ((0.35 - ny) / feather).clamp(0.0, 1.0);
        smooth * (base_t * base_t * (3.0 - 2.0 * base_t))
    }

    /// Curved floor height of settled snow at normalized horizontal offset `nx` (`-1.0..=1.0`).
    /// Peaks gently at the middle and tapers to `0.0` at the dome edges (never a flat bar).
    #[must_use]
    pub fn settled_snow_height(nx: f32, amount: f32) -> f32 {
        if !nx.is_finite() || !amount.is_finite() || amount <= 0.0 || nx.abs() >= 1.0 {
            return 0.0;
        }
        let arch = (1.0 - nx * nx).max(0.0);
        (arch * arch.sqrt() * amount.clamp(0.0, 1.0)).clamp(0.0, 1.0)
    }
}

/// Deterministic per-flake stagger offset in `-1.0..=1.0`.
#[must_use]
pub fn flake_stagger(flake_id: u32, seed: u64) -> f32 {
    let mut x = seed.wrapping_add(u64::from(flake_id).wrapping_mul(0x9E37_79B9_7F4A_7C15));
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    let unit = (x >> 40) as f32 / (1u32 << 24) as f32;
    unit * 2.0 - 1.0
}

/// Resolves which particle kind a single flake shows during a scheduled transition around
/// `transition_s` (for example, [`TRANSITION_1630_SECS`]).
///
/// Each flake switches at its own deterministic time inside
/// `[transition_s - TRANSITION_HALF_WINDOW_S, transition_s + TRANSITION_HALF_WINDOW_S]`, so all
/// flakes never change together in one frame.
#[must_use]
pub fn particle_kind_at(
    flake_id: u32,
    seed: u64,
    time_of_day_s: f32,
    transition_s: f32,
    before: DomeParticleKind,
    after: DomeParticleKind,
) -> DomeParticleKind {
    if !time_of_day_s.is_finite() || !transition_s.is_finite() {
        return before;
    }
    let switch_s = transition_s + flake_stagger(flake_id, seed) * TRANSITION_HALF_WINDOW_S;
    if time_of_day_s >= switch_s {
        after
    } else {
        before
    }
}

/// Pure-Rust wall-protection guard applied to any rendered dome frame.
#[derive(Debug, Clone)]
pub struct DomeGuard {
    /// Pre-allocated `8x6` block rise-limiter state (zero per-frame heap allocation).
    pub limited: Vec<f32>,
    block_sum: Vec<f32>,
    block_count: Vec<u32>,
    block_scale: Vec<f32>,
    blacked_out: bool,
}

impl Default for DomeGuard {
    fn default() -> Self {
        Self::new()
    }
}

impl DomeGuard {
    /// Creates a new guard with pre-allocated limiter buffers.
    #[must_use]
    pub fn new() -> Self {
        let blocks = BLOCK_COLS * BLOCK_ROWS;
        Self {
            limited: vec![0.0; blocks],
            block_sum: vec![0.0; blocks],
            block_count: vec![0; blocks],
            block_scale: vec![1.0; blocks],
            blacked_out: false,
        }
    }

    /// Immediately clears all limiter state and marks the guard blacked out until released.
    pub fn cut_black(&mut self) {
        self.limited.fill(0.0);
        self.block_scale.fill(0.0);
        self.blacked_out = true;
    }

    /// Releases blackout so normal dome rendering resumes through the rise limiter.
    pub fn release_blackout(&mut self) {
        self.blacked_out = false;
    }

    /// Status message to display when the dome cannot be drawn safely (`None` when healthy).
    #[must_use]
    pub const fn status_message(shape: DomeShape) -> Option<&'static str> {
        if shape.object_present {
            None
        } else {
            Some(MISSING_OBJECT_MESSAGE)
        }
    }

    /// Guards `frame` in place with zero heap allocations:
    /// clears everything when blacked out or the target object is missing, forces exact
    /// `[0, 0, 0, 0]` outside `shape` and on the outer 1-pixel border, caps peak brightness at
    /// [`MAX_DOME_BRIGHTNESS`], and enforces the `8x6` block rise limiter.
    pub fn apply(&mut self, shape: DomeShape, dt: f32, frame: &mut Rgba) {
        let (w, h) = (frame.width, frame.height);
        let expected = w as usize * h as usize * 4;
        if w == 0 || h == 0 || frame.data.len() < expected {
            return;
        }
        if self.blacked_out || !shape.object_present {
            frame.data[..expected].fill(0);
            self.limited.fill(0.0);
            return;
        }
        let max_rise = if dt.is_finite() && dt > 0.0 {
            MAX_RISE_PER_SEC * dt.min(0.25)
        } else {
            0.0
        };
        let cap_u8 = (MAX_DOME_BRIGHTNESS * 255.0).round();
        self.block_sum.fill(0.0);
        self.block_count.fill(0);

        for y in 0..h {
            let fy = y as f32 + 0.5;
            let on_y = y == 0 || y + 1 == h;
            let by = ((y as f32 / h as f32) * BLOCK_ROWS as f32) as usize;
            let by = by.min(BLOCK_ROWS - 1);
            for x in 0..w {
                let o = (y as usize * w as usize + x as usize) * 4;
                let cov = if on_y || x == 0 || x + 1 == w {
                    0.0
                } else {
                    shape.coverage_at(x as f32 + 0.5, fy)
                };
                if cov <= 0.0 {
                    frame.data[o] = 0;
                    frame.data[o + 1] = 0;
                    frame.data[o + 2] = 0;
                    frame.data[o + 3] = 0;
                    continue;
                }
                let r = (f32::from(frame.data[o]) * cov).min(cap_u8);
                let g = (f32::from(frame.data[o + 1]) * cov).min(cap_u8);
                let b = (f32::from(frame.data[o + 2]) * cov).min(cap_u8);
                let a = (f32::from(frame.data[o + 3]) * cov).clamp(0.0, 255.0);
                frame.data[o] = r.round() as u8;
                frame.data[o + 1] = g.round() as u8;
                frame.data[o + 2] = b.round() as u8;
                frame.data[o + 3] = a.round() as u8;
                let bx = ((x as f32 / w as f32) * BLOCK_COLS as f32) as usize;
                let bidx = by * BLOCK_COLS + bx.min(BLOCK_COLS - 1);
                self.block_sum[bidx] += r.max(g).max(b) / 255.0;
                self.block_count[bidx] += 1;
            }
        }

        self.update_and_scale(max_rise, frame);
    }

    fn update_block_limits(&mut self, max_rise: f32) {
        for b in 0..(BLOCK_COLS * BLOCK_ROWS) {
            let raw = if self.block_count[b] > 0 {
                self.block_sum[b] / self.block_count[b] as f32
            } else {
                0.0
            };
            let prev = self.limited[b];
            let allowed = if raw > prev {
                (prev + max_rise).min(raw)
            } else {
                raw
            };
            self.limited[b] = allowed;
            self.block_scale[b] = if raw > 1e-6 {
                (allowed / raw).clamp(0.0, 1.0)
            } else {
                0.0
            };
        }
    }

    fn update_and_scale(&mut self, max_rise: f32, frame: &mut Rgba) {
        self.update_block_limits(max_rise);
        let (w, h) = (frame.width, frame.height);
        for y in 0..h {
            let by = ((y as f32 / h as f32) * BLOCK_ROWS as f32) as usize;
            let by = by.min(BLOCK_ROWS - 1);
            for x in 0..w {
                let bx = ((x as f32 / w as f32) * BLOCK_COLS as f32) as usize;
                let scale = self.block_scale[by * BLOCK_COLS + bx.min(BLOCK_COLS - 1)];
                if scale >= 0.9999 {
                    continue;
                }
                let o = (y as usize * w as usize + x as usize) * 4;
                if frame.data[o + 3] == 0 {
                    continue;
                }
                frame.data[o] = (f32::from(frame.data[o]) * scale).round() as u8;
                frame.data[o + 1] = (f32::from(frame.data[o + 1]) * scale).round() as u8;
                frame.data[o + 2] = (f32::from(frame.data[o + 2]) * scale).round() as u8;
                frame.data[o + 3] = (f32::from(frame.data[o + 3]) * scale).round() as u8;
            }
        }
    }

    /// Limits sudden brightness rises in straight-alpha dome frames (where `rgb` holds the hue
    /// and `alpha` carries brightness) with zero heap allocations:
    /// clears everything when blacked out, zeroes the outer 1-pixel border, caps `alpha` at
    /// [`MAX_DOME_BRIGHTNESS`], enforces the `8x6` block rise limiter on emitted light
    /// (`max(r, g, b) * a`), and clears RGB wherever scaled alpha reaches zero.
    pub fn apply_straight_alpha_rise_limit(&mut self, dt: f32, frame: &mut Rgba) {
        let (w, h) = (frame.width, frame.height);
        let expected = w as usize * h as usize * 4;
        if w == 0 || h == 0 || frame.data.len() < expected {
            return;
        }
        if self.blacked_out {
            frame.data[..expected].fill(0);
            self.limited.fill(0.0);
            return;
        }
        let max_rise = if dt.is_finite() && dt > 0.0 {
            MAX_RISE_PER_SEC * dt.min(0.25)
        } else {
            0.0
        };
        let cap_u8 = (MAX_DOME_BRIGHTNESS * 255.0).round() as u8;
        self.block_sum.fill(0.0);
        self.block_count.fill(0);

        for y in 0..h {
            let on_y = y == 0 || y + 1 == h;
            let by = ((y as f32 / h as f32) * BLOCK_ROWS as f32) as usize;
            let by = by.min(BLOCK_ROWS - 1);
            for x in 0..w {
                let o = (y as usize * w as usize + x as usize) * 4;
                if on_y || x == 0 || x + 1 == w {
                    frame.data[o] = 0;
                    frame.data[o + 1] = 0;
                    frame.data[o + 2] = 0;
                    frame.data[o + 3] = 0;
                    continue;
                }
                let a = frame.data[o + 3].min(cap_u8);
                frame.data[o + 3] = a;
                let peak = frame.data[o].max(frame.data[o + 1]).max(frame.data[o + 2]);
                if a == 0 || peak == 0 {
                    frame.data[o] = 0;
                    frame.data[o + 1] = 0;
                    frame.data[o + 2] = 0;
                    frame.data[o + 3] = 0;
                }
                let bx = ((x as f32 / w as f32) * BLOCK_COLS as f32) as usize;
                let bidx = by * BLOCK_COLS + bx.min(BLOCK_COLS - 1);
                self.block_sum[bidx] += (f32::from(peak) / 255.0) * (f32::from(a) / 255.0);
                self.block_count[bidx] += 1;
            }
        }

        self.update_block_limits(max_rise);
        for y in 1..h.saturating_sub(1) {
            let by = ((y as f32 / h as f32) * BLOCK_ROWS as f32) as usize;
            let by = by.min(BLOCK_ROWS - 1);
            for x in 1..w.saturating_sub(1) {
                let bx = ((x as f32 / w as f32) * BLOCK_COLS as f32) as usize;
                let scale = self.block_scale[by * BLOCK_COLS + bx.min(BLOCK_COLS - 1)];
                if scale >= 0.9999 {
                    continue;
                }
                let o = (y as usize * w as usize + x as usize) * 4;
                if frame.data[o + 3] == 0 {
                    continue;
                }
                let a = (f32::from(frame.data[o + 3]) * scale).round() as u8;
                frame.data[o + 3] = a;
                if a == 0 {
                    frame.data[o] = 0;
                    frame.data[o + 1] = 0;
                    frame.data[o + 2] = 0;
                }
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn white_frame(w: u32, h: u32) -> Rgba {
        Rgba {
            width: w,
            height: h,
            data: vec![255; w as usize * h as usize * 4],
        }
    }

    fn px(img: &Rgba, x: u32, y: u32) -> [u8; 4] {
        let i = (y as usize * img.width as usize + x as usize) * 4;
        [
            img.data[i],
            img.data[i + 1],
            img.data[i + 2],
            img.data[i + 3],
        ]
    }

    fn dome(object_present: bool) -> DomeShape {
        DomeShape {
            center_x: 80.0,
            center_y: 60.0,
            radius_x: 30.0,
            radius_y: 30.0,
            object_present,
        }
    }

    #[test]
    fn missing_object_clears_entire_wall_to_black() {
        let mut guard = DomeGuard::new();
        let mut frame = white_frame(160, 100);
        let shape = dome(false);
        assert_eq!(
            DomeGuard::status_message(shape),
            Some(MISSING_OBJECT_MESSAGE)
        );
        guard.apply(shape, 0.1, &mut frame);
        assert!(frame.data.iter().all(|&b| b == 0));
    }

    #[test]
    fn outside_dome_pixels_are_strictly_black_and_inside_capped() {
        let mut guard = DomeGuard::new();
        let shape = dome(true);
        assert_eq!(DomeGuard::status_message(shape), None);
        let mut frame = white_frame(160, 100);
        for _ in 0..40 {
            frame.data.fill(255);
            guard.apply(shape, 0.1, &mut frame);
        }
        assert_eq!(px(&frame, 10, 10), [0, 0, 0, 0]);
        assert_eq!(px(&frame, 150, 90), [0, 0, 0, 0]);
        assert_eq!(px(&frame, 80, 90), [0, 0, 0, 0]);
        let inside = px(&frame, 80, 50);
        let cap = (MAX_DOME_BRIGHTNESS * 255.0).ceil() as u8;
        assert!(inside[0] > 120 && inside[0] <= cap, "inside={inside:?}");
        let max_rgb = frame
            .data
            .chunks_exact(4)
            .map(|p| p[0].max(p[1]).max(p[2]))
            .max()
            .unwrap_or(0);
        assert!(max_rgb <= cap, "max_rgb={max_rgb} > cap={cap}");
    }

    #[test]
    #[allow(
        clippy::float_cmp,
        reason = "This fixture checks exact limits or preserved values."
    )]
    fn settled_snow_follows_curved_floor_not_flat_bar() {
        let mid = DomeShape::settled_snow_height(0.0, 0.8);
        let side = DomeShape::settled_snow_height(0.7, 0.8);
        let edge = DomeShape::settled_snow_height(1.0, 0.8);
        assert!(mid > side && side > edge);
        assert_eq!(edge, 0.0);
        assert_eq!(DomeShape::settled_snow_height(-1.0, 0.8), 0.0);
    }

    #[test]
    fn flakes_at_1630_change_gradually_never_all_at_once() {
        let count = 120u32;
        let t_before = TRANSITION_1630_SECS - 1.0;
        let t_after = TRANSITION_1630_SECS + 1.0;
        let changed = (0..count)
            .filter(|&id| {
                let a = particle_kind_at(
                    id,
                    7,
                    t_before,
                    TRANSITION_1630_SECS,
                    DomeParticleKind::Gold,
                    DomeParticleKind::Snow,
                );
                let b = particle_kind_at(
                    id,
                    7,
                    t_after,
                    TRANSITION_1630_SECS,
                    DomeParticleKind::Gold,
                    DomeParticleKind::Snow,
                );
                a != b
            })
            .count();
        assert!(
            changed < (count as usize) / 10,
            "too many switched at once: {changed}"
        );
        let all_before = (0..count).all(|id| {
            particle_kind_at(
                id,
                7,
                TRANSITION_1630_SECS - TRANSITION_HALF_WINDOW_S - 1.0,
                TRANSITION_1630_SECS,
                DomeParticleKind::Gold,
                DomeParticleKind::Snow,
            ) == DomeParticleKind::Gold
        });
        let all_after = (0..count).all(|id| {
            particle_kind_at(
                id,
                7,
                TRANSITION_1630_SECS + TRANSITION_HALF_WINDOW_S + 1.0,
                TRANSITION_1630_SECS,
                DomeParticleKind::Gold,
                DomeParticleKind::Snow,
            ) == DomeParticleKind::Snow
        });
        assert!(all_before && all_after);
    }

    #[test]
    fn outer_border_stays_black_and_cut_black_clears_immediately() {
        let mut guard = DomeGuard::new();
        let big = DomeShape {
            center_x: 40.0,
            center_y: 30.0,
            radius_x: 100.0,
            radius_y: 100.0,
            object_present: true,
        };
        let mut frame = white_frame(80, 60);
        guard.apply(big, 0.1, &mut frame);
        for x in 0..80 {
            assert_eq!(px(&frame, x, 0), [0, 0, 0, 0]);
            assert_eq!(px(&frame, x, 59), [0, 0, 0, 0]);
        }
        guard.cut_black();
        frame.data.fill(255);
        guard.apply(big, 0.1, &mut frame);
        assert!(frame.data.iter().all(|&b| b == 0));
    }

    #[test]
    fn straight_alpha_rise_limit_preserves_hue_caps_alpha_and_drops_instantly() {
        let mut guard = DomeGuard::new();
        let cap = (MAX_DOME_BRIGHTNESS * 255.0).round() as u8;
        let fill_gold = |f: &mut Rgba, a: u8| {
            for p in f.data.chunks_exact_mut(4) {
                p.copy_from_slice(&[255, 180, 60, a]);
            }
        };
        let mut frame = Rgba {
            width: 80,
            height: 60,
            data: vec![0; 80 * 60 * 4],
        };
        // First step with dt = 0 keeps the frame dark (fail-closed).
        fill_gold(&mut frame, 255);
        guard.apply_straight_alpha_rise_limit(0.0, &mut frame);
        assert!(frame.data.iter().all(|&b| b == 0));

        // Step forward 0.1 s: rises smoothly, preserves RGB hue, zeroes outer border.
        fill_gold(&mut frame, 255);
        guard.apply_straight_alpha_rise_limit(0.1, &mut frame);
        assert_eq!(px(&frame, 0, 30), [0, 0, 0, 0]);
        assert_eq!(px(&frame, 79, 30), [0, 0, 0, 0]);
        assert_eq!(px(&frame, 40, 0), [0, 0, 0, 0]);
        assert_eq!(px(&frame, 40, 59), [0, 0, 0, 0]);
        let mid = px(&frame, 40, 30);
        assert_eq!([mid[0], mid[1], mid[2]], [255, 180, 60]);
        assert!(mid[3] > 0 && mid[3] < 20, "mid={mid:?}");

        // After enough time, alpha reaches cap (never 255).
        for _ in 0..40 {
            fill_gold(&mut frame, 255);
            guard.apply_straight_alpha_rise_limit(0.1, &mut frame);
        }
        assert_eq!(px(&frame, 40, 30), [255, 180, 60, cap]);

        // Falling to zero is immediate and clears RGB too.
        fill_gold(&mut frame, 0);
        guard.apply_straight_alpha_rise_limit(0.1, &mut frame);
        assert!(frame.data.iter().all(|&b| b == 0));
        assert!(guard.limited.iter().all(|&v| v == 0.0));

        // Blackout clears immediately and releasing restarts the smooth fade from zero.
        fill_gold(&mut frame, 255);
        guard.cut_black();
        guard.apply_straight_alpha_rise_limit(0.1, &mut frame);
        assert!(frame.data.iter().all(|&b| b == 0));
        guard.release_blackout();
        fill_gold(&mut frame, 255);
        guard.apply_straight_alpha_rise_limit(0.1, &mut frame);
        let resumed = px(&frame, 40, 30);
        assert!(resumed[3] > 0 && resumed[3] < 20, "resumed={resumed:?}");
    }

    #[test]
    fn straight_alpha_rise_limit_handles_empty_short_and_nan_dt() {
        let mut guard = DomeGuard::new();
        let mut empty = Rgba::default();
        guard.apply_straight_alpha_rise_limit(0.1, &mut empty);
        let mut short = Rgba {
            width: 10,
            height: 10,
            data: vec![255; 12],
        };
        guard.apply_straight_alpha_rise_limit(0.1, &mut short);
        let mut valid = white_frame(16, 16);
        guard.apply_straight_alpha_rise_limit(f32::NAN, &mut valid);
        assert!(valid.data.iter().all(|&b| b == 0));
    }
}
