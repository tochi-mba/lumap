//! Rebuilt `Plasma` (colourful cosine rainbow waves) and `Radar` (crisp dish with crosshairs,
//! rim ticks, range rings, phosphor sweep, and echoing blips).

use super::canvas::{cover, Canvas};
use crate::Frame;
use std::f64::consts::TAU;

/// Deterministic radar echoes inside the dish: `(dx, dy)` relative to the dish centre, where
/// the dish radius is `0.5`.
const BLIPS: [(f64, f64); 3] = [(0.22, -0.14), (-0.30, 0.18), (0.11, 0.32)];

/// Renders `GeneratorKind::Plasma` as four summed sine waves mapped to a smooth cosine rainbow.
///
/// Mirrors `crates/lumap-render/src/shaders/look_plasma.wgsl` so CPU and GPU output match.
pub(super) fn plasma(t: f64, c: Canvas, color: [f32; 4]) -> Frame {
    let third = TAU / 3.0;
    c.paint(color, move |x, y| {
        let (u, v) = c.uv(x, y);
        let s = (u * 8.0 + t).sin()
            + (v * 6.0 - t * 1.3).sin()
            + ((u + v) * 5.0 + t * 0.7).sin()
            + ((u * u + v * v).sqrt() * 9.0 - t * 2.0).sin();
        let angle = s.mul_add(0.125, 0.5) * TAU * 1.25;
        [
            angle.cos().mul_add(0.45, 0.50).clamp(0.0, 1.0),
            (angle - third).cos().mul_add(0.45, 0.50).clamp(0.0, 1.0),
            (angle - 2.0 * third)
                .cos()
                .mul_add(0.45, 0.50)
                .clamp(0.0, 1.0),
        ]
    })
}

/// Renders `GeneratorKind::Radar`: a true-round dish with anti-aliased range rings, rim border,
/// crosshair axes, 12 hour ticks, smooth phosphor sweep, and three echoing blips.
pub(super) fn radar(t: f64, c: Canvas, color: [f32; 4]) -> Frame {
    let sweep = (t * 1.5).rem_euclid(TAU);
    let ring_half = 0.004_f64.max(0.75 * c.px);
    let axis_half = 0.003_f64.max(0.65 * c.px);
    let blip_r = 0.018_f64.max(2.0 * c.px);
    c.shade(color, move |x, y| {
        let (u, v) = c.uv(x, y);
        let (dx, dy) = c.sq(u, v);
        let r = dx.hypot(dy);
        let dish = cover(0.5 - r, c.px);
        if dish <= 0.0 {
            return 0.0;
        }
        let angle = dy.atan2(dx).rem_euclid(TAU);
        let behind = (sweep - angle).rem_euclid(TAU) / TAU;
        // Leading sweep edge, a pixel wide along its arc instead of a staircase.
        let ahead = TAU * (1.0 - behind) * r;
        let lead = (1.0 - ahead / c.px).clamp(0.0, 1.0);
        let trail = ((1.0 - behind).powi(3) * 0.72 + lead * 0.90).clamp(0.0, 0.95);

        let from_ring = ((r * 10.0 + 0.5).rem_euclid(1.0) - 0.5).abs() / 10.0;
        let ring = 0.25 * cover(ring_half - from_ring, c.px);
        let rim = 0.55 * cover(ring_half * 1.4 - (0.494 - r).abs(), c.px);
        let axis = 0.20 * cover(axis_half - dx.abs().min(dy.abs()), c.px);

        let mut tick = 0.0_f64;
        if r > 0.458 && r < 0.496 {
            let sector = (angle * 12.0 / TAU + 0.5).rem_euclid(1.0) - 0.5;
            let arc = sector.abs() * TAU / 12.0 * r;
            tick = 0.42 * cover(axis_half - arc, c.px);
        }

        let mut blip = 0.0_f64;
        for (bx, by) in BLIPS {
            let b_ang = by.atan2(bx).rem_euclid(TAU);
            let b_behind = (sweep - b_ang).rem_euclid(TAU) / TAU;
            let echo = (1.0 - b_behind).powi(2);
            let d = (dx - bx).hypot(dy - by);
            let dot = cover(blip_r - d, c.px) * (0.18 + 0.80 * echo);
            blip = blip.max(dot);
        }

        (trail + ring + axis + tick + rim).max(blip).clamp(0.0, 1.0) * dish
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn hue_bin(p: [u8; 4], bins: usize) -> Option<usize> {
        let (r, g, b) = (f64::from(p[0]), f64::from(p[1]), f64::from(p[2]));
        let max = r.max(g).max(b);
        let min = r.min(g).min(b);
        let delta = max - min;
        if max < 40.0 || delta / max < 0.35 {
            return None;
        }
        let h = if (max - r).abs() < 1e-6 {
            ((g - b) / delta).rem_euclid(6.0) / 6.0
        } else if (max - g).abs() < 1e-6 {
            ((b - r) / delta + 2.0) / 6.0
        } else {
            ((r - g) / delta + 4.0) / 6.0
        };
        Some(((h * bins as f64).floor() as usize).min(bins - 1))
    }

    #[test]
    fn plasma_spans_rainbow_hues_instead_of_grey_fog() {
        let f = plasma(1.2, Canvas::new(128, 128), [1.0; 4]);
        let mut bins = [0usize; 12];
        for px in f.rgba.chunks_exact(4) {
            if let Some(bin) = hue_bin([px[0], px[1], px[2], px[3]], 12) {
                bins[bin] += 1;
            }
        }
        let distinct = bins.iter().filter(|&&n| n > 100).count();
        assert!(distinct >= 6, "expected rainbow hues, got {bins:?}");
        // Avoid large areas pinned at full white 255.
        let pure_white = f
            .rgba
            .chunks_exact(4)
            .filter(|px| px[0] == 255 && px[1] == 255 && px[2] == 255)
            .count();
        assert_eq!(pure_white, 0, "plasma must stay below pure white");
    }

    #[test]
    fn radar_keeps_corners_black_draws_crosshair_rim_and_lit_blip() {
        // Aim sweep right over the first blip at (0.22, -0.14).
        let (bx, by) = BLIPS[0];
        let t = by.atan2(bx).rem_euclid(TAU) / 1.5 + 0.01;
        let f = radar(t, Canvas::new(256, 256), [1.0; 4]);
        for (x, y) in [(0, 0), (255, 0), (0, 255), (255, 255)] {
            assert_eq!(f.pixel(x, y), [0, 0, 0, 255]);
        }
        // Centre crosshair and lit blip are visible.
        assert!(f.pixel(128, 128)[0] > 40, "centre crosshair missing");
        let bpx = (128.0 + bx * 256.0).round() as i64;
        let bpy = (128.0 + by * 256.0).round() as i64;
        assert!(
            f.pixel(bpx, bpy)[0] > 180,
            "blip under sweep should glow brightly: {:?}",
            f.pixel(bpx, bpy)
        );
        // Outer dish rim is crisp.
        assert!(f.pixel(128, 2)[0] > 100, "dish rim missing");
    }
}
