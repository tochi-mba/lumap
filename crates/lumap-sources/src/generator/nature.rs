//! Water, fire, candlelight and sky. Each lights only what it draws: the water between the
//! rings, the air above the flames and the sky between the stars are true black, so a projector
//! throws nothing there.

use super::canvas::{smoothstep, Canvas};
use super::{hash, Lattice};
use crate::Frame;
use lumap_core::project::GeneratorKind;
use std::f64::consts::TAU;
use std::sync::Arc;

/// The square of a star's radius, in the square measure (the picture's short side is 1).
const STAR_REACH: f64 = 0.0002;

/// How many stars the night sky has unless its dial says otherwise.
pub(super) const STARS: usize = 120;

/// The first `count` stars of the night sky: where each is (`0..1` across and down), how fast
/// it twinkles and where in its twinkle it starts. A star is the same whatever the count, so
/// more stars add to the sky and fewer take some away.
fn stars(count: usize) -> impl Iterator<Item = (f64, f64, f64, f64)> {
    (0..count).map(|i| {
        let k = i as i64;
        (
            hash(k, 21, 1),
            hash(k, 23, 2),
            0.5 + hash(k, 29, 3) * 3.0,
            hash(k, 31, 4) * TAU,
        )
    })
}

/// How bright the star at `(sx, sy)` makes the point `(u, v)` of a sky that has drifted
/// sideways by `drift`: `0` outside its disc, `1` in its middle. The sky wraps around
/// sideways, and a star is a round disc whatever the shape of the picture.
fn starlight(c: &Canvas, u: f64, v: f64, sx: f64, sy: f64, drift: f64) -> f64 {
    let dx = (((u - sx - drift).rem_euclid(1.0) + 0.5).rem_euclid(1.0) - 0.5) * c.ax;
    let dy = (v - sy) * c.ay;
    let d2 = dx * dx + dy * dy;
    if d2 < STAR_REACH {
        1.0 - d2 / STAR_REACH
    } else {
        0.0
    }
}

/// The brightness of every pixel of the night sky at time `t`, row by row. Each star is drawn
/// into the pixels around it. Asking every pixel about every star gives the same picture a
/// hundred times slower, and a look is drawn again on every frame of a show.
fn night_sky(t: f64, c: &Canvas, count: usize) -> Vec<f64> {
    let (fw, fh) = (f64::from(c.w), f64::from(c.h));
    let (wide, last) = (c.w as usize, i64::from(c.h) - 1);
    let drift = t * 0.004;
    // How many pixels a star's disc reaches from the pixel its middle is in, and two to spare.
    let reach = (STAR_REACH.sqrt() / c.px).ceil() as i64 + 2;
    let mut sky = c.layer();
    for (sx, sy, rate, phase) in stars(count) {
        let twinkle = (t * rate + phase).sin().mul_add(0.4, 0.6);
        let (cx, cy) = (((sx + drift).rem_euclid(1.0) * fw) as i64, (sy * fh) as i64);
        for y in (cy - reach).max(0)..=(cy + reach).min(last) {
            let v = (y as f64 + 0.5) / fh;
            for across in -reach..=reach {
                let x = (cx + across).rem_euclid(i64::from(c.w));
                let u = (x as f64 + 0.5) / fw;
                let slot = &mut sky[y as usize * wide + x as usize];
                *slot = slot.max(starlight(c, u, v, sx, sy, drift) * twinkle);
            }
        }
    }
    sky
}

/// The colour of something glowing at `heat`, 0 cold and black to 1 white hot: it reddens
/// first, then yellows, then whitens, the way a coal or a flame does.
pub(super) fn blackbody(heat: f64) -> [f64; 3] {
    let h = heat.clamp(0.0, 1.0);
    [
        smoothstep(0.0, 0.5, h),
        smoothstep(0.15, 0.85, h),
        smoothstep(0.5, 1.0, h),
    ]
}

/// One hump: 1 at 0, falling smoothly to 0 at 1 either side and staying there.
#[inline]
fn bump(x: f64) -> f64 {
    let k = 1.0 - x * x;
    if k > 0.0 {
        k * k
    } else {
        0.0
    }
}

/// How many drops ripple the water at once.
const DROPS: usize = 7;

/// The drops rippling the water at time `t`: where each fell (square measure), how far through
/// its life it is (0 as it lands, 1 as its ring dies) and how strong its ring is now. A drop's
/// ring fades to nothing before the next one falls somewhere else, so nothing jumps.
fn drops(t: f64, c: &Canvas) -> [(f64, f64, f64, f64); DROPS] {
    std::array::from_fn(|i| {
        let k = i as i64;
        let turn = t / (2.6 + 1.8 * hash(k, 17, 3)) + hash(k, 19, 4);
        let born = turn.floor();
        let life = turn - born;
        let nth = born as i64;
        let strength = (1.0 - life).powi(2) * (life / 0.06).min(1.0);
        (
            (hash(k, 11, nth) - 0.5) * 0.84 * c.ax,
            (hash(k, 13, nth) - 0.5) * 0.84 * c.ay,
            life,
            strength,
        )
    })
}

/// A candle's flame at time `t`: how tall it stands, how far its tip leans, and how bright it
/// burns, each wavering a little.
fn flicker(t: f64) -> (f64, f64, f64) {
    let tall = 0.46 * (1.0 + 0.05 * (t * 2.3).sin() + 0.03 * (t * 5.9 + 1.3).sin());
    let lean = 0.030 * (t * 1.7).sin() + 0.012 * (t * 4.3 + 0.7).sin();
    let burn = 0.90 + 0.06 * (t * 3.1 + 0.4).sin() + 0.04 * (t * 7.7 + 2.0).sin();
    (tall, lean, burn)
}

/// The night sky at time `t` with `count` stars, tinted with `color`.
pub(super) fn starry(t: f64, c: &Canvas, color: [f32; 4], count: usize) -> Frame {
    let sky = Arc::new(night_sky(t, c, count));
    let wide = c.w as usize;
    let drawn = {
        let sky = Arc::clone(&sky);
        c.shade(color, move |x, y| sky[y as usize * wide + x as usize])
    };
    super::scratch::give_layer(sky);
    drawn
}

/// Renders one of the nature generators, or `None` for a kind this module does not draw.
// One short, self-contained arm per generator; splitting them up would only scatter them.
#[allow(clippy::too_many_lines)]
pub(super) fn render(kind: GeneratorKind, t: f64, c: Canvas, color: [f32; 4]) -> Option<Frame> {
    let frame = match kind {
        GeneratorKind::Water => {
            // Dark water: only the rings spreading from each drop are lit.
            let drops = drops(t, &c);
            c.shade(color, move |x, y| {
                let (u, v) = c.uv(x, y);
                let (px, py) = c.sq(u, v);
                let mut lum = 0.0;
                for (cx, cy, life, strength) in drops {
                    let r = (px - cx).hypot(py - cy);
                    let front = 0.03 + 0.40 * life;
                    if r > front + 0.04 {
                        continue;
                    }
                    let width = (0.010 + 0.022 * life).max(c.px);
                    let ring = bump((r - front) / width) + 0.45 * bump((r - front * 0.6) / width);
                    lum += strength * ring;
                }
                lum
            })
        }
        GeneratorKind::Fire => {
            // The noise's lattice for this frame, hashed once (the same values as hashing it
            // at every pixel, at a fraction of the cost).
            let coarse = Arc::new(Lattice::over((0.0, 5.0), (t * 1.8, 2.5 + t * 1.8), t * 0.3));
            let fine = Arc::new(Lattice::over(
                (0.0, 11.0),
                (t * 3.5, 6.0 + t * 3.5),
                t * 0.6,
            ));
            c.paint(color, move |x, y| {
                let (u, v) = c.uv(x, y);
                // Noise stretched upwards and scrolled up, so it reads as tongues of flame,
                // hottest at the bottom and burning out towards the top. Its colour is its
                // heat: red embers at the tips, yellow lower down, white at the heart. The
                // tallest tongue is out before the top of the picture, so none is cut off there.
                let flame = coarse.noise(u * 5.0, v * 2.5 + t * 1.8, t * 0.3) * 0.7
                    + fine.noise(u * 11.0, v * 6.0 + t * 3.5, t * 0.6) * 0.3;
                let heat = (flame - (1.0 - v) * 1.2 + 0.45).clamp(0.0, 1.0);
                blackbody(heat * smoothstep(0.0, 0.2, v))
            })
        }
        GeneratorKind::Candle => {
            let (tall, lean, burn) = flicker(t);
            c.paint(color, move |x, y| {
                let (u, v) = c.uv(x, y);
                let (px, py) = c.sq(u, v);
                // The wick is a little under the middle; `up` runs 0 there to 1 at the tip.
                let up = (0.30 - py) / tall;
                // The halo: the wall around a flame, lit softly and not at all past its reach,
                // which ends inside the picture on every side.
                let from_heart = px.hypot(py - 0.30 + 0.4 * tall) / 0.36;
                let halo = 0.22 * burn * (1.0 - from_heart * from_heart).max(0.0).powi(3);
                let mut rgb = [halo, halo * 0.82, halo * 0.55];
                if (0.0..1.0).contains(&up) {
                    // Tapered: widest a third of the way up, drawn to a point at the tip, which
                    // leans as the flame wavers.
                    let half = 0.19 * up.powf(0.45) * (1.0 - up).powf(0.9);
                    let off = (px - lean * up * up) / half.max(1e-6);
                    let body = (1.0 - off * off).max(0.0);
                    if body > 0.0 {
                        let heat = burn * body.sqrt() * (0.55 + 0.45 * (1.0 - up));
                        let flame = blackbody(heat);
                        for (part, lit) in rgb.iter_mut().zip(flame) {
                            *part = part.max(lit * body.min(1.0).powf(0.35));
                        }
                    }
                }
                rgb
            })
        }
        GeneratorKind::Aurora => {
            let field = Arc::new(Lattice::over(
                (t * 0.15, 3.0 + t * 0.15),
                (0.0, 1.5),
                t * 0.1,
            ));
            c.paint(color, move |x, y| {
                let (u, v) = c.uv(x, y);
                let curtain = field.noise(u * 3.0 + t * 0.15, v * 1.5, t * 0.1);
                let bands = (u * 20.0 + curtain * 8.0 + t * 0.4).sin().mul_add(0.5, 0.5);
                // The curtains hang across the middle and are gone before the top and the
                // bottom edge; only their brighter folds show, and the rest of the sky is black.
                let hang = smoothstep(0.04, 0.34, v) * smoothstep(0.98, 0.56, v);
                let glow = ((curtain * bands - 0.10) * 2.4 * hang).clamp(0.0, 1.0);
                // Two hues: the curtains burn in the look's own colour and their tops, where
                // they thin out into the sky, turn violet.
                let high = smoothstep(0.46, 0.14, v);
                [
                    glow * (0.75 + 0.25 * high),
                    glow * (1.0 - 0.60 * high),
                    glow * (0.80 + 0.20 * high),
                ]
            })
        }
        GeneratorKind::Stars => starry(t, &c, color, STARS),
        _ => return None,
    };
    Some(frame)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    /// The night sky the slow way: every pixel asks every star. On a real show this took a
    /// tenth of a second a frame and the whole show stuttered while the stars were out.
    fn every_pixel_asks_every_star(t: f64, c: &Canvas) -> Vec<f64> {
        let drift = t * 0.004;
        let mut sky = Vec::new();
        for y in 0..c.h {
            for x in 0..c.w {
                let (u, v) = c.uv(x, y);
                let mut best: f64 = 0.0;
                for (sx, sy, rate, phase) in stars(STARS) {
                    let twinkle = (t * rate + phase).sin().mul_add(0.4, 0.6);
                    best = best.max(starlight(c, u, v, sx, sy, drift) * twinkle);
                }
                sky.push(best);
            }
        }
        sky
    }

    #[test]
    fn the_night_sky_drawn_star_by_star_is_the_same_picture() {
        // Small pictures, where a star's reach wraps right round; the size the show uses; wide
        // and tall ones; and times that drift the sky across the seam, backwards too.
        for (w, h) in [
            (2, 2),
            (3, 3),
            (24, 24),
            (64, 64),
            (256, 256),
            (96, 54),
            (54, 96),
        ] {
            let c = Canvas::new(w, h);
            for t in [0.0, 1.0, 37.5, 249.9, 612.3, -80.0, 12_345.6] {
                assert_eq!(
                    night_sky(t, &c, STARS),
                    every_pixel_asks_every_star(t, &c),
                    "{w}x{h} at {t} s"
                );
            }
        }
        let sky = night_sky(1.0, &Canvas::new(256, 256), STARS);
        assert!(sky.iter().any(|v| *v > 0.5), "there are stars");
        assert!(
            sky.iter().filter(|v| **v == 0.0).count() > sky.len() / 2,
            "and most of the sky is dark"
        );
    }

    #[test]
    fn a_star_is_round_on_a_wide_sky() {
        // The same star on a square sky and on one twice as wide: as many pixels down, and
        // twice the share of the width is not lit, so it is as many pixels across too.
        let lit = |c: &Canvas| {
            let (sx, sy) = (0.5, 0.5);
            let mut across = 0;
            let mut down = 0;
            for x in 0..c.w {
                let (u, _) = c.uv(x, 0);
                across += usize::from(starlight(c, u, sy, sx, sy, 0.0) > 0.0);
            }
            for y in 0..c.h {
                let (_, v) = c.uv(0, y);
                down += usize::from(starlight(c, sx, v, sx, sy, 0.0) > 0.0);
            }
            (across, down)
        };
        let (square_across, square_down) = lit(&Canvas::new(200, 200));
        let (wide_across, wide_down) = lit(&Canvas::new(400, 200));
        assert_eq!(square_across, square_down);
        assert_eq!((wide_across, wide_down), (square_across, square_down));
        assert!(square_across >= 4, "{square_across} pixels across");
    }

    #[test]
    fn fire_goes_from_black_through_red_and_yellow_to_white() {
        assert_eq!(blackbody(0.0), [0.0; 3], "cold is black");
        assert_eq!(blackbody(-1.0), [0.0; 3]);
        assert_eq!(blackbody(1.0), [1.0; 3], "white hot");
        assert_eq!(blackbody(2.0), [1.0; 3]);
        let ember = blackbody(0.15);
        assert!(
            ember[0] > 0.1 && ember[1] == 0.0 && ember[2] == 0.0,
            "{ember:?}"
        );
        let flame = blackbody(0.5);
        assert!(
            flame[0] == 1.0 && flame[1] > 0.3 && flame[2] == 0.0,
            "{flame:?}"
        );
        for i in 0..100 {
            let (a, b) = (
                blackbody(f64::from(i) / 100.0),
                blackbody(f64::from(i + 1) / 100.0),
            );
            assert!(
                a[0] >= a[1] && a[1] >= a[2],
                "red leads, blue trails: {a:?}"
            );
            assert!((0..3).all(|k| b[k] >= a[k]), "hotter is never dimmer");
        }
    }

    #[test]
    fn a_ring_is_born_and_dies_at_nothing() {
        let c = Canvas::new(64, 64);
        for i in 0..400 {
            let t = f64::from(i) * 0.173;
            for (cx, cy, life, strength) in drops(t, &c) {
                assert!((0.0..1.0).contains(&life));
                assert!((0.0..=1.0).contains(&strength));
                assert!(cx.abs() <= 0.42 && cy.abs() <= 0.42, "inside the picture");
                if !(0.002..0.995).contains(&life) {
                    assert!(strength < 0.04, "{strength} at {life} of its life");
                }
            }
        }
        assert_eq!(bump(0.0), 1.0);
        assert_eq!(bump(1.0), 0.0);
        assert_eq!(bump(-3.0), 0.0);
        assert!(bump(0.5) > 0.0 && bump(0.5) < 1.0);
    }

    #[test]
    fn a_candle_wavers_but_never_goes_out() {
        for i in 0..500 {
            let (tall, lean, burn) = flicker(f64::from(i) * 0.137);
            assert!((0.40..0.52).contains(&tall), "{tall}");
            assert!(lean.abs() < 0.05, "{lean}");
            assert!((0.78..=1.0).contains(&burn), "{burn}");
        }
        let f = render(GeneratorKind::Candle, 3.0, Canvas::new(96, 96), [1.0; 4]).unwrap();
        // The flame is narrow: lit down the middle, black at the sides and in the corners.
        assert!(f.pixel(48, 60)[0] > 200, "{:?}", f.pixel(48, 60));
        assert_eq!(f.pixel(2, 60), [0, 0, 0, 255]);
        assert_eq!(f.pixel(93, 60), [0, 0, 0, 255]);
        for (x, y) in [(0, 0), (95, 0), (0, 95), (95, 95)] {
            assert_eq!(f.pixel(x, y), [0, 0, 0, 255], "corner {x},{y}");
        }
        // Tapered: narrower near the tip than a third of the way up.
        let lit = |y: i64| (0..96).filter(|&x| f.pixel(x, y)[1] > 150).count();
        assert!(
            lit(62) > lit(42),
            "{} at the belly, {} near the tip",
            lit(62),
            lit(42)
        );
        assert!(lit(42) >= 1);
    }
}
