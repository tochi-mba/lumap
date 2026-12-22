//! Stepping feet: an orange block and an indigo one glide side by side over a striped floor,
//! at one steady speed, and seem to take turns like feet. Then the stripes fade away, and
//! everybody sees that they were never out of step; the stripes come back, and they walk again.
//!
//! Why it works: the eye judges how fast an edge moves by how much it stands out. The orange
//! foot gives as much light as a lit stripe and the indigo one nearly as little as a dark one,
//! so whenever one stands out from the stripe under its edges the other does not. That needs
//! both ends of a foot to meet the same kind of stripe at the same moment: a foot is a whole
//! number of pairs of stripes long.
//!
//! Why it is safe to light a room with, whatever the music does. The song dims a look by at
//! most three tenths (`AudioPulse::pump`), which leaves over 0.44 of a colour's light. Nothing
//! here gives more than 0.14 of full light, so the song alone can never lift a place by a tenth,
//! and a place that goes from dark to lit rises by a tenth once, however the song flickers
//! meanwhile. What is left is the feet, which come by every `APART` pairs (at speed 10, every
//! 0.63 s: twice in a second), and the stripes coming back, once a round (2.2 s at speed 10).

use super::super::canvas::{cover, Canvas};
use super::{mix, smooth, stripes, PERI};
use crate::Frame;

/// A lit stripe.
const LIT: [f64; 3] = [PERI[0] * 0.7, PERI[1] * 0.7, PERI[2] * 0.7];
/// The foot that is as light as a lit stripe.
const ORANGE: [f64; 3] = [0.72, 0.25, 0.05];
/// The foot that is nearly as dark as a dark stripe.
const INDIGO: [f64; 3] = [0.09, 0.08, 0.50];

/// About how wide a dark and a lit stripe are together, in the picture's short side: as near to
/// it as lets a whole number of them fit along the floor.
const PAIR: f64 = 0.125;
/// How far the feet go in a second, in pairs of stripes: a step each a pair.
const PACE: f64 = 1.12;
/// How far behind one another two couples of feet walk, in pairs of stripes.
const APART: f64 = 7.0;
/// Half as long as a foot is, in pairs of stripes. Twice this must be a whole number.
const HALF_LONG: f64 = 1.0;
/// Half as wide as a foot is, how far its middle is from the middle of the floor, and how round
/// its corners are, in the picture's short side.
const HALF_WIDE: f64 = 0.1;
const ASIDE: f64 = 0.19;
const CORNER: f64 = 0.04;

/// How long a round is, in seconds. The stripes are there for the first 14, take a second and a
/// half to go and as long to come back, and are gone for five between.
const ROUND: f64 = 22.0;

/// How much of the stripes is there at time `t`.
fn floor_there(t: f64) -> f64 {
    let into = t.rem_euclid(ROUND);
    1.0 - smooth(14.0, 15.5, into) * (1.0 - smooth(20.5, ROUND, into))
}

/// Draws the look: the feet walk along the picture's long side, up a door or a square and to
/// the right along a wall, and keep their shape and size on any of them.
pub(super) fn draw(t: f64, c: Canvas, color: [f32; 4]) -> Frame {
    let sideways = c.w > c.h;
    let long = if sideways { c.ax } else { c.ay };
    let pair = long / (long / PAIR).round();
    let there = floor_there(t);
    // The indigo foot lightens as the stripes go, so that both are plain to see on the black.
    let dark_foot = mix(LIT, INDIGO, there);
    let walked = (1.0 + t * PACE).rem_euclid(APART);
    c.paint(color, move |x, y| {
        let (u, v) = c.uv(x, y);
        let (along, across) = if sideways {
            (u * c.ax, v - 0.5)
        } else {
            ((1.0 - v) * c.ay, u - 0.5)
        };
        // Half a stripe of black at either end of the floor.
        let stripe = there * stripes(2.0 * along / pair + 0.5, 2.0 * c.px / pair);
        let ground = LIT.map(|part| part * stripe);
        // How far this is, along the floor, from the middle of the nearest couple of feet.
        let half = 0.5 * APART;
        let from_couple = ((along / pair - walked + half).rem_euclid(APART) - half).abs() * pair;
        let past_end = from_couple - (HALF_LONG * pair - CORNER);
        let foot = |middle: f64| {
            let past_side = (across - middle).abs() - (HALF_WIDE - CORNER);
            let outside = past_end.max(0.0).hypot(past_side.max(0.0))
                + past_end.max(past_side).min(0.0)
                - CORNER;
            cover(-outside, c.px)
        };
        mix(mix(ground, ORANGE, foot(-ASIDE)), dark_foot, foot(ASIDE))
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
#[path = "stepping_feet_tests.rs"]
mod tests;
