//! *Hand in the door*: the door is lit evenly, like stretched cloth, and every half minute a
//! hand presses out from the other side. Five small dents show first, where the fingertips
//! are, then the fingers and the whole palm, and then it draws back and the door is a door.
//!
//! What shows is a cloth, not a hand: a hand made of rounded bones comes up behind a sheet
//! that is held flat, and the sheet rests on whatever has reached it and sinks back beside it.
//! That sheet is worked out once, for [`LEVELS`] depths of the hand, the first time the look
//! is drawn. A frame mixes the two depths nearest to where the hand is, turns the result to
//! where this press is, and shades it with the shallow [`relief`] light. Between presses the
//! door is one flat brightness and costs next to nothing.
//!
//! It is safe on a door people walk through. The door is lit at half of full light and the
//! brightest slope the relief can make stays under two thirds ([`DOOR`]), whatever is asked.
//! A press moves shade about and hardly changes how much light there is; a place in it dips
//! and comes back at most twice, and a press takes a fifth of a round, so even at ten times
//! the speed nothing rises three times in a second. A beat does nothing: only the slow body of
//! the music presses the hand a little deeper. To land each press on the beat, the look has a
//! round ([`GeneratorKind::cycle`]) that a song can hold, never in less than eight beats
//! ([`GeneratorKind::fewest_beats_per_cycle`]).
//!
//! [`GeneratorKind::cycle`]: lumap_core::project::GeneratorKind::cycle
//! [`GeneratorKind::fewest_beats_per_cycle`]: lumap_core::project::GeneratorKind::fewest_beats_per_cycle

use super::super::canvas::{smoothstep, Canvas};
use super::super::hash;
use super::super::helpers::relief;
use super::super::scratch;
use crate::{AudioPulse, Frame};
use std::sync::{Arc, OnceLock};

/// How bright the flat door is, 0 to 1: well under full light, because it is large and at eye
/// height. [`relief`] gives a slope at most 1.28 times this, so nothing passes 0.64.
const DOOR: f64 = 0.5;

/// How often a hand comes, in seconds at speed 1. A song can hold the round to 64 beats: the
/// palm is fullest 3.75 s in (`START` and half of `TAKES`), which is then beat 8 to the dot.
const ROUND: f64 = 30.0;
/// How far into the round a press starts, and how long it takes, in seconds at speed 1.
const START: f64 = 0.75;
const TAKES: f64 = 6.0;

/// Points across and down the square of cloth that is worked out.
const SIDE: u32 = 160;
const N: usize = SIDE as usize;
/// How many centimetres of a grown-up's hand and the cloth round it that square is across.
const WIDE: f64 = 32.0;
/// How far under the square's middle the hand's own middle is, in the same centimetres.
const LOW: f64 = 1.6;
/// How big the square is on the door, in the square measure: the hand is drawn over half the
/// door's width long, larger than life, so it reads from across a room.
const PATCH: f64 = 1.0;
/// How far from the picture's edges the middle of the hand stays, in the square measure.
const KEEP_IN: f64 = 0.43;
/// The outer part of the square in which the cloth is brought down flat, so that the square
/// itself never shows.
const HEM: f64 = 0.16;

/// How many depths of the hand the cloth is worked out for, the first with no hand at all.
const LEVELS: usize = 17;
/// The height of the hand that is just level with the door when it is fully out, in
/// centimetres of the table below: what is lower, the end of the wrist, never touches the cloth.
const SHORT: f64 = 0.4;
/// How far from what lifts it the cloth is still lifted, in centimetres.
const TENT: f64 = 1.5;
/// Rounds of settling the cloth at each depth, and how far each one overshoots to get there
/// sooner. It starts from the depth before, so few are needed.
const SWEEPS: usize = 30;
const OVERSHOOT: f64 = 1.7;

/// How much taller than life the relief is drawn, and how much taller still the loudest music
/// makes it. The second is small on purpose: all of it at once moves no shade by a tenth.
const DEPTH: f64 = 1.15;
const MUSIC: f64 = 0.1;

/// One rounded part of the hand, in centimetres: from `a` to `b` (across, and up from the
/// middle of the palm), how far towards the door its middle line is at each end, its radius at
/// each end, how much that line bows towards the door between them, and how thick it is beside
/// its radius.
#[derive(Debug, Clone, Copy)]
struct Bone {
    a: (f64, f64),
    b: (f64, f64),
    z: (f64, f64),
    r: (f64, f64),
    bow: f64,
    thick: f64,
}

/// A part of the hand as the table below writes it.
const fn bone(
    a: (f64, f64),
    b: (f64, f64),
    z: (f64, f64),
    r: (f64, f64),
    bow: f64,
    thick: f64,
) -> Bone {
    Bone {
        a,
        b,
        z,
        r,
        bow,
        thick,
    }
}

/// A left hand with its palm towards us, the fingers a little bent, so that all five tips are
/// nearest to the door. The first five end in the fingertips.
const HAND: [Bone; 11] = [
    // Index, middle, ring and little finger, then the thumb.
    bone(
        (-2.9, 3.2),
        (-4.54, 10.31),
        (1.0, 2.75),
        (1.2, 0.98),
        -0.15,
        0.9,
    ),
    bone(
        (-0.9, 3.8),
        (-1.33, 11.99),
        (1.05, 2.85),
        (1.25, 1.0),
        -0.15,
        0.9,
    ),
    bone(
        (1.15, 3.5),
        (2.06, 10.94),
        (1.0, 2.75),
        (1.2, 0.96),
        -0.15,
        0.9,
    ),
    bone(
        (3.0, 2.5),
        (5.05, 8.14),
        (0.9, 2.85),
        (1.08, 0.86),
        -0.15,
        0.9,
    ),
    bone(
        (-4.2, -0.8),
        (-7.2, 2.9),
        (1.05, 2.72),
        (1.5, 1.08),
        -0.1,
        0.85,
    ),
    // The ball of the thumb.
    bone(
        (-2.2, -2.9),
        (-4.6, -0.4),
        (1.0, 1.05),
        (2.3, 1.5),
        0.0,
        0.7,
    ),
    // The palm, a wide flat part behind each finger.
    bone(
        (-1.3, -3.6),
        (-2.7, 3.5),
        (1.15, 1.05),
        (2.1, 1.6),
        -0.12,
        0.6,
    ),
    bone(
        (-0.5, -3.8),
        (-0.9, 4.0),
        (1.0, 1.05),
        (2.1, 1.6),
        -0.12,
        0.6,
    ),
    bone((0.6, -3.8), (1.1, 3.7), (0.9, 1.0), (2.1, 1.6), -0.12, 0.6),
    bone((1.5, -3.6), (2.8, 2.7), (1.1, 0.95), (2.1, 1.6), -0.12, 0.6),
    // The wrist, going away from the door.
    bone(
        (0.0, -4.2),
        (0.0, -10.5),
        (0.75, -2.0),
        (2.6, 2.4),
        0.0,
        0.6,
    ),
];

impl Bone {
    /// How far towards the door the part reaches at `(x, y)`: its round back over it, and
    /// falling away steeply beside it.
    fn height(&self, x: f64, y: f64) -> f64 {
        let (dx, dy) = (self.b.0 - self.a.0, self.b.1 - self.a.1);
        let along =
            (((x - self.a.0) * dx + (y - self.a.1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
        let off = (x - self.a.0 - dx * along).hypot(y - self.a.1 - dy * along);
        let mix = |ends: (f64, f64)| ends.0 + (ends.1 - ends.0) * along;
        let radius = mix(self.r);
        let out = off / radius;
        // The round back up to nine tenths of the radius, then straight on down from there.
        let back = if out < 0.9 {
            (1.0 - out * out).sqrt()
        } else {
            0.435_89 - (out - 0.9) * 2.06
        };
        mix(self.z) + self.bow * 4.0 * along * (1.0 - along) + self.thick * radius * back
    }
}

/// How far towards the door the hand reaches at every point of the square, row by row, in
/// centimetres: its parts joined softly, so none meets another in a crease.
fn hand() -> Vec<f64> {
    /// How soft the joins are, in centimetres.
    const SOFT: f64 = 0.3;
    let mut heights = Vec::with_capacity(N * N);
    for row in 0..N {
        for col in 0..N {
            let x = ((col as f64 + 0.5) / N as f64 - 0.5) * WIDE;
            let y = LOW - ((row as f64 + 0.5) / N as f64 - 0.5) * WIDE;
            let sum: f64 = HAND
                .iter()
                .map(|b| (b.height(x, y) / SOFT).clamp(-60.0, 60.0).exp())
                .sum();
            heights.push(SOFT * sum.ln());
        }
    }
    heights
}

/// Settles the cloth `up` over what is behind it (`under`, both in centimetres, row by row):
/// it is pulled flat everywhere and towards its neighbours, never goes through what is under
/// it, and is held down at the square's edge.
fn settle(up: &mut [f64], under: &[f64]) {
    let step = WIDE / N as f64 / TENT;
    let hold = 4.0 + step * step;
    for (cloth, below) in up.iter_mut().zip(under) {
        *cloth = cloth.max(*below);
    }
    for _ in 0..SWEEPS {
        for row in 1..N - 1 {
            for col in 1..N - 1 {
                let i = row * N + col;
                let flat = (up[i - 1] + up[i + 1] + up[i - N] + up[i + N]) / hold;
                up[i] = (up[i] + OVERSHOOT * (flat - up[i])).max(under[i]);
            }
        }
    }
}

/// The cloth at every depth of the hand.
struct Cloth {
    /// How far each point of the square stands out from the door, row by row, as a share of
    /// the square's side: flat first, the hand at its fullest last.
    levels: Vec<Vec<f32>>,
}

impl Cloth {
    /// Works the cloth out. Once in the life of the program: a tenth of a second or two.
    fn bake() -> Self {
        let hand = hand();
        let top = hand.iter().copied().fold(f64::MIN, f64::max);
        let mut up = vec![0.0; N * N];
        let mut levels = vec![vec![0.0_f32; N * N]];
        for level in 1..LEVELS {
            let gap = top - (top - SHORT) * level as f64 / (LEVELS - 1) as f64;
            let under: Vec<f64> = hand.iter().map(|h| (h - gap).max(0.0)).collect();
            settle(&mut up, &under);
            levels.push(up.iter().map(|h| (h / WIDE) as f32).collect());
        }
        Self { levels }
    }

    /// The one cloth of the program.
    fn get() -> &'static Self {
        static CLOTH: OnceLock<Cloth> = OnceLock::new();
        CLOTH.get_or_init(Self::bake)
    }

    /// The cloth with the hand `out` of the way out, 0 to 1.
    fn pushed(&self, out: f64) -> Vec<f32> {
        let at = out.clamp(0.0, 1.0) * (LEVELS - 1) as f64;
        let low = (at as usize).min(LEVELS - 2);
        let part = (at - low as f64) as f32;
        self.levels[low]
            .iter()
            .zip(&self.levels[low + 1])
            .map(|(a, b)| a + (b - a) * part)
            .collect()
    }
}

/// The value of `map` (one a point of the square, row by row) at `(u, v)`, `0..1` across and
/// down, mixed from the four points round it. Past the edge it is the edge's.
#[inline]
fn sample<T: Copy + Into<f64>>(map: &[T], u: f64, v: f64) -> f64 {
    let most = f64::from(SIDE) - 1.001;
    let x = (u * f64::from(SIDE) - 0.5).clamp(0.0, most);
    let y = (v * f64::from(SIDE) - 0.5).clamp(0.0, most);
    let (col, row) = (x as usize, y as usize);
    let (fx, fy) = (x - col as f64, y - row as f64);
    let i = row * N + col;
    let across = |i: usize| {
        let (a, b): (f64, f64) = (map[i].into(), map[i + 1].into());
        a + (b - a) * fx
    };
    let (upper, lower) = (across(i), across(i + N));
    upper + (lower - upper) * fy
}

/// How far out the hand is, 0 to 1, `gone` of the way through its press (`0..1`): the tips
/// come out and wait, the palm follows and is fullest half way through, rests there, and all
/// of it draws back. Every part of it is eased, and it starts and ends at nothing.
fn out(gone: f64) -> f64 {
    let tips = 0.2 * smoothstep(0.0, 0.16, gone);
    let palm = 0.8 * smoothstep(0.26, 0.5, gone);
    (tips + palm - smoothstep(0.6, 1.0, gone)).clamp(0.0, 1.0)
}

/// A hand at the door: which press it is, and how far out it is (0 to 1).
#[derive(Debug, Clone, Copy, PartialEq)]
struct Press {
    nth: i64,
    out: f64,
}

impl Press {
    /// The press going on at `t`, seconds on the look's clock, if there is one.
    fn at(t: f64) -> Option<Self> {
        let nth = (t / ROUND).floor();
        let out = out((t - nth * ROUND - START) / TAKES);
        (out > 0.0).then_some(Self {
            nth: nth as i64,
            out,
        })
    }

    /// Where the middle of the hand is on `c`, in the square measure: the first in the middle,
    /// every other in another place than the one before, and never over the picture's edge.
    fn place(self, c: &Canvas) -> (f64, f64) {
        let spread = |stride: f64| 2.0 * (0.5 + self.nth as f64 * stride).rem_euclid(1.0) - 1.0;
        let room = |side: f64| (0.5 * side - KEEP_IN).max(0.0);
        (
            spread(0.754_878) * room(c.ax),
            spread(0.618_034) * room(c.ay),
        )
    }

    /// How lit each point of the square of cloth is beside the flat door, row by row, the
    /// relief `depth` times as tall as life. A right hand or a left, leaning a little.
    fn lit(self, depth: f64) -> Vec<f64> {
        let cloth = Cloth::get().pushed(self.out);
        let side = if hash(self.nth, 41, 7) < 0.5 {
            1.0
        } else {
            -1.0
        };
        let (sin, cos) = ((hash(self.nth, 43, 9) - 0.5) * 0.44).sin_cos();
        // The hand is turned here and not on the door, so the light comes from the same
        // corner however it leans.
        let square = Canvas::new(SIDE, SIDE);
        let mut heights = Vec::with_capacity(N * N);
        for y in 0..SIDE {
            for x in 0..SIDE {
                let (u, v) = square.uv(x, y);
                let (dx, dy) = (u - 0.5, v - 0.5);
                let (a, b) = (side * (dx * cos + dy * sin), dy * cos - dx * sin);
                let hem = smoothstep(0.0, HEM, square.border(u, v));
                heights.push(hem * depth * sample(&cloth, a + 0.5, b + 0.5));
            }
        }
        relief(&square, &heights)
    }
}

/// Draws the door at `t` (seconds on the look's own clock), tinted `color`, the hand a little
/// deeper in it the fuller the music is.
pub(super) fn draw(t: f64, c: Canvas, color: [f32; 4], pulse: AudioPulse) -> Frame {
    let Some(press) = Press::at(t) else {
        return c.shade(color, |_, _| DOOR);
    };
    let lit = Arc::new(press.lit(DEPTH * (1.0 + MUSIC * f64::from(pulse.bass))));
    let kept = Arc::clone(&lit);
    let (cx, cy) = press.place(&c);
    let drawn = c.shade(color, move |x, y| {
        let (u, v) = c.uv(x, y);
        let (px, py) = c.sq(u, v);
        let (a, b) = ((px - cx) / PATCH, (py - cy) / PATCH);
        if a.abs() >= 0.5 || b.abs() >= 0.5 {
            return DOOR;
        }
        DOOR * sample(&kept, a + 0.5, b + 0.5)
    });
    scratch::give_layer(lit);
    drawn
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
#[path = "hand_in_the_door_tests.rs"]
mod tests;
