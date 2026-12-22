//! Pendulum wave: twelve weights on strings from one point of the picture's top edge, let go
//! together (the dial makes them six to eighteen). Each is hung as short as its swing needs, so
//! they fall out of step into snakes and strands and are back in one line every half minute. A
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
/// How long a round of twelve or fewer lasts, in seconds: from all in line until all are again.
const ROUND: f64 = 30.0;
/// How many swings the shortest of twelve makes in a round.
const MOST: f64 = 23.0;
/// How many swings the longest makes in a round; each shorter one makes one more.
const FIRST: f64 = 12.0;
/// How big a weight is, from its middle to its edge, in the square measure.
const SIZE: f64 = 0.025;
/// The most of the gap to the next weight's arc one may fill on its side: under a half, so the
/// arcs stay apart where the short ones hang close together.
const FILL: f64 = 0.42;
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
/// How bright a weight is; the rest is for music, as it passes the middle.
const RESTING: f64 = 0.85;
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

/// How long the string of weight `i` is when the longest is `longest`: as the square of the
/// time a swing takes, which is what a real one needs.
fn string(i: usize, longest: f64) -> f64 {
    longest * (FIRST / (FIRST + i as f64)).powi(2)
}

/// The colour of weight `i` of `count`: blue for the longest, through rose, to amber for the
/// shortest.
fn tone(i: usize, count: usize) -> [f64; 3] {
    let up = 2.0 * i as f64 / (count - 1) as f64;
    let (from, to, part) = if up < 1.0 {
        (BLUE, ROSE, up)
    } else {
        (ROSE, AMBER, up - 1.0)
    };
    std::array::from_fn(|k| from[k] + (to[k] - from[k]) * part)
}

/// The `count` weights of a set whose longest string is `longest`, longest first.
fn set(longest: f64, count: usize) -> Vec<Weight> {
    let weight = |i: usize| {
        let long = string(i, longest);
        // The nearest arc is the next shorter one's; the shortest has only the one before it.
        let gap = if i + 1 < count {
            long - string(i + 1, longest)
        } else {
            string(i - 1, longest) - long
        };
        Weight {
            long,
            size: SIZE.min(FILL * gap),
            swings: FIRST + i as f64,
            color: tone(i, count),
        }
    };
    (0..count).map(weight).collect()
}

/// How long a round of `count` weights lasts, in seconds. More than twelve take longer, so that
/// the shortest never swings faster than the shortest of twelve: that is the swing the look's
/// speed is held by.
fn round(count: usize) -> f64 {
    let most = FIRST + (count - 1) as f64;
    ROUND * (most / MOST).max(1.0)
}

/// How far a weight making `swings` in a round of `round` seconds is out at time `t`, from 1
/// (where it was let go) through 0 (hanging straight) to -1.
fn swing(swings: f64, round: f64, t: f64) -> f64 {
    (TAU * swings * t.rem_euclid(round) / round).cos()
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
    let round = round(count);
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
            let out = swing(w.swings, round, now);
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
