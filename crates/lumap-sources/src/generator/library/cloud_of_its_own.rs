//! *A cloud of its own*: one small cloud lives under the picture's top edge, and it is having a
//! bad day. It rains itself smaller and smaller until it is a wisp, over water that rises along
//! the bottom edge with a paper boat on it; then the water drains away at a corner, the sun and
//! a short rainbow come out, the wisp looks pleased, and it grows back. One round takes
//! [`ROUND`] seconds at speed 1.
//!
//! It lights a room with people in it, and it is safe by how it is drawn, at any speed lumap runs
//! (ten times is the most) and whatever the music does. The rain, the water's edge, the boat and
//! the lightning each change the light by less than a tenth of full light, the least that counts
//! as a flash. What is brighter (the cloud and its face) drifts so slowly that at ten times its
//! speed one place should brighten no more than twice a second. No beat is answered, and the look
//! keeps no song's time, so nothing but its speed can hurry it.
//!
//! What it costs: six circles a pixel in the cloud's box, some twenty short drops, and one look
//! at each pixel of the water. The rainbow's box is looked at only while there is a rainbow.

use super::super::canvas::{cover, smoothstep, Canvas};
use super::super::hash;
use crate::{AudioPulse, Frame};
use std::f64::consts::TAU;
use std::sync::Arc;

/// How long one round lasts, in seconds: rain, wisp, rainbow, growing back.
const ROUND: f64 = 180.0;
/// How small the cloud rains itself, as a share of its full size.
const WISP: f64 = 0.42;
/// How deep the water gets, as a share of the picture's height. With its waves it stays under a
/// fifth.
const DEEP: f64 = 0.165;
/// How high its two waves are, in the same measure.
const WAVES: (f64, f64) = (0.004, 0.003);
/// How many seconds each takes to pass.
const SWELLS: (f64, f64) = (18.0, 27.0);
/// Seconds between two drops in one lane.
const DROP_EVERY: f64 = 1.7;
/// How far a drop falls in a second, and how long its streak is (the square measure).
const FALL: f64 = 0.28;
const STREAK: f64 = 0.075;
/// How many lanes of rain are as wide as the whole cloud: few, so the streaks are fat.
const LANES: f64 = 15.0;
/// Seconds from one glow of lightning to the next. At ten times speed 1 that is under one a
/// second.
const GLOW_EVERY: f64 = 12.0;
/// How long a glow takes to rise and to die away: at ten times speed 1 it still rises over a
/// fifth of a second.
const GLOW_RISE: f64 = 2.0;
const GLOW_FALL: f64 = 3.0;
/// The most light a glow adds, of full light: on the grey of a raining cloud, less than a flash.
const GLOW_MOST: f64 = 0.1;

/// The rain's colour gives a twelfth of full light at the most, in a white tint. Drops pass a
/// place many times a second when the look runs fast; brighter than a tenth, each would be a
/// flash.
const RAIN: [f64; 3] = [0.22, 0.32, 0.45];
/// The water, and what the light along its top adds: together as dim as the rain, for its waves.
const WATER: [f64; 3] = [0.04, 0.12, 0.22];
const LIP: [f64; 3] = [0.18, 0.20, 0.20];
const SUN: [f64; 3] = [0.78, 0.62, 0.32];
/// The boat's, under a tenth of full light as well: it bobs, drifts and sails off.
const HULL: [f64; 3] = [0.34, 0.33, 0.31];
const SAIL: [f64; 3] = [0.3, 0.3, 0.29];

/// The cloud's puffs: where each is (across and down from the cloud's middle) and how big, in
/// cloud widths. Its underside is cut flat at [`BASE`].
const PUFFS: [(f64, f64, f64); 6] = [
    (-0.34, 0.06, 0.14),
    (-0.17, -0.04, 0.17),
    (0.04, -0.10, 0.20),
    (0.23, -0.02, 0.165),
    (0.37, 0.07, 0.12),
    (0.02, 0.05, 0.16),
];
const BASE: f64 = 0.17;
/// How far the cloud bobs up and down (the square measure).
const BOB: f64 = 0.005;
/// How far the cloud wanders in a second at the most, and for how much of a round it does: it
/// sits still as a wisp. Its eyes pass a place one after the other, and on a wisp they are close.
const WANDER: f64 = 0.006;
const WANDERS: f64 = 90.0;

/// How far the round has come at time `t`, `0..ROUND`.
fn round(t: f64) -> f64 {
    t.rem_euclid(ROUND)
}

/// How hard it rains `r` seconds into the round, 0 to 1. It rains already as a round begins.
fn storm(r: f64) -> f64 {
    1.0 - smoothstep(96.0, 104.0, r) + smoothstep(170.0, 178.0, r)
}

/// How big the cloud is, 1 down to [`WISP`] and back.
fn size(r: f64) -> f64 {
    1.0 - (1.0 - WISP) * (smoothstep(8.0, 100.0, r) - smoothstep(136.0, 176.0, r))
}

/// How much of the water is there, 0 to 1.
fn fill(r: f64) -> f64 {
    smoothstep(4.0, 100.0, r) - smoothstep(112.0, 150.0, r)
}

/// How much of the sun is out, 0 to 1.
fn sun(r: f64) -> f64 {
    smoothstep(100.0, 112.0, r) - smoothstep(136.0, 146.0, r)
}

/// How much of the rainbow is there, 0 to 1.
fn rainbow(r: f64) -> f64 {
    smoothstep(110.0, 118.0, r) - smoothstep(128.0, 138.0, r)
}

/// How the cloud feels, -1 (a bad day) to 1 (pleased).
fn mood(r: f64) -> f64 {
    2.0 * (smoothstep(104.0, 114.0, r) - smoothstep(160.0, 172.0, r)) - 1.0
}

/// How high the water stands `u` across the picture with its waves at `waves`, `r` seconds into
/// the round, as a share of the picture's height. It drains away at the right-hand corner.
fn tide(u: f64, r: f64, waves: f64) -> f64 {
    let lean = 0.9 * smoothstep(116.0, 146.0, r) * (2.0 * u - 1.0);
    (fill(r) * (DEEP * (1.0 + lean) + waves)).max(0.0)
}

/// How high the water stands `u` across the picture at time `t`, waves and all.
fn level(u: f64, t: f64) -> f64 {
    let waves = WAVES.0 * (TAU * (2.3 * u - t / SWELLS.0)).sin()
        + WAVES.1 * (TAU * (1.1 * u + t / SWELLS.1) + 1.0).sin();
    tide(u, round(t), waves)
}

/// How brightly the lightning glows inside the cloud, 0 to [`GLOW_MOST`]: one soft swell at the
/// start of every [`GLOW_EVERY`] seconds while it rains, stronger while the music is loud.
fn lightning(t: f64, bass: f64) -> f64 {
    let nth = (t / GLOW_EVERY).floor();
    let since = t - nth * GLOW_EVERY;
    let swell =
        smoothstep(0.0, GLOW_RISE, since) * smoothstep(GLOW_RISE + GLOW_FALL, GLOW_RISE, since);
    let strength = (0.6 + 0.4 * hash(nth as i64, 227, 1)) * (0.5 + 0.5 * bass);
    GLOW_MOST * swell * strength * storm(round(t))
}

/// Where the cloud is and how big, in the square measure.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Cloud {
    x: f64,
    y: f64,
    /// How wide it is now.
    wide: f64,
    /// How wide it is at its biggest.
    full: f64,
}

impl Cloud {
    /// The cloud on canvas `c` at time `t`. It wanders the length of a shelf; on a square or a
    /// round surface it hardly leaves the middle.
    fn at(t: f64, c: &Canvas) -> Self {
        let full = (0.4 * c.ax).min(0.66);
        let room = (0.5 * c.ax - 0.52 * full - 0.03).max(0.0);
        let sway = (0.06 + 0.5 * (c.ax - 1.0)).min(room);
        // How far round its way it gets in one round. A smooth step is at its quickest half way,
        // one and a half times its mean.
        let stride = (WANDER * WANDERS / 1.5 / sway).min(2.0);
        let gone = (t / ROUND).floor() + smoothstep(0.0, WANDERS, round(t));
        Self {
            x: sway * (stride * gone).sin(),
            y: -0.5 * c.ay + 0.05 + 0.34 * full + BOB * (TAU * t / 24.0).sin(),
            wide: full * size(round(t)),
            full,
        }
    }
}

/// A point of the square measure as `0..1` across and down.
fn place(c: &Canvas, x: f64, y: f64) -> (f64, f64) {
    (x / c.ax + 0.5, y / c.ay + 0.5)
}

/// Lights a pixel to `color` times `v`, unless it is brighter already: lights that cross never
/// add up to white.
fn lighten(dot: &mut [f64; 3], color: [f64; 3], v: f64) {
    for (d, part) in dot.iter_mut().zip(color) {
        *d = d.max(part * v);
    }
}

/// Lays `color` over a pixel, `share` of it.
fn lay(dot: &mut [f64; 3], color: [f64; 3], share: f64) {
    for (d, part) in dot.iter_mut().zip(color) {
        *d += (part - *d) * share;
    }
}

/// Draws the look at time `t`. It comes up over its first two seconds.
pub(super) fn draw(t: f64, c: Canvas, color: [f32; 4], pulse: AudioPulse) -> Frame {
    let r = round(t);
    let cloud = Cloud::at(t, &c);
    let mut dots = c.dots();
    draw_sun(&mut dots, &c, cloud, sun(r));
    draw_rainbow(&mut dots, &c, cloud, rainbow(r));
    draw_rain(&mut dots, &c, t);
    draw_water(&mut dots, &c, t);
    draw_boat(&mut dots, &c, t, cloud.full);
    draw_cloud(&mut dots, &c, t, cloud, lightning(t, f64::from(pulse.bass)));
    let up = 0.35 + 0.65 * smoothstep(0.0, 2.0, t.abs());
    let dots = Arc::new(dots);
    let wide = c.w as usize;
    let drawn = {
        let dots = Arc::clone(&dots);
        c.paint(color, move |x, y| {
            dots[y as usize * wide + x as usize].map(|d| d * up)
        })
    };
    super::super::scratch::give_dots(dots);
    drawn
}

/// The sun, half behind the cloud, `out` of it showing.
fn draw_sun(dots: &mut [[f64; 3]], c: &Canvas, cloud: Cloud, out: f64) {
    if out <= 0.0 {
        return;
    }
    let disc = 0.1 * cloud.full;
    let at = place(c, cloud.x + 0.28 * cloud.full, cloud.y - 0.06 * cloud.full);
    let px = c.px;
    c.around(at, (4.0 * disc, 4.0 * disc), |i, dx, dy| {
        let d = dx.hypot(dy);
        let halo = 0.4 * (-(d / (1.8 * disc)).powi(2)).exp();
        lighten(&mut dots[i], SUN, out * cover(disc - d, px).max(halo));
    });
}

/// How much of a colour whose middle is `at` across the rainbow's band there is at `q`.
fn band(q: f64, at: f64, wide: f64) -> f64 {
    (-((q - at) / wide).powi(2)).exp()
}

/// A short rainbow standing over the wisp, red outside and violet inside, its two feet fading
/// out in the air.
fn draw_rainbow(dots: &mut [[f64; 3]], c: &Canvas, cloud: Cloud, out: f64) {
    if out <= 0.0 {
        return;
    }
    let (reach, thick) = (0.9 * cloud.full, 0.16 * cloud.full);
    let at = place(c, cloud.x, cloud.y + reach);
    let far = reach + thick;
    c.around(at, (far, far), |i, dx, dy| {
        let q = (dx.hypot(dy) - reach) / thick + 0.5;
        if dy > 0.0 || !(0.0..=1.0).contains(&q) {
            return;
        }
        let soft = smoothstep(0.0, 0.15, q) * smoothstep(1.0, 0.85, q);
        let foot = smoothstep(0.0, -0.5 * reach, dy);
        let colours = [
            band(q, 0.9, 0.3).max(0.35 * band(q, 0.0, 0.15)),
            band(q, 0.55, 0.25),
            band(q, 0.15, 0.25),
        ];
        lighten(&mut dots[i], colours, 0.42 * out * soft * foot);
    });
}

/// The rain: fat short streaks, each in its lane. A drop keeps to where the cloud was when it
/// let go of it, so the rain falls straight and trails behind a cloud that wanders.
fn draw_rain(dots: &mut [[f64; 3]], c: &Canvas, t: f64) {
    let full = Cloud::at(t, c).full;
    // On a very small picture the lanes stay wide enough that no two share a pixel.
    let lane = (full / LANES).max(2.5 * c.px);
    let half = 0.3 * lane;
    let px = c.px;
    let lanes = (c.ax / lane).floor() as i64;
    for k in 0..lanes {
        let x = (k as f64 + 0.5 - 0.5 * lanes as f64) * lane;
        let bright = 0.75 + 0.25 * hash(k, 211, 1);
        // A drop is gone just above the highest wave, for the reason its start is hidden below.
        let crest = tide(x / c.ax + 0.5, round(t), WAVES.0 + WAVES.1);
        let sea = (0.5 - crest) * c.ay - px;
        let mut age = (t / DROP_EVERY + hash(k, 223, 2)).rem_euclid(1.0) * DROP_EVERY;
        while FALL * age < c.ay + STREAK {
            let from = Cloud::at(t - age, c);
            let under = smoothstep(0.42, 0.34, (x - from.x).abs() / from.wide);
            let lit = bright * under * storm(round(t - age));
            if lit > 0.0 {
                let middle = from.y + FALL * age - 0.5 * STREAK;
                let reach = (half + px, 0.5 * STREAK + px);
                // Rain shows only below where the cloud's underside ever bobs to: a place that
                // sees both would brighten for each.
                let sill = from.y + BASE * from.wide + 2.0 * BOB + px;
                c.around(place(c, x, middle), reach, |i, dx, dy| {
                    // 0 at the streak's faint tail, 1 at its head.
                    let along = dy / STREAK + 0.5;
                    let shape = cover(half - dx.abs(), px)
                        * smoothstep(0.0, 0.7, along)
                        * cover((1.0 - along) * STREAK, px)
                        * cover(middle + dy - sill, px)
                        * cover(sea - middle - dy, px);
                    lighten(&mut dots[i], RAIN, lit * shape);
                });
            }
            age += DROP_EVERY;
        }
    }
}

/// The water along the bottom edge: dark blue, with a soft light along its top.
fn draw_water(dots: &mut [[f64; 3]], c: &Canvas, t: f64) {
    if fill(round(t)) <= 0.0 {
        return;
    }
    let wide = c.w as usize;
    for x in 0..c.w {
        let deep = level(c.uv(x, 0).0, t);
        if deep <= 0.0 {
            continue;
        }
        let top = 1.0 - deep;
        let there = smoothstep(0.0, 0.01, deep);
        let first = ((top * f64::from(c.h)).floor() as u32).saturating_sub(1);
        for y in first..c.h {
            let under = (c.uv(x, y).1 - top) * c.ay;
            let lip = (-(under / 0.014).powi(2)).exp();
            let water = [
                WATER[0] + LIP[0] * lip,
                WATER[1] + LIP[1] * lip,
                WATER[2] + LIP[2] * lip,
            ];
            let dot = &mut dots[y as usize * wide + x as usize];
            lay(dot, water, there * cover(under, c.px));
        }
    }
}

/// The paper boat. It rocks on the water, and goes with it to the corner where it drains.
fn draw_boat(dots: &mut [[f64; 3]], c: &Canvas, t: f64, full: f64) {
    let r = round(t);
    let there = smoothstep(22.0, 34.0, r) - smoothstep(134.0, 144.0, r);
    if there <= 0.0 {
        return;
    }
    let rocks = 0.3 + 0.06 * (TAU * t / 90.0).sin();
    let u = rocks + (0.86 - rocks) * smoothstep(112.0, 142.0, r);
    let half = 0.11 * full;
    let px = c.px / half;
    let at = (u, 1.0 - level(u, t));
    let reach = (half + c.px, 1.15 * half + c.px);
    c.around(at, reach, |i, dx, dy| {
        // In half boat lengths from the waterline.
        let (q, p) = (dx.abs() / half, dy / half);
        let hull = (1.0 - 0.8 * (p + 0.35) - q).min(p + 0.35).min(0.15 - p);
        // Its foot is behind the hull, so there is no gap between them.
        let sail = (0.65 * (p + 1.1) - q).min(-0.2 - p);
        lay(&mut dots[i], SAIL, there * cover(sail, px));
        lay(&mut dots[i], HULL, there * cover(hull, px));
    });
}

/// How much of a pixel the cloud's eyes and mouth cover, at `(x, y)` in cloud widths: a frown on
/// a bad day (`feels` -1), a smile when it is pleased (1).
fn face(x: f64, y: f64, feels: f64, px: f64) -> f64 {
    if x.abs() > 0.13 || !(-0.03..0.14).contains(&y) {
        return 0.0;
    }
    let eye = cover(
        0.017_f64.max(0.9 * px) - (x.abs() - 0.085).hypot(y - 0.02),
        px,
    );
    let along = x / 0.05;
    let line = 0.09 - 0.022 * feels * (along * along - 0.5);
    let slope = 0.88 * feels * along;
    let off = (y - line).abs() / slope.hypot(1.0);
    let mouth = cover(0.011_f64.max(0.7 * px) - off, px) * cover(0.055 - x.abs(), px);
    eye.max(mouth)
}

/// The cloud itself, over everything else: puffs lit from above, grey while it rains and pale
/// when the sun is out, with the lightning `glow` inside it.
fn draw_cloud(dots: &mut [[f64; 3]], c: &Canvas, t: f64, cloud: Cloud, glow: f64) {
    let r = round(t);
    let wide = cloud.wide;
    let px = c.px / wide;
    let soft = 0.045_f64.max(1.5 * px);
    let pale = 0.72 - 0.26 * storm(r);
    let feels = mood(r);
    // Too small to be a face, it has none.
    let seen = 0.65 * smoothstep(22.0, 36.0, 1.0 / px);
    let mut puffs = PUFFS;
    for (k, puff) in puffs.iter_mut().enumerate() {
        puff.2 *= 1.0 + 0.04 * (TAU * t / 30.0 + 1.7 * k as f64).sin();
    }
    let reach = (0.52 * wide, 0.34 * wide);
    c.around(place(c, cloud.x, cloud.y), reach, |i, dx, dy| {
        let (x, y) = (dx / wide, dy / wide);
        // How far inside the nearest puff, and how far down it: -1 its top, 1 its bottom.
        let (mut inside, mut down) = (f64::MIN, 0.0);
        for (px, py, r) in puffs {
            let d = r - (x - px).hypot(y - py);
            if d > inside {
                (inside, down) = (d, (y - py) / r);
            }
        }
        let there = smoothstep(0.0, soft, inside.min(BASE - y));
        if there <= 0.0 {
            return;
        }
        let dark = 1.0 - seen * face(x, y, feels, px);
        let body = (pale - 0.1 * down) * dark;
        let lit = glow * there * there * band(x.hypot(y - 0.02), 0.0, 0.2);
        let color = [
            0.93 * body + 0.9 * lit,
            0.97 * body + 0.95 * lit,
            body + lit,
        ];
        lay(&mut dots[i], color, there);
    });
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
#[path = "cloud_of_its_own_tests.rs"]
mod tests;
