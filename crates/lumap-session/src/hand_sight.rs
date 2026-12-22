//! Whether lumap sees the hand in front of the camera, in words that say what to do when it does
//! not. Every place that follows hands says it with these.

use crate::hand_point::delay;
use crate::vision::Seen;
use lumap_vision::gestures::palm_size;
use lumap_vision::pointer::{main_hand, LATE};
use std::time::{Duration, Instant};

/// A palm smaller than this share of the picture's longer side is too few pixels for the hand
/// model to tell the fingers apart. How many metres that is depends on the camera's lens, so
/// nobody is told a distance.
const FAR: f64 = 0.025;

/// Whether the hand is seen, and why not.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HandSight {
    /// Somebody switched following hands off.
    Off,
    /// This lumap cannot follow hands, for the reason given.
    Missing(String),
    /// No camera to look through.
    NoCamera,
    /// The camera is used for something that needs it alone, such as a scan.
    Busy,
    /// The camera has not sent its first picture.
    Starting,
    /// It sends nothing new.
    Stopped,
    /// The picture is too dark.
    Dark,
    /// There is no hand in the picture.
    NoHand,
    /// There is one, too small to read well.
    Far,
    /// The hand is followed.
    Seen,
}

impl HandSight {
    /// What the report `seen` of a camera that is `behind` says at `now`.
    #[must_use]
    pub fn of(seen: &Seen, now: Instant, behind: Duration) -> Self {
        if seen.at.is_none() {
            return Self::Starting;
        }
        if seen.stale(now, behind) {
            return Self::Stopped;
        }
        let Some(hand) = main_hand(&seen.hands) else {
            return if seen.cannot_see {
                Self::Dark
            } else {
                Self::NoHand
            };
        };
        let across = f64::from(seen.size.0.max(seen.size.1));
        if palm_size(hand).is_some_and(|palm| palm < FAR * across) {
            Self::Far
        } else {
            Self::Seen
        }
    }

    /// What is so, and what to do about it.
    #[must_use]
    pub fn words(&self) -> String {
        match self {
            Self::Off => "lumap is not following hands. Turn on Follow hands to use them.".into(),
            Self::Missing(why) => format!("Hands cannot be followed here. {why}"),
            Self::NoCamera => "No camera is watching. Plug one in, or choose one in Rig.".into(),
            Self::Busy => "The camera is busy with something else. Hands are followed again when \
                           it is done."
                .into(),
            Self::Starting => "The camera is starting.".into(),
            Self::Stopped => "The camera stopped sending pictures, so no hand can be seen. Wake \
                              the phone, or check the cable."
                .into(),
            Self::Dark => "It is too dark for the camera to see a hand. Turn on a light.".into(),
            Self::NoHand => "No hand seen. Hold one hand up, open, where the camera can see it. \
                             If it is up already, come closer."
                .into(),
            Self::Far => "Your hand is small in the picture, so signs may be missed. Come closer \
                          to the camera."
                .into(),
            Self::Seen => "lumap sees your hand.".into(),
        }
    }

    /// The same in a few words, for a mark in a toolbar.
    #[must_use]
    pub const fn short(&self) -> &'static str {
        match self {
            Self::Off => "Hands are off",
            Self::Missing(_) => "Hands cannot be followed",
            Self::NoCamera => "No camera",
            Self::Busy => "Camera is busy",
            Self::Starting => "Camera is starting",
            Self::Stopped => "Camera stopped",
            Self::Dark => "Too dark",
            Self::NoHand => "No hand seen",
            Self::Far => "Come closer",
            Self::Seen => "Hand seen",
        }
    }
}

/// How many seconds late the camera of `seen` is, when that is known and late enough to notice.
#[must_use]
pub fn late(seen: &Seen) -> Option<f64> {
    delay(seen).filter(|d| *d > LATE)
}

/// What to say about a camera that is `seconds` late.
#[must_use]
pub fn late_words(seconds: f64) -> String {
    format!(
        "The camera is {seconds:.1} seconds late, so what you do shows that much later. Move \
         slowly. A webcam on a cable is quicker."
    )
}

#[cfg(test)]
#[path = "hand_sight_tests.rs"]
mod tests;
