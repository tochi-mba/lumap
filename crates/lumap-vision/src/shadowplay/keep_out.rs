//! Where a shadow trick may put its light: beside a shadow and where one was, never on anybody.
//!
//! The pixels in somebody's shadow are the ones that land on their body, so a trick drawn there
//! is drawn on them. The camera that finds the shadow is also late, can lose a part of it, and
//! can stop. The rule here is one-sided for that reason: wherever it is not sure that nobody is
//! there, it keeps the light off.
//!
//! * **Never in a shadow**, or within [`KEEP`] of one.
//! * **Never at the height of a head.** Everything above the line under the lowest head
//!   ([`heads_end`]) stays dark across the whole frame, not only near the shadow. Somebody who
//!   walks while the camera is late, and somebody whose head the camera lost, keeps the light
//!   off their face: a head that moves sideways stays above the line, and a shape that lost its
//!   top puts the line lower.
//! * **Only once a place has been clear for a while** ([`WAIT`]), and then slowly, so a shadow
//!   whose edge flickers never makes the light flicker. Light gives way to a shadow at once
//!   and comes back slowly ([`FOLLOWS`]).
//! * **Only while every shadow is accounted for.** One that vanishes, or shrinks at once, may be
//!   somebody the camera lost: all the light goes until that is long ago.
//! * **The rim only round somebody who stands still**, because a late camera sees a walking
//!   person where they were.
//!
//! lumap cannot tell metres from a scan, so distances are shares of the picture's width, worked
//! out for a picture 1.5 m wide. A wider one keeps the light further off.
//!
//! With two projectors that reach the same spot, the second could draw inside the shadow the
//! first one casts without lighting anybody. Nothing here does that yet.

use super::follow;
use crate::features;
use crate::paint::light::smoothstep;
use crate::room_fields::distance;
use crate::Gray;

/// How far light stays from a shadow, as a share of the width: 3 cm.
const KEEP: f64 = 0.02;
/// How far past that, and under the heads' line, light takes to come up.
const EDGE: f64 = 0.01;
/// The share of a shape's height, from its top, a head is in. The rule for light and people
/// says a quarter; a little more covers somebody with both arms up.
const HEAD: f64 = 0.35;
/// How far under that share light stays, as a share of the width: 10 cm.
const UNDER: f64 = 0.067;
/// The height of a head and neck, as a share of the width (25 cm): a shape no taller than this
/// may be a head and nothing else.
const HEAD_ALONE: f64 = 0.167;
/// The rim's width as it breathes, as shares of the width: about 4 to 10 cm on a picture 2 m
/// wide.
const RIM: (f64, f64) = (0.02, 0.045);
/// Seconds a place has to be clear before any light comes there, and seconds the light takes to
/// come up. Together they keep one place under two flashes a second whatever the mask does.
const WAIT: f64 = 0.3;
const OPEN: f64 = 0.4;
/// Seconds the colour stays where a shadow was.
const LEFT: f64 = 2.5;
/// Seconds the light takes to come when every shadow is accounted for, and the time constant
/// with which it goes when one is not.
const TRUST: (f64, f64) = (1.0, 0.15);
/// Seconds of standing still after which the rim begins to come, and is there in full.
const SETTLED: (f64, f64) = (0.4, 1.1);
/// The time constant with which the rim goes when somebody moves.
const STARTLED: f64 = 0.1;
/// How far, as a share of the width, a shape is from where it was a moment ago when it counts
/// as moving: about 0.15 m/s on a picture 1.5 m wide.
const MOVING: f64 = 0.015;
/// How fast light follows a shadow, or a head's line, that goes away, as a share of the width a
/// second. It gives way to one that comes at once.
const FOLLOWS: f64 = 0.05;
/// The longest step in seconds one frame may count for: a stall is not time a place was clear.
const LONGEST: f64 = 0.1;
/// Trust below this is none.
const NONE: f64 = 0.01;

/// The row under which light may go for a shape from row `top` to row `bottom` in a frame `w`
/// wide: below its head, or below all of a shape that may be only a head.
pub(super) fn heads_end(top: f64, bottom: f64, w: f64) -> f64 {
    let tall = (bottom - top).max(0.0);
    top + (tall * HEAD + w * UNDER).max(tall.min(w * HEAD_ALONE))
}

/// What one frame's mask says about the people in it.
#[derive(Debug, Clone, Copy)]
pub(super) struct Sighting {
    /// Somebody is there, and every shadow that should be there is, in one piece.
    pub(super) whole: bool,
    /// How far the shape that moved most is from where it was a moment ago, in pixels.
    pub(super) moving: f64,
    /// The lowest [`heads_end`] of the shapes.
    pub(super) heads: f64,
}

/// Where light may go in a frame, carried from frame to frame.
#[derive(Debug, Clone)]
pub(super) struct KeepOut {
    w: u32,
    /// The last mask with a shadow in it.
    mask: Gray,
    /// That mask with a soft edge.
    soft: Gray,
    /// How far each pixel is from it.
    away: Vec<f32>,
    /// The same, growing no faster than [`FOLLOWS`].
    near: Vec<f32>,
    /// The row above which nothing is lit, rising no faster than [`FOLLOWS`].
    heads: f64,
    /// Seconds each pixel has been clear of everybody, up to [`WAIT`] and [`OPEN`].
    clear: Vec<f32>,
    /// How much of the shadow that was at each pixel is still remembered, 0 to 1.
    left: Vec<f32>,
    /// How far every shadow is accounted for, 0 to 1.
    trust: f64,
    /// Seconds everybody has stood still.
    rested: f64,
    /// How far the rim has come round them, 0 to 1.
    still: f64,
}

impl KeepOut {
    pub(super) fn new(w: u32, h: u32) -> Self {
        let n = w as usize * h as usize;
        Self {
            w,
            mask: Gray::new(w, h),
            soft: Gray::new(w, h),
            away: vec![0.0; n],
            near: vec![0.0; n],
            heads: 0.0,
            clear: vec![0.0; n],
            left: vec![0.0; n],
            trust: 0.0,
            rested: 0.0,
            still: 0.0,
        }
    }

    /// How far from a shadow light begins, in pixels.
    fn keep(&self) -> f64 {
        f64::from(self.w) * KEEP + 1.0
    }

    /// The distance light takes to come up in, in pixels.
    fn edge(&self) -> f64 {
        f64::from(self.w) * EDGE
    }

    /// How far beside a shadow light is up in full, in pixels.
    pub(super) fn beside(&self) -> f64 {
        self.keep() + self.edge()
    }

    /// The row from which light is up in full.
    pub(super) fn below(&self) -> f64 {
        self.heads + self.edge()
    }

    /// Whether any light may be drawn at all this frame.
    pub(super) fn any(&self) -> bool {
        self.trust > 0.0
    }

    /// How far the light round somebody who stands still has come, 0 to 1.
    pub(super) fn still(&self) -> f32 {
        self.still as f32
    }

    /// Takes this frame's `mask` (of this frame's size; `None` when it shows nobody) and what
    /// was made of it, `dt` seconds after the last. A frame without a shadow changes nothing
    /// about where people are: the camera may have dropped it.
    pub(super) fn update(&mut self, mask: Option<&Gray>, now: &Sighting, dt: f64) {
        let dt = if dt.is_finite() {
            dt.clamp(0.0, LONGEST)
        } else {
            0.0
        };
        if let Some(mask) = mask {
            // A camera gives a new mask less often than a frame is drawn.
            if *mask != self.mask {
                self.away = distance(mask).dt.data;
                self.soft = features::blur(mask, super::SOFT);
                self.mask.clone_from(mask);
            }
        }
        // While somebody is missing no place counts as clear: it may be theirs.
        let step = if now.whole { dt } else { 0.0 };
        let back = step * f64::from(self.w) * FOLLOWS;
        if mask.is_some() {
            self.heads = now.heads.max(self.heads - back);
        }
        if now.whole {
            if self.trust <= 0.0 {
                // Nothing is lit yet, so nothing has to give way slowly.
                self.near.clone_from(&self.away);
                self.heads = now.heads;
            }
            self.trust = (self.trust + dt / TRUST.0).min(1.0);
        } else {
            self.trust -= self.trust * follow(dt, TRUST.1);
            if self.trust < NONE {
                self.trust = 0.0;
                self.rested = 0.0;
                self.still = 0.0;
                self.clear.fill(0.0);
                self.left.fill(0.0);
                return;
            }
        }
        if now.moving > f64::from(self.w) * MOVING {
            self.rested = 0.0;
        } else {
            self.rested += step;
        }
        let still = smoothstep(SETTLED.0, SETTLED.1, self.rested);
        self.still = if still < self.still {
            self.still + (still - self.still) * follow(dt, STARTLED)
        } else {
            still
        };
        let keep = self.keep() as f32;
        let (step, back) = (step as f32, back as f32);
        let most = (WAIT + OPEN) as f32;
        let fade = (dt / LEFT) as f32;
        let w = self.w.max(1) as usize;
        let places = self
            .clear
            .iter_mut()
            .zip(&mut self.left)
            .zip(&mut self.near);
        for (i, ((clear, left), near)) in places.enumerate() {
            let high = (i / w) as f64 + 0.5 < self.heads;
            *near = self.away[i].min(*near + back);
            *clear = if high || self.away[i] <= keep {
                0.0
            } else {
                (*clear + step).min(most)
            };
            *left = (*left - fade).max(f32::from(self.soft.data[i]) / 255.0);
        }
    }

    /// How much light (0 to 1) may go on pixel `(x, y)`: none in a shadow, near one, at the
    /// height of a head, or where somebody was a moment ago.
    pub(super) fn open(&self, x: u32, y: u32) -> f32 {
        let i = y as usize * self.w as usize + x as usize;
        let clear = f64::from(self.clear[i]);
        if clear <= WAIT {
            return 0.0;
        }
        let (keep, edge) = (self.keep(), self.edge());
        let up = smoothstep(WAIT, WAIT + OPEN, clear)
            * smoothstep(keep, keep + edge, f64::from(self.near[i]))
            * smoothstep(self.heads, self.heads + edge, f64::from(y) + 0.5);
        (up * self.trust) as f32
    }

    /// How strong the fill's colour is at pixel `(x, y)` at time `t`, before [`Self::open`]: the
    /// rim round somebody who stands still, or what is left where a shadow was.
    pub(super) fn colour(&self, x: u32, y: u32, t: f64) -> f32 {
        let i = y as usize * self.w as usize + x as usize;
        let breath = 0.5 + 0.5 * (t * 1.1).sin();
        let width = f64::from(self.w) * (RIM.0 + (RIM.1 - RIM.0) * breath);
        let across = (f64::from(self.near[i]) - self.keep()) / width.max(1.0);
        let rim = smoothstep(0.0, 0.3, across) * (1.0 - smoothstep(0.3, 1.0, across));
        ((rim * self.still) as f32).max(self.left[i])
    }
}
