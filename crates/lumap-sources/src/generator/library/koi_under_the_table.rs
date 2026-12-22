//! *Koi under the table*: a table top turned into a dark pond, with slow orange and white fish
//! that turn at its real edges. Now and then one comes up, breaks the surface with a ring and
//! rolls over gold.
//!
//! Each fish swims round a closed loop of its own that never leaves the picture less [`INSET`],
//! at one pace, and its body follows its head along that loop, so it bends as a fish does. The
//! loops change shape slowly, so no two rounds are the same. A picture is a pure function of
//! the time.
//!
//! What is laid on the picture is always mixed in, never added, so nothing is ever brighter
//! than the palest colour here, whatever swims over what.
//!
//! **It is safe at every speed by how it is drawn.** A fish that swims over a place is a rise of
//! light there. Its colours are those of a fish seen through water, dim enough that the step
//! from its orange to its white is less than a tenth of full light: so its patches and its tail
//! make no rises of their own, and a fish going by is one. [`PACE`] and [`EVERY`] are slow
//! enough that, at speed 10 (the fastest there is), fish and rises come to no more than three a
//! second at any one place. The test at the end counts them; run it when any constant changes.
//!
//! What it costs: twenty small discs and three fins a fish, a dozen glints and one ring.

use super::super::canvas::{cover, smoothstep, Canvas};
use super::super::{hash, scratch};
use crate::{AudioPulse, Frame};
use std::f64::consts::{FRAC_1_SQRT_2, PI, TAU};
use std::sync::Arc;

/// A place or a direction in the square measure.
type Point = (f64, f64);

/// How many fish swim in the pond.
const FISH: usize = 7;
/// How far from the picture's edge every loop stays: further than any part of a fish reaches
/// from its loop, the longest at the top of its rise (a test holds it to that).
const INSET: f64 = 0.085;
/// The furthest any part of a fish reaches from its loop, as a share of its length: the tail's
/// fork (0.2) and the most the body swings (0.055).
#[cfg(test)]
const REACH: f64 = 0.255;
/// How long a fish is: the shortest, and how much longer the longest.
const LONG: (f64, f64) = (0.22, 0.06);
/// How much bigger a fish is at the top of its rise.
const NEARER: f64 = 0.12;
/// How far a fish swims in a second at speed 1.
const PACE: f64 = 0.04;
/// How many times a second its tail beats at speed 1.
const WAG: f64 = 0.2;
/// How many points its loop is measured at.
const SAMPLES: usize = 128;
/// How many discs its body is drawn with.
const DISCS: usize = 20;
/// Half a fish's width, as a share of its length.
const HALF_WIDE: f64 = 0.115;
/// How much darker its sides are than its back, so that it comes and goes softly.
const SHADE: f64 = 0.6;

/// How often one rises, in seconds at speed 1.
const EVERY: f64 = 8.0;
/// How long a rise takes, and how far into it the fish breaks the surface.
const RISE: f64 = 5.0;
const BREAKS: f64 = 1.8;
/// How long the ring it leaves there lasts: gone before the next fish rises.
const RING_LASTS: f64 = 4.0;

/// How many glints of moonlight lie on the water, and how long each lasts.
const GLINTS: usize = 12;
const GLINT_LASTS: f64 = 7.0;

// Orange gives 0.11 of full light and the white 0.16: never a tenth apart (see the top).
const ORANGE: [f64; 3] = [0.62, 0.24, 0.04];
const PALE: [f64; 3] = [0.47, 0.435, 0.365];
const GOLD: [f64; 3] = [0.64, 0.47, 0.14];
const GLINT: [f64; 3] = [0.35, 0.6, 0.9];
const RING: [f64; 3] = [0.5, 0.72, 0.92];

/// The colour `share` of the way from `a` to `b`.
#[inline]
fn mix(a: [f64; 3], b: [f64; 3], share: f64) -> [f64; 3] {
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * share)
}

/// Where the point `p` is on canvas `c`, 0 to 1 across and down.
fn on_canvas(c: &Canvas, p: Point) -> Point {
    (p.0 / c.ax + 0.5, p.1 / c.ay + 0.5)
}

/// A closed loop, measured along its length.
struct Loop {
    points: [Point; SAMPLES + 1],
    /// How far along the loop each point is; the last is the loop's length.
    run: [f64; SAMPLES + 1],
}

impl Loop {
    /// The loop through `point`, which is given 0 to a whole turn.
    fn new(point: impl Fn(f64) -> Point) -> Self {
        let points: [Point; SAMPLES + 1] =
            std::array::from_fn(|i| point(TAU * i as f64 / SAMPLES as f64));
        let mut run = [0.0; SAMPLES + 1];
        for i in 1..=SAMPLES {
            let (a, b) = (points[i - 1], points[i]);
            run[i] = run[i - 1] + (b.0 - a.0).hypot(b.1 - a.1);
        }
        Self { points, run }
    }

    /// The place `far` along the loop, round and round.
    fn at(&self, far: f64) -> Point {
        let far = far.rem_euclid(self.run[SAMPLES]);
        let i = self
            .run
            .partition_point(|r| *r <= far)
            .saturating_sub(1)
            .min(SAMPLES - 1);
        let (a, b) = (self.points[i], self.points[i + 1]);
        let part = (far - self.run[i]) / (self.run[i + 1] - self.run[i]).max(1e-9);
        (a.0 + (b.0 - a.0) * part, a.1 + (b.1 - a.1) * part)
    }
}

/// A place on a fish's back, which way is forwards there and which way is across.
struct Back {
    at: Point,
    fwd: Point,
    side: Point,
}

/// A patch of the other colour: how far along the fish, how far across it, and how big.
#[derive(Clone, Copy)]
struct Patch {
    along: f64,
    across: f64,
    size: f64,
}

/// One fish at one moment.
struct Koi {
    path: Loop,
    /// How long it is, lying deep.
    long: f64,
    /// Which way round its loop it swims: 1 or -1.
    way: f64,
    /// How far along its loop its nose is.
    nose: f64,
    /// Where its tail is in its beat.
    wag: f64,
    /// How bright it is, lying deep.
    bright: f64,
    /// Whether it is white with orange patches, not orange with white ones.
    pale: bool,
    patches: [Patch; 3],
}

impl Koi {
    /// Fish `k` in the pond that canvas `c` is, at time `t`.
    fn new(k: usize, c: &Canvas, t: f64) -> Self {
        let nth = k as f64;
        let h = |n: i64| hash(k as i64, n, 211);
        // Its loop fits in the pond less the inset, and is never so narrow that it could not
        // turn at the ends.
        let (bx, by) = (0.5 * c.ax - INSET, 0.5 * c.ay - INSET);
        let (rx, ry) = (bx * (0.6 + 0.4 * h(2)), by * (0.6 + 0.4 * h(3)));
        let rx = rx.min(3.0 * ry);
        let ry = ry.min(3.0 * rx);
        // Spread over what room is left, no two in the same place.
        let spread = |step: f64, from: f64| 2.0 * (nth * step + from).rem_euclid(1.0) - 1.0;
        let middle = (
            (bx - rx) * spread(0.618_034, 0.2),
            (by - ry) * spread(0.754_878, 0.6),
        );
        // Bending the angle, not the place, keeps the loop inside its box whatever its shape.
        let (lean, squash) = (TAU * h(6) + 0.021 * t, TAU * h(7) - 0.017 * t);
        let path = Loop::new(|a| {
            (
                middle.0 + rx * (a + 0.3 * (a + lean).sin()).sin(),
                middle.1 + ry * (a + 0.2 * (2.0 * a + squash).sin()).cos(),
            )
        });
        let way = if h(8) < 0.5 { 1.0 } else { -1.0 };
        // Counted in rounds, not in length: the loop's length changes as its shape does, and
        // a fish hours into the evening must not jump for it.
        let round = TAU * (0.5 * (rx * rx + ry * ry)).sqrt();
        let rounds = nth * 0.618_034 + way * t * PACE / round;
        let nose = rounds.rem_euclid(1.0) * path.run[SAMPLES];
        Self {
            path,
            long: LONG.0 + LONG.1 * h(1),
            way,
            nose,
            wag: TAU * (WAG * t + h(9)),
            bright: 0.78 + 0.22 * h(10),
            pale: h(11) < 0.4,
            patches: std::array::from_fn(|i| {
                let n = i as i64;
                Patch {
                    along: 0.18 + 0.3 * i as f64 + 0.1 * (h(12 + n) - 0.5),
                    across: 1.2 * (h(15 + n) - 0.5),
                    size: 0.07 + 0.05 * h(18 + n),
                }
            }),
        }
    }

    /// Its back `along` its length (0 the nose, 1 the root of the tail) when it is `long`: on
    /// its loop behind its nose, swung to the side more and more towards the tail.
    fn back(&self, along: f64, long: f64) -> Back {
        let far = self.nose - self.way * along * long;
        let at = self.path.at(far);
        let fore = self.path.at(far + self.way * 0.02);
        let aft = self.path.at(far - self.way * 0.02);
        let (dx, dy) = (fore.0 - aft.0, fore.1 - aft.1);
        let d = dx.hypot(dy).max(1e-9);
        let fwd = (dx / d, dy / d);
        let side = (-fwd.1, fwd.0);
        let swing = 0.055 * long * along * along * (self.wag - 4.0 * along).sin();
        Back {
            at: (at.0 + side.0 * swing, at.1 + side.1 * swing),
            fwd,
            side,
        }
    }

    /// How much of its patches' colour shows `along` it and `across` it (-1 to 1).
    #[inline]
    fn patched(&self, along: f64, across: f64) -> f64 {
        // One wander for all three, so their edges are not round.
        let wander = 0.02 * (along * 31.0 + across * 2.5 + self.bright * 40.0).sin();
        self.patches.iter().fold(0.0, |most: f64, p| {
            let off = (along - p.along).hypot((across - p.across) * HALF_WIDE) + wander;
            most.max(1.0 - smoothstep(p.size - 0.025, p.size + 0.025, off))
        })
    }

    /// Lays it on `dots`, `up` (0 to 1) of the way through the surface and `gold` golden.
    fn lay(&self, c: &Canvas, dots: &mut [[f64; 3]], up: f64, gold: f64) {
        let long = self.long * (1.0 + NEARER * up);
        let bright = self.bright + (1.0 - self.bright) * up;
        let (base, patch) = if self.pale {
            (PALE, ORANGE)
        } else {
            (ORANGE, PALE)
        };
        let fin = mix(base, GOLD, gold).map(|v| 0.75 * bright * v);
        self.lay_fins(c, dots, long, fin);
        // From the tail to the nose, each disc over the one behind it.
        for i in (0..DISCS).rev() {
            let along = i as f64 / (DISCS - 1) as f64;
            let b = self.back(along, long);
            let r = HALF_WIDE * long * girth(along);
            c.around(on_canvas(c, b.at), (r + c.px, r + c.px), |i, dx, dy| {
                let share = cover(r - dx.hypot(dy), c.px);
                if share <= 0.0 {
                    return;
                }
                let off = dx * b.side.0 + dy * b.side.1;
                let here = along - (dx * b.fwd.0 + dy * b.fwd.1) / long;
                let skin = mix(base, patch, self.patched(here, off / (HALF_WIDE * long)));
                // Rounded: darker towards its sides.
                let lit = bright * (1.0 - SHADE * (off / r).powi(2).min(1.0));
                let skin = mix(skin, GOLD, gold).map(|v| v * lit);
                dots[i] = mix(dots[i], skin, share);
            });
        }
    }

    /// Its forked tail and its two side fins, which the water shows through.
    fn lay_fins(&self, c: &Canvas, dots: &mut [[f64; 3]], long: f64, fin: [f64; 3]) {
        let tail = self.back(1.0, long);
        let reach = 0.2 * long;
        c.around(on_canvas(c, tail.at), (reach, reach), |i, dx, dy| {
            let behind = -(dx * tail.fwd.0 + dy * tail.fwd.1) / long;
            let off = (dx * tail.side.0 + dy * tail.side.1).abs() / long;
            let inside = (0.025 + 0.5 * behind - off)
                .min(0.8 * (0.1 + 0.6 * off - behind))
                .min(behind + 0.02);
            let share = 0.55 * cover(inside * long, c.px);
            if share > 0.0 {
                dots[i] = mix(dots[i], fin, share);
            }
        });
        let b = self.back(0.3, long);
        let (fin_long, fin_wide) = (0.06 * long, 0.028 * long);
        for hand in [-1.0, 1.0] {
            let out = |side: f64, fwd: f64| {
                (
                    hand * side * b.side.0 + fwd * b.fwd.0,
                    hand * side * b.side.1 + fwd * b.fwd.1,
                )
            };
            let root = out(0.13 * long, -0.03 * long);
            let at = (b.at.0 + root.0, b.at.1 + root.1);
            let swept = out(FRAC_1_SQRT_2, -FRAC_1_SQRT_2);
            let reach = fin_long + c.px;
            c.around(on_canvas(c, at), (reach, reach), |i, dx, dy| {
                let along = (dx * swept.0 + dy * swept.1) / fin_long;
                let across = (dy * swept.0 - dx * swept.1) / fin_wide;
                let share = 0.55 * cover((1.0 - along.hypot(across)) * fin_wide, c.px);
                if share > 0.0 {
                    dots[i] = mix(dots[i], fin, share);
                }
            });
        }
    }
}

/// How thick a fish is `along` it, as a share of its thickest: a blunt nose, thickest a third
/// of the way back, thin at the root of the tail.
fn girth(along: f64) -> f64 {
    (PI * (0.9 * along + 0.08).powf(0.7)).sin().max(0.3)
}

/// The rise that is on at time `t`: when it began, which fish it is, and how long ago.
fn rising(t: f64) -> (f64, usize, f64) {
    let nth = (t / EVERY).floor();
    let began = nth * EVERY;
    let who = (hash(nth as i64, 239, 3) * FISH as f64) as usize;
    (began, who.min(FISH - 1), t - began)
}

/// How far up a fish is `since` seconds into its rise: from the deep to the top and back, slow
/// at both ends.
fn height(since: f64) -> f64 {
    if (0.0..RISE).contains(&since) {
        (PI * since / RISE).sin().powi(2)
    } else {
        0.0
    }
}

/// Moonlight on the water: short faint lines that come and go, each somewhere new.
fn lay_glints(t: f64, c: &Canvas, dots: &mut [[f64; 3]]) {
    let thick = 0.004_f64.max(0.7 * c.px);
    for k in 0..GLINTS as i64 {
        let turn = t / GLINT_LASTS + hash(k, 223, 1);
        let nth = turn.floor() as i64;
        let gain = 0.3 * (PI * (turn - turn.floor())).sin().powi(2);
        let at = (
            0.05 + 0.9 * hash(k, 227, nth),
            0.05 + 0.9 * hash(k, 229, nth),
        );
        let wide = 0.03 + 0.03 * hash(k, 233, nth);
        c.around(at, (2.5 * wide, 0.006 + 2.5 * thick), |i, dx, dy| {
            let wave = 0.006 * (60.0 * dx + t).sin();
            let off = (dx / wide).powi(2) + ((dy - wave) / thick).powi(2);
            dots[i] = mix(dots[i], GLINT, gain * (-off).exp());
        });
    }
}

/// The ring a fish leaves where it broke the surface, `since` seconds into its rise: it fades
/// in, spreads and is gone before the next fish rises.
fn lay_ring(c: &Canvas, dots: &mut [[f64; 3]], at: Point, since: f64) {
    let spread = (since - BREAKS) / RING_LASTS;
    if !(0.0..1.0).contains(&spread) {
        return;
    }
    let r = 0.03 + 0.27 * spread;
    let gain = 0.45 * smoothstep(0.0, 0.12, spread) * (1.0 - spread).powf(1.5);
    let thick = (0.007 + 0.006 * spread).max(0.8 * c.px);
    let reach = r + 2.5 * thick;
    c.around(on_canvas(c, at), (reach, reach), |i, dx, dy| {
        let off = (dx.hypot(dy) - r) / thick;
        if off.abs() < 2.5 {
            dots[i] = mix(dots[i], RING, gain * (-off * off).exp());
        }
    });
}

/// The whole pond at time `t`.
fn pond(t: f64, c: &Canvas) -> Vec<[f64; 3]> {
    let mut dots = c.dots();
    lay_glints(t, c, &mut dots);
    let (began, who, since) = rising(t);
    for k in 0..FISH {
        let up = if k == who { height(since) } else { 0.0 };
        Koi::new(k, c, t).lay(c, &mut dots, up, up);
    }
    if since > BREAKS {
        let broke = Koi::new(who, c, began + BREAKS).back(0.0, LONG.0).at;
        lay_ring(c, &mut dots, broke, since);
    }
    dots
}

/// Draws the pond at `t` (seconds on the look's own clock), tinted `color`. The music does not
/// move it: a pond is calm whatever plays.
pub(super) fn draw(t: f64, c: Canvas, color: [f32; 4], _pulse: AudioPulse) -> Frame {
    let dots = Arc::new(pond(t, &c));
    let wide = c.w as usize;
    let drawn = {
        let dots = Arc::clone(&dots);
        c.paint(color, move |x, y| {
            let (u, v) = c.uv(x, y);
            let keep = c.vignette(u, v);
            dots[y as usize * wide + x as usize].map(|d| d * keep)
        })
    };
    scratch::give_dots(dots);
    drawn
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::super::super::{render_live, render_sized, GeneratorSource};
    use super::*;
    use crate::{FrameSource, SongPlace};
    use lumap_core::project::GeneratorKind;

    const KIND: GeneratorKind = GeneratorKind::KoiUnderTheTable;
    const WHITE: [f32; 4] = [1.0; 4];
    const SHAPES: [(u32, u32); 4] = [(256, 256), (341, 192), (120, 213), (512, 128)];
    const LOUD: AudioPulse = AudioPulse {
        env: 1.0,
        bass: 1.0,
        beat_phase: 0.0,
        beat_hit: 1.0,
    };

    /// How many pixels of a picture `is` says yes to, by red, green and blue.
    fn count(f: &Frame, is: impl Fn([u16; 3]) -> bool) -> usize {
        f.rgba
            .chunks_exact(4)
            .filter(|p| is([p[0], p[1], p[2]].map(u16::from)))
            .count()
    }

    #[test]
    fn no_part_of_a_fish_crosses_the_edge_in_ten_minutes() {
        let longest = (LONG.0 + LONG.1) * (1.0 + NEARER);
        assert!(REACH * longest < INSET, "{}", REACH * longest);
        for (w, h) in SHAPES {
            let c = Canvas::new(w, h);
            for step in 0..1200 {
                let t = f64::from(step) * 0.5;
                for k in 0..FISH {
                    let koi = Koi::new(k, &c, t);
                    for along in [0.0, 0.3, 0.6, 1.0] {
                        let at = koi.path.at(koi.nose - koi.way * along * longest);
                        let room = (0.5 * c.ax - at.0.abs()).min(0.5 * c.ay - at.1.abs());
                        assert!(room >= INSET - 1e-9, "{k} on {w}x{h} at {t} s: {room}");
                    }
                }
            }
        }
    }

    #[test]
    fn what_is_drawn_of_a_fish_stays_within_its_reach() {
        // The test above trusts REACH; this one looks at the pixels a risen fish lights.
        let c = Canvas::new(200, 200);
        for k in 0..FISH {
            for step in 0..12 {
                let koi = Koi::new(k, &c, f64::from(step) * 7.3);
                let mut dots = c.dots();
                koi.lay(&c, &mut dots, 1.0, 1.0);
                let long = koi.long * (1.0 + NEARER);
                let spine: Vec<Point> = (0..=40)
                    .map(|i| koi.path.at(koi.nose - koi.way * f64::from(i) / 40.0 * long))
                    .collect();
                let mut lit = 0;
                for y in 0..c.h {
                    for x in 0..c.w {
                        if dots[(y * c.w + x) as usize] == [0.0; 3] {
                            continue;
                        }
                        lit += 1;
                        let (u, v) = c.uv(x, y);
                        let (px, py) = c.sq(u, v);
                        let off = spine
                            .iter()
                            .map(|p| (px - p.0).hypot(py - p.1))
                            .fold(f64::MAX, f64::min);
                        assert!(off <= REACH * long + 2.0 * c.px, "{k}: {off} of {long}");
                    }
                }
                assert!(lit > 200, "fish {k} is there: {lit}");
            }
        }
    }

    #[test]
    fn fish_of_both_colours_on_black_at_any_shape_and_nothing_near_white() {
        for (w, h) in SHAPES {
            for t in [0.0, 1.7, 5.4, 61.0] {
                let f = render_sized(KIND, t, WHITE, w, h);
                assert_eq!((f.width, f.height), (w, h));
                let all = (w * h) as usize;
                let black = count(&f, |p| p == [0; 3]);
                assert!(black * 10 > all * 7, "{black} of {all} black at {t} s");
                let orange = count(&f, |p| p[0] > 60 && p[0] > 2 * p[1]);
                let pale = count(&f, |p| p[0] > 60 && p[2] > 40 && p[0] < 2 * p[2]);
                assert!(orange * 400 > all, "{orange} orange on {w}x{h} at {t} s");
                assert!(pale * 400 > all, "{pale} pale on {w}x{h} at {t} s");
                // Tinted white, not one pixel is past two thirds of full in any colour.
                let most = f.rgba.chunks_exact(4).flat_map(|p| p[..3].iter()).max();
                assert!((100..=168).contains(most.unwrap()), "{most:?} at {t} s");
            }
        }
    }

    #[test]
    fn the_same_moment_is_the_same_picture() {
        for t in [0.0, 5.5, 3600.0, -3.0] {
            let a = render_sized(KIND, t, WHITE, 96, 54);
            assert_eq!(a, render_sized(KIND, t, WHITE, 96, 54), "{t}");
        }
        for (w, h) in [(2, 2), (3, 200), (200, 3)] {
            assert!(render_sized(KIND, 1.0, WHITE, w, h).is_consistent());
        }
    }

    #[test]
    fn a_rise_comes_and_goes_softly_and_turns_the_fish_gold() {
        assert_eq!(height(0.0), 0.0);
        assert!(height(RISE - 1e-3) < 1e-5 && height(RISE) == 0.0);
        assert!((height(0.5 * RISE) - 1.0).abs() < 1e-9);
        // Nothing jumps where one rise ends and the next begins, hours in as well, nor where a
        // ring comes and goes.
        let ring = [BREAKS, BREAKS + RING_LASTS];
        let c = Canvas::new(96, 96);
        for seam in [1.0, 2.0, 3.0, 900.0, 3600.0]
            .map(|nth| nth * EVERY)
            .into_iter()
            .chain(ring)
        {
            let before = pond(seam - 1e-6, &c);
            let after = pond(seam + 1e-6, &c);
            for (a, b) in before.iter().zip(&after) {
                let apart = a.iter().zip(b).map(|(a, b)| (a - b).abs());
                assert!(
                    apart.fold(0.0, f64::max) < 0.01,
                    "{a:?} to {b:?} at {seam} s"
                );
            }
        }
        // At the top of a rise the fish is golden; before it, no fish is.
        let gold = |t: f64| {
            let near = |v: u16, of: f64| (f64::from(v) - 255.0 * of).abs() < 20.0;
            count(&render_sized(KIND, t, WHITE, 256, 256), |p| {
                (0..3).all(|i| near(p[i], GOLD[i]))
            })
        };
        let (deep, risen) = (gold(0.0), gold(0.5 * RISE));
        assert!(
            risen > 100 && risen > 5 * deep,
            "{deep} deep, {risen} risen"
        );
    }

    #[test]
    fn neither_the_music_nor_a_song_moves_it() {
        // A song that starts would slide a look with a cycle on to its beat: seconds of
        // swimming in half a second. This one has none, even in a file that asks for it.
        let source = || {
            GeneratorSource::new(KIND, 1.0, WHITE)
                .with_audio_reactive(true)
                .with_beats_per_cycle(Some(8.0))
        };
        let (mut calm, mut party) = (source(), source());
        for i in 0..4 {
            let t = 1.7 + f64::from(i) * 0.1;
            if i > 0 {
                party.set_audio_pulse(LOUD);
                party.set_song_place(Some(SongPlace {
                    beats: 100.0 + f64::from(i) * 0.5,
                    bpm: 300.0,
                }));
            }
            assert_eq!(calm.frame(t).unwrap(), party.frame(t).unwrap(), "{t}");
        }
        assert_eq!(KIND.cycle(), None);
        // On a beat and between two, softly and loudly.
        let between = AudioPulse {
            env: 0.2,
            beat_phase: 0.6,
            beat_hit: 0.0,
            ..LOUD
        };
        for pulse in [LOUD, between] {
            assert_eq!(
                render_live(KIND, 1.7, WHITE, 96, 96, pulse),
                render_sized(KIND, 1.7, WHITE, 96, 96),
                "{pulse:?}"
            );
        }
    }

    /// How much light a colour gives, 0 to 1 (WCAG's relative luminance).
    fn light(rgb: [f64; 3]) -> f64 {
        let part = |c: f64| {
            if c <= 0.040_45 {
                c / 12.92
            } else {
                ((c + 0.055) / 1.055).powf(2.4)
            }
        };
        0.2126 * part(rgb[0]) + 0.7152 * part(rgb[1]) + 0.0722 * part(rgb[2])
    }

    #[test]
    fn a_patch_on_a_fish_is_less_than_a_flash() {
        // The two colours of a fish are under a tenth of full light apart, so its patches going
        // by a place are no rise and fall there.
        let step = light(PALE) - light(ORANGE);
        assert!(step > 0.04 && step < 0.09, "{step}");
    }

    #[test]
    fn a_ring_on_black_water_is_less_than_a_flash() {
        // At speed 10 a ring comes more than once a second: by itself it must be no rise.
        let c = Canvas::new(200, 200);
        let mut most = 0.0_f64;
        for step in 0..160 {
            let mut dots = c.dots();
            lay_ring(&c, &mut dots, (0.0, 0.0), f64::from(step) * 0.05);
            most = dots.iter().map(|d| light(*d)).fold(most, f64::max);
        }
        assert!(most > 0.03 && most < 0.09, "{most}");
    }

    #[test]
    fn no_single_pixel_brightens_more_than_three_times_a_second_at_the_fastest() {
        const RATE: usize = 30;
        // Nothing holds this look: it is drawn as fast as any address may run it.
        let fastest = f64::from(KIND.safe_speed(1000.0));
        assert_eq!(fastest, 10.0);
        for (w, h, start) in [
            (48, 48, 0.0),
            (48, 48, 9000.0),
            (64, 36, 500.0),
            (36, 64, 7000.0),
        ] {
            let frames: Vec<Vec<f64>> = (0..20 * RATE)
                .map(|i| {
                    let t = start + i as f64 / RATE as f64 * fastest;
                    let f = render_sized(KIND, t, WHITE, w, h);
                    f.rgba
                        .chunks_exact(4)
                        .map(|p| light([p[0], p[1], p[2]].map(|v| f64::from(v) / 255.0)))
                        .collect()
                })
                .collect();
            let mut often = 0;
            for at in 0..(w * h) as usize {
                // A rise is a tenth of full light up from the last dip, counted once until
                // it has fallen a tenth again.
                let (mut turn, mut up) = (frames[0][at], false);
                let mut rises: Vec<usize> = Vec::new();
                for (i, f) in frames.iter().enumerate() {
                    let v = f[at];
                    if up {
                        if turn - v >= 0.1 {
                            (turn, up) = (v, false);
                        } else {
                            turn = turn.max(v);
                        }
                    } else if v - turn >= 0.1 {
                        (turn, up) = (v, true);
                        rises.push(i);
                    } else {
                        turn = turn.min(v);
                    }
                }
                let most = rises
                    .iter()
                    .map(|i| rises.iter().filter(|r| (*i..i + RATE).contains(r)).count())
                    .max()
                    .unwrap_or(0);
                assert!(most <= 3, "{most} in a second at pixel {at} of {w}x{h}");
                often += usize::from(most == 3);
            }
            // Room to spare: even three is seen by next to no pixel, never by a patch.
            assert!(often * 200 < (w * h) as usize, "{often} pixels of {w}x{h}");
        }
    }
}
