//! Two hands on the endless drawing: one that pinches draws, one held open drags the drawing,
//! and two held open zoom about the point between them.
//!
//! Zooming takes open hands and not pinches, so that it can never be taken for drawing, and a
//! line under way is never zoomed: a second person's open hand does nothing to it.

use super::super::{hand_on_source, Inputs};
use super::endless::Endless;
use super::HandPen;
use crate::hand_point::picture_time;
use lumap_core::cammap::Held;
use lumap_core::geom::Vec2;
use lumap_vision::gestures::{still_pinching, HandPose};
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
/// Knuckle and tip of the index, middle, ring and little fingers in `MediaPipe`'s order.
const FINGERS: [(usize, usize); 4] = [(5, 8), (9, 12), (13, 16), (17, 20)];

/// Whether `hand` is held up open, facing the camera and not pinching: dragging or zooming does
/// not ask a person to close their hand into a fist first (unlike the mapped `OpenPalm` sign),
/// and [`MEANT`] keeps accidental fleeting open hands from moving the drawing.
fn is_open(hand: &HandPose) -> bool {
    let lm = &hand.landmarks;
    if !lm.iter().all(|p| p.is_finite()) || still_pinching(hand) {
        return false;
    }
    let wrist = lm[0];
    let palm = FINGERS
        .iter()
        .map(|&(k, _)| lm[k].distance(wrist))
        .sum::<f64>()
        / 4.0;
    if palm < 1e-6 {
        return false;
    }
    let up = FINGERS
        .iter()
        .fold(Vec2::ZERO, |sum, &(k, _)| sum + (lm[k] - wrist));
    let down = up.y / up.length().max(1e-9);
    let wide = lm[5].distance(lm[17]) / palm;
    if down > 0.64 || !(0.38..=1.1).contains(&wide) {
        return false;
    }
    FINGERS.iter().all(|&(k, tip)| {
        let along = lm[k] - wrist;
        let reach = (lm[tip] - lm[k]).dot(along) / along.length().max(1e-9) / palm;
        reach >= 0.37
    })
}

/// What the hands do to one endless drawing.
#[derive(Debug, Default)]
pub(crate) struct EndlessHands {
    pen: HandPen,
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
            return None;
        }
        let picture = picture_time(&seen, *self.since.get_or_insert(now), now);
        let mut open = Vec::with_capacity(MOST_HANDS);
        // A hand nobody follows, number 0, cannot be told from the next one.
        for hand in seen.hands.iter().filter(|h| h.track != 0).take(MOST_HANDS) {
            let palm = hand.landmarks[PALM[0]].lerp(hand.landmarks[PALM[1]], 0.5);
            if is_open(hand) {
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
