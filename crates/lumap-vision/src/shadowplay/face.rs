//! A monster's face: eyes that look, lids that shut over them, and a mouth full of teeth that
//! opens, and the horns on its head. Which eyes, teeth and horns it has is its own.

use crate::paint::light;
use crate::room_fx::play_kit::{family, hump};
use crate::Rgba;
use lumap_core::geom::Vec2;

/// One face to draw. Places are in pixels.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Face {
    /// Its middle, how big a circle it fills, and how tall for how wide.
    pub(super) at: [f32; 2],
    pub(super) r: f32,
    pub(super) tall: f32,
    /// The top of the head: where the horns stand.
    pub(super) top: [f32; 2],
    pub(super) id: u64,
    /// How far it has appeared, about 0 to 1.
    pub(super) shown: f32,
    /// Where it looks, each way from -1 to 1.
    pub(super) gaze: [f32; 2],
    /// How far the mouth is open, how wide the eyes stare and how far they are shut, 0 to 1.
    pub(super) mouth: f32,
    pub(super) wide: f32,
    pub(super) shut: f32,
    pub(super) rgb: [f32; 3],
}

/// Paints each pixel of the box `half` round `c` that `shade` gives a colour and an opacity
/// for, given its place in units of `unit` pixels, as far as `cover` lets it.
fn paint(
    out: &mut Rgba,
    (c, half, unit): ([f32; 2], [f32; 2], f32),
    least: &impl Fn(u32, u32) -> f32,
    cover: &impl Fn(u32, u32) -> f32,
    shade: impl Fn(f32, f32) -> Option<([f32; 3], f32)>,
) {
    if !(c[0].is_finite() && c[1].is_finite() && unit > 0.0) {
        return;
    }
    let from = |v: f32| v.floor().max(0.0) as u32;
    let to = |v: f32, n: u32| (v.ceil().max(0.0) as u32).min(n);
    for y in from(c[1] - half[1])..to(c[1] + half[1], out.height) {
        for x in from(c[0] - half[0])..to(c[0] + half[0], out.width) {
            let (u, v) = (
                (x as f32 + 0.5 - c[0]) / unit,
                (y as f32 + 0.5 - c[1]) / unit,
            );
            let Some((rgb, a)) = shade(u, v) else {
                continue;
            };
            let rgb = super::lifted(rgb, least(x, y));
            let a = a.clamp(0.0, 1.0) * cover(x, y);
            if a <= 0.0 {
                continue;
            }
            let i = (y as usize * out.width as usize + x as usize) * 4;
            for (dst, src) in out.data[i..i + 4]
                .iter_mut()
                .zip([rgb[0], rgb[1], rgb[2], 1.0])
            {
                *dst =
                    ((src.clamp(0.0, 1.0) * a * 255.0) + f32::from(*dst) * (1.0 - a) + 0.5) as u8;
            }
        }
    }
}

/// The eyes of face `id`: where each is and how big, in units of the face.
fn eyes(id: u64) -> &'static [([f32; 2], f32)] {
    match id % 4 {
        0 => &[([0.0, -0.3], 0.45)],
        1 => &[([-0.36, -0.28], 0.33), ([0.36, -0.28], 0.33)],
        2 => &[
            ([-0.5, -0.2], 0.25),
            ([0.0, -0.42], 0.3),
            ([0.5, -0.2], 0.25),
        ],
        _ => &[([-0.3, -0.26], 0.4), ([0.42, -0.34], 0.25)],
    }
}

/// Draws `f` where `cover` lets it, `alpha` as opaque as it gets; nothing in it reads darker
/// than `least`.
pub(super) fn draw(
    out: &mut Rgba,
    f: &Face,
    alpha: f32,
    least: &impl Fn(u32, u32) -> f32,
    cover: impl Fn(u32, u32) -> f32,
) {
    let alpha = alpha * (f.shown * 2.0).clamp(0.0, 1.0);
    let r = f.r * f.shown.max(0.0);
    if alpha <= 0.0 || r < 1.0 {
        return;
    }
    mouth(out, f, r, alpha, least, &cover);
    for (at, size) in eyes(f.id) {
        let size = size * (1.0 + 0.14 * f.wide);
        let c = [f.at[0] + at[0] * r, f.at[1] + at[1] * r * f.tall];
        eye(out, f, (c, size * r), alpha, least, &cover);
    }
}

fn eye(
    out: &mut Rgba,
    f: &Face,
    (c, r): ([f32; 2], f32),
    alpha: f32,
    least: &impl Fn(u32, u32) -> f32,
    cover: &impl Fn(u32, u32) -> f32,
) {
    let soft = 1.0 / r;
    let iris = family(f.rgb, 0.6);
    let deep = iris.map(|c| c * 0.4);
    let pupil = [0.05, 0.0, 0.1];
    let lid = super::lifted(family(f.rgb, -0.4).map(|c| c * 0.62), 0.2);
    let look = [f.gaze[0] * 0.4, f.gaze[1] * 0.36];
    // A stare makes the pupils small.
    let hole = 0.3 - 0.12 * f.wide;
    let line = -1.05 + 2.1 * f.shut;
    paint(out, (c, [r + 1.5; 2], r), least, cover, |u, v| {
        let d = u.hypot(v);
        let on = ((1.0 - d) / soft + 0.5).clamp(0.0, 1.0);
        if on <= 0.0 {
            return None;
        }
        // The lid comes down, round as the eye is.
        let under = v - (line + 0.22 * (1.0 - u * u));
        if under < 0.0 && f.shut > 0.02 {
            let crease = 1.0 + 0.5 * hump(under / 0.12);
            return Some((lid.map(|c| c * crease), alpha * on));
        }
        let ball = 1.0 - 0.3 * d * d * d;
        let mut rgb = super::cap_white_tint([ball, ball, ball * 0.97], super::MONSTER_EYE_MAX);
        let (x, y) = (u - look[0], v - look[1]);
        let e = x.hypot(y);
        let step = |edge: f32| ((edge - e) / soft + 0.5).clamp(0.0, 1.0);
        let within = step(0.55);
        if within > 0.0 {
            let ray = 0.8 + 0.2 * (y.atan2(x) * 11.0).sin();
            let k = ((e - 0.2) / 0.35).clamp(0.0, 1.0);
            let ring: [f32; 3] =
                std::array::from_fn(|c| (iris[c] + (deep[c] - iris[c]) * k * k) * ray.max(k));
            let hole = step(hole);
            let ring: [f32; 3] = std::array::from_fn(|c| ring[c] + (pupil[c] - ring[c]) * hole);
            rgb = std::array::from_fn(|c| rgb[c] + (ring[c] - rgb[c]) * within);
        }
        // A window in it.
        let shine = hump((x + 0.2).hypot(y + 0.22) / 0.19).min(0.5) * 2.0;
        let shine = shine.max(0.7 * hump((x - 0.17).hypot(y - 0.18) / 0.12));
        Some((
            super::cap_white_tint(rgb.map(|c| c + (1.0 - c) * shine), super::MONSTER_EYE_MAX),
            alpha * on,
        ))
    });
}

/// How far down a tooth reaches at `x`, 0 to 1, with `n` of them across.
fn tooth(x: f32, n: f32) -> f32 {
    1.0 - ((x * n * 0.5).rem_euclid(1.0) - 0.5).abs() * 2.0
}

fn mouth(
    out: &mut Rgba,
    f: &Face,
    r: f32,
    alpha: f32,
    least: &impl Fn(u32, u32) -> f32,
    cover: &impl Fn(u32, u32) -> f32,
) {
    let open = f.mouth.clamp(0.0, 1.0);
    // Half its width in units of the face: narrower the more it is open, as mouths are.
    let half = 0.62 - 0.1 * open;
    let w = half * r;
    let deep = 0.26 + 0.95 * open;
    let c = [f.at[0], f.at[1] + (0.36 - 0.08 * open) * r * f.tall];
    let teeth = [5.0, 7.0, 4.0, 6.0][(f.id / 2 % 4) as usize];
    let bite = 0.24 + 0.1 * open;
    let throat = [0.42, 0.0, 0.16];
    let tongue = [1.0, 0.3, 0.42];
    let lip = family(f.rgb, -0.2);
    let soft = 1.0 / w.max(1.0);
    paint(
        out,
        (c, [w + 2.5, w * 1.6 + 2.0], w),
        least,
        cover,
        |u, v| {
            let k = 1.0 - u * u;
            if k <= -0.08 {
                return None;
            }
            // The corners are up: it is pleased with itself.
            let up = -0.24 * u * u * (1.0 - 0.5 * open);
            let low = up + deep * k.max(0.0).sqrt();
            let inside = ((v - up).min(low - v) / soft + 0.5).clamp(0.0, 1.0);
            let round = (0.07 - (v - up).min(low - v).abs()) / soft + 0.5;
            if inside <= 0.0 {
                let on = round.clamp(0.0, 1.0);
                return (on > 0.0 && k > -0.04).then_some((lip, alpha * on));
            }
            let mut rgb = throat;
            // The tongue lies at the bottom.
            let lick = hump((u - 0.1) / 0.62) * 0.55 * deep;
            let t = ((v - (low - lick)) / soft + 0.5).clamp(0.0, 1.0);
            rgb = std::array::from_fn(|c| rgb[c] + (tongue[c] - rgb[c]) * t);
            let long = bite * tooth(u + 1.0 / teeth, teeth) * k.max(0.0).sqrt();
            let short = 0.7 * bite * tooth(u, teeth) * k.max(0.0).sqrt() * open.sqrt();
            let bit = ((up + long - v).max(v - (low - short)) / soft + 0.5).clamp(0.0, 1.0);
            let white = 0.93 - 0.12 * u * u;
            let tooth_rgb = super::cap_white_tint([white, white, white], super::MONSTER_EYE_MAX);
            rgb = std::array::from_fn(|c| rgb[c] + (tooth_rgb[c] - rgb[c]) * bit);
            Some((rgb, alpha * inside))
        },
    );
}

/// The pieces a horn is drawn in.
const PARTS: u8 = 7;

/// The horns, feelers or tufts on the head of `f`, light on the wall over the shadow.
pub(super) fn horns(out: &mut Rgba, f: &Face, alpha: f32, least: &impl Fn(u32, u32) -> f32) {
    let grown = f.shown.clamp(0.0, 1.2);
    let r = f.r.max(1.0) * grown;
    if alpha <= 0.0 || r < 3.0 {
        return;
    }
    let base = family(f.rgb, 0.25);
    let tip = family(f.rgb, 0.9);
    let perk = 1.0 + 0.25 * f.wide;
    let kind = f.id % 3;
    // Feelers have a light at their end; horns are thick and bent.
    let (wide, long, bend, thick) = match kind {
        0 => (0.42, 0.62, -0.5, 0.15),
        1 => (0.26, 0.85, 0.35, 0.045),
        _ => (0.5, 0.42, 0.55, 0.17),
    };
    for side in [-1.0f32, 1.0] {
        let root = [f.top[0] + side * wide * r, f.top[1] + 0.16 * r];
        let at = |s: f32| {
            let out = side * (0.22 * s + bend * s * s) * r;
            Vec2::new(
                f64::from(root[0] + out),
                f64::from(root[1] - long * r * perk * s),
            )
        };
        let (p0, p1, p2) = (at(0.0), at(0.5), at(1.0));
        let pad = (thick * r).max(0.3 * r) + 2.5;
        let x0 = (p0.x.min(p1.x).min(p2.x) as f32 - pad).floor().max(0.0) as u32;
        let x1 = ((p0.x.max(p1.x).max(p2.x) as f32 + pad).ceil().max(0.0) as u32).min(out.width);
        let y0 = (p0.y.min(p1.y).min(p2.y) as f32 - pad).floor().max(0.0) as u32;
        let y1 = ((p0.y.max(p1.y).max(p2.y) as f32 + pad).ceil().max(0.0) as u32).min(out.height);
        let mut floor = 0.0f32;
        for y in y0..y1 {
            for x in x0..x1 {
                floor = floor.max(least(x, y));
            }
        }
        for k in 0..PARTS {
            let (s0, s1) = (
                f32::from(k) / f32::from(PARTS),
                f32::from(k + 1) / f32::from(PARTS),
            );
            let slim = |s: f32| {
                let t = if kind == 1 { 1.0 } else { 1.0 - 0.85 * s };
                f64::from(thick * r * t).max(0.8)
            };
            let reach = slim(s0) + 0.8;
            light::segment(out, at(s0), at(s1), reach, k + 1 == PARTS, |d, u| {
                let s = s0 + (s1 - s0) * u as f32;
                let half = slim(s);
                let on = light::disc(d, half);
                // Rings round a horn, and light along its middle.
                let ridge = 0.8 + 0.2 * (s * 26.0).sin();
                let rgb = std::array::from_fn(|c| (base[c] + (tip[c] - base[c]) * s) * ridge);
                let rgb = super::lifted(rgb, floor);
                let cap = super::MONSTER_EYE_MAX.max(floor);
                let shine = 0.35 * hump((d / half) as f32);
                let lit_rgb = super::cap_white_tint(
                    rgb.map(|c| c + (super::MONSTER_EYE_MAX - c).max(0.0) * shine),
                    cap,
                );
                light::tint(lit_rgb, alpha * on, 0.0)
            });
        }
        if kind == 1 {
            let ball = f64::from(0.13 * r).max(1.5);
            let cap = super::MONSTER_EYE_MAX.max(floor);
            let tip = super::cap_white_tint(super::lifted(tip, floor), cap);
            light::radial(out, at(1.0), ball * 2.2, |d, _| {
                let halo = 0.5 * light::glow(d, ball * 1.1);
                let on = light::disc(d, ball);
                let shine = 0.6 * hump((d / ball) as f32);
                let lit_rgb = super::cap_white_tint(
                    tip.map(|c| c + (super::MONSTER_EYE_MAX - c).max(0.0) * shine),
                    cap,
                );
                light::tint(lit_rgb, alpha * on.max(halo), 0.0)
            });
        }
    }
}
