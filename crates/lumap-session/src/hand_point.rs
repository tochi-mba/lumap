//! Where the hand a camera follows points, and whether it draws: what paint, corners and the
//! hand ring all read, so they agree.
//!
//! The camera's worker says what each picture held. A [`HandPointer`] makes one steady point of
//! it (`lumap_vision::pointer`) and says whether thumb and finger are together in it, only just
//! missed, or apart.

use crate::vision::Seen;
use lumap_core::cammap::Gesture;
use lumap_core::geom::Vec2;
use lumap_vision::gestures::{still_pinching, GestureReading};
use lumap_vision::pointer::{main_hand, Moment, Pointer};
use std::time::Instant;

/// What a pinching hand does to what it draws or holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Pen {
    /// Thumb and finger are apart: nothing is drawn or held.
    Up,
    /// The last picture missed the hand or misread it: nothing moves and nothing is let go.
    Held,
    /// Thumb and finger are together.
    Down,
}

/// The hand that is followed, from the newest picture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Followed {
    /// Where it points, in camera pixels.
    pub at: Vec2,
    /// What it does there.
    pub pen: Pen,
    /// The number of the hand, which changes when another one takes over.
    pub hand: u32,
    /// Seconds on the camera's clock when the picture was taken.
    pub picture: f64,
}

/// Follows the hand one camera sees.
#[derive(Debug, Clone, Default)]
pub struct HandPointer {
    pointer: Pointer,
    hand: u32,
    /// What a camera that does not date its pictures is timed from.
    since: Option<Instant>,
}

impl HandPointer {
    /// Where the hand of the report `seen` points at `now`. `None` when no hand is followed.
    pub fn read(&mut self, seen: &Seen, now: Instant) -> Option<Followed> {
        let picture = picture_time(seen, *self.since.get_or_insert(now), now);
        if seen.taken_secs.is_none() {
            // Nothing says how far apart its pictures are, so nothing can be smoothed.
            self.pointer = Pointer::new();
        }
        let when = Moment {
            picture,
            delay: delay(seen),
            age: seen
                .taken
                .map_or(0.0, |t| now.saturating_duration_since(t).as_secs_f64()),
        };
        let place = self.pointer.read(&seen.hands, when)?;
        let hand = main_hand(&seen.hands);
        if let Some(hand) = hand {
            self.hand = hand.track;
        }
        let pen = if reading(&seen.gestures, Gesture::Pinch) < 0.5 {
            Pen::Up
        } else if place.seen && hand.is_some_and(still_pinching) {
            Pen::Down
        } else {
            Pen::Held
        };
        Some(Followed {
            at: inside(place.at, seen.size),
            pen,
            hand: self.hand,
            picture,
        })
    }
}

/// When the newest picture of `seen` was taken, in seconds on the camera's clock; since `since`
/// by this computer's when the camera does not date its pictures.
#[must_use]
pub fn picture_time(seen: &Seen, since: Instant, now: Instant) -> f64 {
    seen.taken_secs
        .unwrap_or_else(|| now.saturating_duration_since(since).as_secs_f64())
}

/// How late the camera's newest picture arrived, in seconds, when that is known.
#[must_use]
pub fn delay(seen: &Seen) -> Option<f64> {
    if !seen.delay_known {
        return None;
    }
    let (arrived, taken) = (seen.at?, seen.taken?);
    Some(arrived.saturating_duration_since(taken).as_secs_f64())
}

/// What `gesture` reads in `readings`: 0 when it is not among them.
#[must_use]
pub fn reading(readings: &[GestureReading], gesture: Gesture) -> f64 {
    readings
        .iter()
        .find(|g| g.gesture == gesture)
        .map_or(0.0, |g| g.value)
}

/// The signs of `readings` as the person who made them means them. A camera that faces somebody
/// sees their left on its right, so its swipes are turned round; one behind them is right as it
/// is.
#[must_use]
pub fn meant(readings: &[GestureReading], faces_person: bool) -> Vec<GestureReading> {
    readings
        .iter()
        .map(|g| GestureReading {
            gesture: if faces_person {
                g.gesture.mirrored()
            } else {
                g.gesture
            },
            value: g.value,
        })
        .collect()
}

/// `at` moved into a picture of `size`: a guess of where a hand goes may be just outside it.
fn inside(at: Vec2, size: (u32, u32)) -> Vec2 {
    if size.0 == 0 || size.1 == 0 {
        return at;
    }
    Vec2::new(
        at.x.clamp(0.0, f64::from(size.0)),
        at.y.clamp(0.0, f64::from(size.1)),
    )
}

#[cfg(test)]
#[path = "hand_point_tests.rs"]
mod tests;
