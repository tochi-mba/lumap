//! Living-scene rendering for the remaining ten Odyssey scenes:
//! `EscherStairwell`, `BiolumJellyfish`, `MonolithRift`, `FloatingSaturn`, `NocturnalAlley`,
//! `TesseractPrism`, `GhibliWorkshop`, `NeonSubway`, `StainedGlassWaltz`, and `StopmotionVillage`.
//!
//! Each scene crops inside its measured `assets/scenes/*.jpg` content bounds (keeping square
//! cutouts unstretched), adds depth-weighted parallax capped at 1.5 %, animates a subtle living
//! subject on the 12 s loop, and stages one slow raised-cosine event every 20 to 40 s that is
//! `0.0` at `t = 0, 12, 20, 24 s`.

use super::super::canvas::{cover, smoothstep, Canvas};
use super::super::scenes::{come_and_go, EmbeddedTex, CYAN_GLOW, GOLD_BRIGHT, GOLD_WARM};
use super::super::scratch::give_layer;
use super::living::{calm, parallax_shift, Bounds, EventSpec, BASE_LOOP_S};
use super::{glint, hash, hsv_to_rgb, square_fit, FIREFLIES, GLINTS, GLINT_ARM, RAIN};
use crate::Frame;
use std::f64::consts::TAU;
use std::sync::Arc;

const ESCHER_BOUNDS: Bounds = Bounds {
    u0: 0.050,
    u_span: 0.912,
    v0: 0.055,
    v_span: 0.915,
};
// Square cutout: trims empty outer margins without squashing the jellyfish.
const JELLY_BOUNDS: Bounds = Bounds {
    u0: 0.095,
    u_span: 0.790,
    v0: 0.125,
    v_span: 0.790,
};
const RIFT_BOUNDS: Bounds = Bounds {
    u0: 0.056,
    u_span: 0.860,
    v0: 0.010,
    v_span: 0.965,
};
// Square cutout: trims outer dark border while keeping Saturn round.
const SATURN_BOUNDS: Bounds = Bounds {
    u0: 0.060,
    u_span: 0.880,
    v0: 0.060,
    v_span: 0.880,
};
const ALLEY_BOUNDS: Bounds = Bounds {
    u0: 0.064,
    u_span: 0.868,
    v0: 0.142,
    v_span: 0.850,
};
// Square cutout: trims outer frame while keeping the prism unstretched.
const TESSERACT_BOUNDS: Bounds = Bounds {
    u0: 0.105,
    u_span: 0.795,
    v0: 0.108,
    v_span: 0.795,
};
const WORKSHOP_BOUNDS: Bounds = Bounds {
    u0: 0.075,
    u_span: 0.844,
    v0: 0.078,
    v_span: 0.846,
};
const SUBWAY_BOUNDS: Bounds = Bounds {
    u0: 0.036,
    u_span: 0.925,
    v0: 0.160,
    v_span: 0.680,
};
const GLASS_BOUNDS: Bounds = Bounds {
    u0: 0.098,
    u_span: 0.804,
    v0: 0.038,
    v_span: 0.924,
};
const VILLAGE_BOUNDS: Bounds = Bounds {
    u0: 0.028,
    u_span: 0.946,
    v0: 0.026,
    v_span: 0.954,
};

const ESCHER_EVENT: EventSpec = EventSpec {
    period_s: 34.0,
    center_s: 16.0,
    half_width_s: 3.5,
};
const JELLY_EVENT: EventSpec = EventSpec {
    period_s: 32.0,
    center_s: 16.0,
    half_width_s: 3.5,
};
const RIFT_EVENT: EventSpec = EventSpec {
    period_s: 36.0,
    center_s: 16.0,
    half_width_s: 3.5,
};
const SATURN_EVENT: EventSpec = EventSpec {
    period_s: 38.0,
    center_s: 16.0,
    half_width_s: 3.5,
};
const ALLEY_EVENT: EventSpec = EventSpec {
    period_s: 28.0,
    center_s: 16.0,
    half_width_s: 3.5,
};
const TESSERACT_EVENT: EventSpec = EventSpec {
    period_s: 30.0,
    center_s: 16.0,
    half_width_s: 3.5,
};
const WORKSHOP_EVENT: EventSpec = EventSpec {
    period_s: 34.0,
    center_s: 15.5,
    half_width_s: 3.0,
};
const SUBWAY_EVENT: EventSpec = EventSpec {
    period_s: 30.0,
    center_s: 16.0,
    half_width_s: 3.5,
};
const GLASS_EVENT: EventSpec = EventSpec {
    period_s: 32.0,
    center_s: 15.5,
    half_width_s: 3.0,
};
const VILLAGE_EVENT: EventSpec = EventSpec {
    period_s: 36.0,
    center_s: 16.0,
    half_width_s: 3.5,
};

fn clock_of(t: f64) -> (f64, f64, f64) {
    let cycle = (t / BASE_LOOP_S).rem_euclid(1.0);
    let phase = cycle * TAU;
    (cycle, phase, 0.5 + 0.5 * phase.sin())
}

/// Drifting torchlight and distant stair-climber lantern mote, with a warm atrium swell.
pub(super) fn render_escher(
    tex: &'static EmbeddedTex,
    t: f64,
    c: Canvas,
    color: [f32; 4],
) -> Frame {
    let (cycle, phase, breathe) = clock_of(t);
    let ev = ESCHER_EVENT.pulse(t);
    let lx = 0.5 + 0.25 * phase.sin();
    let ly = 0.5 + 0.28 * (phase * 2.0).cos();
    let orb_u = 0.30 + 0.40 * cycle;
    let orb_v = 0.68 - 0.36 * (0.5 - 0.5 * phase.cos());
    c.paint(color, move |x, y| {
        let (u, v) = c.uv(x, y);
        let depth = ((u - 0.5).hypot(v - 0.5) * 1.7).clamp(0.0, 1.0);
        let (du, dv) = parallax_shift(phase, depth, 0.011, 0.007);
        let (su, sv) = ESCHER_BOUNDS.sample_uv(u, v, du, dv);
        let base = tex.sample(su, sv, false);
        let torch = (-((u - lx) / 0.28).powi(2) - ((v - ly) / 0.28).powi(2)).exp();
        let orb = (-((u - orb_u) / 0.025).powi(2) - ((v - orb_v) / 0.025).powi(2)).exp()
            * come_and_go(cycle, 0.10);
        let glow = ev * (-((u - 0.5) / 0.36).powi(2) - ((v - 0.46) / 0.30).powi(2)).exp();
        let boost = 0.84 + 0.40 * torch + 0.08 * breathe;
        calm(
            [
                base[0] * boost + GOLD_WARM[0] * (torch * 0.10 + orb * 0.50 + glow * 0.22),
                base[1] * boost + GOLD_WARM[1] * (torch * 0.08 + orb * 0.42 + glow * 0.16),
                base[2] * boost + GOLD_WARM[2] * (torch * 0.05 + orb * 0.20 + glow * 0.08),
            ],
            c.vignette(u, v),
        )
    })
}

/// Square jellyfish cutout with breathing parallax, drifting plankton motes, and bioluminescent bloom.
pub(super) fn render_jelly(tex: &'static EmbeddedTex, t: f64, c: Canvas, color: [f32; 4]) -> Frame {
    let (cycle, phase, _) = clock_of(t);
    let ev = JELLY_EVENT.pulse(t);
    let bob = 0.024 * phase.sin();
    let stretch = 1.0 + 0.05 * (phase - 0.8).cos();
    let mote_v = 1.0 - cycle;
    c.paint(color, move |x, y| {
        let (u, v) = c.uv(x, y);
        let (pu, pv, edge) = square_fit(&c, u, v);
        if edge <= 0.0 {
            return [0.0; 3];
        }
        let depth = (1.0 - (pu - 0.5).hypot(pv - 0.5) * 1.4).clamp(0.0, 1.0);
        let (du, dv) = parallax_shift(phase, depth, 0.008, 0.006);
        let su_raw = (pu - 0.5) / stretch + 0.5;
        let sv_raw = (pv - 0.5 - bob) / (2.0 - stretch) + 0.5;
        let base = if (0.0..=1.0).contains(&su_raw) && (0.0..=1.0).contains(&sv_raw) {
            let (su, sv) = JELLY_BOUNDS.sample_uv(su_raw, sv_raw, du, dv);
            tex.sample(su, sv, false)
        } else {
            [0.0; 3]
        };
        let mote = (-((pu - (0.34 + 0.08 * phase.sin())) / 0.020).powi(2)
            - ((pv - mote_v) / 0.020).powi(2))
        .exp()
            * come_and_go(cycle, 0.14);
        let pulse = 0.85 + 0.24 * (0.5 + 0.5 * (phase * 2.0 - pv * 5.0).sin()) + 0.26 * ev;
        calm(
            [
                base[0] * pulse + CYAN_GLOW[0] * mote * 0.35,
                base[1] * pulse + CYAN_GLOW[1] * (mote * 0.45 + ev * 0.10),
                base[2] * pulse + CYAN_GLOW[2] * (mote * 0.55 + ev * 0.16),
            ],
            edge,
        )
    })
}

/// Vertical monolith seam with parallax, ascending energy spark, and a calm golden-cyan harmonic surge.
pub(super) fn render_rift(tex: &'static EmbeddedTex, t: f64, c: Canvas, color: [f32; 4]) -> Frame {
    let (cycle, phase, _) = clock_of(t);
    let ev = RIFT_EVENT.pulse(t);
    let pulse = 0.88 + 0.22 * (0.5 + 0.5 * (phase * 3.0).sin());
    let spark_v = 0.90 - 0.80 * cycle;
    c.paint(color, move |x, y| {
        let (u, v) = c.uv(x, y);
        let depth = (1.0 - (u - 0.5).abs() * 1.8).clamp(0.0, 1.0);
        let (du, dv) = parallax_shift(phase, depth, 0.011, 0.006);
        let (su, sv) = RIFT_BOUNDS.sample_uv(u, v, du, dv);
        let base = tex.sample(su, sv, false);
        let seam = (-((u - 0.5) / 0.14).powi(2)).exp();
        let surge = 0.5 + 0.5 * (v * 10.0 - phase * 2.0).sin();
        let spark = (-((u - 0.5) / 0.025).powi(2) - ((v - spark_v) / 0.05).powi(2)).exp()
            * come_and_go(cycle, 0.10);
        let boost = pulse + 0.30 * seam * surge;
        calm(
            [
                base[0] * boost
                    + GOLD_BRIGHT[0] * (seam * (surge * 0.12 + ev * 0.24) + spark * 0.45),
                base[1] * boost
                    + GOLD_BRIGHT[1] * (seam * (surge * 0.08 + ev * 0.16) + spark * 0.35),
                base[2] * boost
                    + CYAN_GLOW[2] * (seam * ((1.0 - surge) * 0.10 + ev * 0.16) + spark * 0.25),
            ],
            c.vignette(u, v),
        )
    })
}

/// Square Saturn cutout with gentle ring parallax, an orbiting moon speck, and a warm solar glint event.
pub(super) fn render_saturn(
    tex: &'static EmbeddedTex,
    t: f64,
    c: Canvas,
    color: [f32; 4],
) -> Frame {
    let (_, phase, breathe) = clock_of(t);
    let ev = SATURN_EVENT.pulse(t);
    let bob = 0.016 * phase.sin();
    let moon_u = 0.5 + 0.36 * phase.cos();
    let moon_v = 0.52 + 0.09 * phase.sin();
    let moon_front = phase.sin() >= 0.0;
    c.paint(color, move |x, y| {
        let (u, v) = c.uv(x, y);
        let (pu, pv, edge) = square_fit(&c, u, v);
        if edge <= 0.0 {
            return [0.0; 3];
        }
        let depth = (1.0 - (pv - 0.5).abs() * 1.4).clamp(0.0, 1.0);
        let (du, dv) = parallax_shift(phase, depth, 0.008, 0.005);
        let (su, sv) = SATURN_BOUNDS.sample_uv(pu, (pv - bob).clamp(0.0, 1.0), du, dv);
        let base = tex.sample(su, sv, false);
        let ring_zone = (-((pv - 0.52 - bob) / 0.12).powi(2)).exp();
        let glints = (0.5 + 0.5 * (pu * 36.0 + pv * 18.0 + phase * 2.0).sin()).powi(6);
        let lum = (base[0] + base[1] + base[2]) / 3.0;
        let shimmer =
            1.0 + 0.12 * breathe + 0.32 * ring_zone * glints * smoothstep(0.08, 0.35, lum);
        let moon = cover(0.014 - (pu - moon_u).hypot(pv - moon_v), c.px)
            * if moon_front { 0.85 } else { 0.30 };
        let flare = ev * ring_zone;
        calm(
            [
                base[0] * shimmer + GOLD_BRIGHT[0] * (flare * 0.22 + moon * 0.65),
                base[1] * shimmer + GOLD_BRIGHT[1] * (flare * 0.18 + moon * 0.60),
                base[2] * shimmer + CYAN_GLOW[2] * (flare * 0.10 + moon * 0.45),
            ],
            edge,
        )
    })
}

/// Rain-slicked alley with perspective parallax, falling rain streaks, and passing headlights event.
pub(super) fn render_alley(tex: &'static EmbeddedTex, t: f64, c: Canvas, color: [f32; 4]) -> Frame {
    let (cycle, phase, _) = clock_of(t);
    let ev = ALLEY_EVENT.pulse(t);
    let car = (0.5 + 0.5 * phase.sin()).powf(1.8);
    let passer_u = 0.20 + 0.60 * cycle;
    let rain: [(f64, f64, f64); RAIN] = std::array::from_fn(|i| {
        let k = i as i64;
        let at = (i as f64 + 0.25 + 0.5 * hash(k, 83, 1)) / RAIN as f64;
        let falls = 9.0 + (hash(k, 89, 2) * 7.0).floor();
        let head = (falls * cycle + hash(k, 97, 3)).rem_euclid(1.0) * 1.3 - 0.15;
        (at, head, 0.45 + 0.55 * hash(k, 101, 4))
    });
    let thin = 0.0035_f64.max(c.px);
    c.paint(color, move |x, y| {
        let (u, v) = c.uv(x, y);
        let depth = ((u - 0.5).hypot(v - 0.52) * 1.7).clamp(0.0, 1.0);
        let (du, dv) = parallax_shift(phase, depth, 0.011, 0.005);
        let (su, sv) = ALLEY_BOUNDS.sample_uv(u, v, du, dv);
        let base = tex.sample(su, sv, false);
        let mist = (-((u - 0.5) / 0.26).powi(2) - ((v - 0.55) / 0.24).powi(2)).exp();
        let wet_glint = 0.90 + 0.14 * smoothstep(0.45, 0.95, v) * (phase + u * 18.0).sin();
        let (at, head, weight) = rain[((u * RAIN as f64) as usize).min(RAIN - 1)];
        let above = (head - v) * c.ay;
        let fall = if above > -c.px && above < 0.09 {
            let aside = ((u - at) * c.ax - 0.04 * above).abs();
            weight * (1.0 - aside / thin).max(0.0) * cover(above, c.px) * (1.0 - above / 0.09)
        } else {
            0.0
        };
        let wet = fall * (0.20 + 0.30 * mist);
        let walker = cover(0.016 - ((u - passer_u) / 0.8).hypot((v - 0.72) / 3.0), c.px)
            * 0.45
            * come_and_go(cycle, 0.15);
        let headlights = ev * (-((u - 0.5) / 0.34).powi(2) - ((v - 0.66) / 0.20).powi(2)).exp();
        calm(
            [
                base[0] * wet_glint * (1.0 - walker)
                    + GOLD_BRIGHT[0] * mist * car * 0.22
                    + GOLD_BRIGHT[0] * headlights * 0.26
                    + 0.62 * wet,
                base[1] * wet_glint * (1.0 - walker)
                    + GOLD_BRIGHT[1] * mist * car * 0.17
                    + GOLD_WARM[1] * headlights * 0.20
                    + 0.74 * wet,
                base[2] * wet_glint * (1.0 - walker)
                    + CYAN_GLOW[2] * (mist * 0.06 + headlights * 0.08)
                    + 0.95 * wet,
            ],
            c.vignette(u, v),
        )
    })
}

/// Square prism cutout with parallax, prismatic shimmer, orbiting vertex glint, and spectral sweep.
pub(super) fn render_tesseract(
    tex: &'static EmbeddedTex,
    t: f64,
    c: Canvas,
    color: [f32; 4],
) -> Frame {
    let (_, phase, breathe) = clock_of(t);
    let ev = TESSERACT_EVENT.pulse(t);
    let bob = 0.016 * (phase * 2.0).sin();
    let glint_u = 0.5 + 0.24 * phase.cos();
    let glint_v = 0.5 + 0.24 * phase.sin();
    c.paint(color, move |x, y| {
        let (u, v) = c.uv(x, y);
        let (pu, pv, edge) = square_fit(&c, u, v);
        if edge <= 0.0 {
            return [0.0; 3];
        }
        let depth = (1.0 - (pu - 0.5).hypot(pv - 0.5) * 1.5).clamp(0.0, 1.0);
        let (du, dv) = parallax_shift(phase, depth, 0.008, 0.008);
        let (su, sv) = TESSERACT_BOUNDS.sample_uv(pu, (pv - bob).clamp(0.0, 1.0), du, dv);
        let base = tex.sample(su, sv, false);
        let ang = (pv - 0.5).atan2(pu - 0.5);
        let r = (pu - 0.5).hypot(pv - 0.5);
        let spec = 0.5 + 0.5 * (ang * 4.0 + phase).sin();
        let lum = (base[0] + base[1] + base[2]) / 3.0;
        let disp = smoothstep(0.12, 0.55, lum) * smoothstep(0.55, 0.05, r);
        let spark = (-((pu - glint_u) / 0.025).powi(2) - ((pv - glint_v) / 0.025).powi(2)).exp();
        calm(
            [
                base[0] * (0.92 + 0.20 * spec)
                    + GOLD_BRIGHT[0] * (disp * (spec * 0.14 + ev * 0.18) + spark * 0.35),
                base[1] * (0.92 + 0.20 * breathe) + GOLD_BRIGHT[1] * (disp * 0.08 + spark * 0.30),
                base[2] * (0.92 + 0.20 * (1.0 - spec))
                    + CYAN_GLOW[2] * (disp * ((1.0 - spec) * 0.16 + ev * 0.20) + spark * 0.38),
            ],
            edge,
        )
    })
}

/// Cozy workshop with gentle parallax, wavering lantern, rising dust mote, and hearth-warmth swell.
pub(super) fn render_workshop(
    tex: &'static EmbeddedTex,
    t: f64,
    c: Canvas,
    color: [f32; 4],
) -> Frame {
    let (cycle, phase, breathe) = clock_of(t);
    let ev = WORKSHOP_EVENT.pulse(t);
    let glow = 0.88 + 0.20 * breathe;
    let flicker = 1.0 + 0.09 * (phase * 17.0 + 0.6).sin() + 0.05 * (phase * 29.0 + 2.1).sin();
    let mote_u = 0.62 + 0.08 * (phase * 2.0).sin();
    let mote_v = 0.72 - 0.38 * cycle;
    c.paint(color, move |x, y| {
        let (u, v) = c.uv(x, y);
        let depth = (0.3 + 0.7 * v).clamp(0.0, 1.0);
        let (du, dv) = parallax_shift(phase, depth, 0.010, 0.005);
        let (su, sv) = WORKSHOP_BOUNDS.sample_uv(u, v, du, dv);
        let base = tex.sample(su, sv, false);
        let lantern = flicker * (-((u - 0.64) / 0.24).powi(2) - ((v - 0.56) / 0.24).powi(2)).exp();
        let mote = (-((u - mote_u) / 0.016).powi(2) - ((v - mote_v) / 0.016).powi(2)).exp()
            * come_and_go(cycle, 0.12);
        let hearth = ev * (-((u - 0.58) / 0.30).powi(2) - ((v - 0.58) / 0.28).powi(2)).exp();
        calm(
            [
                base[0] * (glow + 0.22 * lantern)
                    + GOLD_BRIGHT[0] * (lantern * 0.14 + mote * 0.45 + hearth * 0.22),
                base[1] * (glow + 0.18 * lantern)
                    + GOLD_WARM[1] * (lantern * 0.10 + mote * 0.38 + hearth * 0.16),
                base[2] * glow + GOLD_WARM[2] * hearth * 0.08,
            ],
            c.vignette(u, v),
        )
    })
}

/// Neon subway tunnel with depth parallax, passing sweep band, and an approaching-train glow event.
pub(super) fn render_subway(
    tex: &'static EmbeddedTex,
    t: f64,
    c: Canvas,
    color: [f32; 4],
) -> Frame {
    let (cycle, phase, _) = clock_of(t);
    let ev = SUBWAY_EVENT.pulse(t);
    let ring_v = 1.6 * cycle - 0.3;
    let train_u = 0.24 + 0.52 * cycle;
    c.paint(color, move |x, y| {
        let (u, v) = c.uv(x, y);
        let depth = ((u - 0.5).hypot(v - 0.5) * 1.9).clamp(0.0, 1.0);
        let (du, dv) = parallax_shift(phase, depth, 0.011, 0.006);
        let (su, sv) = SUBWAY_BOUNDS.sample_uv(u, v, du, dv);
        let base = tex.sample(su, sv, false);
        let sweep = (-(((v - ring_v).abs()) / 0.12).powi(2)).exp();
        let headlight = ev * (-((u - train_u) / 0.18).powi(2) - ((v - 0.56) / 0.16).powi(2)).exp();
        calm(
            [
                base[0] * 0.94 + GOLD_BRIGHT[0] * (sweep * 0.12 + headlight * 0.24),
                base[1] * 0.94 + CYAN_GLOW[1] * (sweep * 0.16 + headlight * 0.22),
                base[2] * 0.96 + CYAN_GLOW[2] * (sweep * 0.20 + headlight * 0.26),
            ],
            c.vignette(u, v),
        )
    })
}

/// Stained glass window with parallax, twinkling glass stars, and a slow sun-shaft crossing event.
pub(super) fn render_stained_glass(
    tex: &'static EmbeddedTex,
    t: f64,
    c: Canvas,
    color: [f32; 4],
) -> Frame {
    let (_, phase, breathe) = clock_of(t);
    let ev = GLASS_EVENT.pulse(t);
    let sweep_u = 0.5 + 0.35 * phase.sin();
    let thin = 0.0022_f64.max(0.6 * c.px);
    let mut stars = vec![[0.0_f32; 3]; c.w as usize * c.h as usize];
    for k in 0..GLINTS {
        let k = k as i64;
        let su = 0.10 + 0.80 * hash(k, 139, 1);
        let sv = 0.08 + 0.84 * hash(k, 149, 2);
        let beats = 3.0 + (hash(k, 157, 4) * 5.0).floor();
        let twinkle = (phase * beats + TAU * hash(k, 163, 5))
            .sin()
            .max(0.0)
            .powi(3);
        let in_ray = (-((su - sweep_u) / 0.18).powi(2)).exp();
        let lit = 0.75 * twinkle * (0.25 + 0.75 * in_ray);
        if lit <= 0.0 {
            continue;
        }
        let hue = hsv_to_rgb(hash(k, 151, 3), 0.55, 1.0);
        c.around((su, sv), (GLINT_ARM, GLINT_ARM), |i, dx, dy| {
            let shine = lit * glint(dx, dy, thin);
            for (part, tone) in stars[i].iter_mut().zip(hue) {
                *part += (tone * shine) as f32;
            }
        });
    }
    let stars = Arc::new(stars);
    let wide = c.w as usize;
    c.paint(color, move |x, y| {
        let (u, v) = c.uv(x, y);
        let depth = (1.0 - (u - 0.5).abs()).clamp(0.0, 1.0);
        let (du, dv) = parallax_shift(phase, depth, 0.009, 0.004);
        let (su, sv) = GLASS_BOUNDS.sample_uv(u, v, du, dv);
        let base = tex.sample(su, sv, false);
        let ray = (-((u - sweep_u) / 0.18).powi(2)).exp() * (0.6 + 0.4 * (v * 5.0).sin());
        let shaft = ev * (-((u - 0.5 + (v - 0.5) * 0.25) / 0.20).powi(2)).exp();
        let boost = 0.90 + 0.22 * ray + 0.08 * breathe;
        let mut rgb = [
            base[0] * boost + GOLD_BRIGHT[0] * (ray * 0.10 + shaft * 0.20),
            base[1] * boost + GOLD_WARM[1] * shaft * 0.12,
            base[2] * boost + CYAN_GLOW[2] * (ray * 0.08 + shaft * 0.12),
        ];
        for (part, shine) in rgb.iter_mut().zip(stars[y as usize * wide + x as usize]) {
            *part += f64::from(shine);
        }
        calm(rgb, c.vignette(u, v))
    })
}

/// Miniature village with hillside parallax, rising fireflies, and a warm village-bells lantern swell.
pub(super) fn render_village(
    tex: &'static EmbeddedTex,
    t: f64,
    c: Canvas,
    color: [f32; 4],
) -> Frame {
    let (cycle, phase, breathe) = clock_of(t);
    let ev = VILLAGE_EVENT.pulse(t);
    let ff = 0.5 + 0.5 * (phase * 2.0).sin();
    let mut flies = c.layer();
    for k in 0..FIREFLIES {
        let k = k as i64;
        let rises = 1.0 + (hash(k, 167, 1) * 2.0).floor();
        let life = (rises * cycle + hash(k, 173, 2)).rem_euclid(1.0);
        let wander = (phase * (2.0 + rises) + TAU * hash(k, 179, 3)).sin();
        let blinks = 5.0 + (hash(k, 191, 5) * 7.0).floor();
        let blink = (0.5 + 0.5 * (phase * blinks + TAU * hash(k, 193, 6)).sin()).powi(2);
        let at = (
            0.10 + 0.80 * hash(k, 181, 4) + 0.035 * wander,
            0.94 - 0.70 * life,
        );
        let r = 0.005 + 0.004 * hash(k, 197, 7);
        let lit = (0.25 + 0.75 * blink) * come_and_go(life, 0.15);
        c.light(&mut flies, at, 3.0 * r, 0.24 * lit);
        c.light(&mut flies, at, r, lit);
    }
    let flies = Arc::new(flies);
    let kept = Arc::clone(&flies);
    let wide = c.w as usize;
    let frame = c.paint(color, move |x, y| {
        let (u, v) = c.uv(x, y);
        let depth = v.clamp(0.0, 1.0);
        let (du, dv) = parallax_shift(phase, depth, 0.011, 0.004);
        let (su, sv) = VILLAGE_BOUNDS.sample_uv(u, v, du, dv);
        let base = tex.sample(su, sv, false);
        let warm = (-((u - 0.35) / 0.22).powi(2) - ((v - 0.58) / 0.22).powi(2)).exp();
        let lantern_swell = ev * (-((u - 0.48) / 0.34).powi(2) - ((v - 0.56) / 0.26).powi(2)).exp();
        let fly = flies[y as usize * wide + x as usize];
        calm(
            [
                base[0] * (0.90 + 0.20 * warm + 0.08 * ff)
                    + GOLD_WARM[0] * (warm * 0.08 + lantern_swell * 0.22)
                    + fly,
                base[1] * (0.90 + 0.16 * warm + 0.06 * ff)
                    + GOLD_WARM[1] * (warm * 0.05 + lantern_swell * 0.16)
                    + 0.93 * fly,
                base[2] * (0.90 + 0.08 * breathe) + 0.45 * fly,
            ],
            c.vignette(u, v),
        )
    });
    give_layer(kept);
    frame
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
    fn remaining_event_specs_stay_in_range_and_zero_at_loop_seams() {
        for spec in [
            ESCHER_EVENT,
            JELLY_EVENT,
            RIFT_EVENT,
            SATURN_EVENT,
            ALLEY_EVENT,
            TESSERACT_EVENT,
            WORKSHOP_EVENT,
            SUBWAY_EVENT,
            GLASS_EVENT,
            VILLAGE_EVENT,
        ] {
            assert!((20.0..=40.0).contains(&spec.period_s));
            for seam in [0.0, 12.0, 20.0, 24.0] {
                assert_eq!(spec.pulse(seam), 0.0, "non-zero at {seam} s");
            }
            let peak = (0..=600)
                .map(|i| spec.pulse(f64::from(i) * 0.1))
                .fold(0.0_f64, f64::max);
            assert!(peak > 0.99);
        }
    }

    #[test]
    fn remaining_ten_scenes_move_stage_events_close_loops_and_keep_black_borders() {
        let cases = [
            (
                GeneratorKind::EscherStairwell,
                (72, 96),
                ESCHER_EVENT.center_s,
            ),
            (
                GeneratorKind::BiolumJellyfish,
                (72, 72),
                JELLY_EVENT.center_s,
            ),
            (GeneratorKind::MonolithRift, (72, 96), RIFT_EVENT.center_s),
            (
                GeneratorKind::FloatingSaturn,
                (72, 72),
                SATURN_EVENT.center_s,
            ),
            (
                GeneratorKind::NocturnalAlley,
                (72, 128),
                ALLEY_EVENT.center_s,
            ),
            (
                GeneratorKind::TesseractPrism,
                (72, 72),
                TESSERACT_EVENT.center_s,
            ),
            (
                GeneratorKind::GhibliWorkshop,
                (72, 96),
                WORKSHOP_EVENT.center_s,
            ),
            (GeneratorKind::NeonSubway, (72, 128), SUBWAY_EVENT.center_s),
            (
                GeneratorKind::StainedGlassWaltz,
                (72, 128),
                GLASS_EVENT.center_s,
            ),
            (
                GeneratorKind::StopmotionVillage,
                (72, 96),
                VILLAGE_EVENT.center_s,
            ),
        ];
        for (kind, (w, h), peak_t) in cases {
            let c = Canvas::new(w, h);
            let start = super::super::render(kind, 0.0, c, [1.0; 4]).unwrap();
            let loop_end = super::super::render(kind, BASE_LOOP_S, c, [1.0; 4]).unwrap();
            assert_eq!(start.rgba, loop_end.rgba, "{kind:?} 12 s seam");
            assert!(outer_ring_is_black(&start), "{kind:?} outer ring");
            let t10 = super::super::render(kind, 10.0, c, [1.0; 4]).unwrap();
            assert!(diff_count(&start, &t10, 4) > 20, "{kind:?} moved over 10 s");
            let quiet = super::super::render(kind, peak_t - BASE_LOOP_S, c, [1.0; 4]).unwrap();
            let peak = super::super::render(kind, peak_t, c, [1.0; 4]).unwrap();
            assert!(
                diff_count(&quiet, &peak, 6) > 80,
                "{kind:?} event peak at {peak_t} s"
            );
            let white = peak
                .rgba
                .chunks_exact(4)
                .filter(|p| p[0] == 255 && p[1] == 255 && p[2] == 255)
                .count();
            assert_eq!(white, 0, "{kind:?} pure white pixels");
        }
    }
}
