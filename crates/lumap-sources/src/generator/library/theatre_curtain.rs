//! *Theatre curtain*: deep red velvet folds hanging from the real top edge with gold fringe at
//! the bottom. With music the two halves gather to the sides and the middle is completely clear
//! (`alpha == 0`) so whatever look sits on the surface beneath shows through unchanged. With no
//! music it opens smoothly for one minute in every three. Turning the dial all the way up
//! (`>= 0.995`) reveals a warm spotlight and a pair of shoes behind the open gap.
//!
//! Shade is computed once per column for low frame time. Fold tops stay lifted toward warm light
//! while valleys stay true dark, so the curtain reads clearly even on dark furniture without ever
//! producing a full-white frame.

use super::super::canvas::{smoothstep, Canvas};
use crate::{AudioPulse, Frame};
use std::f64::consts::TAU;

/// Period of the silent automatic cycle: open for 1 minute in every 3 (180 s).
const SILENT_CYCLE_S: f64 = 180.0;
/// When the 60-second silent opening begins within each 3-minute cycle so the curtain starts
/// closed and calm for the first few seconds.
const SILENT_OPEN_START_S: f64 = 5.0;
/// Duration the curtain stays open during a silent cycle (60 s including ramps).
const SILENT_OPEN_S: f64 = 60.0;
/// Smooth opening and closing ramp length (seconds) so nothing snaps or flashes.
const RAMP_S: f64 = 3.0;
/// Number of vertical velvet pleats per curtain half.
const PLEATS_PER_HALF: f64 = 6.0;
/// Bottom share of the frame occupied by gold tassel fringe.
const FRINGE_SHARE: f64 = 0.06;
/// Half-width of the soft anti-aliased inner curtain edge.
const EDGE_AA: f64 = 0.008;

/// Precomputed per-column velvet shading and geometry for one frame.
#[derive(Debug, Clone, Copy)]
struct Column {
    /// True when the column lies inside the left or right curtain half.
    in_curtain: bool,
    /// Soft alpha (`0..=1`) of the curtain edge for smooth parting.
    curtain_alpha: f64,
    /// Velvet fold brightness (`0..=1`, lifted tops and deep valleys).
    fold: f64,
    /// Subtle specular highlight added toward warm white on fold crests.
    lift: f64,
    /// Bottom hem vertical offset from gentle travelling hand bulge.
    bulge: f64,
    /// Gold fringe strand modulation (`0..=1`).
    tassel: f64,
}

/// Computes the curtain opening factor `gate` in `0.0..=1.0`.
/// With music, eased bass drives the opening smoothly (ignoring raw loudness spikes so drum hits
/// cannot flap the curtain); without music, opens for 1 minute in every 3.
pub(super) fn opening_gate(t: f64, pulse: AudioPulse) -> f64 {
    if !pulse.is_quiet() {
        let energy = f64::from(pulse.bass).clamp(0.0, 1.0);
        return smoothstep(0.05, 0.45, energy);
    }
    let phase = t.rem_euclid(SILENT_CYCLE_S);
    let end = SILENT_OPEN_START_S + SILENT_OPEN_S;
    if phase < SILENT_OPEN_START_S || phase >= end {
        0.0
    } else if phase < SILENT_OPEN_START_S + RAMP_S {
        smoothstep(SILENT_OPEN_START_S, SILENT_OPEN_START_S + RAMP_S, phase)
    } else if phase > end - RAMP_S {
        smoothstep(end, end - RAMP_S, phase)
    } else {
        1.0
    }
}

/// Draws the warm spotlight and silhouette of a pair of shoes in the open gap when the dial is
/// turned all the way up.
fn spotlight_pixel(u: f64, v: f64, t: f64, tint: [f64; 3], base_alpha: u8) -> [u8; 4] {
    let dx = (u - 0.5) / 0.24;
    let cone_width = 0.28 + 0.72 * v;
    let beam = (1.0 - (dx / cone_width).abs()).clamp(0.0, 1.0);
    let pool_dx = (u - 0.5) / 0.22;
    let pool_dy = (v - 0.84) / 0.11;
    let pool = (1.0 - (pool_dx * pool_dx + pool_dy * pool_dy).sqrt()).clamp(0.0, 1.0);
    let light = (beam * 0.16 * (0.35 + 0.65 * v) + pool * 0.68).clamp(0.0, 0.76);
    if light <= 0.002 {
        return [0, 0, 0, base_alpha];
    }
    // Pair of shoes gently shifting in the warm pool.
    let shuffle = (t * 0.45).sin() * 0.006;
    let left_shoe =
        (((u - (0.455 + shuffle)) / 0.030).powi(2) + ((v - 0.825) / 0.022).powi(2)) < 1.0;
    let right_shoe =
        (((u - (0.545 + shuffle)) / 0.030).powi(2) + ((v - 0.830) / 0.022).powi(2)) < 1.0;
    if left_shoe || right_shoe {
        let sheen = 0.06 * pool;
        return [
            (sheen * tint[0] * 255.0).round() as u8,
            (sheen * 0.85 * tint[1] * 255.0).round() as u8,
            (sheen * 0.70 * tint[2] * 255.0).round() as u8,
            base_alpha,
        ];
    }
    [
        (light * tint[0] * 255.0).round() as u8,
        (light * 0.84 * tint[1] * 255.0).round() as u8,
        (light * 0.56 * tint[2] * 255.0).round() as u8,
        base_alpha,
    ]
}

/// Precomputes per-column shading across width `w` so the pixel loop does no trigonometry.
fn build_columns(w: u32, t: f64, gap_half: f64) -> Vec<Column> {
    let edge_l = (0.5 - gap_half).clamp(0.0, 0.5);
    let edge_r = (0.5 + gap_half).clamp(0.5, 1.0);
    // Gentle angular rates keep even speed 10 well under 3 flashes/s.
    let sway = (t * 0.55).sin() * 0.18;
    let bulge_u = 0.5 + 0.42 * (t * 0.08).sin();
    let wf = f64::from(w.max(1));
    let mut cols = Vec::with_capacity(w as usize);
    for x in 0..w {
        let u = (f64::from(x) + 0.5) / wf;
        let dist_l = edge_l - u;
        let dist_r = u - edge_r;
        let dist_in = dist_l.max(dist_r);
        let curtain_alpha = if gap_half <= 1e-4 {
            1.0
        } else {
            smoothstep(-EDGE_AA, EDGE_AA, dist_in)
        };
        let in_curtain = curtain_alpha > 0.0;
        let s = if u <= 0.5 {
            if edge_l > 1e-4 {
                (u / edge_l).clamp(0.0, 1.0)
            } else {
                0.0
            }
        } else if 1.0 - edge_r > 1e-4 {
            ((1.0 - u) / (1.0 - edge_r)).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let phase = s * PLEATS_PER_HALF * TAU + sway;
        let ridge = (0.5 + 0.5 * phase.cos()).powf(1.55);
        // Deep valleys stay near black; bright fold tops carry the velvet colour clearly.
        let fold = 0.05 + 0.88 * ridge;
        let du_b = (u - bulge_u) / 0.07;
        let bulge = (-du_b * du_b).exp();
        let lift = 0.18 * ridge.powi(3) + 0.14 * bulge * ridge;
        let tassel = 0.52 + 0.48 * (u * f64::from(w.min(180)) * 0.9).sin().abs();
        cols.push(Column {
            in_curtain,
            curtain_alpha,
            fold,
            lift,
            bulge,
            tassel,
        });
    }
    cols
}

/// Renders one frame of *Theatre curtain* onto canvas `c`.
/// `dial` runs `0.0..=1.0` (`None` defaults to `0.8`, i.e. 80%). Turning it to the far end
/// (`>= 0.995`) enables the warm spotlight and shoes inside the opened middle.
#[must_use]
pub(super) fn draw(
    t: f64,
    c: Canvas,
    color: [f32; 4],
    pulse: AudioPulse,
    dial: Option<f32>,
) -> Frame {
    let w = c.w.max(2);
    let h = c.h.max(2);
    let d = dial.unwrap_or(0.8).clamp(0.0, 1.0);
    let spotlight = d >= 0.995;
    let max_open = if spotlight { 0.78 } else { f64::from(d) * 0.85 };
    let gate = opening_gate(t, pulse);
    let gap_half = 0.5 * max_open * gate;
    let cols = build_columns(w, t, gap_half);

    let tint = [
        f64::from(color[0].clamp(0.0, 1.0)),
        f64::from(color[1].clamp(0.0, 1.0)),
        f64::from(color[2].clamp(0.0, 1.0)),
    ];
    let base_alpha_f = f64::from(color[3].clamp(0.0, 1.0));
    let base_alpha = (base_alpha_f * 255.0).round() as u8;
    let mut rgba = vec![0_u8; (w as usize) * (h as usize) * 4];
    let hf = f64::from(h);
    let wf = f64::from(w);
    for y in 0..h {
        let v = (f64::from(y) + 0.5) / hf;
        let is_fringe = v >= 1.0 - FRINGE_SHARE;
        // Subtle vertical falloff from hanging top edge toward lower hem.
        let drape = 0.78 + 0.22 * (1.0 - v * 0.6);
        let row_off = (y as usize) * (w as usize) * 4;
        for (x, col) in cols.iter().enumerate() {
            let px_off = row_off + x * 4;
            if !col.in_curtain {
                if spotlight {
                    let u = (f64::from(x as u32) + 0.5) / wf;
                    rgba[px_off..px_off + 4]
                        .copy_from_slice(&spotlight_pixel(u, v, t, tint, base_alpha));
                }
                // Otherwise strictly [0, 0, 0, 0] so the look beneath shows through unchanged.
                continue;
            }
            let bulge_band = (1.0 - ((v - 0.68) / 0.22).abs()).clamp(0.0, 1.0) * col.bulge;
            let (mut r, mut g, mut b) = if is_fringe {
                let shine = (0.45 + 0.55 * col.fold) * col.tassel;
                (
                    0.95 * shine * tint[0],
                    0.76 * shine * tint[1],
                    0.24 * shine * tint[2],
                )
            } else {
                let shade = (col.fold * drape + bulge_band * 0.16).clamp(0.0, 0.96);
                let lift = col.lift * 0.75;
                (
                    (tint[0] * (shade + lift)).clamp(0.0, 0.95),
                    (tint[1] * (shade + lift * 0.82)).clamp(0.0, 0.95),
                    (tint[2] * (shade + lift * 0.72)).clamp(0.0, 0.95),
                )
            };
            let a = col.curtain_alpha;
            if a < 1.0 && spotlight {
                let u = (f64::from(x as u32) + 0.5) / wf;
                let bg = spotlight_pixel(u, v, t, tint, base_alpha);
                let inv = 1.0 - a;
                r = r * a + f64::from(bg[0]) / 255.0 * inv;
                g = g * a + f64::from(bg[1]) / 255.0 * inv;
                b = b * a + f64::from(bg[2]) / 255.0 * inv;
                rgba[px_off] = (r.clamp(0.0, 1.0) * 255.0).round() as u8;
                rgba[px_off + 1] = (g.clamp(0.0, 1.0) * 255.0).round() as u8;
                rgba[px_off + 2] = (b.clamp(0.0, 1.0) * 255.0).round() as u8;
                rgba[px_off + 3] = base_alpha;
            } else {
                rgba[px_off] = (r * 255.0).round() as u8;
                rgba[px_off + 1] = (g * 255.0).round() as u8;
                rgba[px_off + 2] = (b * 255.0).round() as u8;
                rgba[px_off + 3] = (a * base_alpha_f * 255.0).round() as u8;
            }
        }
    }
    Frame {
        width: w,
        height: h,
        rgba,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    const RED: [f32; 4] = [0.85, 0.14, 0.16, 1.0];

    #[test]
    fn opens_clear_middle_with_alpha_zero_and_closes_when_silent() {
        // At t = 0 with no music the curtain is closed and opaque across the middle.
        let closed = draw(0.0, Canvas::new(160, 240), RED, AudioPulse::QUIET, None);
        assert_eq!(closed.pixel(80, 120)[3], 255);

        // At t = 30 with no music the curtain is wide open: middle is strictly [0, 0, 0, 0].
        let open = draw(30.0, Canvas::new(160, 240), RED, AudioPulse::QUIET, None);
        assert_eq!(open.pixel(80, 120), [0, 0, 0, 0]);
        // Sides still hold opaque red velvet folds.
        assert_eq!(open.pixel(8, 120)[3], 255);
        assert!(open.pixel(8, 120)[0] > 0 || open.pixel(16, 120)[0] > 0);
        // Bottom fringe is gold and opaque on the sides.
        let fringe = (0..32)
            .map(|x| open.pixel(x, 232))
            .max_by_key(|p| u16::from(p[0]) + u16::from(p[1]))
            .unwrap();
        assert_eq!(fringe[3], 255);
        assert!(
            fringe[1] > fringe[2],
            "gold fringe should be warm: {fringe:?}"
        );

        // Wall aspect ratio also opens cleanly.
        let wall = draw(30.0, Canvas::new(320, 180), RED, AudioPulse::QUIET, None);
        assert_eq!(wall.pixel(160, 90), [0, 0, 0, 0]);
    }

    #[test]
    fn dial_far_end_reveals_warm_spotlight_and_shoes() {
        let spot = draw(
            30.0,
            Canvas::new(200, 200),
            RED,
            AudioPulse::QUIET,
            Some(1.0),
        );
        let pool = spot.pixel(100, 168);
        assert_eq!(pool[3], 255);
        assert!(pool[0] > pool[2], "warm spotlight: {pool:?}");
        // Left shoe silhouette inside the pool is noticeably darker than the pool center.
        let shoe = spot.pixel(91, 165);
        assert!(shoe[0] < pool[0], "shoe={shoe:?} pool={pool:?}");
    }

    #[test]
    fn never_renders_a_full_white_frame_and_responds_to_bass() {
        let pulse = AudioPulse {
            env: 0.7,
            bass: 0.85,
            beat_phase: 0.25,
            beat_hit: 0.0,
        };
        let music_open = draw(0.0, Canvas::new(160, 160), RED, pulse, None);
        assert_eq!(music_open.pixel(80, 80)[3], 0);
        let brightest = music_open
            .rgba
            .chunks_exact(4)
            .map(|p| p[0].min(p[1]).min(p[2]))
            .max()
            .unwrap_or(0);
        assert!(brightest < 245, "must never be full white: {brightest}");
        assert_eq!(
            opening_gate(0.0, AudioPulse::QUIET),
            opening_gate(180.0, AudioPulse::QUIET)
        );
    }
}
