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
/// Where three quarters of the picture are darker than this, of 255, a hand that is not found is
/// most likely in the dark.
const DIM: f64 = 22.0;
/// Hand tracking below this frame rate is reported as slow so people know signs may come late.
pub const SLOW_FPS: f32 = 8.0;
/// Once reported slow, frame rate must reach at least this level to clear (hysteresis).
pub const SLOW_CLEAR_FPS: f32 = 10.0;
/// How long low (or recovered) frame rate must persist before switching [`HandSight::Slow`].
pub const WAIT_SLOW: Duration = Duration::from_secs(3);
/// How long an evenly black (or uncovered) picture must persist before switching
/// [`HandSight::LensCovered`].
pub const WAIT_COVERED: Duration = Duration::from_secs(2);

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
    /// The picture is black and even all over, like a covered lens.
    LensCovered,
    /// The picture is too dark.
    Dark,
    /// There is no hand in the picture.
    NoHand,
    /// There is one, too small to read well: how long its palm is in the picture and how long it
    /// has to be, in pixels.
    Far {
        /// How long its palm is.
        palm: u32,
        /// How long it has to be.
        needs: u32,
    },
    /// The hand is followed, but no scan says where on the wall this camera sees it.
    NoMap,
    /// It is followed, and the camera has moved since the scan.
    Moved,
    /// It is followed, where the scan knows no place on the wall.
    OffTheWall,
    /// It is followed, and the camera is this many tenths of a second late.
    Late(u32),
    /// It is followed, and the room is too dark for the short pictures a quick hand needs.
    OnlySlow,
    /// Hands are being read slowly, so signs may arrive late.
    Slow,
    /// The hand is followed.
    Seen,
}

/// What is known of where on the wall a hand is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OnTheWall {
    /// It has a place there.
    Placed,
    /// No scan was made with this camera.
    NoMap,
    /// The camera has moved since the scan.
    Moved,
    /// It is outside of what the scan saw.
    Outside,
    /// Nobody asks: hands only make signs, and those need no place.
    NotAsked,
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
            let level = seen.look.level;
            return if seen.lens_covered {
                Self::LensCovered
            } else if seen.cannot_see || (level > 0.0 && level < DIM) {
                Self::Dark
            } else {
                // One that is there and could not be read is too small most of the time.
                Self::far(seen, seen.glimpse).unwrap_or(Self::NoHand)
            };
        };
        Self::far(seen, palm_size(hand)).unwrap_or(Self::Seen)
    }

    /// That a hand whose palm is this long in the picture is too far away, when it is.
    fn far(seen: &Seen, palm: Option<f64>) -> Option<Self> {
        let needs = FAR * f64::from(seen.size.0.max(seen.size.1));
        let palm = palm.filter(|palm| *palm < needs)?;
        Some(Self::Far {
            // Rounded apart, so that it never says a hand of 16 has to be 16.
            palm: palm.floor() as u32,
            needs: needs.ceil() as u32,
        })
    }

    /// The same, with what else keeps a hand that is seen well from doing what is wanted: where
    /// it is on the wall, and a camera that is `late` by some seconds.
    #[must_use]
    pub fn and(self, wall: OnTheWall, late: Option<f64>) -> Self {
        if self != Self::Seen {
            return self;
        }
        match wall {
            OnTheWall::NoMap => Self::NoMap,
            OnTheWall::Moved => Self::Moved,
            OnTheWall::Outside => Self::OffTheWall,
            OnTheWall::Placed | OnTheWall::NotAsked => {
                late.map_or(Self::Seen, |s| Self::Late((s * 10.0).round() as u32))
            }
        }
    }

    /// The same, when the light is `too_dark` for a quick hand to be more than a smear.
    #[must_use]
    pub fn in_light(self, too_dark: bool) -> Self {
        if too_dark && self == Self::Seen {
            Self::OnlySlow
        } else {
            self
        }
    }

    /// The same, taking the vision worker's measured `fps` into account (`0.0` means not yet
    /// measured and never reports slow).
    #[must_use]
    pub fn at_speed(self, fps: f32) -> Self {
        if fps > 0.0 && fps < SLOW_FPS && matches!(self, Self::Seen | Self::OnlySlow) {
            Self::Slow
        } else {
            self
        }
    }

    /// How good the news is: 0 when there is no hand to follow, 1 when there is one and
    /// something is in its way, 2 when all is well.
    #[must_use]
    pub const fn good(&self) -> u8 {
        match self {
            Self::Off
            | Self::Missing(_)
            | Self::NoCamera
            | Self::Busy
            | Self::Starting
            | Self::Stopped
            | Self::LensCovered
            | Self::Dark
            | Self::NoHand => 0,
            Self::Far { .. }
            | Self::NoMap
            | Self::Moved
            | Self::OffTheWall
            | Self::Late(_)
            | Self::OnlySlow
            | Self::Slow => 1,
            Self::Seen => 2,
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
            Self::LensCovered => "The camera sees nothing: is the lens covered?".into(),
            Self::Dark => "It is too dark for the camera to see a hand. Turn on a light.".into(),
            Self::NoHand => "No hand seen. Hold one hand up, open, where the camera can see it. \
                             If it is up already, come closer."
                .into(),
            Self::Far { palm, needs } => format!(
                "Come closer to the camera. Your palm is {palm} pixels long in its picture, and \
                 lumap needs {needs} to read your fingers."
            ),
            Self::NoMap => "lumap sees your hand, and signs work. To draw on the wall or move a \
                            corner with it, scan the room with this camera first, in Rig."
                .into(),
            Self::Moved => "lumap sees your hand, but the camera has moved since the scan, so its \
                            place on the wall is not known. Put the camera back, or scan again."
                .into(),
            Self::OffTheWall => "lumap sees your hand, but not in front of the picture on the \
                                 wall. Move it there: the scan knows no other place."
                .into(),
            Self::Late(tenths) => format!(
                "lumap sees your hand, but the camera is {:.1} seconds late, and so is all your \
                 hand does. Move slowly, or use a webcam on a cable.",
                f64::from(*tenths) / 10.0
            ),
            Self::OnlySlow => "lumap sees your hand, but it is too dark to keep up with a quick \
                               one. Turn on a light, or move slowly."
                .into(),
            Self::Slow => "Hands are slow: signs may come late".into(),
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
            Self::LensCovered => "Is the lens covered?",
            Self::Dark => "Too dark",
            Self::NoHand => "No hand seen",
            Self::Far { .. } => "Come closer",
            Self::NoMap => "Hand seen, no scan yet",
            Self::Moved => "Hand seen, camera moved",
            Self::OffTheWall => "Hand is off the picture",
            Self::Late(_) => "Hand seen, camera is late",
            Self::OnlySlow => "Hand seen, move slowly",
            Self::Slow => "Hands are slow",
            Self::Seen => "Hand seen",
        }
    }
}

/// How many seconds late the camera of `seen` is, when that is known and late enough to notice.
#[must_use]
pub fn late(seen: &Seen) -> Option<f64> {
    delay(seen).filter(|d| *d > LATE)
}

/// Debounces [`HandSight::Slow`] and [`HandSight::LensCovered`] so brief dips or blinks never
/// flicker on screen.
#[derive(Debug, Clone, Default)]
pub struct SightHold {
    slow_active: bool,
    slow_since: Option<Instant>,
    slow_clear_since: Option<Instant>,
    covered_active: bool,
    covered_since: Option<Instant>,
    covered_clear_since: Option<Instant>,
}

impl SightHold {
    /// Applies the wait and hysteresis for [`HandSight::Slow`] and [`HandSight::LensCovered`].
    #[must_use]
    pub fn settle(&mut self, raw: HandSight, fps: f32, now: Instant) -> HandSight {
        // Covered lens: wait WAIT_COVERED before asserting or clearing (unless a hand is found).
        let is_covered = raw == HandSight::LensCovered;
        let hand_found = matches!(
            raw,
            HandSight::Seen | HandSight::OnlySlow | HandSight::Slow | HandSight::Late(_)
        );
        if hand_found {
            self.covered_active = false;
            self.covered_since = None;
            self.covered_clear_since = None;
        } else if is_covered {
            self.covered_clear_since = None;
            let since = *self.covered_since.get_or_insert(now);
            if now.saturating_duration_since(since) >= WAIT_COVERED {
                self.covered_active = true;
            }
        } else {
            self.covered_since = None;
            if self.covered_active {
                let since = *self.covered_clear_since.get_or_insert(now);
                if now.saturating_duration_since(since) >= WAIT_COVERED {
                    self.covered_active = false;
                    self.covered_clear_since = None;
                }
            }
        }
        if is_covered && !self.covered_active {
            return HandSight::Dark;
        }
        if self.covered_active && !is_covered && !hand_found {
            return HandSight::LensCovered;
        }

        // Slow hand tracking: wait WAIT_SLOW before asserting or clearing (with hysteresis).
        if matches!(raw, HandSight::Seen | HandSight::OnlySlow) {
            let is_low = fps > 0.0 && fps < SLOW_FPS;
            let is_recovered = fps >= SLOW_CLEAR_FPS;
            if is_low {
                self.slow_clear_since = None;
                let since = *self.slow_since.get_or_insert(now);
                if now.saturating_duration_since(since) >= WAIT_SLOW {
                    self.slow_active = true;
                }
            } else if is_recovered {
                self.slow_since = None;
                if self.slow_active {
                    let since = *self.slow_clear_since.get_or_insert(now);
                    if now.saturating_duration_since(since) >= WAIT_SLOW {
                        self.slow_active = false;
                        self.slow_clear_since = None;
                    }
                }
            } else {
                // Inside hysteresis band (SLOW_FPS..SLOW_CLEAR_FPS) or unmeasured (0.0): hold.
                self.slow_since = None;
                self.slow_clear_since = None;
            }
            if self.slow_active {
                return HandSight::Slow;
            }
        } else {
            self.slow_since = None;
            self.slow_clear_since = None;
        }
        raw
    }
}

#[cfg(test)]
#[path = "hand_sight_tests.rs"]
mod tests;
