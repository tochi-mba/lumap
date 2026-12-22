//! Noticing that a camera has gone over to night vision: in the dark many Wi-Fi and network
//! cameras light the room with infrared and send a picture in black and white. People and
//! movement show in it as well as ever, or better. Colours do not.
//!
//! A picture without colour is not proof by itself: a grey wall with nothing else in view can
//! look the same. What tells them apart is how the colour went. A camera that changes over loses
//! it all at once, from a picture that was in colour through and through ([`BROAD`]). One that
//! had no colour from the start, or lost it little by little as the room grew dim, may be either,
//! and [`NightVision::NotSure`] says so.
//!
//! It runs beside the hub's other watches, on the frame that asks for the camera: at most once a
//! second ([`EVERY`]) it reads 576 pixels, and never the whole picture. What it finds changes
//! only once it has been so for [`HOLD`], so that dusk does not make it flicker.

use crate::live_input::camera::CameraStream;
use crate::Frame;
use std::time::{Duration, Instant};

/// The pixels that are read: a grid over the whole picture.
const ACROSS: u32 = 32;
const DOWN: u32 = 18;
/// How often a picture is looked at.
const EVERY: Duration = Duration::from_secs(1);
/// How long a picture has to stay as it is, and in how many looks, before that counts.
const HOLD: Duration = Duration::from_secs(10);
const LOOKS: u32 = 5;
/// The longest a camera takes to change over: it clicks, goes dark, finds its exposure, and some
/// start their stream again.
const CHANGES_OVER: Duration = Duration::from_secs(15);
/// A pixel darker than this, or burnt out in every channel, says nothing of colour.
const LIT: u8 = 32;
const BURNT: u8 = 250;
/// How far a pixel's channels lie apart when it has a colour. Black and white comes out of a
/// video stream with its channels equal, or a step or two apart from rounding.
const TINT: u8 = 4;
/// Shares of the pixels read, in percent: fewer lit ones than `ENOUGH` cannot be judged. Up to
/// `NONE` with a colour is a picture without (a camera writes the time in its corner); from
/// `SOME` it is a picture with; between the two it stays what it was.
const ENOUGH: u32 = 10;
const NONE: u32 = 1;
const SOME: u32 = 3;
/// From here on a picture is in colour through and through, as nearly every picture from a colour
/// camera is: lamps and white balance leave a tint on what is grey.
const BROAD: u32 = 50;
/// How far the lit pixels lie from their mean, on average, when there is something to see. A
/// picture flatter than this is a bare wall or a cover, and nothing is said of it.
const DETAIL: u32 = 6;

/// Whether a camera sees in infrared now.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum NightVision {
    /// It does not, or nothing says so.
    #[default]
    No,
    /// Its picture has no colour, and that may be the room.
    NotSure,
    /// It went over to black and white all at once.
    Yes,
}

impl NightVision {
    /// The badge's words. Empty when there is no badge.
    #[must_use]
    pub const fn pill(self) -> &'static str {
        match self {
            Self::No => "",
            Self::NotSure => "Night vision?",
            Self::Yes => "Night vision",
        }
    }

    /// What the badge means, in a sentence or two. Empty when there is no badge.
    #[must_use]
    pub const fn say(self) -> &'static str {
        match self {
            Self::No => "",
            Self::NotSure => {
                "This camera's picture has no colour in it. It may be seeing in the dark with \
                 infrared light, or everything in front of it may be grey: lumap cannot tell which. \
                 Hold something with a strong colour in front of it to find out."
            }
            Self::Yes => {
                "This camera sees in the dark with infrared light now. Its picture is black and \
                 white, so its colours are not real. Turn a lamp on for colours, or use it only to \
                 find people."
            }
        }
    }
}

/// What one picture says.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Look {
    /// Too dark, too flat or too close to call.
    Nothing,
    /// There is something to see in it, and no colour.
    Grey,
    /// It has colour, `broad` when it is all over the picture.
    Colour { broad: bool },
}

/// Reads one picture.
fn look(frame: &Frame) -> Look {
    let (mut lit, mut tinted) = (Vec::with_capacity((ACROSS * DOWN) as usize), 0u32);
    for row in 0..DOWN {
        let y = (2 * row + 1) * frame.height / (2 * DOWN);
        for column in 0..ACROSS {
            let x = (2 * column + 1) * frame.width / (2 * ACROSS);
            let [r, g, b, _] = frame.pixel(i64::from(x), i64::from(y));
            let (most, least) = (r.max(g).max(b), r.min(g).min(b));
            if most >= LIT && least < BURNT {
                lit.push(u32::from(most));
                tinted += u32::from(most - least >= TINT);
            }
        }
    }
    let count = lit.len() as u32;
    if count * 100 < ACROSS * DOWN * ENOUGH {
        return Look::Nothing;
    }
    if tinted * 100 >= count * SOME {
        let broad = tinted * 100 >= count * BROAD;
        return Look::Colour { broad };
    }
    let mean = lit.iter().sum::<u32>() / count;
    let apart: u32 = lit.iter().map(|v| v.abs_diff(mean)).sum();
    if tinted * 100 > count * NONE || apart < count * DETAIL {
        return Look::Nothing;
    }
    Look::Grey
}

/// Looks in a row that said the same.
#[derive(Debug, Clone, Copy)]
struct Run {
    grey: bool,
    since: Instant,
    looks: u32,
}

/// The watch on one camera. It outlives the camera's streams: some start afresh as they change
/// over.
#[derive(Debug, Default)]
pub(super) struct Night {
    /// The stream's frame count when its picture was last looked at, and when that was.
    seen: u64,
    looked: Option<Instant>,
    run: Option<Run>,
    /// When it last showed colour through and through, having shown colour for [`HOLD`].
    coloured: Option<Instant>,
    /// The colour went all at once when this grey run began.
    at_once: bool,
    is: NightVision,
}

impl Night {
    /// Looks at `stream`, when it is time to and it has a new picture.
    pub(super) fn watch(&mut self, stream: &dyn CameraStream, now: Instant) {
        let since = |at| now.saturating_duration_since(at);
        if self.looked.is_some_and(|at| since(at) < EVERY) {
            return;
        }
        let seen = stream.frames_seen();
        if seen == self.seen {
            return;
        }
        let Some(frame) = stream.latest() else {
            return;
        };
        (self.seen, self.looked) = (seen, Some(now));
        self.take(look(&frame), now);
    }

    /// Leaves the camera alone for this frame: what it sees now is a scan's doing.
    pub(super) fn rest(&mut self, now: Instant) {
        (self.looked, self.run) = (Some(now), None);
    }

    /// What it has found.
    pub(super) const fn is(&self) -> NightVision {
        self.is
    }

    fn take(&mut self, look: Look, now: Instant) {
        let (grey, broad) = match look {
            Look::Nothing => return,
            Look::Grey => (true, false),
            Look::Colour { broad } => (false, broad),
        };
        let run = match self.run {
            Some(run) if run.grey == grey => Run {
                looks: run.looks.saturating_add(1),
                ..run
            },
            _ => {
                let since = |at| now.saturating_duration_since(at);
                self.at_once = grey && self.coloured.is_some_and(|at| since(at) <= CHANGES_OVER);
                Run {
                    grey,
                    since: now,
                    looks: 1,
                }
            }
        };
        self.run = Some(run);
        if run.looks < LOOKS || now.saturating_duration_since(run.since) < HOLD {
            return;
        }
        if broad {
            self.coloured = Some(now);
        }
        self.is = match (grey, self.is) {
            (false, _) => NightVision::No,
            (true, NightVision::Yes) => NightVision::Yes,
            (true, _) if self.at_once => NightVision::Yes,
            (true, _) => NightVision::NotSure,
        };
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::super::fakes::{eventually, room, watch_room};
    use super::super::CameraHub;
    use super::*;
    use crate::live_input::camera::{CameraInfo, FakeCamera};
    use std::sync::{Arc, Mutex};

    const COLOUR: Look = Look::Colour { broad: true };

    /// A picture 64 by 36 whose pixels `f` makes from the grey of a furnished room.
    fn made(f: impl Fn(u32, u32, u8) -> [u8; 3]) -> Frame {
        let grey = room(0, true);
        Frame::from_fn(64, 36, |x, y| {
            let [r, g, b] = f(x, y, grey.pixel(i64::from(x), i64::from(y))[0]);
            [r, g, b, 255]
        })
    }

    #[test]
    fn a_picture_is_in_colour_or_grey_or_says_nothing() {
        assert_eq!(look(&room(0, false)), COLOUR);
        assert_eq!(look(&room(0, true)), Look::Grey);
        // A covered lens, a room too dark to judge, a bare wall, a wall burnt out, no picture.
        for v in [0, 20, 128, 255] {
            assert_eq!(look(&Frame::solid(64, 36, [v, v, v, 255])), Look::Nothing);
        }
        let none = Frame {
            width: 0,
            height: 0,
            rgba: Vec::new(),
        };
        assert_eq!(look(&none), Look::Nothing);
        // One coloured thing on a grey wall is colour, though not all over.
        let thing = made(|x, y, v| {
            if x < 16 && y < 12 {
                [200, 60, 50]
            } else {
                [v, v, v]
            }
        });
        assert_eq!(look(&thing), Look::Colour { broad: false });
        // A warm lamp on a grey room is colour all over.
        assert_eq!(look(&made(|_, _, v| [v, v - 6, v - 14])), COLOUR);
        // So is a room whose only light is a projector that shows blue.
        assert_eq!(look(&made(|_, _, v| [v / 20, v / 8, v])), COLOUR);
        // Rounding is no colour, nor is grain that is the same in every channel.
        assert_eq!(look(&made(|_, _, v| [v, v - 1, v - 2])), Look::Grey);
        let grain = |x: u32, y: u32, c: u32| ((x * 31 + y * 17 + c * 23) % 13) as u8;
        let still = made(|x, y, v| [v + grain(x, y, 0); 3]);
        assert_eq!(look(&still), Look::Grey);
        // A colour camera's grain differs from channel to channel.
        let noisy = made(|x, y, v| [0, 1, 2].map(|c| v + grain(x, y, c)));
        assert_eq!(look(&noisy), COLOUR);
    }

    /// Gives `night` `look` once a second for the seconds in `secs`, and says what it finds.
    fn shown(
        night: &mut Night,
        look: Look,
        from: Instant,
        secs: std::ops::Range<u64>,
    ) -> NightVision {
        for s in secs {
            night.take(look, from + Duration::from_secs(s));
        }
        night.is()
    }

    #[test]
    fn colour_that_goes_all_at_once_is_night_vision_and_comes_back_as_slowly() {
        let (mut n, t) = (Night::default(), Instant::now());
        assert_eq!(shown(&mut n, COLOUR, t, 0..20), NightVision::No);
        // Dark for a moment as it changes over, then grey: not said before it has lasted.
        shown(&mut n, Look::Nothing, t, 20..24);
        assert_eq!(shown(&mut n, Look::Grey, t, 24..34), NightVision::No);
        assert_eq!(shown(&mut n, Look::Grey, t, 34..36), NightVision::Yes);
        // Headlights through the window, a lamp for a moment: it stays.
        assert_eq!(shown(&mut n, COLOUR, t, 36..41), NightVision::Yes);
        assert_eq!(shown(&mut n, Look::Grey, t, 41..60), NightVision::Yes);
        assert_eq!(shown(&mut n, COLOUR, t, 60..70), NightVision::Yes);
        assert_eq!(shown(&mut n, COLOUR, t, 70..72), NightVision::No);
    }

    #[test]
    fn a_room_that_may_only_be_grey_is_not_called_night_vision() {
        let t = Instant::now();
        // No colour since the camera was opened.
        let mut n = Night::default();
        assert_eq!(shown(&mut n, Look::Grey, t, 0..60), NightVision::NotSure);
        // Somebody in colour walks close by, and is gone again.
        shown(&mut n, COLOUR, t, 60..65);
        assert_eq!(shown(&mut n, Look::Grey, t, 65..90), NightVision::NotSure);
        // A grey wall whose one coloured thing is carried off.
        let mut n = Night::default();
        shown(&mut n, Look::Colour { broad: false }, t, 0..60);
        assert_eq!(shown(&mut n, Look::Grey, t, 60..90), NightVision::NotSure);
        // A room that grows dim: less and less colour, for longer than a camera takes.
        let mut n = Night::default();
        shown(&mut n, COLOUR, t, 0..30);
        shown(&mut n, Look::Colour { broad: false }, t, 30..50);
        assert_eq!(shown(&mut n, Look::Grey, t, 50..90), NightVision::NotSure);
        // A bare wall, or a covered lens, says nothing for as long as it likes.
        let mut n = Night::default();
        assert_eq!(shown(&mut n, Look::Nothing, t, 0..90), NightVision::No);
    }

    #[test]
    fn dusk_that_goes_back_and_forth_changes_nothing() {
        let (mut n, t) = (Night::default(), Instant::now());
        shown(&mut n, COLOUR, t, 0..20);
        for turn in 0..10 {
            let at = 20 + turn * 8;
            assert_eq!(
                shown(&mut n, Look::Grey, t, at..at + 4),
                NightVision::No,
                "turn {turn}"
            );
            shown(&mut n, COLOUR, t, at + 4..at + 8);
        }
    }

    #[test]
    fn the_hub_says_which_camera_is_in_night_vision() {
        let name = "Camera at dusk";
        let seen = Arc::new(Mutex::new(room(0, false)));
        let from = Arc::clone(&seen);
        let camera = Arc::new(FakeCamera::stepped(
            vec![CameraInfo::new(name, name)],
            Arc::new(move |_| from.lock().unwrap().clone()),
        ));
        let mut hub = CameraHub::new(Arc::clone(&camera) as Arc<_>);
        let t = Instant::now();
        assert!(eventually(|| hub.ensure(name, t).is_some()));
        let mut show = |f: Frame| {
            *seen.lock().unwrap() = f;
            camera.advance();
        };
        watch_room(&mut hub, name, t, 1..21, false, &mut show);
        assert_eq!(hub.night_vision(name), NightVision::No);
        // A scan looks for a while, with its own light on the wall: nothing is made of it.
        for s in 21..24 {
            show(room(s, true));
            hub.ensure_through_black(name, t + Duration::from_secs(u64::from(s)));
        }
        watch_room(&mut hub, name, t, 24..30, true, &mut show);
        assert_eq!(hub.night_vision(name), NightVision::No);
        watch_room(&mut hub, name, t, 30..40, true, &mut show);
        assert_eq!(hub.night_vision(name), NightVision::Yes);
        assert_eq!(hub.night_vision("Another camera"), NightVision::No);
        watch_room(&mut hub, name, t, 40..55, false, &mut show);
        assert_eq!(hub.night_vision(name), NightVision::No);
    }

    #[test]
    fn a_badge_says_what_it_means() {
        for sight in [NightVision::NotSure, NightVision::Yes] {
            assert!(sight.pill().starts_with("Night vision"));
            assert!(sight.say().is_ascii() && sight.say().contains("infrared"));
        }
        // What to do about it, not only what it is.
        assert!(NightVision::Yes.say().contains("Turn a lamp on"));
        assert!(NightVision::NotSure.say().contains("strong colour"));
        assert!(NightVision::No.pill().is_empty() && NightVision::No.say().is_empty());
    }
}
