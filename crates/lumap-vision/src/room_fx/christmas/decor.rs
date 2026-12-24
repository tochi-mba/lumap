//! What hangs on the tree and stands under it: glass baubles that show the lights round them,
//! the star, the presents; and the bulbs, icicles and berries of the whole room.

use super::canvas::{hash, plus, scaled, times, Canvas, Rgb};
use super::plan::{Icicle, P2};
use std::f32::consts::{FRAC_PI_4, TAU};

/// The light at the heart of a bulb, and that of a window in a bauble.
const HOT: Rgb = [1.0, 0.94, 0.80];

/// A light as a bauble sees it.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Shine {
    pub(super) at: [f32; 3],
    /// Its colour times how bright it is.
    pub(super) light: Rgb,
}

/// How many lights a bauble shows.
pub(super) const SHINES: usize = 5;

/// A bulb of colour `c`, `much` bright: hot in the middle, its colour round it, and a little
/// of it far out.
pub(super) fn bulb(on: &mut Canvas, at: P2, c: Rgb, much: f32, size: f32) {
    if much <= 0.004 {
        return;
    }
    let u = on.u;
    let r = 6.6 * u * size.sqrt();
    let per = 1.0 / (u * u * size * size).max(1e-6);
    on.each(at, r, r, |on, dx, dy, i| {
        let flat = dx * dx + dy * dy;
        let end = 1.0 - flat / (r * r);
        if end <= 0.0 {
            return;
        }
        let d = flat * per;
        let hot = much * 1.2 * on.fade(d / 1.25);
        let far = 1.0 + d / 10.0;
        let ring = much * (0.62 * on.fade(d / 7.0) + 0.17 * end / (far * far));
        on.add(i, plus(scaled(c, ring + 0.3 * hot), scaled(HOT, 0.7 * hot)));
    });
}

/// A glint: a small cross of light.
pub(super) fn glint(on: &mut Canvas, at: P2, c: Rgb, much: f32, r: f32) {
    let wide = 0.55 * on.u;
    let c = plus(scaled(c, 0.4), [0.6, 0.58, 0.52]);
    on.each(at, r, r, |on, dx, dy, i| {
        let (x, y) = ((dx.abs() / r).min(1.0), (dy.abs() / r).min(1.0));
        let across = on.fade((dy / wide).powi(2)) * (1.0 - x).powi(2);
        let down = on.fade((dx / wide).powi(2)) * (1.0 - y).powi(2);
        on.add(i, scaled(c, much * (across + down)));
    });
}

/// A glass ball of colour `c` and radius `r` at `at`: it shows `shines`, the light on the wall
/// behind it round its rim, and a window. `on_share` is how far the tree is lit.
pub(super) fn bauble(on: &mut Canvas, at: [f32; 3], r: f32, c: Rgb, shines: &[Shine], lit: f32) {
    let u = on.u;
    let wall = on.light_at(at[0], at[1]);
    let mut seen = [([0.0f32; 3], [0.0f32; 3]); SHINES];
    for (s, l) in seen.iter_mut().zip(shines) {
        let way = [
            l.at[0] - at[0],
            l.at[1] - at[1],
            (l.at[2] - at[2] + 8.0 * u).max(3.0 * u),
        ];
        let far = (way[0] * way[0] + way[1] * way[1] + way[2] * way[2]).sqrt();
        let much = 1.0 / (1.0 + (far / (26.0 * u)).powi(2));
        *s = (way.map(|v| v / far), scaled(l.light, much));
    }
    let seen = &seen[..shines.len().min(SHINES)];
    on.each([at[0], at[1]], r + 1.0, r + 1.0, |on, px, py, i| {
        let (dx, dy) = (px / r, py / r);
        let flat = dx * dx + dy * dy;
        let cover = ((1.0 - flat.sqrt()) * r + 0.5).clamp(0.0, 1.0);
        if cover <= 0.0 {
            return;
        }
        let nz = (1.0 - flat).max(0.0).sqrt();
        // What a mirror ball shows: the way each pixel looks back at the room.
        let back = [2.0 * nz * dx, 2.0 * nz * dy, 2.0 * nz * nz - 1.0];
        let mut o = scaled(c, 0.02 + 0.09 * nz * lit);
        for (way, light) in seen {
            let faces = (dx * way[0] + dy * way[1] + nz * way[2]).max(0.0);
            let shows = (back[0] * way[0] + back[1] * way[1] + back[2] * way[2]).max(0.0);
            let (wide, sharp) = (shows.powi(8) * 0.55, shows.powi(70) * 1.8);
            for k in 0..3 {
                let body = faces * 0.58 + wide;
                o[k] += light[k] * (c[k] * (body + 0.4 * sharp) + 0.6 * sharp);
            }
        }
        let rim = (1.0 - nz).powi(3) * (0.8 - 0.4 * dy) * 1.5;
        let window = on.fade((dx + 0.36).powi(2) / 0.02 + (dy + 0.42).powi(2) / 0.045) * 0.7;
        let below = on.fade((dx - 0.30).powi(2) / 0.05 + (dy - 0.55).powi(2) / 0.012) * 0.1;
        o = plus(o, scaled(times(c, wall), rim));
        o = plus(o, scaled(HOT, (window + below) * lit));
        on.over(i, cover, o);
    });
    let cap = [at[0], at[1] - r - 0.4 * u];
    on.each(cap, 1.2 * u, 0.9 * u, |on, dx, dy, i| {
        let round = 1.0 - (dx / (1.7 * u)).powi(2) - (dy / (1.5 * u)).powi(2);
        on.add(i, scaled([0.55, 0.38, 0.16], round.max(0.0) * lit));
    });
}

/// The star: five folded points of gold, with long thin rays that breathe at their own pace.
pub(super) fn star(on: &mut Canvas, at: P2, c: Rgb, much: f32, t: f64) {
    if much <= 0.003 {
        return;
    }
    let u = on.u;
    let (size, reach) = (15.0 * u, 72.0 * u);
    let rays: [([f32; 2], f32, f32); 8] = std::array::from_fn(|k| {
        let way = FRAC_PI_4 * k as f32;
        let long = [70.0, 27.0, 46.0, 27.0][k % 4];
        let pace = 0.5 + 0.13 * k as f64;
        let breath = (t * pace + k as f64 * 1.9).sin() as f32;
        let strong = if k % 2 == 0 { 0.56 } else { 0.29 };
        (
            [way.sin(), way.cos()],
            long * u * (0.86 + 0.14 * breath),
            strong,
        )
    });
    // Past the shorter rays only the two upright ones are left.
    let near = 47.0 * u;
    on.each(at, near, reach, |on, dx, dy, i| {
        if dy.abs() > near && dx.abs() > 5.0 * u {
            return;
        }
        let d = (dx * dx + dy * dy).sqrt();
        if d >= reach {
            return;
        }
        let far = 1.0 + (d / (15.0 * u)).powi(2);
        let mut v = 0.46 * on.fade((d / (13.0 * u)).powi(2));
        v += 0.20 * (1.0 - d / near).max(0.0) / (far * far);
        for ([s, c], long, strong) in rays {
            let (along, off) = (dx * s - dy * c, dx * c + dy * s);
            // Beside a ray there is none of it, and a pixel is beside most.
            if along <= 0.0 || along >= long || off.abs() > 4.0 * u {
                continue;
            }
            let q = 1.0 - along / long;
            let wide = (0.42 + 0.7 * q) * u;
            v += strong * on.fade((off / wide).powi(2)) * q * q;
        }
        on.add(i, scaled(c, v * much));
        if d < size + 1.0 {
            fold(on, i, [dx, dy], size, c, much);
        }
    });
}

/// One pixel of the star's body, `p` from its middle.
fn fold(on: &mut Canvas, i: usize, p: P2, size: f32, c: Rgb, much: f32) {
    let u = on.u;
    let part = TAU / 5.0;
    let d = p[0].hypot(p[1]);
    let way = p[0].atan2(-p[1]);
    let q = (way + part / 2.0).rem_euclid(part) - part / 2.0;
    let inner = 0.42 * size;
    let (ix, iy) = (inner * (part / 2.0).sin(), inner * (part / 2.0).cos());
    let (ax, ay) = (d * q.abs().sin(), d * q.cos());
    let past = (ax * (size - iy) + (ay - size) * ix) / (size - iy).hypot(ix);
    let cover = (0.5 - past).clamp(0.0, 1.0);
    if cover <= 0.0 {
        return;
    }
    // Each point is folded down its middle: one side takes the light, the other does not.
    let side = if q > 0.0 { 1.02 } else { 0.40 };
    let face = side * (0.84 + 0.16 * (way - 0.6).cos());
    let hot = 0.22 * on.fade((ax / (0.6 * u)).powi(2)) + 0.45 * on.fade((d / (2.6 * u)).powi(2));
    let k = much.min(1.3);
    let c = scaled(plus(scaled(c, face), scaled([1.0, 0.96, 0.86], hot)), k);
    on.over(i, cover * (much * 1.5).min(1.0), c);
}

/// A present: where it stands, how wide and high, its paper and its ribbon.
#[derive(Debug, Clone, Copy)]
pub(super) struct Present {
    pub(super) at: P2,
    pub(super) wide: f32,
    pub(super) high: f32,
    pub(super) paper: Rgb,
    pub(super) ribbon: Rgb,
}

/// Draws a present `hop` pixels off the floor, as bright as the tree beside it is lit.
pub(super) fn present(on: &mut Canvas, p: &Present, lit: f32, hop: f32) {
    let u = on.u;
    let (w, h) = (p.wide, p.high);
    let deep = h * 0.28;
    let light = on
        .light_at(p.at[0], p.at[1] - h * 0.7)
        .map(|v| (v * 1.9 + 0.07) * lit * 2.4);
    let middle = [p.at[0], p.at[1] - hop - h * 0.75];
    let inside = |v: f32, half: f32| (half - v.abs() + 0.5).clamp(0.0, 1.0);
    on.each(middle, w * 0.75, h * 0.9, |on, dx, dy, i| {
        let dy = dy - h * 0.25;
        let from_top = dy + h / 2.0;
        // The front, darker toward the floor and under the lid.
        let mut cover = inside(dx, w / 2.0) * inside(dy, h / 2.0);
        let mut bright = (0.62 - 0.5 * dy / h) * (0.92 - 0.35 * dx / w);
        if from_top < 1.6 * u {
            bright *= 0.55;
        }
        let mut ribbon = dx.abs() < w * 0.085;
        // The lid, seen a little from above.
        let slant = dx - 0.2 * from_top;
        let lid = inside(slant, w / 2.0)
            * (0.5 - from_top).clamp(0.0, 1.0)
            * (from_top + deep + 0.5).clamp(0.0, 1.0);
        if lid > cover {
            cover = lid;
            bright = 1.35;
            ribbon = slant.abs() < w * 0.085 || (from_top + deep / 2.0).abs() < deep * 0.17;
        }
        for side in [-1.0f32, 1.0] {
            let (x, y) = (dx - side * w * 0.15, from_top + deep * 0.5 + h * 0.12);
            let long = (x * 0.86 + side * y * 0.5) / (w * 0.17);
            let short = (y * 0.86 - side * x * 0.5) / (h * 0.13);
            let e = long.hypot(short);
            if e < 1.0 {
                cover = cover.max(((1.0 - e) * 4.0).min(1.0));
                ribbon = true;
                bright = 0.6 + 1.1 * e;
            }
        }
        if cover > 0.0 {
            let c = if ribbon { p.ribbon } else { p.paper };
            on.over(
                i,
                cover,
                scaled(times(c, light), bright).map(|v| v.min(1.0)),
            );
        }
    });
}

/// A bow of colour `c` with its knot at `at`, for a wreath of radius `size`: two loops and two
/// tails, lit by what falls on the wall there.
pub(super) fn bow(on: &mut Canvas, at: P2, size: f32, c: Rgb, own: f32) {
    let light = on.light_at(at[0], at[1]).map(|v| 0.10 * own + 2.4 * v);
    let c = times(c, light);
    let s = size * 0.42;
    on.each(at, 1.5 * s, 1.9 * s, |on, dx, dy, i| {
        let (x, y) = (dx.abs() / s, dy / s);
        // A loop leans up and out from the knot; its middle is in shade.
        let (lx, ly) = (x - 0.72, y + 0.16 + 0.28 * (x - 0.72));
        let loops = (lx / 0.66).hypot(ly / 0.40);
        let tail = ((x - 0.10 - 0.34 * y) / 0.19).abs();
        let knot = x.hypot(y) / 0.27;
        let edge = |e: f32| ((1.0 - e) * 0.3 * s + 0.5).clamp(0.0, 1.0);
        let (cover, bright) = if knot < 1.0 {
            (edge(knot), 1.25 - 0.5 * y)
        } else if loops < 1.1 {
            (edge(loops), 0.35 + 0.85 * loops * loops - 0.4 * ly)
        } else if y > 0.0 && y < 1.7 - 0.5 * tail {
            (edge(tail), 1.0 - 0.32 * y)
        } else {
            return;
        };
        on.over(i, cover, scaled(c, bright.max(0.0)));
    });
}

/// Three berries at `at`, lit by what falls on the wall there.
pub(super) fn berries(on: &mut Canvas, at: P2, c: Rgb, own: f32) {
    let u = on.u;
    let r = 1.8 * u;
    for (x, y) in [(-2.0, -1.0), (2.0, -1.0), (0.0, 1.2)] {
        let at = [at[0] + x * u, at[1] + y * u];
        let light = on.light_at(at[0], at[1]);
        on.each(at, r + 1.0, r + 1.0, |on, dx, dy, i| {
            let cover = (r - dx.hypot(dy) + 0.5).clamp(0.0, 1.0);
            if cover <= 0.0 {
                return;
            }
            let round = (0.95 - 0.35 * (dx + dy) / r).clamp(0.2, 1.3);
            let spot = (dx + 0.35 * r).powi(2) + (dy + 0.4 * r).powi(2);
            let wet = on.fade(spot / (0.12 * r * r));
            let c = std::array::from_fn(|k| {
                c[k] * round * (light[k] * 2.8 + 0.1 * own) + wet * (light[k] * 1.7 + 0.1 * own)
            });
            on.over(i, cover, c);
        });
    }
}

/// An icicle of colour `c`: clear, its edges bright, a light running down inside now and then
/// and a drop at its tip.
pub(super) fn icicle(on: &mut Canvas, ice: &Icicle, c: Rgb, own: f32, t: f64) {
    let u = on.u;
    let Icicle {
        at,
        long,
        wide,
        own: n,
    } = *ice;
    let light = on.light_at(at[0], at[1] + 2.0 * u);
    let run = (t * 0.33 + f64::from(n) * 5.0).rem_euclid(3.0 + 3.0 * f64::from(n)) as f32;
    let middle = [at[0], at[1] + long / 2.0];
    on.each(middle, wide + u, long / 2.0 + u, |on, dx, dy, i| {
        let v = (dy + long / 2.0) / long;
        if !(0.0..=1.02).contains(&v) {
            return;
        }
        let ripple = 1.0 + 0.1 * (v * 17.0 + n * 9.0).sin();
        let half = wide * (1.0 - v.min(1.0)).powf(0.75) * ripple + 0.28 * u;
        let cover = (half - dx.abs() + 0.5).clamp(0.0, 1.0);
        if cover <= 0.0 {
            return;
        }
        let q = dx / half.max(0.3);
        let edge = 0.5 * on.fade(((q + 0.35) / 0.35).powi(2)) + 0.18 * q.abs().powi(3);
        let b = (0.12 + edge) * (1.0 - 0.4 * v) + 0.6 * on.fade(((v - run) / 0.13).powi(2));
        let c = std::array::from_fn(|k| b * (c[k] * 0.62 * own + light[k] * 1.5));
        on.over(i, cover * 0.75, c);
    });
    let gleam = ((t * 0.8 + f64::from(n) * 40.0).sin() as f32)
        .max(0.0)
        .powi(20);
    let much = (0.10 + 0.6 * gleam) * own;
    let r = 1.8 * u;
    on.each([at[0], at[1] + long], r, r, |on, dx, dy, i| {
        let v = much * on.fade((dx * dx + dy * dy) / (u * u));
        on.add(i, scaled(c, v));
    });
}

/// A thin line of light from `a` to `b`, only where `shown` says.
pub(super) fn stroke(
    on: &mut Canvas,
    (a, b): (P2, P2),
    half: f32,
    c: Rgb,
    shown: &impl Fn(P2) -> bool,
) {
    let d = [b[0] - a[0], b[1] - a[1]];
    let long = (d[0] * d[0] + d[1] * d[1]).max(1e-6);
    let middle = [f32::midpoint(a[0], b[0]), f32::midpoint(a[1], b[1])];
    let (rx, ry) = (d[0].abs() / 2.0 + half + 1.0, d[1].abs() / 2.0 + half + 1.0);
    on.each(middle, rx, ry, |on, dx, dy, i| {
        let (x, y) = (dx + d[0] / 2.0, dy + d[1] / 2.0);
        let t = ((x * d[0] + y * d[1]) / long).clamp(0.0, 1.0);
        let off = (x - d[0] * t).hypot(y - d[1] * t);
        let v = (half - off + 0.5).clamp(0.0, 1.0);
        if v > 0.0 && shown([middle[0] + dx, middle[1] + dy]) {
            on.add(i, scaled(c, v));
        }
    });
}

/// A speck of light of radius `r`.
pub(super) fn speck(on: &mut Canvas, at: P2, r: f32, c: Rgb) {
    on.each(at, 2.0 * r, 2.0 * r, |on, dx, dy, i| {
        let v = on.fade((dx * dx + dy * dy) / (r * r));
        on.add(i, scaled(c, v));
    });
}

/// A number of its own for light `i` in `slot`, for what comes and goes at random.
pub(super) fn chance(i: u32, slot: f64) -> f32 {
    hash(i, (slot.rem_euclid(1_000_000.0)) as u32 + 50)
}
