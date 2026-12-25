//! What is wrong with a film while it is being made.
//!
//! A film that plays is not yet a film of the show: the camera may repeat one picture, send none
//! of the room, send too few, or look at something other than the wall. `Watch` looks at what
//! each slot of the film is filled with, says what is wrong now, so that whoever records hears of
//! it while it can still be put right, and keeps a [`Mark`] for each time and place.
//!
//! What "the same picture" and "too long" mean is the camera hub's own rule
//! (`camera_hub::stuck_rule`): the hub restarts a camera by it, and the film is judged by it.

use super::writer::clock;
use crate::camera_hub::frozen::{FROZEN_FRAMES, PATIENCE};
use crate::camera_hub::stuck_rule::{hash_frame, stuck};
use crate::record::FPS;
use crate::Frame;
use std::time::{Duration, Instant};

/// The camera's pace is read over this long.
const PACE: Duration = Duration::from_secs(5);
/// Fewer new pictures a second than this looks jerky.
const JERKY: f64 = 8.0;
/// Once it was jerky, it counts as smooth again from here: a camera between the two does not
/// switch the warning on and off.
const SMOOTH: f64 = 10.0;
/// Two marks of the same trouble closer together than this (two seconds of film) are one: a
/// camera that is started again comes and goes.
const TOGETHER: u64 = FPS as u64 * 2;
/// A trouble shorter than this, in seconds, is not worth a word afterwards.
const WORTH: f64 = 1.0;
/// Marks kept of one film: an evening of trouble stays small.
const MOST: usize = 200;

/// What is wrong with the picture being filmed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Trouble {
    /// The camera is down, or sends black or a sign instead of the room.
    NoPicture,
    /// The picture does not change any more.
    Stuck,
    /// The camera was checked and does not see what the projectors light.
    NotWall,
    /// Much of the wall is pure white in the picture.
    Burnt,
    /// Too few pictures a second.
    Jerky,
}

impl Trouble {
    /// Every trouble, the worst first.
    pub const ALL: [Self; 5] = [
        Self::NoPicture,
        Self::Stuck,
        Self::NotWall,
        Self::Burnt,
        Self::Jerky,
    ];

    /// The words behind the time in the pill: `REC 12:04, picture stuck`.
    pub const fn pill(self) -> &'static str {
        match self {
            Self::NoPicture => "no picture",
            Self::Stuck => "picture stuck",
            Self::NotWall => "not the wall",
            Self::Burnt => "burnt out",
            Self::Jerky => "picture jerky",
        }
    }

    /// What it means and what helps, for the card and the pill's tip.
    pub const fn says(self) -> &'static str {
        match self {
            Self::NoPicture => {
                "The camera sends no picture, so the film holds the last one. If it is a phone, \
                 check that it is unlocked and not too hot. lumap keeps trying by itself."
            }
            Self::Stuck => {
                "The camera's picture is stuck, so the film stands still. lumap starts the camera \
                 again by itself. If it stays stuck, open the camera app on the phone, or unplug \
                 the camera and plug it back in."
            }
            Self::NotWall => {
                "The camera does not see what the projectors light. Turn it to the wall, or \
                 choose another camera in Rig."
            }
            Self::Burnt => {
                "Much of the wall is pure white in the film: the camera takes in too much light. \
                 The Recording card in Perform can set it."
            }
            Self::Jerky => {
                "The camera sends only a few pictures a second, so the film looks jerky. More \
                 light in the room, or a phone closer to the Wi-Fi router, often helps."
            }
        }
    }

    /// What the go-live check says of a camera that has it, before anything is filmed.
    pub const fn before(self) -> &'static str {
        match self {
            Self::NoPicture => "The camera sends no picture, so the show cannot be recorded",
            Self::Stuck => "The camera's picture is stuck, so a film of the show would stand still",
            Self::NotWall => "The camera does not see the wall, so a film would not show the show",
            Self::Burnt => "The wall is burnt out in the camera's picture: press Test shot",
            Self::Jerky => "The camera sends few pictures a second, so a film would look jerky",
        }
    }

    /// What is said of it once the film is finished, before how long and where.
    const fn was(self) -> &'static str {
        match self {
            Self::NoPicture => "The camera sent no picture for",
            Self::Stuck => "The picture was stuck for",
            Self::NotWall => "The camera did not see the wall for",
            Self::Burnt => "Much of the wall was pure white for",
            Self::Jerky => "The picture was jerky for",
        }
    }
}

/// One stretch of a film with something wrong.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mark {
    /// What was wrong.
    pub trouble: Trouble,
    /// Where it began, in seconds of film.
    pub at: f64,
    /// How long it lasted, in seconds of film: when it came and went, only the bad parts.
    pub seconds: f64,
}

/// What `marks` say of `trouble` in a sentence: how long, and where in the film to look. `None`
/// when there was none worth a word.
pub fn said(marks: &[Mark], trouble: Trouble) -> Option<String> {
    let of: Vec<&Mark> = marks
        .iter()
        .filter(|m| m.trouble == trouble && m.seconds >= WORTH)
        .collect();
    let first = of.first()?;
    let long = clock(of.iter().map(|m| m.seconds).sum());
    let (what, at) = (trouble.was(), clock(first.at));
    Some(match of.len() {
        1 => format!("{what} {long}, at {at} in the film."),
        n => format!("{what} {long} in all, {n} times, first at {at} in the film."),
    })
}

/// What the writer knows of the camera in one round.
#[derive(Debug, Clone, Copy, Default)]
#[allow(clippy::struct_excessive_bools)] // four things that are each true or not
pub(super) struct Seen {
    /// There is no stream to film.
    pub gone: bool,
    /// The picture is black, or a sign on black.
    pub dark: bool,
    /// The camera was checked and does not see the wall.
    pub off_wall: bool,
    /// Much of the wall is pure white, and has been for a while.
    pub burnt: bool,
}

/// Follows the pictures one film is made of. Places in the film are counted in slots written.
pub(super) struct Watch {
    /// The last picture, and how many in a row were that one.
    picture: Option<u64>,
    same: u32,
    /// When a new picture last came.
    new_at: Instant,
    /// When, and where in the film, a different one last came.
    changed: (Instant, u64),
    /// The pictures counted for the pace: since when, from where in the film, how many.
    pace: (Instant, u64, u64),
    jerky: Option<u64>,
    /// What is wrong now, and from where in the film.
    now: Option<(Trouble, u64)>,
    /// Where the last mark ended.
    ended: u64,
    marks: Vec<Mark>,
}

impl Watch {
    /// A film that starts at `now`.
    pub fn new(now: Instant) -> Self {
        Self {
            picture: None,
            same: 0,
            new_at: now,
            changed: (now, 0),
            pace: (now, 0, 0),
            jerky: None,
            now: None,
            ended: 0,
            marks: Vec::new(),
        }
    }

    /// The camera sent `pictures` new ones, the last of them `frame`, at slot `at`. `dark` is a
    /// picture of nothing, which is never the same picture as another.
    pub fn took(&mut self, frame: &Frame, dark: bool, pictures: u64, now: Instant, at: u64) {
        self.new_at = now;
        self.pace.2 = self.pace.2.saturating_add(pictures);
        let picture = (!dark).then(|| hash_frame(frame));
        if picture.is_some() && picture == self.picture {
            self.same = self.same.saturating_add(1);
            return;
        }
        (self.picture, self.same, self.changed) = (picture, 1, (now, at));
        if matches!(self.now, Some((Trouble::Stuck, _))) {
            self.turn(None, at);
        }
    }

    /// What is wrong with the picture that fills the film from slot `at` on.
    pub fn judge(&mut self, seen: Seen, now: Instant, at: u64) -> Option<Trouble> {
        let was_stuck = matches!(self.now, Some((Trouble::Stuck, _)));
        let found = if seen.dark || (seen.gone && !was_stuck) {
            // A camera that comes back is given its time again before it counts as stuck.
            self.new_at = now;
            Some((Trouble::NoPicture, at))
        } else if was_stuck || self.is_stuck(now) {
            Some((Trouble::Stuck, self.changed.1))
        } else {
            self.keep_pace(now, at);
            let off = seen.off_wall.then_some((Trouble::NotWall, at));
            let burnt = seen.burnt.then_some((Trouble::Burnt, at));
            off.or(burnt)
                .or(self.jerky.map(|from| (Trouble::Jerky, from)))
        };
        if matches!(found, Some((Trouble::NoPicture | Trouble::Stuck, _))) {
            // Nothing to count a pace from.
            (self.pace, self.jerky) = ((now, at, 0), None);
        }
        self.turn(found, at);
        self.now.map(|(trouble, _)| trouble)
    }

    /// The picture is stuck by the hub's rule. Once it is, it stays so until a different one
    /// comes ([`Self::took`]): a camera started again often returns with the very picture it was
    /// stuck on.
    fn is_stuck(&self, now: Instant) -> bool {
        let since = |at: Instant| now.saturating_duration_since(at);
        let same_for = (self.same >= FROZEN_FRAMES).then(|| since(self.changed.0));
        self.picture.is_some() && stuck(since(self.new_at), true, same_for, PATIENCE).is_some()
    }

    /// Reads the camera's pace every [`PACE`].
    fn keep_pace(&mut self, now: Instant, at: u64) {
        let (since, from, pictures) = self.pace;
        let long = now.saturating_duration_since(since);
        if long < PACE {
            return;
        }
        let least = if self.jerky.is_some() { SMOOTH } else { JERKY };
        self.jerky = if pictures as f64 / long.as_secs_f64() < least {
            self.jerky.or(Some(from))
        } else {
            None
        };
        self.pace = (now, at, 0);
    }

    /// What is wrong becomes `found`, at slot `at`: the mark of what was wrong until then ends
    /// where that begins.
    fn turn(&mut self, found: Option<(Trouble, u64)>, at: u64) {
        if found.map(|(t, _)| t) == self.now.map(|(t, _)| t) {
            return;
        }
        let from = found.map_or(at, |(_, from)| from);
        if let Some((trouble, began)) = self.now.take() {
            let until = from.max(began);
            self.mark(trouble, began, until);
            self.ended = until;
        }
        self.now = found.map(|(trouble, from)| (trouble, from.max(self.ended)));
    }

    fn mark(&mut self, trouble: Trouble, from: u64, until: u64) {
        if until <= from {
            return;
        }
        let per = f64::from(FPS);
        let seconds = (until - from) as f64 / per;
        if from <= self.ended + TOGETHER {
            if let Some(last) = self.marks.last_mut().filter(|m| m.trouble == trouble) {
                last.seconds += seconds;
                return;
            }
        }
        if self.marks.len() < MOST {
            self.marks.push(Mark {
                trouble,
                at: from as f64 / per,
                seconds,
            });
        }
    }

    /// The film ends at slot `at`: every mark in it.
    pub fn finish(&mut self, at: u64) -> Vec<Mark> {
        self.turn(None, at);
        std::mem::take(&mut self.marks)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A watch fed a picture each thirtieth of a second.
    struct Film {
        watch: Watch,
        t0: Instant,
        slot: u64,
        said: Option<Trouble>,
    }

    impl Film {
        fn new() -> Self {
            let t0 = Instant::now();
            Self {
                watch: Watch::new(t0),
                t0,
                slot: 0,
                said: None,
            }
        }

        /// `seconds` of film; `picture` gives the brightness of a slot's new picture, if any.
        fn run(&mut self, seconds: u64, seen: Seen, picture: impl Fn(u64) -> Option<u8>) {
            for _ in 0..seconds * u64::from(FPS) {
                let now = self.t0 + Duration::from_micros(self.slot * 1_000_000 / u64::from(FPS));
                if let Some(v) = picture(self.slot) {
                    let frame = Frame::solid(16, 9, [v, v, v, 255]);
                    self.watch.took(&frame, seen.dark, 1, now, self.slot);
                }
                self.said = self.watch.judge(seen, now, self.slot);
                self.slot += 1;
            }
        }
    }

    #[allow(clippy::unnecessary_wraps)] // the shape `run` asks for
    fn moving(slot: u64) -> Option<u8> {
        Some(60 + (slot % 100) as u8)
    }

    #[test]
    fn a_picture_that_changes_leaves_no_mark() {
        let mut film = Film::new();
        film.run(20, Seen::default(), moving);
        assert_eq!(film.said, None);
        assert!(film.watch.finish(film.slot).is_empty());
    }

    #[test]
    fn five_seconds_of_one_picture_are_marked_where_they_began() {
        // Both ways a camera freezes: it repeats a picture, or it sends no more.
        for repeats in [true, false] {
            let mut film = Film::new();
            film.run(12, Seen::default(), moving);
            film.run(5, Seen::default(), |_| repeats.then_some(200));
            assert_eq!(film.said, Some(Trouble::Stuck), "repeats: {repeats}");
            film.run(3, Seen::default(), moving);
            assert_eq!(film.said, None);
            let marks = film.watch.finish(film.slot);
            assert_eq!(marks.len(), 1, "{marks:?}");
            assert!((marks[0].at - 12.0).abs() < 0.1, "{marks:?}");
            assert!((marks[0].seconds - 5.0).abs() < 0.1, "{marks:?}");
            assert_eq!(
                said(&marks, Trouble::Stuck).as_deref(),
                Some("The picture was stuck for 0:05, at 0:12 in the film.")
            );
        }
    }

    #[test]
    fn a_stuck_camera_that_is_started_again_is_one_mark_until_its_picture_changes() {
        let mut film = Film::new();
        film.run(4, Seen::default(), moving);
        film.run(5, Seen::default(), |_| None);
        // The hub opens it afresh: no stream for two seconds, then the very same picture.
        let gone = Seen {
            gone: true,
            ..Seen::default()
        };
        film.run(2, gone, |_| None);
        film.run(2, Seen::default(), |_| moving(119));
        assert_eq!(film.said, Some(Trouble::Stuck));
        film.run(1, Seen::default(), moving);
        let marks = film.watch.finish(film.slot);
        assert_eq!(marks.len(), 1, "{marks:?}");
        assert!((marks[0].seconds - 9.0).abs() < 0.1, "{marks:?}");
    }

    #[test]
    fn a_camera_that_goes_before_it_is_stuck_sent_no_picture() {
        let gone = Seen {
            gone: true,
            ..Seen::default()
        };
        let mut film = Film::new();
        film.run(4, Seen::default(), moving);
        film.run(6, gone, |_| None);
        // Held for more than three seconds without a stream, it is still the camera that is
        // missing. A camera that comes back for a moment does not make two of it.
        film.run(1, Seen::default(), moving);
        film.run(2, gone, |_| None);
        let marks = film.watch.finish(film.slot);
        assert_eq!(marks.len(), 1, "{marks:?}");
        assert_eq!(marks[0].trouble, Trouble::NoPicture);
        assert!((marks[0].at - 4.0).abs() < 0.1, "{marks:?}");
    }

    #[test]
    fn a_few_pictures_a_second_are_jerky_and_the_wall_comes_before_that() {
        let few = |slot: u64| slot.is_multiple_of(6).then(|| moving(slot)).flatten();
        let mut film = Film::new();
        film.run(11, Seen::default(), few);
        assert_eq!(film.said, Some(Trouble::Jerky));
        let off = Seen {
            off_wall: true,
            ..Seen::default()
        };
        film.run(1, off, few);
        assert_eq!(film.said, Some(Trouble::NotWall));
        film.run(11, Seen::default(), moving);
        assert_eq!(film.said, None);
        let marks = film.watch.finish(film.slot);
        assert!(marks
            .iter()
            .any(|m| m.trouble == Trouble::Jerky && m.at < 0.1));
        // Fifteen a second, as a webcam in a dim room sends, is not worth a warning.
        let mut film = Film::new();
        film.run(11, Seen::default(), |slot| {
            slot.is_multiple_of(2).then(|| moving(slot)).flatten()
        });
        assert_eq!(film.said, None);
    }

    #[test]
    fn several_times_are_added_up_and_a_blink_is_not_told() {
        let mark = |at: f64, seconds: f64| Mark {
            trouble: Trouble::Stuck,
            at,
            seconds,
        };
        let marks = [mark(5.0, 0.4), mark(724.0, 25.0), mark(900.0, 15.0)];
        assert_eq!(
            said(&marks, Trouble::Stuck).as_deref(),
            Some("The picture was stuck for 0:40 in all, 2 times, first at 12:04 in the film.")
        );
        assert_eq!(said(&marks[..1], Trouble::Stuck), None);
        assert_eq!(said(&marks, Trouble::Jerky), None);
        for t in Trouble::ALL {
            assert!(t.pill().len() <= 14 && t.says().ends_with('.'));
        }
    }
}
