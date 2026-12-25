//! Where a hand points, steady enough to draw a line with.
//!
//! The hand model reads its points anew in every picture, and they shiver. A [`Pointer`] follows
//! one hand from picture to picture: it smooths the point between thumb and finger with the
//! one-euro filter lights are followed with ([`OneEuro`]), which holds a slow hand still and lets
//! a quick one go; it looks a little ahead, to make up for the time since the picture was taken;
//! and it stays where it was over a picture that missed the hand. Speeds are measured in palms,
//! so none of this depends on how far the hand is from the camera.

use crate::gestures::{palm_size, pinch_point, HandPose};
use crate::spots::OneEuro;
use lumap_core::cammap::SIGN_LETS_GO;
use lumap_core::Vec2;

/// How slowly a still hand's point moves, in Hz: this is what holds it still.
const STILL: f64 = 1.2;
/// How much quicker it follows for each palm a second the hand moves.
const FOLLOW: f64 = 1.5;
/// How quickly it hears that the hand moves faster or slower, in Hz.
const HEARS: f64 = 1.5;
/// The most it looks ahead, in seconds. Further than this a guess is worse than being late.
pub const LEAD: f64 = 0.1;
/// A camera later than this, in seconds, is not made up for at all: what a hand did so long ago
/// says nothing of where it is.
pub const LATE: f64 = 0.4;
/// The most it looks ahead, in palms, however fast the hand is.
const LEAD_FAR: f64 = 0.5;
/// A hand slower than this, in palms a second, is not looked ahead for: that would only make its
/// shiver larger...
const LEAD_FROM: f64 = 0.7;
/// ...and one at least this fast gets all of it.
const LEAD_WHOLE: f64 = 2.5;
/// Pictures further apart than this, in seconds, are not one movement.
const APART: f64 = 0.5;
/// The unit for points that make no hand, in pixels.
const SOME_PALM: f64 = 40.0;

/// The hand that points, draws and makes signs. The tracker puts the hand it has followed
/// longest first, so it stays the same person's while that hand is there.
#[must_use]
pub fn main_hand(hands: &[HandPose]) -> Option<&HandPose> {
    hands.first()
}

/// When a picture was taken.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Moment {
    /// Seconds on the camera's clock: the same number is the same picture.
    pub picture: f64,
    /// Seconds from taking the picture to its arrival, when that is known.
    pub delay: Option<f64>,
    /// Seconds since it was taken.
    pub age: f64,
}

/// Where the hand points now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Place {
    /// The point, in camera pixels.
    pub at: Vec2,
    /// False while the last picture missed the hand and the point only waits for it.
    pub seen: bool,
    /// The time of the picture it was read from.
    pub picture: f64,
}

/// What the pointer knows of the hand from the picture before.
#[derive(Debug, Clone, Copy)]
struct Last {
    track: u32,
    picture: f64,
    /// The filters' own clock, which never runs backwards.
    clock: f64,
    at: Vec2,
    /// Smoothed, in pixels a second.
    velocity: Vec2,
    /// From the picture before to this one, in pixels a second.
    step: Vec2,
    /// How much slower that was than the step before it.
    braking: f64,
    palm: f64,
    shown: Vec2,
}

/// Follows where one hand points. Ask it as often as you like: it moves on with new pictures.
#[derive(Debug, Clone)]
pub struct Pointer {
    x: OneEuro,
    y: OneEuro,
    last: Option<Last>,
    /// When the hand was first missed, until it is seen again.
    missed: Option<f64>,
}

impl Default for Pointer {
    fn default() -> Self {
        Self::new()
    }
}

impl Pointer {
    /// A pointer that has seen no hand yet.
    #[must_use]
    pub fn new() -> Self {
        let filter = OneEuro::new(STILL, FOLLOW, HEARS);
        Self {
            x: filter,
            y: filter,
            last: None,
            missed: None,
        }
    }

    /// Where the main hand of `hands` points, from the picture taken at `when`. A hand the
    /// picture missed is waited for where it was for [`SIGN_LETS_GO`]; `None` after that.
    pub fn read(&mut self, hands: &[HandPose], when: Moment) -> Option<Place> {
        let hand = main_hand(hands).filter(|h| pinch_point(h).is_finite());
        let Some(hand) = hand else {
            return self.wait(when.picture);
        };
        if hand.carried {
            // When the tracker gives it up, it has been waited for long enough already.
            self.missed.get_or_insert(when.picture);
            return self.last.filter(|l| l.track == hand.track).map(Last::waits);
        }
        self.missed = None;
        let raw = pinch_point(hand);
        let palm = palm_size(hand).unwrap_or(SOME_PALM);
        let before = self
            .last
            .filter(|l| l.track == hand.track && (when.picture - l.picture).abs() < APART);
        let mut now = match before {
            None => self.start(hand.track, raw, palm, when.picture),
            Some(l) if (when.picture - l.picture).abs() < 1e-6 => l,
            Some(l) => self.follow(&l, raw, palm, when.picture),
        };
        now.shown = now.at + now.ahead(when);
        self.last = Some(now);
        Some(Place {
            at: now.shown,
            seen: true,
            picture: now.picture,
        })
    }

    fn wait(&mut self, picture: f64) -> Option<Place> {
        let last = self.last?;
        let missed = *self.missed.get_or_insert(picture);
        if (0.0..SIGN_LETS_GO).contains(&(picture - missed)) {
            return Some(last.waits());
        }
        *self = Self::new();
        None
    }

    fn start(&mut self, track: u32, raw: Vec2, palm: f64, picture: f64) -> Last {
        *self = Self::new();
        self.x.filter(raw.x, 0.0);
        self.y.filter(raw.y, 0.0);
        Last {
            track,
            picture,
            clock: 0.0,
            at: raw,
            velocity: Vec2::ZERO,
            step: Vec2::ZERO,
            braking: 0.0,
            palm,
            shown: raw,
        }
    }

    fn follow(&mut self, last: &Last, raw: Vec2, palm: f64, picture: f64) -> Last {
        // A camera whose delay is measured anew dates its pictures a little back.
        let dt = (picture - last.picture).max(0.005);
        let clock = last.clock + dt;
        self.x.beta = FOLLOW / palm;
        self.y.beta = FOLLOW / palm;
        let at = Vec2::new(self.x.filter(raw.x, clock), self.y.filter(raw.y, clock));
        let step = (at - last.at) * (1.0 / dt);
        Last {
            track: last.track,
            picture,
            clock,
            at,
            velocity: last.velocity.lerp(step, 0.5),
            step,
            braking: (last.step.length() - step.length()).max(0.0),
            palm,
            shown: at,
        }
    }
}

impl Last {
    /// The same place again, for a picture that missed the hand.
    fn waits(self) -> Place {
        Place {
            at: self.shown,
            seen: false,
            picture: self.picture,
        }
    }

    /// How far the hand has gone on since the picture was taken, as far as that can be said: a
    /// hand that turns or brakes is not carried past where it stops.
    fn ahead(&self, when: Moment) -> Vec2 {
        let known = when.delay.is_some_and(|d| d <= LATE);
        let smooth = self.velocity.length();
        if !known || smooth < 1e-9 || self.velocity.dot(self.step) <= 0.0 {
            return Vec2::ZERO;
        }
        let speed = (smooth.min(self.step.length()) - self.braking).max(0.0);
        let share = ((speed / self.palm - LEAD_FROM) / (LEAD_WHOLE - LEAD_FROM)).clamp(0.0, 1.0);
        let far = speed * share * when.age.clamp(0.0, LEAD);
        self.velocity * (far.min(LEAD_FAR * self.palm) / smooth)
    }
}

#[cfg(test)]
#[path = "pointer_tests.rs"]
mod tests;
