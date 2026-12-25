//! Whether a film shows the colours on the wall or white blobs.
//!
//! A camera left to itself sets its exposure by the dark room, and the projection comes out
//! white. So only what the projectors light counts: the picture is cut to the projection first
//! (the film's own cut), and of that only the places that are lit are judged. White there is
//! white in every channel, which no colour on the wall is unless the camera burnt it.

use crate::Frame;
use std::time::{Duration, Instant};

/// A level at which a channel holds nothing any more: the scan's own (`lumap_vision::framing`).
const BURNT: u8 = 250;
/// From this share of the lit wall in pure white, the wall is burnt out: the scan's own.
pub const TOO_MUCH: f64 = 0.15;
/// A place counts as lit from here, by its strongest channel.
const LIT: u8 = 40;
/// Less than this share of the picture lit is nothing to judge by.
const LEAST_LIT: f64 = 0.01;
/// The brightest hundredth of the lit wall under this makes a dim film.
const DIM: u8 = 90;
/// One pixel in this many is looked at, a number that is no part of a usual picture's width, so
/// that the places looked at do not stand in columns.
const EVERY: usize = 7;

/// How the lit wall came out in one picture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Exposure {
    /// The share of it that is pure white, 0 to 1.
    pub white: f64,
    /// How bright its brightest hundredth is at least, 0 to 255.
    pub top: u8,
}

/// What an [`Exposure`] means for a film.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Verdict {
    /// The colours are in it.
    Good,
    /// Too much of the wall is pure white.
    Burnt,
    /// Even the brightest of the wall is dim.
    Dim,
}

impl Exposure {
    /// How the lit part of `picture` came out; `None` with next to nothing lit in it.
    pub fn of(picture: &Frame) -> Option<Self> {
        let (mut seen, mut lit, mut white) = (0usize, 0usize, 0usize);
        let mut levels = [0usize; 256];
        for px in picture.rgba.chunks_exact(4).step_by(EVERY) {
            seen += 1;
            let strongest = px[0].max(px[1]).max(px[2]);
            if strongest < LIT {
                continue;
            }
            lit += 1;
            levels[usize::from(strongest)] += 1;
            white += usize::from(px[..3].iter().all(|v| *v >= BURNT));
        }
        if lit == 0 || (lit as f64) < seen as f64 * LEAST_LIT {
            return None;
        }
        let mut above = 0;
        let top = (0..=255u8).rev().find(|level| {
            above += levels[usize::from(*level)];
            above * 100 >= lit
        });
        Some(Self {
            white: white as f64 / lit as f64,
            top: top.unwrap_or(0),
        })
    }

    /// What it means for a film.
    pub fn verdict(self) -> Verdict {
        if self.white >= TOO_MUCH {
            Verdict::Burnt
        } else if self.top < DIM {
            Verdict::Dim
        } else {
            Verdict::Good
        }
    }

    /// The share in pure white as a person reads it: `30 %`.
    pub fn percent(self) -> String {
        format!("{:.0} %", self.white * 100.0)
    }
}

/// True when so much of `picture`'s lit wall is pure white that a film of it is white blobs.
pub fn burnt(picture: &Frame) -> bool {
    Exposure::of(picture).is_some_and(|e| e.verdict() == Verdict::Burnt)
}

/// How often the film's picture is looked at for burnt places.
const BURNT_EVERY: Duration = Duration::from_secs(1);
/// So many looks in a row find the wall burnt before it is called that: a flash or a white cue is
/// part of a show. As many find it good again before it is not.
const BURNT_LOOKS: u8 = 3;

/// Whether the film is burnt out, looked at now and then.
#[derive(Debug, Clone)]
pub struct Burn {
    next: Instant,
    /// Looks in a row that say otherwise than `is`.
    against: u8,
    is: bool,
}

impl Burn {
    /// Looks from `now` on.
    pub fn new(now: Instant) -> Self {
        Self {
            next: now,
            against: 0,
            is: false,
        }
    }

    /// Whether a picture is to be looked at by now.
    pub fn due(&self, now: Instant) -> bool {
        now >= self.next
    }

    /// Whether the film was burnt out when it was last looked at.
    pub fn is(&self) -> bool {
        self.is
    }

    /// Whether the film is burnt out at `now`, when it shows `picture`.
    pub fn look(&mut self, picture: &Frame, now: Instant) -> bool {
        if self.due(now) {
            self.next = now + BURNT_EVERY;
            self.against = if burnt(picture) == self.is {
                0
            } else {
                self.against + 1
            };
            if self.against >= BURNT_LOOKS {
                (self.is, self.against) = (!self.is, 0);
            }
        }
        self.is
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// A dark room with a projection in its middle, `inside` drawing that.
    fn wall(inside: impl Fn(u32, u32) -> [u8; 3]) -> Frame {
        Frame::from_fn(320, 180, |x, y| {
            if (80..240).contains(&x) && (40..140).contains(&y) {
                let [r, g, b] = inside(x - 80, y - 40);
                [r, g, b, 255]
            } else {
                [12, 11, 14, 255]
            }
        })
    }

    #[test]
    fn white_blobs_are_burnt_and_colours_are_not() {
        // A third of the projection white, the rest pale: what the automatic makes of a wall in
        // a dark room. The dark room round it does not count, or it would hide it.
        let blobs = wall(|x, _| {
            if x < 53 {
                [255, 255, 254]
            } else {
                [236, 214, 190]
            }
        });
        let e = Exposure::of(&blobs).unwrap();
        assert!((e.white - 0.33).abs() < 0.03, "{e:?}");
        assert_eq!(
            (e.verdict(), e.percent().as_str()),
            (Verdict::Burnt, "33 %")
        );
        assert!(burnt(&blobs));
        // The same wall well taken: strong colours, a channel at its end here and there, and a
        // small white logo.
        let good = wall(|x, y| match (x / 40, y / 50) {
            (0, 0) if x < 20 && y < 20 => [255, 255, 255],
            (0, _) => [255, 40, 30],
            (1, _) => [30, 90, 255],
            (2, _) => [40, 230, 60],
            _ => [200, 180, 40],
        });
        let e = Exposure::of(&good).unwrap();
        assert_eq!(e.verdict(), Verdict::Good, "{e:?}");
        assert!(!burnt(&good));
    }

    #[test]
    fn a_dim_wall_is_dim_and_a_dark_room_says_nothing() {
        let dim = wall(|_, _| [60, 50, 44]);
        assert_eq!(Exposure::of(&dim).unwrap().verdict(), Verdict::Dim);
        assert_eq!(Exposure::of(&wall(|_, _| [9, 9, 9])), None);
        assert_eq!(Exposure::of(&Frame::solid(0, 0, [0; 4])), None);
    }

    #[test]
    fn a_white_wall_is_burnt_once_it_lasts_and_a_flash_is_not() {
        let t0 = Instant::now();
        let (white, colour) = (
            Frame::solid(64, 36, [255, 255, 255, 255]),
            Frame::solid(64, 36, [200, 60, 40, 255]),
        );
        let mut burn = Burn::new(t0);
        let mut at = |second: u64, white_now: bool| {
            let picture = if white_now { &white } else { &colour };
            burn.look(picture, t0 + Duration::from_secs(second))
        };
        // One white look in a show of colours, then a wall that stays white.
        assert!(!at(0, false) && !at(1, true) && !at(2, false));
        assert!(!at(3, true) && !at(4, true));
        assert!(at(5, true));
        // Set right again: three good looks end it.
        assert!(at(6, false) && at(7, false));
        assert!(!at(8, false));
    }
}
