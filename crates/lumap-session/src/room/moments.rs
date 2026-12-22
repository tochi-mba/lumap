//! A person's call for an effect's big moment, handed to the frame that brings it.
//!
//! The editor says when ([`Inputs::moment`], from [`crate::state::big_moment`]); the thread
//! that draws the effect takes each such time once and passes it on through the room's signals,
//! where a controller's trigger and the beat of the music arrive too. Every effect that answers
//! those answers a press, with nothing of its own for it.

use super::signals::{decay, TRIGGER_TAU};
use super::Inputs;
use std::time::{Duration, Instant};

/// A call this old when its effect draws again is over: a wall that was dark meanwhile does
/// not save it up.
const LATE: Duration = Duration::from_secs(1);
/// A beat fresher than this hides a press from an effect that waits for the sound to rise, so
/// the press comes right after it...
const BEAT_FRESH: f32 = 0.45;
/// ...or after this long, whatever the music does.
const BEAT_WAIT: Duration = Duration::from_millis(250);

/// The calls one effect's thread has taken.
#[derive(Debug, Default)]
pub(crate) struct Calls {
    /// The last one looked at.
    seen: Option<Instant>,
    /// One that waits for the beat to pass.
    due: Option<Instant>,
    /// When the last one was handed on.
    given: Option<Instant>,
}

impl Calls {
    /// Puts a call that is due at `now` into the signals of the frame about to be drawn: the
    /// one frame it is `called`, and the trigger's pulse, which dies away as a real one does.
    pub(crate) fn hand(&mut self, inputs: &mut Inputs, now: Instant) {
        let asked = inputs.moment.filter(|at| *at <= now);
        if asked.is_some() && asked != self.seen {
            self.seen = asked;
            self.due = asked.filter(|at| now.duration_since(*at) < LATE);
        }
        let signals = &mut inputs.signals;
        signals.at = Some(now);
        if let Some(at) = self.due {
            // Not over a beat that has only just landed. (A pulse that is no number is none.)
            let beating = signals.beat_pulse > BEAT_FRESH;
            if !beating || now.duration_since(at) >= BEAT_WAIT {
                self.due = None;
                self.given = Some(now);
                signals.called = true;
            }
        }
        if let Some(at) = self.given {
            let pulse = decay(now.duration_since(at).as_secs_f64(), TRIGGER_TAU);
            signals.trigger_pulse = signals.trigger_pulse.max(pulse);
        }
    }
}

#[cfg(test)]
#[path = "moments_tests.rs"]
mod tests;
