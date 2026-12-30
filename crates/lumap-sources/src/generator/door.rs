//! *Somebody's in there*: warm light leaking out all round a closed door, as if a bright room
//! were behind it, and now and then the shadows of two feet going past in the gap along the
//! floor. With music there is a party in there: the light pumps with the bass, flares on each
//! beat and turns party colours, and many feet shuffle; when the song stops it is one lamp
//! again.
//!
//! It is drawn on the surface `lumap_core::behind_door` grows round the door, which reaches
//! [`REACH`] door widths past each side and the same number of pixels past the top and the
//! bottom. So the door sits in the middle of the picture with a margin of the same size all
//! round, and the light is drawn outwards from there: nothing at all inside the door or within
//! a pixel and a half of its edge (the door's own surface draws black over it anyway), the most
//! at the gap along the floor, less up the sides and least over the top, all of it gone before
//! the picture's edge.
//!
//! What it costs: a handful of comparisons a pixel, a few smooth steps in the band round the
//! door, and nothing at all in the door, which is most of the picture.

use super::canvas::{smoothstep, Canvas};
use super::hash;
use crate::{AudioPulse, Frame};
use lumap_core::behind_door::REACH;
use lumap_core::project::{Dial, GeneratorKind};
use std::f64::consts::TAU;

/// How far past the door's edge the light starts, in pixels of the picture: the door's black
/// is drawn over its edge, and a picture sampled between pixels would carry light onto it.
const DEAD: f64 = 1.5;

/// How bright, and how far, the light goes from each side, beside the spill the dial sets: the
/// gap along the floor is the brightest and reaches furthest, the top the least.
const FLOOR: (f64, f64) = (1.0, 1.25);
const SIDES: (f64, f64) = (0.55, 1.0);
const TOP: (f64, f64) = (0.35, 0.75);

/// How often somebody walks past while nothing plays, in seconds at speed 1, and how long it
/// takes them: in from one side, a pause, and out the far side.
pub(super) const WALK_EVERY: f64 = 14.0;
pub(super) const WALK_TAKES: f64 = 7.0;
/// Steps a second while walking.
const STEPS: f64 = 1.8;
/// How many more people shuffle about in there at a party.
const DANCERS: usize = 4;

/// How much darker the gap is under a foot.
const FOOT_DARK: f64 = 0.85;

/// The party's colours, one after another every two seconds.
const PARTY: [[f64; 3]; 5] = [
    [1.0, 0.3, 0.6],
    [0.3, 0.6, 1.0],
    [0.5, 1.0, 0.4],
    [1.0, 0.6, 0.2],
    [0.7, 0.35, 1.0],
];

/// The door in the picture, in the square measure: half its width and height, and how far
/// the light may spill from it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Door {
    pub(super) hx: f64,
    pub(super) hy: f64,
    /// How far the light goes from the sides at most.
    pub(super) spill: f64,
}

impl Door {
    /// Where the door is on canvas `c`, the light spilling `percent` % of its width.
    pub(super) fn on(c: &Canvas, percent: f64) -> Option<Self> {
        let margin = c.ax * REACH / (1.0 + 2.0 * REACH);
        let (hx, hy) = (0.5 * c.ax - margin, 0.5 * c.ay - margin);
        // The furthest-reaching side must fade out before the picture's edge.
        let most = (0.85 * margin - DEAD * c.px) / FLOOR.1;
        let spill = (percent / 100.0 * 2.0 * hx).min(most);
        (hx > 0.0 && hy > 0.0 && spill > 0.0).then_some(Self { hx, hy, spill })
    }

    /// How far across from the door's middle somebody walking past starts and ends: far enough
    /// that neither their feet's shadows nor their body's shows yet.
    pub(super) fn off(self) -> f64 {
        1.25 * self.hx + 1.5 * self.spill * FLOOR.1
    }
}

/// How much of the lamp's light a body crossing in front of it inside takes away at most from
/// the sides and the top. Seen alone where the floor gap is out of the projector's reach (the
/// light's surface masks that side off), so somebody still passes.
const BODY_DARK: f64 = 0.6;

/// Somebody inside between the lamp and the door: where across (square measure, 0 the door's
/// middle) and how much of them is in front of it (0 while still beside the door, to 1).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Body {
    pub(super) x: f64,
    pub(super) there: f64,
}

impl Body {
    /// The body of whoever `feet` belong to.
    pub(super) fn of(feet: Feet, door: Door) -> Self {
        let off = door.off();
        Self {
            x: feet.x,
            // Gone well before the edge of the walk, so a step's sway out there shows nothing.
            there: 1.0 - smoothstep(0.7 * off, 0.9 * off, feet.x.abs()),
        }
    }

    /// How much light gets past the body over the top at `px`, and down the side at `px` (its
    /// sign says which) at height `py`: a soft shadow along the top line where they are, and
    /// down a side line, the lower part most, as they pass close to it.
    #[inline]
    pub(super) fn past(self, px: f64, py: f64, door: Door, top: bool) -> f64 {
        let wide = 0.35 * door.hx;
        let near = |d: f64| (-(d / wide) * (d / wide)).exp();
        let dark = if top {
            near(px - self.x)
        } else {
            let side = px.signum() * door.hx;
            near(self.x - side) * smoothstep(-door.hy, -0.3 * door.hy, py)
        };
        1.0 - BODY_DARK * self.there * dark
    }
}

/// How the light falls off `d` from the door's edge over `reach`: nothing within [`DEAD`]
/// pixels, then brightest in the gap itself, a softer glow further out, and nothing `reach`
/// past the dead pixels.
#[inline]
fn fall(d: f64, reach: f64, px: f64) -> f64 {
    let e = d - DEAD * px;
    if e <= 0.0 {
        return 0.0;
    }
    let x = (e / reach).clamp(0.0, 1.0);
    let glow = (1.0 - x) * (1.0 - x) * (0.4 + 0.6 * (-6.0 * x).exp());
    glow * smoothstep(0.0, px, e)
}

/// A pair of feet: where they are across the door (square measure, 0 its middle), how far
/// apart, and how dark each one's shadow is (a lifted foot lets more light by).
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Feet {
    pub(super) x: f64,
    pub(super) apart: f64,
    pub(super) dark: [f64; 2],
}

/// The one who walks past at `t` (seconds on the look's clock), if anyone is: in from one side
/// to a place across the door, a pause, and on out the other side.
pub(super) fn walker(t: f64, door: Door) -> Option<Feet> {
    let slot = (t / WALK_EVERY).floor() as i64;
    let start = slot as f64 * WALK_EVERY + hash(slot, 71, 3) * (WALK_EVERY - WALK_TAKES);
    let gone = (t - start) / WALK_TAKES;
    if !(0.0..1.0).contains(&gone) {
        return None;
    }
    let way = if hash(slot, 73, 5) < 0.5 { 1.0 } else { -1.0 };
    let off = door.off();
    let stop = (hash(slot, 79, 11) - 0.5) * door.hx;
    let (x, moving) = if gone < 0.35 {
        let k = smoothstep(0.0, 0.35, gone);
        (-way * off + (stop + way * off) * k, 1.0)
    } else if gone < 0.6 {
        (stop, 0.0)
    } else {
        let k = smoothstep(0.6, 1.0, gone);
        (stop + (way * off - stop) * k, 1.0)
    };
    Some(feet(x, t * STEPS, moving, door, 1.0))
}

/// Two feet at `x`, `step` steps into a walk: while `moving`, one lifts as the other is down.
fn feet(x: f64, step: f64, moving: f64, door: Door, depth: f64) -> Feet {
    let swing = (TAU * step).sin();
    let lift = |s: f64| 1.0 - 0.5 * moving * s.max(0.0);
    Feet {
        x: x + 0.04 * door.hx * moving * swing,
        apart: 0.22 * door.hx,
        dark: [depth * lift(swing), depth * lift(-swing)],
    }
}

/// The people dancing at a party (`party` 0 to 1 is how much of one there is).
fn dancers(t: f64, door: Door, party: f64) -> [Option<Feet>; DANCERS] {
    std::array::from_fn(|k| {
        (party > 0.0).then(|| {
            let k = k as i64;
            let home = (hash(k, 83, 13) - 0.5) * 1.6 * door.hx;
            let sway = 0.25 * door.hx * (t * (0.6 + 0.5 * hash(k, 89, 17)) + k as f64).sin();
            feet(home + sway, t * 2.0 + 0.37 * k as f64, 1.0, door, party)
        })
    })
}

/// How much light gets past the feet at `px` (square measure across) in the gap along the floor,
/// `below` under the door's bottom edge: a foot's shadow widens a little as it falls out from
/// the gap.
#[inline]
fn past_feet(px: f64, below: f64, door: Door, all: &[Option<Feet>]) -> f64 {
    let half = 0.06 * door.hx;
    let mut light = 1.0;
    for f in all.iter().flatten() {
        for (side, dark) in [(-0.5, f.dark[0]), (0.5, f.dark[1])] {
            let off = (px - f.x - side * f.apart).abs();
            let edge = half + 0.4 * below;
            let shade = 1.0 - smoothstep(0.7 * edge, edge + 0.3 * half, off);
            light *= 1.0 - FOOT_DARK * dark * shade;
        }
    }
    light
}

/// The light at `(px, py)` (square measure) round `door`, before its colour: none inside the
/// door, the gap's light below it with the feet's shadows, the sides' and the top's.
#[inline]
fn lit(px: f64, py: f64, door: Door, pixel: f64, feet: &[Option<Feet>], body: Option<Body>) -> f64 {
    let (dx, dy) = (px.abs() - door.hx, py.abs() - door.hy);
    if dx <= 0.0 && dy <= 0.0 {
        return 0.0;
    }
    let s = door.spill;
    // Each side's light reaches a little way round the door's corners, then fades.
    let round = |o: f64, reach: f64| 1.0 - smoothstep(0.0, 0.6 * reach, o.max(0.0));
    let mut v = 0.0;
    let past = |top: bool| body.map_or(1.0, |b| b.past(px, py, door, top));
    if dx > 0.0 {
        v += SIDES.0 * fall(dx, s * SIDES.1, pixel) * round(dy, s * SIDES.1) * past(false);
    }
    if dy > 0.0 && py > 0.0 {
        let gap = FLOOR.0 * fall(dy, s * FLOOR.1, pixel) * round(dx, s * FLOOR.1);
        if gap > 0.0 {
            v += gap * past_feet(px, dy, door, feet);
        }
    } else if dy > 0.0 {
        v += TOP.0 * fall(dy, s * TOP.1, pixel) * round(dx, s * TOP.1) * past(true);
    }
    v.min(1.0)
}

/// The spill the look draws with its dial at `dial` (`None`: its default), in % of the door's
/// width.
pub(super) fn percent(dial: Option<f32>) -> f64 {
    GeneratorKind::SomebodysInThere
        .dial()
        .map_or(10.0, |d: Dial| d.value(dial))
}

/// Draws the light round the door at `t` (seconds on the look's own clock, so its speed is how
/// busy it is in there) with its dial at `dial`, tinted `color` while nothing plays.
pub(super) fn light(
    t: f64,
    c: Canvas,
    color: [f32; 4],
    pulse: AudioPulse,
    dial: Option<f32>,
) -> Frame {
    let Some(door) = Door::on(&c, percent(dial)) else {
        return c.paint(color, |_, _| [0.0; 3]);
    };
    let pulse = pulse.clamped();
    // Follows the eased bass alone, not raw env, so short drum hits cannot flash the door.
    let party = smoothstep(0.02, 0.25, f64::from(pulse.bass));
    let lamp = color.map(|v| f64::from(v.clamp(0.0, 1.0)));
    let hue = PARTY[((t * 0.5).floor() as i64).rem_euclid(PARTY.len() as i64) as usize];
    // The lamp's light stirs slowly, as if somebody moves about in the room: under a quarter
    // of a change a second, never a flicker.
    let stir = 0.82 + 0.09 * (1.0 + (1.3 * t + 0.7 * (0.37 * t).sin()).sin());
    let gain = stir
        * (1.0 - 0.3 * party
            + party * (0.3 * f64::from(pulse.bass) + 0.35 * f64::from(pulse.beat_hit)));
    let ink: [f64; 3] = std::array::from_fn(|i| gain * (lamp[i] + (hue[i] - lamp[i]) * party));
    let mut all = [None; DANCERS + 1];
    all[0] = walker(t, door);
    let body = all[0].map(|f| Body::of(f, door));
    all[1..].copy_from_slice(&dancers(t, door, party));
    let edge = c.ax * REACH / (1.0 + 2.0 * REACH);
    c.paint([1.0, 1.0, 1.0, color[3]], move |x, y| {
        let (u, v) = c.uv(x, y);
        let (px, py) = c.sq(u, v);
        let l = lit(px, py, door, c.px, &all, body);
        if l <= 0.0 {
            return [0.0; 3];
        }
        let fade = smoothstep(0.0, 0.1 * edge, c.border(u, v));
        ink.map(|k| k * l * fade)
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
#[path = "door_tests.rs"]
mod tests;
