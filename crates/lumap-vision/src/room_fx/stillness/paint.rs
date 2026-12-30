//! Colours for the flowers of Hold still, and laying one of their pictures into a frame.

use super::blossom::{smooth, Picture, FILLS, MOST_LIGHT};
use crate::image::Rgba;
use crate::paint::light;

/// The colours a petal runs through, each channel 0 to 1.
#[derive(Debug, Clone, Copy)]
pub(super) struct Colours {
    /// In plain light, in the shade, and at its pale foot and rim.
    pub mid: [f32; 3],
    pub deep: [f32; 3],
    pub pale: [f32; 3],
    pub heart: [f32; 3],
}

/// A leaf.
pub(super) const LEAF: Colours = Colours {
    mid: [0.20, 0.60, 0.34],
    deep: [0.0, 0.20, 0.15],
    pale: [0.70, 1.0, 0.60],
    heart: [1.0; 3],
};

/// How many colours one plant's flowers come in.
pub(super) const SHADES: usize = 6;
/// Each of them, off the plant's own colour: turns of hue, times its saturation, its value.
const OFF: [[f32; 3]; SHADES] = [
    [0.0, 1.0, 1.0],
    [-0.04, 1.4, 1.0],
    [0.06, 1.15, 1.0],
    [-0.17, 0.9, 1.0],
    [0.02, 0.30, 1.0],
    [-0.08, 1.8, 0.95],
];

/// The hue in turns and the saturation of `rgb`.
fn hue([r, g, b]: [f32; 3]) -> (f32, f32) {
    let (most, least) = (r.max(g).max(b), r.min(g).min(b));
    let span = most - least;
    if !(span > 0.0 && most > 0.0) {
        return (0.0, 0.0);
    }
    let h = if r >= most {
        ((g - b) / span).rem_euclid(6.0)
    } else if g >= most {
        (b - r) / span + 2.0
    } else {
        (r - g) / span + 4.0
    };
    (h / 6.0, span / most)
}

/// The colours of the `shade`th flower of a plant whose own colour is `rgb`, turned `turn` of
/// the way round the wheel, with its shades `spread` as far apart (1 a garden, less for a
/// controller, whose flowers are to be known by their colour). `paler` lifts it toward white
/// for a dark wall. A white tint gives white flowers with a blush.
pub(super) fn colours(rgb: [f32; 3], turn: f32, shade: usize, spread: f32, paler: f32) -> Colours {
    let (h, s) = hue(rgb);
    let (h, s) = if s < 0.12 {
        (0.94, 0.16)
    } else {
        (h, s.max(0.35))
    };
    let [dh, ds, v] = OFF[shade % SHADES];
    let (h, s) = (h + turn + dh * spread, (s * ds).min(0.92));
    let paint = |h: f32, s: f32, v: f32| light::hsv(f64::from(h), s.clamp(0.0, 1.0), v);
    Colours {
        mid: paint(h, s * (1.0 - paler), v),
        // Never grey: the shade of a pale petal is a deep blush.
        deep: paint(h - 0.02, 0.5 + 0.5 * s, 0.7 * v),
        pale: paint(h + 0.03, s * 0.2, 1.0),
        heart: [1.0, 0.74, 0.24],
    }
}

/// The premultiplied light of a point of a picture: `light`, `pale` and `heart` where `cover`
/// of it is petal.
fn shade([lit, pale, heart, cover]: [f32; 4], c: &Colours) -> [f32; 3] {
    let k = (lit * MOST_LIGHT / cover * 1.2).min(1.35);
    let pale = (pale / cover).min(1.0) * 0.75;
    let heart = heart * MOST_LIGHT / cover;
    let t = (k * 1.25).min(1.0);
    let hot = ((k - 0.85) * 0.7).clamp(0.0, 0.5);
    std::array::from_fn(|i| {
        let v = (c.deep[i] * (1.0 - t) * 1.4 + c.mid[i] * t) * k;
        let v = v * (1.0 - pale) + c.pale[i] * k * pale;
        let v = v + (1.0 - v) * hot + c.heart[i] * heart;
        v.clamp(0.0, 1.0) * cover
    })
}

/// How a picture is laid.
#[derive(Debug, Clone, Copy)]
pub(super) struct Laid {
    pub at: [f32; 2],
    /// Its radius in pixels, and how far it is turned.
    pub radius: f32,
    pub turn: f32,
    /// How bright, 1 as painted.
    pub gain: f32,
    /// How dark the shade it throws on the light under it is, 0 none.
    pub shadow: f32,
    /// How flat it lies, 1 upright.
    pub flat: f32,
    /// How solid it is, 0 to 1.
    pub solid: f32,
}

/// Lays `picture` in `colours` over the premultiplied frame `out`. It covers what is under it
/// and throws a soft shade on the light round it; where nothing is lit it adds nothing.
pub(super) fn lay(out: &mut Rgba, picture: Picture<'_>, how: &Laid, colours: &Colours) {
    let (w, h, n) = (out.width as usize, out.height as usize, picture.side);
    let r = how.radius;
    let sane = [
        how.at[0], how.at[1], r, how.turn, how.gain, how.flat, how.solid,
    ];
    if !sane.iter().all(|v| v.is_finite()) || r <= 0.0 || how.flat <= 0.0 {
        return;
    }
    let reach = r * if how.shadow > 0.0 { 1.18 } else { 1.04 };
    let petal_reach = r * 1.12;
    let span = |c: f32, size: usize| {
        let from = (c - reach).floor().max(0.0) as usize;
        from..((c + reach).ceil().max(0.0) as usize).min(size)
    };
    let scale = n as f32 / (2.0 * r / FILLS);
    let (sin, cos) = how.turn.sin_cos();
    let (sin, cos) = (sin * scale, cos * scale);
    let middle = n as f32 / 2.0 - 0.5;
    let last = (n - 1) as f32;
    for py in span(how.at[1], h) {
        let y = py as f32 + 0.5 - how.at[1];
        for px in span(how.at[0], w) {
            let x = px as f32 + 0.5 - how.at[0];
            let d2 = x * x + y * y;
            if d2 > reach * reach {
                continue;
            }
            let u = x * cos + y * sin + middle;
            let v = (y * cos - x * sin) / how.flat + middle;
            let point = if d2 <= petal_reach * petal_reach
                && u >= 0.0
                && v >= 0.0
                && u < last
                && v < last
            {
                between(picture, u, v).map(|c| c * how.solid)
            } else {
                [0.0; 4]
            };
            let cover = point[3];
            let o = (py * w + px) * 4;
            let Some(to) = out.data.get_mut(o..o + 4) else {
                return;
            };
            let under = to[3] > 0;
            if cover < 0.004 && !(under && how.shadow > 0.0) {
                continue;
            }
            let mut keep = 1.0 - cover;
            if under && how.shadow > 0.0 && cover < 0.97 {
                let y = y - r * 0.1;
                let d = (x * x + y * y).sqrt() / r;
                keep *= 1.0 - how.shadow * (1.0 - smooth(0.72, 1.16, d));
            }
            let lit = if cover < 0.004 {
                [0.0; 3]
            } else {
                shade(point, colours)
            };
            for (c, l) in to.iter_mut().zip(lit) {
                *c = (f32::from(*c) * keep + l * how.gain * 255.0 + 0.5) as u8;
            }
            to[3] = (f32::from(to[3]) * (1.0 - cover) + cover * 255.0 + 0.5) as u8;
        }
    }
    // Brighter than full is full, and no channel goes over the cover: `as u8` saturates, and
    // what is over the cover is cut when the frame is finished.
}

/// The point of `picture` at `(u, v)`, between the four round it, each channel 0 to 1.
fn between(picture: Picture<'_>, u: f32, v: f32) -> [f32; 4] {
    let (x, y) = (u as usize, v as usize);
    let (a, b) = (u - x as f32, v - y as f32);
    let i = y * picture.side + x;
    let share = [(1.0 - a) * (1.0 - b), a * (1.0 - b), (1.0 - a) * b, a * b];
    let four = [i, i + 1, i + picture.side, i + picture.side + 1];
    let mut out = [0.0f32; 4];
    for (i, share) in four.into_iter().zip(share) {
        for (o, v) in out.iter_mut().zip(picture.points[i]) {
            *o += f32::from(v) * share / 255.0;
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::super::blossom::Blossoms;
    use super::*;

    #[test]
    fn a_flower_takes_the_colour_asked_for_and_stays_inside_its_circle() {
        let at = [40.0, 40.0];
        let picture = Blossoms::get().flower(1, 1.0, 0, 48.0).0;
        let how = Laid {
            at,
            radius: 24.0,
            turn: 0.3,
            gain: 1.0,
            shadow: 0.5,
            flat: 1.0,
            solid: 1.0,
        };
        for (rgb, most) in [
            ([1.0, 0.1, 0.1], 0),
            ([0.1, 1.0, 0.1], 1),
            ([0.1, 0.2, 1.0], 2),
        ] {
            let mut out = Rgba::new(80, 80);
            lay(&mut out, picture, &how, &colours(rgb, 0.0, 0, 0.3, 0.0));
            let mut sum = [0u64; 3];
            for (i, px) in out.data.chunks_exact(4).enumerate() {
                let d = ((i % 80) as f32 + 0.5 - at[0]).hypot((i / 80) as f32 + 0.5 - at[1]);
                assert!(d < 27.0 || px == [0; 4], "{d}: {px:?}");
                for (s, c) in sum.iter_mut().zip(px) {
                    *s += u64::from(*c);
                }
            }
            assert!(sum[most] > 100_000, "{rgb:?}: {sum:?}");
            assert!(
                (0..3).all(|c| c == most || sum[c] * 5 < sum[most] * 4),
                "{sum:?}"
            );
        }
        // No size, no place: nothing.
        let mut out = Rgba::new(80, 80);
        for how in [
            Laid { radius: 0.0, ..how },
            Laid {
                at: [f32::NAN; 2],
                ..how
            },
        ] {
            lay(&mut out, picture, &how, &LEAF);
        }
        assert!(out.data.iter().all(|v| *v == 0));
    }

    #[test]
    fn a_hue_comes_back_as_it_went_in_and_white_is_pale() {
        for h in [0.0, 0.2, 0.45, 0.7, 0.95] {
            let (back, s) = hue(light::hsv(f64::from(h), 0.6, 0.8));
            assert!(
                (back - h).abs() < 0.01 && (s - 0.6).abs() < 0.01,
                "{h}: {back}"
            );
        }
        let white = colours([1.0; 3], 0.0, 0, 1.0, 0.0);
        assert!(white.mid.iter().all(|c| *c > 0.8), "{white:?}");
    }
}
