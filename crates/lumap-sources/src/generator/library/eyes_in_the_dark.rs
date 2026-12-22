//! *Eyes in the dark*: pairs of eyes that open in the black, look one way, blink, look the
//! other way and close again, each pair in its own time and never twice in quite the same
//! spot. Cats, owls, something small and something sleepy. For Halloween, on anything dark: a
//! door, a hedge, the gap under a shelf.
//!
//! Nothing jumps out. Lids take more than a second to open and to close, a blink is the only
//! quick thing, and the eyes never come nearer or grow.
//!
//! It cannot flash. All the light is in the eyes, a few hundredths of the picture, and what a
//! pair does is a fixed list of moments ([`lids`], [`gaze`]) spaced so that no point of it
//! brightens more than twice in any ten seconds of the look, forwards or backwards: two a second
//! at the fastest speed there is. The music only dims the eyes a little between beats,
//! by less than a tenth of full light ([`DIP`]), so no music can add a flash of its own.
//!
//! The surface is cut into places a third of its short side or a little more, one pair to each
//! ([`pairs`]): a door gets a tall crowd and a shelf a wide one, every eye round and whole.

use super::super::canvas::{cover, smoothstep, Canvas};
use super::super::{hash, scratch};
use crate::{AudioPulse, Frame};
use std::sync::Arc;

/// How many seconds pass between one pair opening in a place and the next, at speed 1.
const ROUND: f64 = 72.0;
/// How many of those seconds a pair is there: the first half.
const STAYS: f64 = 36.0;
/// How far round its own time each place is from the one before it, in rounds: the golden
/// ratio, so however many places there are about half have somebody in them.
const APART: f64 = 0.618_034;
/// The most the music takes from the eyes between beats. The brightest part of an eye gives
/// 0.75 of full light, and this much less level is 0.07 less light: not a flash.
const DIP: f64 = 0.04;
/// The glint in an eye: the brightest thing here, and not white.
const GLINT: [f64; 3] = [0.9, 0.88, 0.8];
/// How far each eye's middle is from the middle of the pair, and how far its glow reaches, in
/// eyes (half the width of one).
const SET_APART: f64 = 1.3;
const GLOW: f64 = 2.6;

/// One sort of creature. Lengths are in eyes: half the width of one.
struct Sort {
    color: [f64; 3],
    /// How the lids curve: 0.5 is a circle, nearer 1 an almond.
    curve: f64,
    /// How far the upper and the lower lid are from the middle.
    up: f64,
    low: f64,
    /// How far the outer corners are raised, in radians.
    tilt: f64,
    /// Half the width and half the height of the pupil.
    pupil: (f64, f64),
    /// How far the pupil goes when it looks aside.
    glance: f64,
    /// How wide it opens its eyes, 0 to 1.
    widest: f64,
    /// How big its eyes are beside a cat's.
    size: f64,
}

/// A cat, an owl, something small, and something that would rather be asleep.
static SORTS: [Sort; 4] = [
    Sort {
        color: [0.6, 0.92, 0.22],
        curve: 0.8,
        up: 0.66,
        low: 0.5,
        tilt: 0.2,
        pupil: (0.17, 0.62),
        glance: 0.42,
        widest: 1.0,
        size: 1.0,
    },
    Sort {
        color: [0.96, 0.64, 0.1],
        curve: 0.5,
        up: 0.95,
        low: 0.95,
        tilt: 0.0,
        pupil: (0.42, 0.42),
        glance: 0.36,
        widest: 1.0,
        size: 0.9,
    },
    Sort {
        color: [0.96, 0.44, 0.12],
        curve: 0.5,
        up: 0.9,
        low: 0.9,
        tilt: 0.0,
        pupil: (0.5, 0.5),
        glance: 0.3,
        widest: 1.0,
        size: 0.62,
    },
    Sort {
        color: [0.5, 0.62, 0.94],
        curve: 0.6,
        up: 0.75,
        low: 0.6,
        tilt: -0.12,
        pupil: (0.3, 0.36),
        glance: 0.4,
        widest: 0.55,
        size: 0.95,
    },
];

/// One pair of eyes as it is now, in the canvas's square measure.
struct Pair {
    sort: &'static Sort,
    /// The middle of the pair.
    at: (f64, f64),
    /// Half the width of one eye.
    r: f64,
    /// How open its lids are, over 0 to 1.
    open: f64,
    /// How far its pupils are from the middle, in eyes.
    aside: f64,
}

/// How open the lids are `s` seconds after a pair came: they open, blink once and close.
fn lids(s: f64) -> f64 {
    let blink = smoothstep(17.0, 17.25, s) * smoothstep(17.75, 17.35, s);
    smoothstep(0.0, 1.2, s) * smoothstep(STAYS, STAYS - 1.5, s) * (1.0 - blink)
}

/// Where a pair looks `s` seconds after it came: ahead (0), once to one side (1) before it
/// blinks, and once to the other (-1) after. It looks for a long time: a pupil lights a point as
/// it leaves it, so moves close together would be too many rises at the fastest speed.
fn gaze(s: f64) -> f64 {
    let first = smoothstep(4.0, 4.5, s) * smoothstep(12.5, 12.0, s);
    let second = smoothstep(21.0, 21.5, s) * smoothstep(30.5, 30.0, s);
    first - second
}

/// How many places for a pair fit along a side `long`: at least a third of the short side each.
fn places(long: f64) -> usize {
    (3.0 * long + 1e-9).floor().max(1.0) as usize
}

/// Where the middle of a pair is along a side `long` cut into `n` places: in place `i`,
/// somewhere (`at`, 0 to 1) that leaves its `half` clear of the next place and of the
/// picture's dark border.
fn settle(i: usize, n: usize, long: f64, half: f64, at: f64) -> f64 {
    let place = long / n as f64;
    let free = (0.5 * place - half - 0.01).max(0.0);
    let edge = half + 0.06;
    let middle = (i as f64 + 0.5) * place + (2.0 * at - 1.0) * free;
    middle.clamp(edge, long - edge) - 0.5 * long
}

/// Every pair that is there at `t` seconds with its lids at all open.
fn pairs(t: f64, c: &Canvas) -> Vec<Pair> {
    let (across, down) = (places(c.ax), places(c.ay));
    let mut found = Vec::new();
    for k in 0..across * down {
        let turn = t / ROUND + k as f64 * APART;
        let (nth, since) = (turn.floor() as i64, turn.rem_euclid(1.0) * ROUND);
        let open = lids(since);
        if open <= 0.0 {
            continue;
        }
        // Who comes, where to and how big is settled anew each time, while nobody is there.
        let chance = |what: i64| hash(k as i64 + 1, nth, what);
        let (i, j) = (k % across, k / across);
        let sort = &SORTS[((i + 2 * j) as i64 + nth).rem_euclid(4) as usize];
        let r = (0.036 + 0.02 * chance(2)) * sort.size;
        let side = if chance(5) < 0.5 { 1.0 } else { -1.0 };
        found.push(Pair {
            sort,
            at: (
                settle(i, across, c.ax, 2.4 * r, chance(3)),
                settle(j, down, c.ay, 1.6 * r, chance(4)),
            ),
            r,
            open,
            aside: side * gaze(since) * sort.glance,
        });
    }
    found
}

/// Draws one eye of `pair` into `dots`: the left one for `side` -1, the right one for 1.
fn eye(dots: &mut [[f64; 3]], c: &Canvas, pair: &Pair, side: f64) {
    let (sort, r) = (pair.sort, pair.r);
    let x = pair.at.0 + side * SET_APART * r;
    let at = (x / c.ax + 0.5, pair.at.1 / c.ay + 0.5);
    let (sin, cos) = (sort.tilt * side).sin_cos();
    let wide = pair.open * sort.widest;
    // The last sliver between the lids goes out as they meet.
    let parted = smoothstep(0.0, 0.12, pair.open);
    c.around(at, (GLOW * r, GLOW * r), |i, dx, dy| {
        let (dx, dy) = (dx / r, dy / r);
        let far = dx * dx + dy * dy;
        if far >= GLOW * GLOW {
            return;
        }
        let (a, b) = (dx * cos + dy * sin, dy * cos - dx * sin);
        // The lids meet a little under the middle, along a line that sags.
        let arc = (1.0 - a * a).max(0.0).powf(sort.curve);
        let shut = 0.12 * arc;
        let upper = shut - (sort.up * arc + shut) * wide;
        let lower = shut + (sort.low * arc - shut) * wide;
        let inside = (b - upper).min(lower - b).min(1.0 - a.abs());
        let lit = cover(inside * r, c.px) * parted;
        let halo = 0.09 * pair.open * (-far / 1.7).exp();
        // The colour is the eye's own and stays put: only the pupil moves over it.
        let body = 0.5 + 0.5 * (-(a * a + b * b) / 0.6).exp();
        let (pw, ph) = sort.pupil;
        let off = ((a - pair.aside) / pw).hypot(b / ph);
        let pupil = cover((1.0 - off) * pw * r, c.px);
        let glint = cover((0.15 - (a + 0.3).hypot(b + 0.3)) * r, c.px);
        for ((dot, color), white) in dots[i].iter_mut().zip(sort.color).zip(GLINT) {
            let iris = color * body * (1.0 - 0.96 * pupil);
            *dot += (iris + (white - iris) * glint) * lit + color * halo * (1.0 - lit);
        }
    });
}

/// Draws the look at `t` seconds. With music the eyes shine a little less between beats.
pub(super) fn draw(t: f64, c: Canvas, color: [f32; 4], pulse: AudioPulse) -> Frame {
    let heard = (2.0 * f64::from(pulse.env.max(pulse.bass))).min(1.0);
    let level = 1.0 - DIP * heard * (1.0 - f64::from(pulse.beat_hit));
    let mut dots = c.dots();
    for pair in pairs(t, &c) {
        eye(&mut dots, &c, &pair, -1.0);
        eye(&mut dots, &c, &pair, 1.0);
    }
    let dots = Arc::new(dots);
    let wide = c.w as usize;
    let drawn = {
        let dots = Arc::clone(&dots);
        c.paint(color, move |x, y| {
            let (u, v) = c.uv(x, y);
            let kept = level * c.vignette(u, v);
            dots[y as usize * wide + x as usize].map(|d| d * kept)
        })
    };
    scratch::give_dots(dots);
    drawn
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "eyes_in_the_dark_tests.rs"]
mod tests;
