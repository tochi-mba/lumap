//! Flame organ: a row of flames standing on the surface's bottom edge, blue at the root and
//! yellow at the tip. Each is a small blue pilot light until it is told to stand up. Every one
//! is a pure function of the time and how far up it is asked to burn, on a canvas of any shape,
//! and lights only itself and a faint glow on the wall round it: the rest is true black.
//!
//! It does not answer the music yet. How loud a sound is can fall to nothing and come back many
//! times a second, and a flame drawn from this moment's loudness alone would flash with it. The
//! source has to keep loudness that rises and falls slowly first; [`flames`] already draws what
//! it is told (see `todo/look-flame-organ.md`). Until then each flame licks up by itself now
//! and then ([`lick`]).

use super::super::canvas::{smoothstep, Canvas};
use super::super::hash;
use crate::{AudioPulse, Frame};
use std::f64::consts::TAU;

/// The most flames in a row, and how many a tall surface gets, which is also the fewest.
const MOST: f64 = 16.0;
const FEWEST: f64 = 5.0;

/// One flame of the row at one moment, in the square measure.
#[derive(Clone, Copy)]
struct Flame {
    /// Where it stands, across from the middle of the picture.
    x: f64,
    /// How tall it is.
    tall: f64,
    /// Half its width where it is widest.
    wide: f64,
    /// How far its tip leans, and how far the wave that climbs it carries it sideways.
    lean: f64,
    curl: f64,
    /// How far through its sway it is, in radians.
    sway: f64,
    /// How far up from its pilot light it burns, 0 to 1.
    grown: f64,
}

/// Renders the row with every flame licking up by itself now and then. The music changes
/// nothing yet: see the top of this file.
pub(super) fn draw(t: f64, c: Canvas, color: [f32; 4], _pulse: AudioPulse) -> Frame {
    let up: Vec<f64> = (0..how_many(&c)).map(|k| lick(k, t)).collect();
    flames(t, c, color, &up)
}

/// How many flames suit the canvas: sixteen along a shelf, fewer on a square so that each keeps
/// the shape of a flame, five big ones on a tall surface.
fn how_many(c: &Canvas) -> usize {
    if c.ay > 1.2 {
        return FEWEST as usize;
    }
    (c.ax * 8.0).round().clamp(FEWEST, MOST) as usize
}

/// How far up flame `k` burns at time `t` when nothing tells it to: nothing for most of its
/// turn, then a lick to a height of its own. It takes five seconds up and five down and is a
/// pilot light again at both ends of its turn, so nothing jumps from one to the next. At speed
/// 10, the fastest there is, that is half a second up, and never twice in a second.
fn lick(k: usize, t: f64) -> f64 {
    let k = k as i64;
    let span = 14.0 + 6.0 * hash(k, 61, 1);
    let turn = t / span + hash(k, 67, 2);
    let nth = turn.floor();
    let into = (turn - nth) * span;
    let height = 0.4 + 0.6 * hash(k, 71, nth as i64);
    smoothstep(0.0, 5.0, into) * smoothstep(10.0, 5.0, into) * height
}

/// Flame `k` of `n` at time `t`, burning `up` (0 its pilot light, 1 as tall as it goes).
///
/// Everything about it that moves by itself turns with one slow sway of its own, 0.3 to 0.4
/// radians a second, so a place on its edge brightens at most twice in a sway. That is what
/// keeps it from flashing: at speed 10, the fastest there is, a sway still takes more than a
/// second and a half. Make it no faster and no wider without counting again (the last test).
fn flame(k: usize, n: usize, t: f64, up: f64, c: &Canvas) -> Flame {
    let cell = c.ax / n as f64;
    let id = k as i64;
    let sway = TAU * hash(id, 73, 3) + t * (0.3 + 0.1 * hash(id, 79, 4));
    let grown = up.clamp(0.0, 1.0);
    let pilot = (0.7 * cell).min(0.3 * c.ay);
    let most = (7.0 * cell).min(0.9 * c.ay);
    let stir = cell * (0.3 + 0.7 * grown);
    Flame {
        x: (k as f64 + 0.5) * cell - 0.5 * c.ax,
        tall: pilot + (most - pilot) * grown * (0.94 + 0.06 * sway.sin()),
        wide: cell * (0.24 + 0.12 * grown),
        lean: 0.12 * stir * sway.sin(),
        curl: 0.04 * stir,
        sway,
        grown,
    }
}

impl Flame {
    /// How much its glow lights the wall `px` across and `high` above the bottom edge. It is
    /// gone one `cell` to either side.
    fn glow(&self, px: f64, high: f64, cell: f64) -> f64 {
        let across = (px - self.x) / cell;
        let along = (high - 0.4 * self.tall) / (0.75 * self.tall);
        let near = (1.0 - across * across - along * along).max(0.0);
        0.16 * self.grown * near.powi(3)
    }

    /// How much of the point `px` across and `high` above the bottom edge it covers, and its
    /// colour there. It is widest a third of the way up and drawn to a point at its tip. The
    /// blue is lost where the yellow is bright, so no part of it is ever white.
    fn body(&self, px: f64, high: f64, cell: f64) -> (f64, [f64; 3]) {
        let up = high / self.tall;
        if !(0.0..1.0).contains(&up) {
            return (0.0, [0.0; 3]);
        }
        // 0.4237 is how wide the curve is at its widest.
        let half = self.wide * up.powf(0.45) * (1.0 - up).powf(0.9) / 0.4237;
        let middle =
            self.x + self.lean * up * up + self.curl * up * (self.sway + 1.0 - 4.0 * up).sin();
        let off = (px - middle) / half.max(1e-6);
        let deep = (1.0 - off * off).max(0.0);
        // A pilot light is blue all over; a flame that stands up turns yellow above its root.
        let gold = smoothstep(0.35 * cell, 1.05 * cell, high) * (5.0 * self.grown).min(1.0);
        let mix = |blue: f64, yellow: f64| blue + (yellow - blue) * gold;
        let rgb = [
            mix(0.05, 0.95),
            mix(0.10 + 0.25 * deep, 0.25 + 0.5 * deep),
            mix(0.90, 0.04 + 0.14 * deep),
        ];
        (smoothstep(0.0, 1.0, 1.6 * deep), rgb)
    }
}

/// Draws a row of one flame for each part of `up`, left to right: how far up each burns, 0 its
/// pilot light and 1 as tall as it goes. A flame never leaves its own share of the width, so a
/// pixel asks one flame for its body and the two beside it for their glow only.
fn flames(t: f64, c: Canvas, color: [f32; 4], up: &[f64]) -> Frame {
    let n = up.len().max(1);
    let cell = c.ax / n as f64;
    let row: Vec<Flame> = up
        .iter()
        .enumerate()
        .map(|(k, &up)| flame(k, n, t, up, &c))
        .collect();
    c.paint(color, move |x, y| {
        let (u, v) = c.uv(x, y);
        let (px, _) = c.sq(u, v);
        let high = (1.0 - v) * c.ay;
        let own = ((u * n as f64) as usize).min(n - 1);
        // The glow ends softly at the two sides of the picture, not at a hard edge.
        let side = smoothstep(0.0, 0.3 * cell, u.min(1.0 - u) * c.ax);
        let glow: f64 = row
            .iter()
            .skip(own.saturating_sub(1))
            .take(3)
            .map(|f| f.glow(px, high, cell))
            .sum::<f64>()
            * side;
        let (lit, rgb) = row
            .get(own)
            .map_or((0.0, [0.0; 3]), |f| f.body(px, high, cell));
        let part = |wall: f64, flame: f64| wall * glow * (1.0 - lit) + flame * lit;
        [part(1.0, rgb[0]), part(0.62, rgb[1]), part(0.22, rgb[2])]
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::super::super::{render_live, render_sized, GeneratorSource};
    use super::*;
    use crate::FrameSource;
    use lumap_core::project::GeneratorKind;

    const WHITE: [f32; 4] = [1.0; 4];
    const KIND: GeneratorKind = GeneratorKind::FlameOrgan;
    /// A long shelf, a wall, a square, a door and a small picture.
    const SHAPES: [(u32, u32); 5] = [(384, 96), (341, 192), (256, 256), (120, 213), (96, 64)];

    /// How much of a picture is true black.
    fn black_share(f: &Frame) -> f64 {
        let black = f.rgba.chunks_exact(4).filter(|p| p[..3] == [0, 0, 0]);
        black.count() as f64 / f64::from(f.width * f.height)
    }

    /// How many pixels up from the bottom edge each of `n` equal shares of the width is lit.
    fn heights(f: &Frame, n: u32) -> Vec<u32> {
        let wide = f.width / n;
        let lit = |x: u32, y: u32| {
            let p = f.pixel(i64::from(x), i64::from(y));
            p[..3].iter().any(|part| *part > 100)
        };
        (0..n)
            .map(|k| {
                let top = (0..f.height).find(|&y| (k * wide..(k + 1) * wide).any(|x| lit(x, y)));
                top.map_or(0, |y| f.height - y)
            })
            .collect()
    }

    #[test]
    fn one_loud_note_stands_one_flame_up_and_leaves_the_rest_low() {
        for loud in [0, 3, 15] {
            let mut up = [0.0; 16];
            up[loud] = 1.0;
            let f = flames(2.0, Canvas::new(384, 96), WHITE, &up);
            for (k, high) in heights(&f, 16).into_iter().enumerate() {
                if k == loud {
                    assert!(high > 70, "flame {k} is {high} pixels tall");
                } else {
                    assert!((8..=24).contains(&high), "flame {k} is {high} pixels tall");
                }
            }
        }
        // Half as loud is between the two.
        let half = heights(&flames(2.0, Canvas::new(384, 96), WHITE, &[0.5; 16]), 16);
        assert!(half.iter().all(|h| (35..=65).contains(h)), "{half:?}");
    }

    #[test]
    fn the_pilot_lights_are_blue_and_never_go_out() {
        for (w, h) in SHAPES {
            let c = Canvas::new(w, h);
            let n = how_many(&c);
            for i in 0..12 {
                let f = flames(f64::from(i) * 1.7, c, WHITE, &vec![0.0; n]);
                let blue = f.rgba.chunks_exact(4).filter(|p| p[2] > 120).count();
                assert!(blue >= 8 * n, "{blue} blue pixels of {n} pilots at {w}x{h}");
                assert!(f.rgba.chunks_exact(4).all(|p| p[2] >= p[0]), "{w}x{h}");
                assert!(black_share(&f) > 0.8, "{} at {w}x{h}", black_share(&f));
            }
        }
    }

    #[test]
    fn a_flame_is_blue_at_the_root_and_yellow_at_the_tip() {
        let f = flames(2.0, Canvas::new(384, 96), WHITE, &[1.0; 16]);
        let count = |rows: std::ops::Range<i64>, is: fn([u8; 4]) -> bool| {
            rows.flat_map(|y| (0..384).map(move |x| (x, y)))
                .filter(|&(x, y)| is(f.pixel(x, y)))
                .count()
        };
        let blue = |p: [u8; 4]| p[2] > 120 && p[0] < 80;
        let yellow = |p: [u8; 4]| p[0] > 180 && p[1] > 100 && p[2] < 80;
        assert!(count(88..96, blue) > 300 && count(88..96, yellow) == 0);
        assert!(count(20..60, yellow) > 1000 && count(20..60, blue) == 0);
    }

    #[test]
    fn nothing_is_white_and_most_of_a_resting_row_is_black() {
        for (w, h) in SHAPES {
            for t in [0.0, 3.7, 12.5, 40.0] {
                let f = render_sized(KIND, t, WHITE, w, h);
                assert_eq!((f.width, f.height), (w, h));
                // White is all three parts bright at once: the darkest of them stays well down.
                let whitest = f.rgba.chunks_exact(4).map(|p| p[0].min(p[1]).min(p[2]));
                assert!(whitest.max().unwrap() < 150, "{w}x{h} at {t} s");
                let brightest = f.rgba.chunks_exact(4).map(|p| p[0].max(p[1]).max(p[2]));
                let brightest = brightest.max().unwrap();
                assert!((150..255).contains(&brightest), "{brightest} at {w}x{h}");
                assert!(black_share(&f) > 0.3, "{} at {w}x{h}", black_share(&f));
            }
            // As loud as it goes, every flame at once, it is no whiter.
            let c = Canvas::new(w, h);
            let f = flames(3.7, c, WHITE, &vec![1.0; how_many(&c)]);
            let whitest = f.rgba.chunks_exact(4).map(|p| p[0].min(p[1]).min(p[2]));
            assert!(whitest.max().unwrap() < 150, "{w}x{h}, all of them up");
        }
    }

    #[test]
    fn a_shelf_gets_sixteen_flames_and_a_door_five() {
        let row = |w, h| how_many(&Canvas::new(w, h));
        assert_eq!(row(384, 96), 16);
        assert_eq!(row(4000, 40), 16);
        assert_eq!(row(341, 192), 14);
        assert_eq!(row(256, 256), 8);
        assert_eq!(row(120, 213), 5);
        // A row of none is drawn black, not a panic.
        let none = flames(1.0, Canvas::new(40, 40), WHITE, &[]);
        assert_eq!(black_share(&none), 1.0);
    }

    #[test]
    fn a_flame_licks_up_and_sinks_slowly_and_the_same_moment_is_the_same_picture() {
        // At the fastest the look runs, ten seconds of its time a second, sixty frames a second.
        let step = 10.0 / 60.0;
        let mut highest = 0.0_f64;
        for k in 0..16 {
            for i in 0..3000 {
                let t = f64::from(i) * step;
                let (now, next) = (lick(k, t), lick(k, t + step));
                assert!((0.0..=1.0).contains(&now));
                assert!((next - now).abs() < 0.06, "flame {k} jumps at {t} s");
                highest = highest.max(now);
            }
        }
        assert!(highest > 0.8, "{highest}");
        let again = || render_sized(KIND, 6.3, WHITE, 96, 64);
        assert_eq!(again(), again());
    }

    #[test]
    fn the_music_changes_nothing_until_the_source_smooths_it() {
        let beat = AudioPulse {
            env: 0.9,
            bass: 0.8,
            beat_phase: 0.0,
            beat_hit: 1.0,
        };
        assert_eq!(
            render_live(KIND, 4.0, WHITE, 96, 64, beat),
            render_sized(KIND, 4.0, WHITE, 96, 64)
        );
    }

    /// How much light a pixel gives, 0 to 1 (WCAG's relative luminance).
    fn light(p: &[u8]) -> f64 {
        let part = |c: u8| {
            let c = f64::from(c) / 255.0;
            if c <= 0.040_45 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * part(p[0]) + 0.7152 * part(p[1]) + 0.0722 * part(p[2])
    }

    /// The most times any one pixel brightens by a tenth of full light or more within a second,
    /// over twenty seconds of the pictures `draw` gives, thirty a second.
    fn most_rises(mut draw: impl FnMut(f64) -> Frame) -> usize {
        let first = draw(0.0);
        // For each pixel: its last dip or peak, whether it is on its way up, and its rises.
        let mut seen: Vec<(f64, bool, Vec<u32>)> = first
            .rgba
            .chunks_exact(4)
            .map(|p| (light(p), false, Vec::new()))
            .collect();
        for i in 1..600_u32 {
            let f = draw(f64::from(i) / 30.0);
            for (p, (turned, rising, rises)) in f.rgba.chunks_exact(4).zip(&mut seen) {
                let v = light(p);
                if *rising {
                    *turned = turned.max(v);
                    if *turned - v >= 0.1 {
                        (*turned, *rising) = (v, false);
                    }
                } else {
                    *turned = turned.min(v);
                    if v - *turned >= 0.1 {
                        (*turned, *rising) = (v, true);
                        rises.push(i);
                    }
                }
            }
        }
        seen.iter()
            .flat_map(|(_, _, rises)| {
                rises.iter().map(move |from| {
                    rises
                        .iter()
                        .filter(|i| (*from..from + 30).contains(i))
                        .count()
                })
            })
            .max()
            .unwrap_or(0)
    }

    #[test]
    fn no_place_on_a_flame_brightens_more_than_twice_a_second_at_any_speed() {
        // It needs no holding back: this is the fastest any address may run it.
        assert_eq!(KIND.fastest_safe_speed(), 10.0);
        for (w, h) in [(150, 36), (64, 64), (40, 90)] {
            let mut g = GeneratorSource::new(KIND, 10.0, WHITE);
            g.size = (w, h);
            let n = most_rises(|t| (*g.frame(t).unwrap()).clone());
            // Three is the limit; the look keeps one below it.
            assert!((1..=2).contains(&n), "{n} times a second at {w}x{h}");
        }
        // Four times faster than it can be run it would flash, so the count sees what it is for.
        let n = most_rises(|t| render_sized(KIND, t * 40.0, WHITE, 150, 36));
        assert!(n > 3, "{n} times a second at speed 40");
    }
}
