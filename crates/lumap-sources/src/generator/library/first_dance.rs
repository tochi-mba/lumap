//! First dance: a gold and a silver pair of footprints walk towards each other from the two
//! ends of the surface, meet in the middle and dance, turning slowly as they go round. Each
//! print glows up as its foot lands and fades over four beats. Now and then small paw prints
//! run straight through.
//!
//! Everything is counted in beats, [`BEATS_PER_SECOND`] of them at speed 1, so a look held on a
//! song's beats steps on them. Where a foot lands depends only on which beat it is, never on
//! how the show got there.
//!
//! Set fast, a foot comes down in the same place many times a second. What makes that safe is
//! how it is drawn: no place ever gives a tenth of full light, so whatever the speed, the dial
//! or the music does, none of it is a flash ([`GOLD`]). Added to a lit picture under it a print
//! can lift a place by more than that; what holds there is that prints are small, and never light
//! as much as a quarter of the surface.
//!
//! The dancers are worked out with the surface's long side across, whichever way it lies, and
//! turned a quarter for a tall one: `(along, over)` from the middle, in units of its short side.

use super::super::canvas::{cover, smoothstep, Canvas};
use super::super::scratch;
use crate::{AudioPulse, Frame};
use lumap_core::project::GeneratorKind;
use std::f64::consts::{PI, TAU};
use std::sync::Arc;

/// How many beats there are in a second at speed 1: ninety a minute, as
/// [`GeneratorKind::cycle`] has it.
const BEATS_PER_SECOND: f64 = 1.5;
/// How many beats the two walk before they dance: whole bars whether counted in threes or fours.
const WALK: i64 = 24;
/// How long a shoe is: a real one on a floor about two and a half metres across.
const SHOE: f64 = 0.11;
/// How far a foot is to the side of its dancer's middle.
const HIP: f64 = 0.032;
/// How far each dancer stands from the middle of the couple.
const APART: f64 = 0.085;
/// How far from the ends of the surface the walk starts.
const START_IN: f64 = 0.15;
/// How far from the edge the middle of the couple stays: the widest step, half a shoe, and the
/// edge that fades to black.
const REACH: f64 = 0.28;
/// How many beats the couple takes to turn once on the spot.
const TURN: f64 = 48.0;
/// How many beats the couple takes to go once round the surface.
const ROUND: f64 = 96.0;
/// How many beats a print glows up before its foot is down, and how many it takes to fade.
const LAND: f64 = 0.35;
const FADE: f64 = 4.0;
/// How far the soft glow round a print goes, and how bright it is beside the print.
const GLOW: f64 = 0.09;
const GLOW_GAIN: f64 = 0.14;

/// How many beats pass between two runs of the paws, and how far into that a run begins.
const PAWS_EVERY: f64 = 180.0;
const PAWS_AT: f64 = 120.0;
/// How many paw prints cross the surface, how many beats after each other they land, and how
/// many each takes to fade.
const PAWS: usize = 20;
const PAW_GAP: f64 = 0.4;
const PAW_FADE: f64 = 2.0;
/// How long a paw print is, and how far to the side of its line it lands.
const PAW: f64 = 0.04;
const PAW_SIDE: f64 = 0.022;

/// The first dancer's prints, the second's and the paws'. Where prints cross, each part of the
/// light is the brightest of theirs, so it is the brightest red, green and blue of all three
/// together that stay under a tenth of full light: a rise of less than that is not a flash.
/// Nothing below makes a print brighter than its ink. A brighter ink here is a flash at speed 10.
const GOLD: [f64; 3] = [0.44, 0.285, 0.07];
const SILVER: [f64; 3] = [0.27, 0.285, 0.36];
const COPPER: [f64; 3] = [0.36, 0.19, 0.11];

/// Which of the first dancer's feet a step is.
const LEFT: f64 = -1.0;
const RIGHT: f64 = 1.0;

/// One step of a dance: the beat it lands on, the first dancer's foot, and where that dancer
/// then stands, to their right and forward of where the couple's middle is.
type Step = (f64, f64, (f64, f64));

/// A dance: its steps and how many beats they take before they come round. Left and right take
/// turns all the way through, and from the last step to the first.
struct Dance {
    steps: &'static [Step],
    beats: f64,
}

/// The dances in the dial's order.
static DANCES: [Dance; 3] = [
    // The box step: forward, side, close; back, side, close.
    Dance {
        steps: &[
            (0.0, LEFT, (-0.035, 0.035)),
            (1.0, RIGHT, (0.035, 0.035)),
            (2.0, LEFT, (0.035, 0.035)),
            (3.0, RIGHT, (0.035, -0.035)),
            (4.0, LEFT, (-0.035, -0.035)),
            (5.0, RIGHT, (-0.035, -0.035)),
        ],
        beats: 6.0,
    },
    // A slow rock: forward, in place, back, in place.
    Dance {
        steps: &[
            (0.0, LEFT, (0.0, 0.06)),
            (1.0, RIGHT, (0.0, 0.0)),
            (2.0, LEFT, (0.0, -0.06)),
            (3.0, RIGHT, (0.0, 0.0)),
        ],
        beats: 4.0,
    },
    // Side, rock back, in place, cha-cha; side, rock forward, in place, cha-cha.
    Dance {
        steps: &[
            (0.0, LEFT, (-0.05, 0.0)),
            (1.0, RIGHT, (-0.05, -0.055)),
            (2.0, LEFT, (-0.05, 0.0)),
            (3.0, RIGHT, (0.0, 0.0)),
            (3.5, LEFT, (0.0, 0.0)),
            (4.0, RIGHT, (0.05, 0.0)),
            (5.0, LEFT, (0.05, 0.055)),
            (6.0, RIGHT, (0.05, 0.0)),
            (7.0, LEFT, (0.0, 0.0)),
            (7.5, RIGHT, (0.0, 0.0)),
        ],
        beats: 8.0,
    },
];

/// One footprint on the surface.
#[derive(Debug, Clone, Copy)]
struct Print {
    /// The beat its foot is down on, the walk's first beat being 0.
    landed: f64,
    /// Whether it is the first dancer's.
    gold: bool,
    /// [`LEFT`] or [`RIGHT`].
    foot: f64,
    at: (f64, f64),
    /// Which way its toes point, one long.
    toes: (f64, f64),
}

/// Renders the look at `t` seconds, with its dial at `dial` (`None`: the waltz). Music it
/// moves with swells every print a little on the beat.
pub(super) fn draw(
    t: f64,
    c: Canvas,
    color: [f32; 4],
    pulse: AudioPulse,
    dial: Option<f32>,
) -> Frame {
    let beat = (t * BEATS_PER_SECOND).max(0.0);
    // Starting again is a little dimmer than dancing, and never black. Never more than 1.
    let gain = (0.7 + 0.3 * smoothstep(0.0, 3.0, beat)) * f64::from(pulse.pump());
    let wide = c.ax >= c.ay;
    let turned = |v: (f64, f64)| if wide { v } else { (-v.1, v.0) };
    let mut dots = c.dots();
    for p in footprints(beat, chosen(dial), c.ax.max(c.ay)) {
        let lit = glow(beat - p.landed, FADE) * gain;
        let ink = if p.gold { GOLD } else { SILVER };
        let toes = turned(p.toes);
        stamp(&c, &mut dots, turned(p.at), GLOW, ink, |dx, dy| {
            let (over, along) = shoe_ways(dx, dy, toes);
            let far = (dx * dx + dy * dy) / (GLOW * GLOW);
            let halo = GLOW_GAIN * (1.0 - far).max(0.0).powi(2);
            lit * sole(over * p.foot / SHOE, along / SHOE, c.px / SHOE).max(halo)
        });
    }
    for (landed, at, way) in paws(beat, c.ax.max(c.ay)) {
        let lit = glow(beat - landed, PAW_FADE) * gain;
        let toes = turned((way, 0.0));
        stamp(&c, &mut dots, turned(at), PAW, COPPER, |dx, dy| {
            let (over, along) = shoe_ways(dx, dy, toes);
            lit * paw(over / PAW, along / PAW, c.px / PAW)
        });
    }
    let dots = Arc::new(dots);
    let across = c.w as usize;
    let drawn = {
        let dots = Arc::clone(&dots);
        c.paint(color, move |x, y| {
            let dot = dots[y as usize * across + x as usize];
            if dot[0] <= 0.0 {
                return dot;
            }
            let (u, v) = c.uv(x, y);
            let kept = c.vignette(u, v);
            dot.map(|d| d * kept)
        })
    };
    scratch::give_dots(dots);
    drawn
}

/// The dance the dial stands at.
fn chosen(dial: Option<f32>) -> &'static Dance {
    let nth = GeneratorKind::FirstDance
        .dial()
        .map_or(1, |d| d.value(dial) as usize);
    &DANCES[nth.clamp(1, DANCES.len()) - 1]
}

/// How bright a print is `age` beats after its foot came down: it glows up just before, and
/// then fades over `fade` beats.
fn glow(age: f64, fade: f64) -> f64 {
    smoothstep(-LAND, 0.0, age) * smoothstep(fade, 0.0, age)
}

/// Lights every pixel within `reach` of `at` with as much of `ink` as `lit` says for how far
/// across and down it is. What is brighter already stays: prints on top of each other are never
/// brighter than one.
fn stamp(
    c: &Canvas,
    dots: &mut [[f64; 3]],
    at: (f64, f64),
    reach: f64,
    ink: [f64; 3],
    lit: impl Fn(f64, f64) -> f64,
) {
    let middle = (at.0 / c.ax + 0.5, at.1 / c.ay + 0.5);
    c.around(middle, (reach, reach), |i, dx, dy| {
        let v = lit(dx, dy);
        for (dot, part) in dots[i].iter_mut().zip(ink) {
            *dot = dot.max(v * part);
        }
    });
}

/// How far `(dx, dy)` is to the right of a foot whose toes point along `toes`, and forward of it.
fn shoe_ways(dx: f64, dy: f64, toes: (f64, f64)) -> (f64, f64) {
    (dy * toes.0 - dx * toes.1, dx * toes.0 + dy * toes.1)
}

/// How much of a pixel a right shoe's print covers, `x` to the right of its middle and `y`
/// towards its toes, a shoe being 1 long: the ball of the foot and the heel, bent a little
/// inwards. `px` is one pixel in the same measure.
fn sole(x: f64, y: f64, px: f64) -> f64 {
    let x = x + 0.22 * y * y - 0.02;
    let part = |middle: f64, wide: f64, long: f64| {
        cover(
            (1.0 - (x / wide).hypot((y - middle) / long)) * wide.min(long),
            px,
        )
    };
    part(0.15, 0.19, 0.35).max(part(-0.345, 0.135, 0.155))
}

/// How much of a pixel a paw print covers, in paws: a pad and four toes.
fn paw(x: f64, y: f64, px: f64) -> f64 {
    let pad = cover((1.0 - (x / 0.34).hypot((y + 0.12) / 0.28)) * 0.28, px);
    [(-0.36, 0.2), (-0.13, 0.42), (0.13, 0.42), (0.36, 0.2)]
        .into_iter()
        .map(|(tx, ty)| cover(0.12 - (x - tx).hypot(y - ty), px))
        .fold(pad, f64::max)
}

/// The direction of `v`, one long; along the surface when it has none.
fn direction(v: (f64, f64)) -> (f64, f64) {
    let long = v.0.hypot(v.1);
    if long > 1e-9 {
        (v.0 / long, v.1 / long)
    } else {
        (1.0, 0.0)
    }
}

/// Where the first dancer is `s` (0 to 1) of the way along their walk on a surface `long`
/// short sides long: from one end, winding in to stand [`APART`] from the middle. The second
/// is always straight across the middle from them.
fn walk(s: f64, long: f64) -> (f64, f64) {
    let angle = PI + TAU / long * s;
    let from = |half: f64| (half - START_IN) * (1.0 - s) + APART * s;
    (from(0.5 * long) * angle.cos(), from(0.5) * angle.sin())
}

/// Every footprint still lit at `beat`, on a surface `long` short sides long.
fn footprints(beat: f64, dance: &Dance, long: f64) -> Vec<Print> {
    let mut prints = Vec::with_capacity(16);
    // The walk: a step a beat. The two before the first beat are where each of them waits.
    let first = ((beat - FADE).floor() as i64).max(-2);
    let last = ((beat + LAND).ceil() as i64).min(WALK - 1);
    for k in first..=last {
        let s = (k + 1).max(0) as f64 / WALK as f64;
        let at = walk(s, long);
        let (behind, ahead) = (
            walk((s - 0.01).max(0.0), long),
            walk((s + 0.01).min(1.0), long),
        );
        let on = direction((ahead.0 - behind.0, ahead.1 - behind.1));
        let to_other = direction((-at.0, -at.1));
        // They look where they are going until, near the end, they look at each other.
        let see = smoothstep(0.7, 1.0, s);
        let toes = direction((
            on.0 + (to_other.0 - on.0) * see,
            on.1 + (to_other.1 - on.1) * see,
        ));
        let foot = if k % 2 == 0 { LEFT } else { RIGHT };
        for (gold, way, foot) in [(true, 1.0, foot), (false, -1.0, -foot)] {
            let (at, toes) = ((way * at.0, way * at.1), (way * toes.0, way * toes.1));
            prints.push(Print {
                landed: k as f64,
                gold,
                foot,
                at: (at.0 - toes.1 * HIP * foot, at.1 + toes.0 * HIP * foot),
                toes,
            });
        }
    }
    // The dance, from where the walk ended.
    let danced = beat - WALK as f64;
    let first = (((danced - FADE) / dance.beats).floor() as i64).max(0);
    let last = ((danced + LAND) / dance.beats).floor() as i64;
    for round in first..=last {
        for &(on, foot, (side, forward)) in dance.steps {
            let landed = round as f64 * dance.beats + on;
            let middle = (
                (0.5 * long - REACH) * (TAU * landed / ROUND).sin(),
                (0.5 - REACH) * (2.0 * TAU * landed / ROUND).sin(),
            );
            let angle = PI + TAU / long + TAU * landed / TURN;
            let toes = (-angle.cos(), -angle.sin());
            // Face to face, the other's opposite foot goes where this one's does.
            for (gold, way) in [(true, 1.0), (false, -1.0)] {
                let (x, y) = (HIP * foot + side, forward - way * APART);
                prints.push(Print {
                    landed: landed + WALK as f64,
                    gold,
                    foot: way * foot,
                    at: (
                        middle.0 - toes.1 * x + toes.0 * y,
                        middle.1 + toes.0 * x + toes.1 * y,
                    ),
                    toes: (way * toes.0, way * toes.1),
                });
            }
        }
    }
    prints.retain(|p| glow(beat - p.landed, FADE) > 0.0);
    prints
}

/// Every paw print still lit at `beat`: the beat it landed on, where it is, and which way along
/// the surface it runs (1 or -1, a run each).
fn paws(beat: f64, long: f64) -> Vec<(f64, (f64, f64), f64)> {
    let run = ((beat - WALK as f64) / PAWS_EVERY).floor();
    if run < 0.0 {
        return Vec::new();
    }
    let begins = WALK as f64 + run * PAWS_EVERY + PAWS_AT;
    let way = if run as i64 % 2 == 0 { 1.0 } else { -1.0 };
    (0..PAWS)
        .map(|n| {
            let along = (n as f64 + 0.5) / PAWS as f64 - 0.5;
            let side = if n % 2 == 0 { -PAW_SIDE } else { PAW_SIDE };
            (begins + n as f64 * PAW_GAP, (way * along * long, side), way)
        })
        .filter(|(landed, ..)| glow(beat - landed, PAW_FADE) > 0.0)
        .collect()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
#[path = "first_dance_tests.rs"]
mod tests;
