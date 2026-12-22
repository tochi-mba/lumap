//! *Theatre curtain*: heavy velvet hanging in deep folds from the top edge of the surface, gold
//! fringe along the floor. It sways a little, and now and then a bulge goes along it as somebody
//! behind feels for the gap. It starts closed, and for a minute in every three its two halves
//! draw aside and the middle is clear (alpha 0), so what lies beneath shows through.
//!
//! What keeps it safe to look at, up to speed 10, the fastest anything runs. The folds never
//! run past a place: they stir by less than a third of a fold, and slowly, and as a half draws
//! back they close up by at most [`GATHER`] of one. Its leading edge is evenly bright, so it
//! does not go dark and light again just before it uncovers what is beneath, and nobody feels
//! along the cloth while it moves. So a place brightens at most twice in a second: once as a
//! fold goes by, once as it is uncovered (that sweep takes [`SWEEP`] seconds, one second at
//! speed 10). A beat lifts the light by under [`SWELL`], and swells: it starts from nothing on
//! the beat itself. The music does not pull the curtain: its level comes and goes in one frame,
//! and a picture that remembers nothing would cut from shut to open with it.
//!
//! What it costs: the folds are worked out once a column and the hem once a row.

use super::super::canvas::{cover, smoothstep, Canvas};
use crate::{AudioPulse, Frame};
use std::f64::consts::TAU;
use std::sync::Arc;

/// How far each half draws aside, as a share of its width.
const HOW_FAR: f64 = 0.8;
/// How often it opens, when in that time it starts to open and to close, and how long either
/// takes, in seconds at speed 1.
const EVERY: f64 = 180.0;
const OPENS: f64 = 10.0;
const CLOSES: f64 = 70.0;
const SWEEP: f64 = 10.0;
/// How long the hem trails behind the top as the cloth is drawn, in seconds.
const TRAIL: f64 = 0.7;

/// How wide a fold is, in the square measure (as every length here).
const FOLD: f64 = 0.13;
/// How far the folds stir each way, as a share of a fold, and how fast, in radians a second.
/// Twice [`SWAY`] stays under half a fold: a place sees one side of one fold go by, not many.
const SWAY: f64 = 0.15;
const SWAY_RATE: f64 = 0.14;
/// How far the folds of a half close up as it draws back, in folds, at its leading edge.
const GATHER: f64 = 0.3;
/// How wide the bunched cloth along each half's leading edge is.
const BUNCH: f64 = 0.06;
/// How bright that cloth is at its two sides, as a share of its middle: under a tenth of full
/// light apart, or its passing would count as a flash.
const ROLL: f64 = 0.92;
/// How tall the fringe is, and the braid it hangs from.
const FRINGE: f64 = 0.08;
const BRAID: f64 = 0.014;
/// How long somebody takes to feel their way along the back of it, in seconds. They go across
/// and back at the end of every [`EVERY`] seconds, once it has closed.
const WANDER: f64 = 45.0;

/// How bright the top of a fold is: near full, and never full white whatever the tint.
const TOP: f64 = 0.85;
/// The most a beat could brighten the cloth.
const SWELL: f64 = 0.05;
/// The fringe's own colour.
const GOLD: [f64; 3] = [1.0, 0.76, 0.32];

/// Draws the curtain at time `t`.
pub(super) fn draw(t: f64, c: Canvas, color: [f32; 4], pulse: AudioPulse) -> Frame {
    hang(t, c, color, swell(pulse), HOW_FAR)
}

/// How far a beat lifts the light now, from 0 to 1. `beat_hit` is whole in the very frame of the
/// beat; this comes up from nothing over the first quarter of it, then dies away with it.
fn swell(pulse: AudioPulse) -> f64 {
    f64::from(pulse.beat_hit) * smoothstep(0.0, 0.25, f64::from(pulse.beat_phase))
}

/// How far open the curtain is at time `t`, from 0 (closed) to 1.
fn opening(t: f64) -> f64 {
    let s = t.rem_euclid(EVERY);
    smoothstep(OPENS, OPENS + SWEEP, s) * (1.0 - smoothstep(CLOSES, CLOSES + SWEEP, s))
}

/// How bright the folds are at each column, `0..=1`. `across` is how far each column is from the
/// side its half hangs at.
fn folds(t: f64, c: &Canvas, across: &[f64]) -> Vec<f64> {
    let half = 0.5 * c.ax;
    let open = opening(t);
    across
        .iter()
        .enumerate()
        .map(|(x, &d)| {
            // The two halves are cut from one cloth but do not hang alike.
            let side = if x * 2 < across.len() { 0.0 } else { 1.7 };
            let uneven = 0.35 * (9.0 * d + side).sin();
            let sway = SWAY * (SWAY_RATE * t + 3.0 * d + side).sin();
            let fold = d / FOLD + uneven + sway + GATHER * open * d / half;
            (0.5 - 0.5 * (TAU * fold).cos()).powf(1.5)
        })
        .collect()
}

/// The bulge of somebody behind it at time `t`: how much it fills the folds at each column and
/// at each row. It goes from one side to the other and back, and is gone at both ends and until
/// the curtain has closed.
fn bulge(t: f64, c: &Canvas) -> (Vec<f64>, Vec<f64>) {
    let turn = (t.rem_euclid(EVERY) - (EVERY - 2.0 * WANDER)) / WANDER;
    let p = turn - turn.floor();
    let there = if turn < 0.0 {
        0.0
    } else {
        smoothstep(0.0, 0.2, p) * smoothstep(1.0, 0.8, p)
    };
    let along = 0.15 + 0.7 * smoothstep(0.1, 0.9, p);
    let u0 = if turn < 1.0 { along } else { 1.0 - along };
    let v0 = 0.5 - 0.4 * p * (1.0 - p);
    let near = |d: f64, wide: f64| (-(d / wide) * (d / wide)).exp();
    let columns = (0..c.w)
        .map(|x| 0.6 * there * near((c.uv(x, 0).0 - u0) * c.ax, 0.09))
        .collect();
    let rows = (0..c.h)
        .map(|y| near((c.uv(0, y).1 - v0) * c.ay, 0.16))
        .collect();
    (columns, rows)
}

/// The curtain at time `t`, its light lifted by a beat by `lift` (0 to 1, see [`swell`]), its
/// halves drawing aside by `far` (0 to 1) of their width when it is open.
fn hang(t: f64, c: Canvas, color: [f32; 4], lift: f64, far: f64) -> Frame {
    let px = c.px;
    let half = 0.5 * c.ax;
    let across: Arc<Vec<f64>> = Arc::new(
        (0..c.w)
            .map(|x| {
                let u = c.uv(x, 0).0;
                u.min(1.0 - u) * c.ax
            })
            .collect(),
    );
    // Where each half ends at each row. Closed, they overlap by a pixel: no light between them.
    let ends: Arc<Vec<f64>> = Arc::new(
        (0..c.h)
            .map(|y| {
                let open = opening(t - TRAIL * c.uv(0, y).1);
                half * (1.0 - far * open) + px * (1.0 - open)
            })
            .collect(),
    );
    let velvet = folds(t, &c, &across);
    let (push, reach) = bulge(t, &c);
    // The fringe's threads, never finer than the pixels can show, and how high each one ends.
    let thread = 0.02_f64.max(4.0 * px);
    let threads: Vec<(f64, f64)> = across
        .iter()
        .map(|&d| {
            (
                0.6 + 0.4 * (TAU * d / thread).cos(),
                0.006 + 0.006 * (40.0 * d).sin(),
            )
        })
        .collect();
    let tint = [0, 1, 2].map(|i: usize| f64::from(color[i].clamp(0.0, 1.0)));
    // Gold on velvet of any colour, and still nothing in a part the tint has none of.
    let gold = [0, 1, 2].map(|i: usize| GOLD[i] * (6.0 * tint[i]).min(1.0));
    let top = TOP * (1.0 + SWELL * lift);

    let (columns, rows) = (Arc::clone(&across), Arc::clone(&ends));
    let mut frame = c.paint([1.0, 1.0, 1.0, color[3]], move |x, y| {
        let v = c.uv(x, y).1;
        let (x, y) = (x as usize, y as usize);
        let from_end = rows[y] - columns[x];
        // The cloth's colour runs a pixel past its edge, where it is clear: a picture is read
        // between its pixels, and black there would draw a dark line down the edge.
        if from_end <= -1.5 * px {
            return [0.0; 3];
        }
        let mut cloth = velvet[x];
        if from_end < BUNCH {
            // The leading edge, gathered in one round roll, nearly as bright at its sides.
            let r = (from_end / BUNCH).max(0.0);
            let roll = smoothstep(1.0, 0.6, r);
            let round = ROLL + (1.0 - ROLL) * 4.0 * r * (1.0 - r);
            cloth = cloth * (1.0 - roll) + round * roll;
        }
        cloth += (0.75 - cloth) * push[x] * reach[y];
        // A little more light from below, as footlights give.
        let lit = cloth * (0.78 + 0.22 * v) * top;
        let velvet_here = tint.map(|part| part * lit);
        let up = (1.0 - v) * c.ay;
        let trim = cover(FRINGE - up, px);
        if trim <= 0.0 {
            return velvet_here;
        }
        let (strand, tip) = threads[x];
        let braid = cover(up - (FRINGE - BRAID), px);
        let woven = braid + (1.0 - braid) * strand * cover(up - tip, px);
        let shine = (0.35 + 0.65 * cloth) * woven * top;
        [0, 1, 2].map(|i: usize| velvet_here[i] * (1.0 - trim) + gold[i] * shine * trim)
    });
    // Where the halves have drawn aside there is nothing, not black: what is beneath shows.
    for (row, end) in frame.rgba.chunks_exact_mut(c.w as usize * 4).zip(&*ends) {
        for (pixel, d) in row.chunks_exact_mut(4).zip(&*across) {
            let there = cover(end - d, px);
            if there < 1.0 {
                pixel[3] = (f64::from(pixel[3]) * there).round() as u8;
            }
        }
    }
    frame
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use crate::generator::flash_tests::light;
    use crate::generator::{render_live, render_sized};
    use lumap_core::project::GeneratorKind;

    const KIND: GeneratorKind = GeneratorKind::TheatreCurtain;
    const WHITE: [f32; 4] = [1.0; 4];
    /// A wall, a door, a square, a shelf and a preview tile.
    const SHAPES: [(u32, u32); 5] = [(341, 192), (171, 384), (256, 256), (400, 40), (96, 54)];
    /// Seconds at which it stands open, and at which it is shut.
    const OPEN: f64 = 40.0;
    const SHUT: [f64; 4] = [0.0, 1.25, 9.9, 120.0];

    fn brightest(f: &Frame) -> u8 {
        f.rgba
            .chunks_exact(4)
            .map(|p| p[0].max(p[1]).max(p[2]))
            .max()
            .unwrap()
    }

    fn mean(f: &Frame) -> f64 {
        let sum: u64 = f.rgba.chunks_exact(4).map(|p| u64::from(p[0])).sum();
        sum as f64 / f64::from(f.width * f.height)
    }

    #[test]
    fn shut_it_covers_all_of_the_surface_and_hides_what_is_beneath() {
        // An odd width too: no line of light where the halves meet.
        for (w, h) in SHAPES.into_iter().chain([(255, 101)]) {
            for t in SHUT {
                let f = render_sized(KIND, t, WHITE, w, h);
                assert!(
                    f.rgba.chunks_exact(4).all(|p| p[3] == 255),
                    "{w}x{h} at {t} s"
                );
                assert!(brightest(&f) > 150, "{w}x{h} at {t} s: {}", brightest(&f));
            }
        }
    }

    #[test]
    fn open_the_middle_is_clear_and_the_cloth_hangs_at_the_sides() {
        for (w, h) in SHAPES {
            let f = render_sized(KIND, OPEN, WHITE, w, h);
            let (mut left, mut right) = (0, 0);
            for y in 0..i64::from(h) {
                for x in 0..i64::from(w) {
                    let u = (x as f64 + 0.5) / f64::from(w);
                    let p = f.pixel(x, y);
                    if (0.15..=0.85).contains(&u) {
                        assert_eq!(p, [0; 4], "{x},{y} of {w}x{h}");
                    } else if u < 0.05 {
                        assert_eq!(p[3], 255, "{x},{y} of {w}x{h}");
                        left = left.max(p[0]);
                    } else if u > 0.95 {
                        assert_eq!(p[3], 255, "{x},{y} of {w}x{h}");
                        right = right.max(p[0]);
                    }
                }
            }
            assert!(left > 60 && right > 60, "{w}x{h}: {left}, {right}");
        }
    }

    #[test]
    fn how_far_it_opens_runs_from_not_at_all_to_all_the_way() {
        let c = Canvas::new(128, 128);
        let clear = |far| {
            let f = hang(OPEN, c, WHITE, 0.0, far);
            f.rgba.chunks_exact(4).filter(|p| p[3] == 0).count()
        };
        assert_eq!(clear(0.0), 0);
        let half = clear(0.5);
        assert!((7900..=8192).contains(&half), "{half} of 16384");
        assert_eq!(clear(1.0), 128 * 128);
    }

    #[test]
    fn it_opens_and_closes_slowly_and_comes_round_shut() {
        assert_eq!(opening(0.0), 0.0);
        assert_eq!(opening(OPEN), 1.0);
        assert_eq!(opening(OPEN + EVERY), 1.0);
        assert_eq!(opening(EVERY - 0.01), 0.0);
        for i in 0..2000 {
            let t = f64::from(i) * 0.1;
            let step = (opening(t + 0.1) - opening(t)).abs();
            assert!(step < 0.016, "{step} in a tenth of a second at {t} s");
        }
        // The picture itself has no jump there.
        let before = render_sized(KIND, EVERY - 0.01, WHITE, 96, 96);
        let after = render_sized(KIND, EVERY + 0.01, WHITE, 96, 96);
        let most = before
            .rgba
            .iter()
            .zip(&after.rgba)
            .map(|(a, b)| a.abs_diff(*b))
            .max();
        assert!(most.unwrap() < 12, "{most:?}");
    }

    #[test]
    fn it_is_never_white_and_its_folds_are_dark_between() {
        let loud = AudioPulse {
            env: 1.0,
            bass: 1.0,
            beat_phase: 0.25,
            beat_hit: 1.0,
        };
        for (w, h) in SHAPES {
            for t in [0.0, 15.0, OPEN, 75.0, 108.0] {
                let f = render_live(KIND, t, WHITE, w, h, loud);
                assert!(brightest(&f) < 240, "{w}x{h} at {t} s: {}", brightest(&f));
                assert!(mean(&f) < 128.0, "{w}x{h} at {t} s: {}", mean(&f));
            }
        }
        let f = render_sized(KIND, 0.0, WHITE, 256, 256);
        let dark = f.rgba.chunks_exact(4).filter(|p| p[0] < 40).count();
        assert!(dark > 256 * 256 / 4, "{dark}");
    }

    #[test]
    fn the_velvet_is_red_and_the_fringe_gold() {
        let red = lumap_core::looks::for_kind(KIND).unwrap().color;
        let f = render_sized(KIND, 0.0, red, 256, 256);
        // How green the brightest pixel of a row is beside its red.
        let green = |y: i64| {
            let p = (0..256).map(|x| f.pixel(x, y)).max_by_key(|p| p[0]);
            let p = p.unwrap();
            assert!(p[0] > 100, "row {y}: {p:?}");
            f64::from(p[1]) / f64::from(p[0])
        };
        assert!(green(120) < 0.35, "velvet: {}", green(120));
        assert!(green(245) > 0.65, "fringe: {}", green(245));
    }

    #[test]
    fn the_same_moment_draws_the_same_picture_and_a_beat_is_a_swell_not_a_flash() {
        let beat = AudioPulse {
            env: 0.6,
            bass: 0.5,
            beat_phase: 0.25,
            beat_hit: 1.0,
        };
        let still = render_sized(KIND, 5.0, WHITE, 96, 96);
        assert_eq!(still, render_sized(KIND, 5.0, WHITE, 96, 96));
        let lifted = render_live(KIND, 5.0, WHITE, 96, 96, beat);
        assert_eq!(lifted, render_live(KIND, 5.0, WHITE, 96, 96, beat));
        assert!(mean(&lifted) > mean(&still));
        for (a, b) in still.rgba.iter().zip(&lifted.rgba) {
            assert!(b >= a && b - a < 14, "{a} to {b}");
        }
        // In the frame of the beat itself nothing has changed yet: it swells from there.
        let struck = AudioPulse {
            beat_phase: 0.0,
            ..beat
        };
        assert_eq!(still, render_live(KIND, 5.0, WHITE, 96, 96, struck));
    }

    /// The most times `lit` rises by a tenth of full light or more in any `rate` pictures on end.
    fn rises(lit: &[f64], rate: usize) -> usize {
        const STEP: f64 = 0.1;
        let (mut low, mut high, mut up) = (lit[0], lit[0], false);
        let mut at = Vec::new();
        for (i, &v) in lit.iter().enumerate() {
            if up {
                high = high.max(v);
                if high - v >= STEP {
                    (up, low) = (false, v);
                }
            } else {
                low = low.min(v);
                if v - low >= STEP {
                    (up, high) = (true, v);
                    at.push(i);
                }
            }
        }
        at.iter()
            .map(|i| at.iter().filter(|j| (*i..i + rate).contains(j)).count())
            .max()
            .unwrap_or(0)
    }

    #[test]
    fn no_place_brightens_more_than_twice_a_second_at_the_fastest_speed() {
        const RATE: usize = 60;
        /// Beats a second: the most the looks are ever told of.
        const BEATS: f64 = 3.0;
        let speed = f64::from(KIND.fastest_safe_speed());
        assert_eq!(speed, 10.0, "the fastest any address may run it");
        let blink = [0.0, 0.4, 0.0, 0.4, 0.0, 0.4, 0.0, 0.4];
        assert_eq!(rises(&blink, RATE), 4, "it can count");
        // How much light a place gives with black, or full white, on the surface beneath.
        let over = |p: [u8; 4], beneath: f64| {
            let there = f64::from(p[3]) / 255.0;
            let part = |v: u8| (f64::from(v) * there + beneath * (1.0 - there)).round() as u8;
            light([part(p[0]), part(p[1]), part(p[2]), 255])
        };
        // All three minutes of it, and into the next.
        let pictures = ((EVERY / speed + 2.0) * RATE as f64) as usize;
        for (w, h) in [(48, 48), (72, 40), (24, 54)] {
            let wide = w as usize;
            let rows = [h / 8, h / 2, h - 2];
            let mut places = vec![[Vec::new(), Vec::new()]; wide * rows.len()];
            for i in 0..pictures {
                let real = i as f64 / RATE as f64;
                let since = real % (1.0 / BEATS);
                let pulse = AudioPulse {
                    env: 0.8,
                    bass: 0.8,
                    beat_phase: (since * BEATS) as f32,
                    beat_hit: (-since / 0.15).exp() as f32,
                };
                let f = render_live(KIND, real * speed, WHITE, w, h, pulse);
                for (n, [black, white]) in places.iter_mut().enumerate() {
                    let p = f.pixel((n % wide) as i64, i64::from(rows[n / wide]));
                    black.push(over(p, 0.0));
                    white.push(over(p, 255.0));
                }
            }
            for (n, beneath) in places.iter().enumerate() {
                for lit in beneath {
                    let most = rises(lit, RATE);
                    assert!(most <= 2, "{most} rises at place {n} of {w}x{h}");
                }
            }
        }
    }
}
