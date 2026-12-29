//! Under the wallpaper: dim sage-and-cream striped wallpaper with a soft shaded lump running
//! beneath it, pushing the stripes apart and keeping well clear of full white.
//!
//! Runs smoothly on a 60-second loop: quick scurries between six hiding spots with calm pauses
//! in between (roughly every ten seconds when quiet). Music adds gentle beat nudges and
//! breathing without flashing the picture. Outside the bump disc the stripes stay straight.

use super::super::canvas::{smoothstep, Canvas};
use crate::{AudioPulse, Frame};
use std::f64::consts::TAU;

/// Full loop duration in seconds at speed 1 (joins smoothly at `t = 0` and `t = 60`).
const LOOP_SECS: f64 = 60.0;
/// Duration of one burst-and-pause beat segment.
const SEGMENT_SECS: f64 = 10.0;
/// How long each scurry dash lasts within a 10-second segment.
const DASH_SECS: f64 = 2.6;
/// Default normalized dial (`6 cm` within `3..=12 cm`).
const DEFAULT_DIAL: f64 = 3.0 / 9.0;
/// Bump radius range as a share of the surface's shorter side.
const MIN_RADIUS: f64 = 0.045;
const MAX_RADIUS: f64 = 0.140;
/// Upper-left virtual lamp direction (unit length).
const LIGHT_X: f64 = -0.65;
const LIGHT_Y: f64 = -0.76;
/// Peak RGB ceiling (keeps the whole frame well below full white).
const MAX_CHANNEL: f64 = 0.85;
/// Sage and cream wallpaper colours held near half light.
const SAGE: [f64; 3] = [0.46, 0.56, 0.44];
const CREAM: [f64; 3] = [0.58, 0.56, 0.49];
const LEAF: [f64; 3] = [0.39, 0.49, 0.37];

/// Six hiding spots inside `[0.20, 0.80]^2` so the lump never clips a surface edge.
const WAYPOINTS: [(f64, f64); 6] = [
    (0.24, 0.30),
    (0.74, 0.28),
    (0.68, 0.72),
    (0.26, 0.68),
    (0.48, 0.42),
    (0.76, 0.56),
];

/// Current lump position, travel direction, and breathing factor in square canvas units.
struct Lump {
    x: f64,
    y: f64,
    vx: f64,
    vy: f64,
    radius: f64,
    breath: f64,
}

fn lump_radius(dial: Option<f32>) -> f64 {
    let d = dial.map_or(DEFAULT_DIAL, |v| {
        if v.is_finite() {
            f64::from(v.clamp(0.0, 1.0))
        } else {
            DEFAULT_DIAL
        }
    });
    MIN_RADIUS + (MAX_RADIUS - MIN_RADIUS) * d
}

/// Computes the lump's smooth looping position `(u, v)` and heading at time `t`.
fn lump_at(t: f64, c: &Canvas, pulse: AudioPulse, dial: Option<f32>) -> Lump {
    let wrapped = t.rem_euclid(LOOP_SECS);
    let idx = (wrapped / SEGMENT_SECS).floor() as usize % WAYPOINTS.len();
    let next = (idx + 1) % WAYPOINTS.len();
    let local = wrapped - (idx as f64) * SEGMENT_SECS;
    let dash = smoothstep(0.0, DASH_SECS, local);

    let (ax, ay) = WAYPOINTS[idx];
    let (bx, by) = WAYPOINTS[next];
    let mut u = ax + (bx - ax) * dash;
    let mut v = ay + (by - ay) * dash;

    // Gentle beat sway when music plays; zero when quiet.
    let env = if pulse.is_quiet() {
        0.0
    } else {
        f64::from(pulse.env.clamp(0.0, 1.0))
    };
    let beat_sin = (f64::from(pulse.beat_phase) * TAU).sin();
    let sway = env * 0.014 * beat_sin;
    u = (u + sway).clamp(0.18, 0.82);
    v = (v + sway * 0.6).clamp(0.18, 0.82);

    let (dx, dy) = (bx - ax, by - ay);
    let len = dx.hypot(dy).max(1e-6);
    let breath = 1.0 + 0.06 * (wrapped * TAU / 5.0).sin() + 0.10 * env * (0.5 + 0.5 * beat_sin);
    let (x, y) = c.sq(u, v);
    Lump {
        x,
        y,
        vx: dx / len,
        vy: dy / len,
        radius: lump_radius(dial) * breath,
        breath,
    }
}

/// Evaluates the sage-and-cream striped wallpaper with subtle leaf diamonds at square `(sx, sy)`.
fn wallpaper_rgb(sx: f64, sy: f64) -> [f64; 3] {
    let stripe_pos = (sx * 12.0).rem_euclid(2.0);
    let stripe_mix = smoothstep(0.94, 1.06, stripe_pos) * (1.0 - smoothstep(1.94, 2.0, stripe_pos))
        + (1.0 - smoothstep(0.0, 0.06, stripe_pos));
    let m = stripe_mix.clamp(0.0, 1.0);
    let mut rgb = [
        SAGE[0] + (CREAM[0] - SAGE[0]) * m,
        SAGE[1] + (CREAM[1] - SAGE[1]) * m,
        SAGE[2] + (CREAM[2] - SAGE[2]) * m,
    ];
    // Subtle leafy diamond motif centred inside the sage stripes.
    let cx = (sx * 12.0).rem_euclid(2.0) - 0.5;
    let cy = (sy * 12.0).rem_euclid(1.0) - 0.5;
    let diamond = (cx.abs() * 1.9 + cy.abs() * 1.1) < 0.34;
    if diamond && m < 0.35 {
        for (ch, leaf) in rgb.iter_mut().zip(LEAF) {
            *ch = *ch * 0.55 + leaf * 0.45;
        }
    }
    rgb
}

/// Soft torn-edge fade near the surface rim so open walls look intentional.
fn torn_edge(c: &Canvas, u: f64, v: f64) -> f64 {
    let wobble = 0.012 * (u * 23.0).sin() * (v * 19.0).cos();
    let d = c.border(u, v) + wobble;
    smoothstep(0.5 * c.px, 0.5 * c.px + 0.07, d)
}

/// Draws the wallpaper and shaded moving lump at time `t`.
pub(super) fn draw(
    t: f64,
    c: Canvas,
    color: [f32; 4],
    pulse: AudioPulse,
    dial: Option<f32>,
) -> Frame {
    let lump = lump_at(t, &c, pulse, dial);
    c.paint(color, move |x, y| {
        let (u, v) = c.uv(x, y);
        let (sx, sy) = c.sq(u, v);
        let edge = torn_edge(&c, u, v);
        if edge <= 0.0 {
            return [0.0; 3];
        }
        let dx = sx - lump.x;
        let dy = sy - lump.y;
        let dist = dx.hypot(dy);
        let (mut wx, mut wy) = (sx, sy);
        let mut shade = 1.0;
        let mut crest = 0.0;
        if dist < lump.radius {
            let r = dist / lump.radius;
            let base = 1.0 - r * r;
            let dome = base * base;
            // Bend stripes smoothly outward around the lump.
            if dist > 1e-6 {
                let push = 0.42 * lump.radius * r * dome;
                wx -= (dx / dist) * push;
                wy -= (dy / dist) * push;
            }
            // Upper-left lamp shading: bright rim facing the lamp, dark shadow opposite.
            let inv_len = if dist > 1e-6 { 1.0 / dist } else { 0.0 };
            let slope = 4.0 * r * base;
            let nx = (dx * inv_len) * slope;
            let ny = (dy * inv_len) * slope;
            let dot = (nx * LIGHT_X + ny * LIGHT_Y).clamp(-1.0, 1.0);
            shade = (1.0 + 0.30 * dot.max(0.0) - 0.52 * (-dot).max(0.0)).clamp(0.28, 1.32);
            crest = 0.14 * dot.max(0.0) * dome * lump.breath;
        } else {
            // Subtle trailing creases behind the lump as the paper settles.
            let along = -(dx * lump.vx + dy * lump.vy);
            let across = dx * (-lump.vy) + dy * lump.vx;
            let tail_len = lump.radius * 2.2;
            if along > lump.radius * 0.6 && along < tail_len && across.abs() < lump.radius * 0.75 {
                let fade = (1.0 - (along - lump.radius * 0.6) / (tail_len - lump.radius * 0.6))
                    * (1.0 - across.abs() / (lump.radius * 0.75));
                let ripple = (across / (lump.radius * 0.22)).cos() * 0.08 * fade;
                shade = 1.0 + ripple;
            }
        }
        let base_rgb = wallpaper_rgb(wx, wy);
        base_rgb.map(|ch| ((ch * shade + crest) * edge).clamp(0.0, MAX_CHANNEL))
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use crate::generator::render_sized;
    use lumap_core::project::GeneratorKind;

    const WHITE: [f32; 4] = [1.0; 4];

    #[test]
    fn loop_joins_cleanly_and_never_hits_full_white() {
        let c = Canvas::new(160, 90);
        let a = draw(0.0, c, WHITE, AudioPulse::QUIET, None);
        let b = draw(LOOP_SECS, c, WHITE, AudioPulse::QUIET, None);
        assert_eq!(a.rgba, b.rgba, "60 s loop must wrap seamlessly");
        for t in [0.0, 1.5, 10.0, 22.0, 35.0, 50.0] {
            let f = draw(t, c, WHITE, AudioPulse::QUIET, Some(1.0));
            let peak = f.rgba.chunks_exact(4).flat_map(|p| &p[..3]).max().unwrap();
            assert!(*peak <= 225, "peak {peak} too bright at t={t}");
        }
    }

    #[test]
    fn stripes_bend_at_lump_and_stay_straight_elsewhere() {
        let c = Canvas::new(240, 160);
        let f0 = draw(0.0, c, WHITE, AudioPulse::QUIET, Some(0.5));
        let f10 = draw(10.0, c, WHITE, AudioPulse::QUIET, Some(0.5));
        let l0 = lump_at(0.0, &c, AudioPulse::QUIET, Some(0.5));
        let l10 = lump_at(10.0, &c, AudioPulse::QUIET, Some(0.5));
        // Far away from both positions, pixels must match exactly.
        let mut far_checked = 0usize;
        for y in 0..c.h {
            for x in 0..c.w {
                let (u, v) = c.uv(x, y);
                let (sx, sy) = c.sq(u, v);
                let d0 = (sx - l0.x).hypot(sy - l0.y);
                let d10 = (sx - l10.x).hypot(sy - l10.y);
                if d0 > l0.radius * 2.5 && d10 > l10.radius * 2.5 {
                    assert_eq!(
                        f0.pixel(i64::from(x), i64::from(y)),
                        f10.pixel(i64::from(x), i64::from(y))
                    );
                    far_checked += 1;
                }
            }
        }
        assert!(far_checked > 1000);
        // Near l0, pixels must differ between t=0 and t=10.
        let px = ((0.24 * f64::from(c.w)) as i64).clamp(1, i64::from(c.w) - 2);
        let py = ((0.30 * f64::from(c.h)) as i64).clamp(1, i64::from(c.h) - 2);
        assert_ne!(f0.pixel(px, py), f10.pixel(px, py));
    }

    #[test]
    fn dial_scales_lump_size_and_stays_within_bounds() {
        let c = Canvas::new(160, 120);
        let small = lump_at(0.0, &c, AudioPulse::QUIET, Some(0.0));
        let large = lump_at(0.0, &c, AudioPulse::QUIET, Some(1.0));
        assert!(large.radius > small.radius * 2.0);
        for i in 0..60 {
            let l = lump_at(f64::from(i), &c, AudioPulse::QUIET, Some(1.0));
            assert!(l.x.abs() < c.ax * 0.5 && l.y.abs() < c.ay * 0.5);
        }
        let rendered = render_sized(GeneratorKind::UnderTheWallpaper, 1.0, WHITE, 128, 128);
        assert_eq!((rendered.width, rendered.height), (128, 128));
    }
}
