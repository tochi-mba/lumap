//! Two hands on the endless drawing: one that pinches draws, one held open drags the drawing,
//! and two held open zoom about the point between them.
//!
//! Zooming takes open hands and not pinches, so that it can never be taken for drawing, and a
//! line under way is never zoomed: a second person's open hand does nothing to it.

use super::super::{hand_on_source, Inputs};
use super::endless::Endless;
use super::HandPen;
use crate::hand_point::{picture_time, reading};
use lumap_core::cammap::{Gesture, Held};
use lumap_core::geom::Vec2;
use lumap_vision::gestures::GestureClassifier;
use lumap_vision::hand_track::MOST_HANDS;
use std::sync::PoisonError;
use std::time::Instant;

/// Seconds the same hands are read as open before they move the drawing. The to-do asks for it:
/// an open hand is misread too often in a room of people to act on sooner.
const MEANT: f64 = 0.3;
/// Hands nearer than this part of the wall's width count as this far apart: the closer they are,
/// the more one pixel of tremble zooms.
const NEAREST: f64 = 0.05;
/// The wrist and the middle finger's knuckle: half way is the palm, which stays put when
/// fingers move.
const PALM: [usize; 2] = [0, 9];

/// What the hands do to one endless drawing.
#[derive(Debug, Default)]
pub(crate) struct EndlessHands {
    pen: HandPen,
    /// What each hand in the picture shows, by its number: the camera's own readings are only of
    /// the first hand.
    signs: Vec<(u32, GestureClassifier)>,
    grip: Option<Grip>,
    /// What a camera that does not date its pictures is timed from.
    since: Option<Instant>,
}

/// Open hands on the drawing.
#[derive(Debug)]
struct Grip {
    /// Their numbers; 0 for no second hand.
    hands: [u32; 2],
    held: Held,
    /// How far apart they were, and how deep the wall was, when they took hold.
    from: Option<(f64, f64)>,
}

/// The open hands in one picture.
struct Open {
    hands: [u32; 2],
    /// The point between them, and how far apart they are, in the wall's pixels.
    at: Vec2,
    apart: f64,
    /// The newest picture shows them all.
    seen: bool,
    picture: f64,
}

impl EndlessHands {
    /// Does to `drawing`, a wall of `size` pixels, what the hands in the newest picture do at
    /// time `t`. Gives where the drawing hand is, in the wall's pixels.
    pub(crate) fn read(
        &mut self,
        inputs: &Inputs,
        drawing: &mut Endless,
        size: (u32, u32),
        t: f64,
    ) -> Option<Vec2> {
        let open = self.open(inputs, size);
        let zooming = matches!((&self.grip, &open), (Some(grip), Some(open))
            if grip.from.is_some() && grip.hands == open.hands && open.hands[1] != 0);
        if !zooming {
            let at = self.pen.draw(inputs, drawing, size, t);
            if self.pen.line.is_some() {
                self.grip = None;
                return at;
            }
        }
        let Some(open) = open else {
            self.grip = None;
            return None;
        };
        let grip = match self.grip.take() {
            Some(grip) if grip.hands == open.hands => self.grip.insert(grip),
            _ => self.grip.insert(Grip {
                hands: open.hands,
                held: Held::default(),
                from: None,
            }),
        };
        let held = grip.held.tick(true, open.seen, open.picture);
        if let Some((apart, depth)) = grip.from {
            drawing.carry(open.at, depth + (open.apart / apart).log2());
        } else if held >= MEANT {
            drawing.grab(open.at);
            grip.from = Some((open.apart, drawing.depth()));
        }
        None
    }

    /// The hands the newest picture shows open.
    fn open(&mut self, inputs: &Inputs, size: (u32, u32)) -> Option<Open> {
        let now = Instant::now();
        let vision = inputs.vision.as_ref()?;
        let seen = vision.seen.lock().unwrap_or_else(PoisonError::into_inner);
        if seen.stale(now, vision.delay()) {
            self.signs.clear();
            return None;
        }
        let picture = picture_time(&seen, *self.since.get_or_insert(now), now);
        self.signs
            .retain(|(track, _)| seen.hands.iter().any(|h| h.track == *track));
        let mut open = Vec::with_capacity(MOST_HANDS);
        // A hand nobody follows, number 0, cannot be told from the next one.
        for hand in seen.hands.iter().filter(|h| h.track != 0).take(MOST_HANDS) {
            let known = self
                .signs
                .iter()
                .position(|(track, _)| *track == hand.track);
            let i = known.unwrap_or_else(|| {
                self.signs.push((hand.track, GestureClassifier::new()));
                self.signs.len() - 1
            });
            let signs = self.signs[i].1.update(Some(hand), picture);
            let palm = hand.landmarks[PALM[0]].lerp(hand.landmarks[PALM[1]], 0.5);
            if reading(&signs, Gesture::OpenPalm) >= 0.5 {
                if let Some(at) = hand_on_source(inputs, &seen, palm, size) {
                    open.push((hand.track, at, !hand.carried));
                }
            }
        }
        // The same two hands are the same grip, whichever is followed longest.
        open.sort_by_key(|(track, _, _)| *track);
        match *open.as_slice() {
            [(one, a, seen_a), (two, b, seen_b)] => Some(Open {
                hands: [one, two],
                at: a.lerp(b, 0.5),
                apart: a.distance(b).max(NEAREST * f64::from(size.0.max(1))),
                seen: seen_a && seen_b,
                picture,
            }),
            [(one, at, seen)] => Some(Open {
                hands: [one, 0],
                at,
                apart: 1.0,
                seen,
                picture,
            }),
            _ => None,
        }
    }
}

#[cfg(test)]
#[path = "endless_hands_tests.rs"]
mod tests;
