//! Living-scene rendering for the first four curated Odyssey openings:
//! `AbyssalHallway`, `OrbitalAirlock`, `PaperForest`, and `UkiyoeStorm`.
//!
//! Each scene crops inside its photograph's measured content bounds, adds depth-weighted parallax
//! capped at [`MAX_PARALLAX`] (1.5 %), animates a gentle living subject on the 12 s base loop,
//! and stages one slow, smooth event every 20 to 40 s that stays at zero at `t = 0, 12, 20 s`.

use super::super::canvas::{cover, smoothstep, Canvas};
use super::super::scenes::{come_and_go, settle, EmbeddedTex, CYAN_GLOW, GOLD_BRIGHT, GOLD_WARM};
use super::{crane, hash, CRANES};
use crate::Frame;
use std::f64::consts::TAU;

/// Maximum parallax shift (fraction of the cropped frame) between far background and near plane.
pub(super) const MAX_PARALLAX: f64 = 0.015;

/// Base loop duration (seconds) matching `wall_tests::no_look_jumps_where_its_loop_comes_round`.
pub(super) const BASE_LOOP_S: f64 = 12.0;

/// Cropped photo bounds `[u0, u_span, v0, v_span]` measured from `assets/scenes/*.jpg`.
#[derive(Debug, Clone, Copy)]
pub(super) struct Bounds {
    pub(super) u0: f64,
    pub(super) u_span: f64,
    pub(super) v0: f64,
    pub(super) v_span: f64,
}

impl Bounds {
    /// Maps canvas `(u, v)` with depth-weighted parallax `(du, dv)` strictly inside the crop.
    pub(super) fn sample_uv(self, u: f64, v: f64, du: f64, dv: f64) -> (f64, f64) {
        let pu = (self.u0 + self.u_span * (MAX_PARALLAX + u * (1.0 - 2.0 * MAX_PARALLAX) + du))
            .clamp(self.u0, self.u0 + self.u_span);
        let pv = (self.v0 + self.v_span * (MAX_PARALLAX + v * (1.0 - 2.0 * MAX_PARALLAX) + dv))
            .clamp(self.v0, self.v0 + self.v_span);
        (pu, pv)
    }
}

/// Slow recurring event schedule (period in 20..=40 s, smooth raised-cosine bell).
#[derive(Debug, Clone, Copy)]
pub(super) struct EventSpec {
    pub(super) period: f64,
    pub(super) center: f64,
    pub(super) half_width: f64,
}

impl EventSpec {
    /// Returns `0.0` outside the event window and rises smoothly to `1.0` at its midpoint.
    pub(super) fn pulse(self, t: f64) -> f64 {
        let phase = t.rem_euclid(self.period);
        let dist = (phase - self.center).abs();
        if dist >= self.half_width {
            return 0.0;
        }
        0.5 * (1.0 + (std::f64::consts::PI * dist / self.half_width).cos())
    }
}

const ABYSSAL_BOUNDS: Bounds = Bounds {
    u0: 0.015,
    u_span: 0.970,
    v0: 0.095,
    v_span: 0.830,
};
const AIRLOCK_BOUNDS: Bounds = Bounds {
    u0: 0.015,
    u_span: 0.970,
    v0: 0.175,
    v_span: 0.650,
};
const FOREST_BOUNDS: Bounds = Bounds {
    u0: 0.050,
    u_span: 0.898,
    v0: 0.128,
    v_span: 0.732,
};
const STORM_BOUNDS: Bounds = Bounds {
    u0: 0.036,
    u_span: 0.920,
    v0: 0.036,
    v_span: 0.933,
};

pub(super) const ABYSSAL_EVENT: EventSpec = EventSpec {
    period: 30.0,
    center: 16.0,
    half_width: 3.5,
};
pub(super) const AIRLOCK_EVENT: EventSpec = EventSpec {
    period: 36.0,
    center: 16.0,
    half_width: 3.5,
};
pub(super) const FOREST_EVENT: EventSpec = EventSpec {
    period: 32.0,
    center: 15.5,
    half_width: 3.5,
};
pub(super) const STORM_EVENT: EventSpec = EventSpec {
    period: 28.0,
    center: 15.5,
    half_width: 3.0,
};

/// Smooth periodic parallax shift `(du, dv)` whose magnitude never exceeds [`MAX_PARALLAX`].
pub(super) fn parallax_shift(phase: f64, depth: f64, amp_u: f64, amp_v: f64) -> (f64, f64) {
    let d = depth.clamp(0.0, 1.0);
    let len = amp_u.hypot(amp_v);
    let scale = if len > MAX_PARALLAX {
        MAX_PARALLAX / len
    } else {
        1.0
    };
    (
        amp_u * scale * d * phase.sin(),
        amp_v * scale * d * phase.cos(),
    )
}

/// Soft cap keeping projected scenes away from large pure-white areas on bedroom walls.
pub(super) fn calm(rgb: [f64; 3], edge: f64) -> [f64; 3] {
    settle([rgb[0].min(0.92), rgb[1].min(0.92), rgb[2].min(0.92)], edge)
}

/// Soft silhouette of a small swimming fish or gliding craft centered at `(0, 0)`.
fn fish_alpha(dx: f64, dy: f64, soft: f64) -> f64 {
    let body = cover(
        1.0 - (dx / 0.032).powi(2) - (dy / 0.012).powi(2),
        soft * 25.0,
    );
    let tail = cover(
        1.0 - ((dx + 0.038) / 0.016).powi(2) - (dy / 0.020).powi(2),
        soft * 20.0,
    ) * smoothstep(-0.022, -0.048, dx);
    body.max(tail * 0.85)
}

/// Renders the living `AbyssalHallway`: cropped tunnel, radial depth parallax, rising bubbles,
/// a gliding deep-sea fish silhouette, and a slow passing searchlight event every 30 s.
pub(super) fn render_abyssal(
    tex: &'static EmbeddedTex,
    t: f64,
    c: Canvas,
    color: [f32; 4],
) -> Frame {
    let cycle = (t / BASE_LOOP_S).rem_euclid(1.0);
    let phase = cycle * TAU;
    let ev = ABYSSAL_EVENT.pulse(t);
    let rays_u = 0.5 + 0.16 * phase.sin();
    let fish_u = (cycle * 1.3 - 0.15).rem_euclid(1.3) - 0.15;
    let fish_v = 0.54 + 0.05 * (phase * 2.0).sin();
    let beam_u = 0.22 + 0.56 * ((t.rem_euclid(ABYSSAL_EVENT.period) - 12.5) / 7.0).clamp(0.0, 1.0);

    let mut bubbles = c.layer();
    for k in 0..18 {
        let fk = f64::from(k);
        let bx = 0.18 + 0.64 * (0.5 + 0.5 * (fk * 1.93 + 0.7).sin());
        let by = (fk / 18.0 - cycle * (1.0 + f64::from(k % 2))).rem_euclid(1.0);
        let br = 0.004 + 0.002 * f64::from(k % 3);
        c.light(&mut bubbles, (bx, by), br, 0.42 * come_and_go(by, 0.1));
    }
    let bubbles = std::sync::Arc::new(bubbles);
    let kept = std::sync::Arc::clone(&bubbles);
    let wide = c.w as usize;
    let frame = c.paint(color, move |x, y| {
        let (u, v) = c.uv(x, y);
        let depth = ((u - 0.5).hypot(v - 0.48) * 1.8).clamp(0.0, 1.0);
        let (du, dv) = parallax_shift(phase, depth, 0.012, 0.006);
        let (su, sv) = ABYSSAL_BOUNDS.sample_uv(u, v, du, dv);
        let base = tex.sample(su, sv, false);
        let ray = (-(u - rays_u - (v - 0.1) * 0.25).powi(2) / 0.035).exp() * (1.0 - v).max(0.0);
        let shimmer =
            0.86 + 0.14 * (u * 14.0 - v * 9.0 + phase).sin() * (u * 11.0 + v * 13.0).cos();
        let bub = bubbles[y as usize * wide + x as usize];
        let fish = 0.55 * fish_alpha(u - fish_u, v - fish_v, c.px) * come_and_go(cycle, 0.12);
        let sweep = ev * (-((u - beam_u) / 0.14).powi(2) - ((v - 0.52) / 0.22).powi(2)).exp();
        calm(
            [
                base[0] * shimmer * (1.0 - fish) + CYAN_GLOW[0] * (ray * 0.20 + bub + sweep * 0.18),
                base[1] * shimmer * (1.0 - fish) + CYAN_GLOW[1] * (ray * 0.26 + bub + sweep * 0.24),
                base[2] * shimmer * (1.0 - fish) + CYAN_GLOW[2] * (ray * 0.32 + bub + sweep * 0.30),
            ],
            c.vignette(u, v),
        )
    });
    super::super::scratch::give_layer(kept);
    frame
}

/// Renders the living `OrbitalAirlock`: cropped viewport, depth parallax, twinkling stars,
/// a slow drifting orbital shuttle silhouette, and a warm beacon sweep every 36 s.
pub(super) fn render_airlock(
    tex: &'static EmbeddedTex,
    t: f64,
    c: Canvas,
    color: [f32; 4],
) -> Frame {
    let cycle = (t / BASE_LOOP_S).rem_euclid(1.0);
    let phase = cycle * TAU;
    let ev = AIRLOCK_EVENT.pulse(t);
    let sun_u = 0.48 + 0.22 * phase.cos();
    let craft_u = 0.16 + 0.68 * cycle;
    let craft_v = 0.36 + 0.03 * (phase * 2.0).sin();

    let mut stars = c.layer();
    for k in 0..22 {
        let fk = f64::from(k);
        let sx = 0.22 + 0.56 * (0.5 + 0.5 * (fk * 2.13 + 0.3).sin());
        let sy = 0.18 + 0.42 * (0.5 + 0.5 * (fk * 3.07 + 1.1).cos());
        let tw = (0.4 + 0.6 * (phase * 2.0 + fk * 1.4).sin()).max(0.0);
        c.light(&mut stars, (sx, sy), 0.004, tw * 0.42);
    }
    let stars = std::sync::Arc::new(stars);
    let kept = std::sync::Arc::clone(&stars);
    let wide = c.w as usize;
    let frame = c.paint(color, move |x, y| {
        let (u, v) = c.uv(x, y);
        let depth = ((u - 0.5).hypot(v - 0.44) * 1.7).clamp(0.0, 1.0);
        let (du, dv) = parallax_shift(phase, depth, 0.011, 0.007);
        let (su, sv) = AIRLOCK_BOUNDS.sample_uv(u, v, du, dv);
        let base = tex.sample(su, sv, false);
        let flare = (-((u - sun_u) / 0.24).powi(2) - ((v - 0.58) / 0.14).powi(2)).exp();
        let st = stars[y as usize * wide + x as usize];
        let lum = (base[0] + base[1] + base[2]) / 3.0;
        let tint = 0.90 + 0.16 * flare * smoothstep(0.08, 0.45, lum);
        let hull = cover(0.012 - ((u - craft_u) / 1.8).hypot(v - craft_v), c.px)
            * come_and_go(cycle, 0.10);
        let beacon = ev * (-((u - 0.5) / 0.30).powi(2) - ((v - 0.42) / 0.28).powi(2)).exp();
        calm(
            [
                base[0] * tint + GOLD_BRIGHT[0] * (flare * 0.14 + beacon * 0.20 + hull * 0.30) + st,
                base[1] * tint + GOLD_BRIGHT[1] * (flare * 0.12 + beacon * 0.13 + hull * 0.26) + st,
                base[2] * tint + CYAN_GLOW[2] * (flare * 0.10 + hull * 0.22) + st,
            ],
            c.vignette(u, v),
        )
    });
    super::super::scratch::give_layer(kept);
    frame
}

/// Renders the living `PaperForest`: cropped clearing, canopy-to-ground parallax, rising golden
/// paper cranes, and a slow golden sunbeam event every 32 s.
pub(super) fn render_paper_forest(
    tex: &'static EmbeddedTex,
    t: f64,
    c: Canvas,
    color: [f32; 4],
) -> Frame {
    let cycle = (t / BASE_LOOP_S).rem_euclid(1.0);
    let phase = cycle * TAU;
    let breathe = 0.5 + 0.5 * phase.sin();
    let ev = FOREST_EVENT.pulse(t);
    let ray_u = 0.28 + 0.44 * ((t.rem_euclid(FOREST_EVENT.period) - 12.0) / 7.0).clamp(0.0, 1.0);

    let mut paper = c.layer();
    for k in 0..CRANES {
        let k = k as i64;
        let rises = 1.0 + (hash(k, 103, 1) * 2.0).floor();
        let life = (rises * cycle + hash(k, 107, 2)).rem_euclid(1.0);
        let drift = (phase * (1.0 + rises) + TAU * hash(k, 113, 4)).sin();
        let beats = 16.0 + (hash(k, 131, 6) * 9.0).floor();
        let at = (
            0.14 + 0.72 * hash(k, 109, 3) + 0.05 * drift,
            1.10 - 1.20 * life,
        );
        let span = 0.030 + 0.022 * hash(k, 127, 5);
        let flap = (phase * beats + TAU * hash(k, 137, 7)).sin();
        let there = 0.9 * come_and_go(life, 0.08);
        c.around(at, (1.3 * span, 1.3 * span), |i, dx, dy| {
            let covered = there * crane(dx / span, dy / span, flap, c.px / span);
            paper[i] = 1.0 - (1.0 - paper[i]) * (1.0 - covered);
        });
    }
    let paper = std::sync::Arc::new(paper);
    let kept = std::sync::Arc::clone(&paper);
    let wide = c.w as usize;
    let frame = c.paint(color, move |x, y| {
        let (u, v) = c.uv(x, y);
        let depth = (1.0 - v * 0.65).clamp(0.0, 1.0);
        let (du, dv) = parallax_shift(phase, depth, 0.013, 0.004);
        let (su, sv) = FOREST_BOUNDS.sample_uv(u, v, du, dv);
        let base = tex.sample(su, sv, false);
        let core = (-((u - 0.5) / 0.26).powi(2) - ((v - 0.55) / 0.30).powi(2)).exp();
        let sunbeam = ev * (-((u - ray_u + (v - 0.5) * 0.22) / 0.14).powi(2)).exp();
        let warmth = 0.88 + 0.20 * breathe + 0.14 * core;
        let mut rgb = [
            base[0] * warmth + GOLD_WARM[0] * (core * 0.08 + sunbeam * 0.22),
            base[1] * warmth + GOLD_WARM[1] * (core * 0.06 + sunbeam * 0.17),
            base[2] * (0.90 + 0.12 * breathe) + GOLD_BRIGHT[2] * sunbeam * 0.08,
        ];
        let folded = paper[y as usize * wide + x as usize];
        for (part, gold) in rgb.iter_mut().zip(GOLD_BRIGHT) {
            *part += (gold - *part) * folded;
        }
        calm(rgb, c.vignette(u, v))
    });
    super::super::scratch::give_layer(kept);
    frame
}

/// Renders the living `UkiyoeStorm`: cropped print, foreground-wave parallax, a gliding seabird
/// silhouette, and a slow distant sheet-lightning swell every 28 s (never a flash).
pub(super) fn render_ukiyoe_storm(
    tex: &'static EmbeddedTex,
    t: f64,
    c: Canvas,
    color: [f32; 4],
) -> Frame {
    let cycle = (t / BASE_LOOP_S).rem_euclid(1.0);
    let phase = cycle * TAU;
    let swell = STORM_EVENT.pulse(t);
    let bird_u = 0.12 + 0.76 * cycle;
    let bird_v = 0.26 + 0.04 * (phase * 2.0).sin();

    c.paint(color, move |x, y| {
        let (u, v) = c.uv(x, y);
        let depth = v.clamp(0.0, 1.0);
        let (du, dv) = parallax_shift(phase, depth, 0.012, 0.005);
        let wave_wobble = 0.005 * depth * (phase + v * 6.0).sin();
        let (su, sv) = STORM_BOUNDS.sample_uv(u, v, du + wave_wobble, dv);
        let base = tex.sample(su, sv, false);
        let bird =
            0.7 * crane(
                (u - bird_u) / 0.028,
                (v - bird_v) / 0.028,
                (phase * 4.0).sin(),
                c.px / 0.028,
            ) * come_and_go(cycle, 0.12);
        let horizon = swell * (-((v - 0.34) / 0.22).powi(2)).exp();
        calm(
            [
                base[0] * (0.92 + 0.18 * horizon) * (1.0 - bird) + GOLD_BRIGHT[0] * horizon * 0.14,
                base[1] * (0.92 + 0.16 * horizon) * (1.0 - bird) + GOLD_BRIGHT[1] * horizon * 0.12,
                base[2] * (0.94 + 0.18 * horizon) * (1.0 - bird) + CYAN_GLOW[2] * horizon * 0.12,
            ],
            c.vignette(u, v),
        )
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use lumap_core::project::GeneratorKind;

    fn outer_ring_is_black(f: &Frame) -> bool {
        let (w, h) = (i64::from(f.width), i64::from(f.height));
        (0..w).all(|x| f.pixel(x, 0) == [0, 0, 0, 255] && f.pixel(x, h - 1) == [0, 0, 0, 255])
            && (0..h)
                .all(|y| f.pixel(0, y) == [0, 0, 0, 255] && f.pixel(w - 1, y) == [0, 0, 0, 255])
    }

    fn diff_count(a: &Frame, b: &Frame, threshold: u8) -> usize {
        a.rgba
            .chunks_exact(4)
            .zip(b.rgba.chunks_exact(4))
            .filter(|(p, q)| {
                p[0].abs_diff(q[0]) > threshold
                    || p[1].abs_diff(q[1]) > threshold
                    || p[2].abs_diff(q[2]) > threshold
            })
            .count()
    }

    #[test]
    fn parallax_stays_within_one_and_a_half_percent() {
        for i in 0..64 {
            let phase = f64::from(i) / 64.0 * TAU;
            let (du_far, dv_far) = parallax_shift(phase, 0.0, 0.03, 0.02);
            assert_eq!((du_far, dv_far), (0.0, 0.0));
            let (du_mid, dv_mid) = parallax_shift(phase, 0.5, 0.03, 0.02);
            let (du_near, dv_near) = parallax_shift(phase, 1.0, 0.03, 0.02);
            assert!(du_near.hypot(dv_near) <= MAX_PARALLAX + 1e-12);
            assert!(du_mid.hypot(dv_mid) <= du_near.hypot(dv_near) + 1e-12);
        }
    }

    #[test]
    fn event_pulses_fire_between_twenty_and_forty_seconds_and_close_cleanly() {
        for spec in [ABYSSAL_EVENT, AIRLOCK_EVENT, FOREST_EVENT, STORM_EVENT] {
            assert!((20.0..=40.0).contains(&spec.period));
            assert_eq!(spec.pulse(0.0), 0.0);
            assert_eq!(spec.pulse(12.0), 0.0);
            assert_eq!(spec.pulse(20.0), 0.0);
            let peak = (0..=600)
                .map(|i| spec.pulse(f64::from(i) * 0.1))
                .fold(0.0_f64, f64::max);
            assert!(peak > 0.99, "expected full event within 60 s, got {peak}");
        }
    }

    #[test]
    fn living_scenes_crop_move_stage_events_and_keep_black_borders() {
        let cases = [
            (GeneratorKind::AbyssalHallway, ABYSSAL_EVENT.center),
            (GeneratorKind::OrbitalAirlock, AIRLOCK_EVENT.center),
            (GeneratorKind::PaperForest, FOREST_EVENT.center),
            (GeneratorKind::UkiyoeStorm, STORM_EVENT.center),
        ];
        for (kind, peak_t) in cases {
            let c = Canvas::new(96, 170);
            let t0 = super::super::render(kind, 1.0, c, [1.0; 4]).unwrap();
            let t10 = super::super::render(kind, 11.0, c, [1.0; 4]).unwrap();
            assert!(outer_ring_is_black(&t0), "{kind:?} outer ring");
            assert!(outer_ring_is_black(&t10), "{kind:?} outer ring");
            assert!(
                diff_count(&t0, &t10, 4) > 25,
                "{kind:?} did not move across 10 s"
            );
            let quiet = super::super::render(kind, peak_t - 12.0, c, [1.0; 4]).unwrap();
            let peak = super::super::render(kind, peak_t, c, [1.0; 4]).unwrap();
            assert!(
                diff_count(&quiet, &peak, 8) > 150,
                "{kind:?} missing slow event peak at {peak_t} s"
            );
            let white_px = peak
                .rgba
                .chunks_exact(4)
                .filter(|p| p[0] == 255 && p[1] == 255 && p[2] == 255)
                .count();
            assert!(white_px == 0, "{kind:?} had {white_px} pure white pixels");
        }
    }

    #[test]
    fn four_opening_scenes_have_no_double_black_frame_inside_vignette() {
        let kinds = [
            GeneratorKind::AbyssalHallway,
            GeneratorKind::OrbitalAirlock,
            GeneratorKind::PaperForest,
            GeneratorKind::UkiyoeStorm,
        ];
        for kind in kinds {
            let (w, h) = (96_u32, 170_u32);
            let f = super::super::render(kind, 2.0, Canvas::new(w, h), [1.0; 4]).unwrap();
            let lum = |x: i64, y: i64| {
                let p = f.pixel(x, y);
                p[0].max(p[1]).max(p[2])
            };
            // Inside the 0.065 square-measure vignette (~6 px), every edge carries real art
            // rather than a second black frame from the uncropped source image.
            let pad = 10_i64;
            let (iw, ih) = (i64::from(w), i64::from(h));
            let top = (pad..iw - pad).filter(|&x| lum(x, pad) > 10).count();
            let bottom = (pad..iw - pad)
                .filter(|&x| lum(x, ih - 1 - pad) > 10)
                .count();
            let left = (pad..ih - pad).filter(|&y| lum(pad, y) > 10).count();
            let right = (pad..ih - pad)
                .filter(|&y| lum(iw - 1 - pad, y) > 10)
                .count();
            assert!(top > 10, "{kind:?} top inner frame dark ({top})");
            assert!(bottom > 10, "{kind:?} bottom inner frame dark ({bottom})");
            assert!(left > 20, "{kind:?} left inner frame dark ({left})");
            assert!(right > 20, "{kind:?} right inner frame dark ({right})");
        }
    }

    #[test]
    fn bounds_sample_uv_clamps_parallax_strictly_inside_crop() {
        let b = ABYSSAL_BOUNDS;
        let (u_lo, v_lo) = b.sample_uv(0.0, 0.0, -0.05, -0.05);
        let (u_hi, v_hi) = b.sample_uv(1.0, 1.0, 0.05, 0.05);
        assert!(u_lo >= b.u0 && v_lo >= b.v0);
        assert!(u_hi <= b.u0 + b.u_span && v_hi <= b.v0 + b.v_span);
    }
}
