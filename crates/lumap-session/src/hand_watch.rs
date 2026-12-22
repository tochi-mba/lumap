//! What the screen shows of the hands a camera sees, from frame to frame: the line that is
//! told, which stands long enough to be read, the number of each hand, how far the sign it
//! makes has come, and which signs were read while somebody tried them. All of it is read from
//! the camera's report; no picture is looked at here.

use crate::hand_sight::HandSight;
use lumap_core::cammap::{Gesture, Held, PRESS_AT, SIGN_HOLD};
use lumap_vision::gestures::GestureReading;
use std::time::{Duration, Instant};

/// How long a line stands before another takes its place, unless that is good news.
pub const LINE_STANDS: Duration = Duration::from_secs(1);
/// A sign whose shape is there reads just under the half that counts until it was held for
/// long enough.
const SHAPED: f64 = 0.485;
/// How long a swipe, which is over at once, is shown.
const SWIPE_SHOWS: Duration = Duration::from_millis(800);

/// The line about the hand, without flicker. Good news shows at once: a hand that comes into
/// the picture, or one that was not read well and is now. Anything else waits until the line
/// before it stood for [`LINE_STANDS`], and a hand that is told of has been away for as long.
#[derive(Debug, Clone, Default)]
pub struct SteadyLine {
    shown: Option<HandSight>,
    since: Option<Instant>,
    /// When what was seen was last at least this good, by [`HandSight::good`].
    was: [Option<Instant>; 3],
}

impl SteadyLine {
    /// Takes what is so at `now` and gives what to tell.
    pub fn tell(&mut self, new: HandSight, now: Instant) -> HandSight {
        let good = usize::from(new.good());
        for was in &mut self.was[..=good] {
            *was = Some(now);
        }
        let recent = |at: Option<Instant>| {
            at.is_some_and(|t| now.saturating_duration_since(t) < LINE_STANDS)
        };
        let changes = match &self.shown {
            None => true,
            Some(old) if *old == new => false,
            // Somebody pressed the switch: that is answered at once.
            Some(old) if *old == HandSight::Off || new == HandSight::Off => true,
            Some(old) if new.good() > old.good() => true,
            Some(old) if new.good() < old.good() => !recent(self.was[usize::from(old.good())]),
            Some(_) => !recent(self.since),
        };
        if changes {
            self.since = Some(now);
            self.shown = Some(new.clone());
        }
        self.shown.clone().unwrap_or(new)
    }
}

/// Which number each followed hand has on the screen: the lowest free one when it comes, and
/// the same one until it goes. The tracker's own numbers only ever grow.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct HandNumbers([u32; 4]);

impl HandNumbers {
    /// Takes the tracker's numbers of the hands that are followed now.
    pub fn keep(&mut self, tracks: &[u32]) {
        for place in &mut self.0 {
            if !tracks.contains(place) {
                *place = 0;
            }
        }
        for track in tracks.iter().filter(|t| **t != 0) {
            if self.of(*track).is_none() {
                if let Some(free) = self.0.iter_mut().find(|p| **p == 0) {
                    *free = *track;
                }
            }
        }
    }

    /// The number on the screen of the hand the tracker calls `track`, from 1.
    #[must_use]
    pub fn of(&self, track: u32) -> Option<usize> {
        let at = self.0.iter().position(|t| *t == track && track != 0)?;
        Some(at + 1)
    }
}

/// The sign a hand makes now.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SignNow {
    /// Which one.
    pub gesture: Gesture,
    /// How far it has been held towards counting, `0..=1`; at 1 it counts.
    pub hold: f64,
}

impl SignNow {
    /// Whether it counts.
    #[must_use]
    pub fn counts(&self) -> bool {
        self.hold >= 1.0
    }
}

/// Watches the sign one hand makes.
#[derive(Debug, Clone, Default)]
pub struct SignWatch {
    now: Option<Gesture>,
    held: Held,
    swiped: Option<(Gesture, Instant)>,
    read: Vec<Gesture>,
}

impl SignWatch {
    /// Takes the `readings` of the picture taken at `picture` seconds, as the person means
    /// them. `shown` is false when that picture missed the hand.
    pub fn take(
        &mut self,
        readings: &[GestureReading],
        shown: bool,
        picture: f64,
        now: Instant,
    ) -> Option<SignNow> {
        let made = readings
            .iter()
            .filter(|r| r.value >= SHAPED)
            .max_by(|a, b| a.value.total_cmp(&b.value));
        let sign = if let Some(made) = made {
            Some(self.held(made, shown, picture, now))
        } else {
            (self.now, self.held) = (None, Held::default());
            self.swiped
                .filter(|(_, at)| now.saturating_duration_since(*at) < SWIPE_SHOWS)
                .map(|(gesture, _)| SignNow { gesture, hold: 1.0 })
        };
        if let Some(sign) = sign.filter(SignNow::counts) {
            if !self.read.contains(&sign.gesture) {
                self.read.push(sign.gesture);
            }
        }
        sign
    }

    fn held(&mut self, made: &GestureReading, shown: bool, picture: f64, now: Instant) -> SignNow {
        let gesture = made.gesture;
        if self.now != Some(gesture) {
            (self.now, self.held) = (Some(gesture), Held::default());
        }
        let share = (self.held.tick(true, shown, picture) / SIGN_HOLD).clamp(0.0, 1.0);
        let swipe = matches!(gesture, Gesture::SwipeLeft | Gesture::SwipeRight);
        self.swiped = swipe.then_some((gesture, now));
        let hold = match gesture {
            // The pen hears a pinch at once; what it is tied to waits until it is held.
            Gesture::Pinch => share,
            _ if made.value >= PRESS_AT => 1.0,
            _ => share.min(0.95),
        };
        SignNow { gesture, hold }
    }

    /// Whether `gesture` counted since the last [`SignWatch::start_again`].
    #[must_use]
    pub fn was_read(&self, gesture: Gesture) -> bool {
        self.read.contains(&gesture)
    }

    /// How many signs counted.
    #[must_use]
    pub fn how_many(&self) -> usize {
        self.read.len()
    }

    /// Forgets which signs were read.
    pub fn start_again(&mut self) {
        self.read.clear();
    }
}

#[cfg(test)]
#[path = "hand_watch_tests.rs"]
mod tests;
