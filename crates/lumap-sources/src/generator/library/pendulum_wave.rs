//! Pendulum wave: twelve weights on strings from one point of the picture's top edge, let go
//! together (the dial makes them six to eighteen). Each is hung as short as its swing needs, so
//! they fall out of step into snakes and strands and are back in one line every half minute (with
//! more than twelve every minute: at the half the rest stand opposite, in a line of their own). A
//! pure function of the time and the music's [`AudioPulse`]; everything but the weights and
//! their strings is true black.
//!
//! The strings leave from one point, so each weight keeps to an arc of its own and no two ever
//! cross the same place. A place is lit up only by its own weight, twice a swing, and
//! [`GeneratorKind::safe_speed`] holds the fastest weight to one swing a second.

use super::super::canvas::{cover, Canvas};
use super::super::scratch;
use crate::{AudioPulse, Frame};
use lumap_core::project::GeneratorKind;
use std::f64::consts::TAU;
use std::sync::Arc;

/// How many weights hang in a set unless the dial says otherwise.
const WEIGHTS: usize = 12;
/// How long a round lasts, in seconds: from the twelve in line until they are again.
const ROUND: f64 = 30.0;
/// How many swings the longest makes in a round; each shorter one of the twelve makes one more,
/// so the shortest makes 23. The look's speed is held by that one.
const FIRST: f64 = 12.0;
/// How big a weight is, from its middle to its edge, in the square measure.
const SIZE: f64 = 0.025;
/// The most of the gap to the nearest other arc of the twelve one of them may fill on its side:
/// under a half, so the arcs stay apart where the short ones hang close together.
const FILL: f64 = 0.42;
/// How much of the room the twelve leave between them a weight past the twelfth may fill.
const ROOM: f64 = 0.8;
/// How much is left dark between the furthest a weight goes and the picture's edge.
const MARGIN: f64 = 0.03;
/// The furthest a string leans, in radians.
const LEAN: f64 = 0.55;
/// A picture this many times as wide as it is tall has three sets side by side.
const SHELF: f64 = 2.5;
/// How much later than the set before it each set on a shelf starts, in seconds.
const LATER: f64 = 10.0;
/// How bright a string is: well under a tenth of full light, so it is no flash as it goes by.
const STRING: f64 = 0.14;
/// How bright a weight is; the rest is for music, as it passes the middle. So little is left that
/// music coming or going, however suddenly, changes no place by a tenth of full light.
const RESTING: f64 = 0.9;
/// The swell of the music that brightens the weights in full. It is low because a look with a
/// rate of its own is told of the music softly, never over 0.075.
const HEARD: f64 = 0.06;

/// The set's colours from the shortest weight to the longest.
const AMBER: [f64; 3] = [1.0, 0.62, 0.2];
const ROSE: [f64; 3] = [0.95, 0.34, 0.46];
const BLUE: [f64; 3] = [0.3, 0.52, 1.0];

/// One weight on its string.
#[derive(Clone, Copy)]
struct Weight {
    /// How long its string is, in the square measure.
    long: f64,
    /// From its middle to its edge.
    size: f64,
    /// Swings in a round.
    swings: f64,
    color: [f64; 3],
}

/// The colour of a weight `up` the set: blue for the longest (0), through rose, to amber for the
/// shortest (1).
fn tone(up: f64) -> [f64; 3] {
    let (from, to, part) = if up < 0.5 {
        (BLUE, ROSE, 2.0 * up)
    } else {
        (ROSE, AMBER, 2.0 * up - 1.0)
    };
    std::array::from_fn(|k| from[k] + (to[k] - from[k]) * part)
}

/// The `count` weights of a set whose longest string is `longest`, longest first.
///
/// How long a weight's string is, how big it is and how it swings never depend on how many
/// there are, so one more or one less lights no place but its own. (A size that made room for a
/// new neighbour lit places at its edge a fourth time in a second.) Only the tints of the first
/// twelve shift a little while there are fewer, to run from blue to amber whatever the count. The
/// twelve make 12 to 23 swings in a round; each past the twelfth hangs in the wide gaps between
/// the long ones, as big as they leave room for, and makes half a swing more than the one above.
fn set(longest: f64, count: usize) -> Vec<Weight> {
    let mut swings: Vec<f64> = (0..count)
        .map(|i| {
            if i < WEIGHTS {
                FIRST + i as f64
            } else {
                FIRST + (i - WEIGHTS) as f64 + 0.5
            }
        })
        .collect();
    swings.sort_by(f64::total_cmp);
    // As the square of the time a swing takes, which is what a real one needs.
    let long = |swings: f64| longest * (FIRST / swings).powi(2);
    let most = (count.min(WEIGHTS) - 1) as f64;
    let shortest = FIRST + (WEIGHTS - 1) as f64;
    // How big one of the twelve is: by the gap to the next shorter, which is its smaller one.
    let whole = |swings: f64| {
        let next = if swings < shortest {
            swings + 1.0
        } else {
            swings - 1.0
        };
        SIZE.min(FILL * (long(swings) - long(next)).abs())
    };
    let weight = |own: f64| {
        // The room between the arc of this one and the edge of the one of the twelve at `other`.
        let room = |other: f64| (long(own) - long(other)).abs() - whole(other);
        let between = own.fract() > 0.0;
        Weight {
            long: long(own),
            size: if between {
                SIZE.min(ROOM * room(own - 0.5).min(room(own + 0.5)))
            } else {
                whole(own)
            },
            swings: own,
            color: tone((own - FIRST) / most),
        }
    };
    swings.into_iter().map(weight).collect()
}

/// How far a weight making `swings` in a round is out at time `t`, from 1 (where it was let go)
/// through 0 (hanging straight) to -1. Two rounds are a whole number of swings for every weight.
fn swing(swings: f64, t: f64) -> f64 {
    (TAU * swings * t.rem_euclid(2.0 * ROUND) / ROUND).cos()
}

/// Draws the string of a weight into `dots`: two pixels wide, from the top edge at `from`
/// (across, in the square measure) down to `long`, leaning by `lean`.
fn hang(dots: &mut [[f64; 3]], c: &Canvas, from: f64, lean: f64, weight: &Weight) {
    let (sin, cos) = lean.sin_cos();
    let slope = sin / cos;
    let end = weight.long * cos;
    let reach = 1.5 / cos;
    for y in 0..c.h {
        let down = (f64::from(y) + 0.5) * c.px;
        if down > end {
            break;
        }
        // Where the string is on this row, in pixels.
        let at = (from + down * slope) / c.px;
        let right = ((at + reach).ceil() as u32).min(c.w);
        for x in (at - reach).floor() as u32..right {
            let off = (f64::from(x) + 0.5 - at).abs() * cos;
            let lit = STRING * cover(1.0 - off, 1.0);
            let dot = &mut dots[y as usize * c.w as usize + x as usize];
            for (part, ink) in dot.iter_mut().zip(weight.color) {
                *part = part.max(lit * ink);
            }
        }
    }
}

/// Draws the look at time `t` with its dial, the number of weights, at `dial`. With music each
/// weight rings a little brighter as it passes the middle, by how loud the last bar has been; a
/// beat alone changes nothing.
pub(super) fn draw(
    t: f64,
    c: Canvas,
    color: [f32; 4],
    pulse: AudioPulse,
    dial: Option<f32>,
) -> Frame {
    let count = GeneratorKind::PendulumWave
        .dial()
        .map_or(WEIGHTS, |d| d.value(dial) as usize);
    let sets = if c.ax >= SHELF { 3 } else { 1 };
    let each = c.ax / f64::from(sets);
    let longest = c.ay - SIZE - MARGIN;
    let furthest = ((0.5 * each - SIZE - MARGIN) / longest)
        .clamp(0.0, 1.0)
        .asin()
        .min(LEAN);
    let ring = (f64::from(pulse.bass) / HEARD).min(1.0);
    let weights = set(longest, count);
    let mut dots = c.dots();
    for k in 0..sets {
        let from = (f64::from(k) + 0.5) * each;
        let now = t - LATER * f64::from(k);
        for w in &weights {
            let out = swing(w.swings, now);
            let lean = furthest * out;
            hang(&mut dots, &c, from, lean, w);
            let (sin, cos) = lean.sin_cos();
            let at = ((from + w.long * sin) / c.ax, w.long * cos / c.ay);
            let lit = RESTING + (1.0 - RESTING) * ring * (1.0 - out * out);
            let reach = w.size + c.px;
            c.around(at, (reach, reach), |i, dx, dy| {
                let off = dx.hypot(dy);
                let shade = 1.0 - 0.3 * (off / w.size).min(1.0).powi(2);
                let body = lit * shade * cover(w.size - off, c.px);
                for (part, ink) in dots[i].iter_mut().zip(w.color) {
                    *part = part.max(body * ink);
                }
            });
        }
    }
    let dots = Arc::new(dots);
    let wide = c.w as usize;
    let drawn = {
        let dots = Arc::clone(&dots);
        c.paint(color, move |x, y| dots[y as usize * wide + x as usize])
    };
    scratch::give_dots(dots);
    drawn
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
#[path = "pendulum_wave_tests.rs"]
mod tests;
