//! The pen a hand paints with: a line starts the moment thumb and finger meet, and is taken back
//! when they part again at once; one picture that missed the hand breaks no line.

use super::{hand_on_source, Inputs};
use crate::hand_point::{HandPointer, Pen};
use lumap_core::geom::Vec2;
use lumap_vision::paint::Canvas;
use std::sync::PoisonError;
use std::time::Instant;

/// A pinch that lasts less than this, in seconds, was not meant to draw. A quick dot is longer:
/// closing and parting the fingers on purpose takes about a sixth of a second.
const MEANT: f64 = 0.1;

/// A hand's pen on one canvas.
#[derive(Debug, Default)]
pub(crate) struct HandPen {
    pointer: HandPointer,
    line: Option<Line>,
    /// Where the hand drew last, which is kept lit so the camera goes on seeing it.
    lit: Option<Vec2>,
}

/// The line under way.
#[derive(Debug, Clone, Copy)]
struct Line {
    hand: u32,
    /// The canvas as it was before the line.
    before: u64,
    /// The first and the newest picture that showed the fingers together.
    first: f64,
    last: f64,
}

impl HandPen {
    /// Draws on `canvas` what the hand in the newest picture does, at time `t`. Gives where the
    /// drawing hand is, in the canvas's pixels.
    pub(crate) fn draw(
        &mut self,
        inputs: &Inputs,
        canvas: &mut Canvas,
        size: (u32, u32),
        t: f64,
    ) -> Option<Vec2> {
        let now = Instant::now();
        let mut read = None;
        if let Some(vision) = &inputs.vision {
            let seen = vision.seen.lock().unwrap_or_else(PoisonError::into_inner);
            if seen.stale(now, vision.delay()) {
                // The camera stopped: the pen is lifted, wherever the hand was last seen.
                self.pointer = HandPointer::default();
            } else if let Some(hand) = self.pointer.read(&seen, now) {
                read = Some((hand, hand_on_source(inputs, &seen, hand.at, size)));
            }
        }
        let Some((hand, at)) = read.filter(|(h, _)| h.pen != Pen::Up) else {
            self.lift(canvas, t);
            return None;
        };
        if self.line.is_some_and(|l| l.hand != hand.hand) {
            self.lift(canvas, t);
        }
        if hand.pen == Pen::Down {
            let line = self.line.get_or_insert(Line {
                hand: hand.hand,
                before: canvas.mark(),
                first: hand.picture,
                last: hand.picture,
            });
            line.last = hand.picture;
            canvas.pen(at, t);
            self.lit = at;
        }
        self.lit
    }

    /// Ends the line, and takes it back when it was too short to be meant.
    fn lift(&mut self, canvas: &mut Canvas, t: f64) {
        canvas.pen(None, t);
        self.lit = None;
        if let Some(line) = self.line.take() {
            if line.last - line.first < MEANT - 1e-6 {
                canvas.take_back(line.before);
            }
        }
    }
}

#[cfg(test)]
#[path = "hand_pen_tests.rs"]
mod tests;
