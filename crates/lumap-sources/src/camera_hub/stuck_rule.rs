//! The one rule that says a stream which has not ended is stuck, and the record of its pictures
//! the rule reads. The camera hub's watch ([`super::frozen`]) and camera content's quiet watch
//! ([`crate::live_input::camera::Reopener::noticing_quiet`]) both keep a [`Pictures`] and both
//! ask [`stuck`]; they differ only in how patient they are ([`Patience`]) and in what each does
//! about it.
//!
//! What "the same picture" means here: two pictures are the same when they have the same width
//! and height and the same byte at every one of about 8192 places spread evenly over the
//! picture ([`hash_frame`]: every byte of a picture up to 8 KB, about one byte in 450 of a 720p
//! one). That is bit-identical as far as anything can tell: a real camera's sensor noise
//! changes nearly every byte of every picture, so a tripod camera pointed at a dark, still room
//! sends pictures that are never the same by this rule, while a phone webcam app that froze
//! sends the very same bytes again and again. A source that really does send bit-identical
//! pictures of a still scene (a virtual camera, a capture card showing a still slide) is taken
//! for stuck once and opened afresh; when it comes back with that very picture it is left alone
//! until its picture changes ([`Pictures::restarted`]).

use super::frozen::{Trouble, FROZEN_FRAMES};
use crate::live_input::camera::CameraStream;
use crate::Frame;
use std::time::{Duration, Instant};

/// How long a watch waits before it calls a stream stuck.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) struct Patience {
    /// How long a stream may take over its first picture.
    pub(crate) first: Duration,
    /// How long it may then go without a new picture, or repeat the same one.
    pub(crate) stuck: Duration,
}

/// The one rule. A stream that has not ended is stuck when no new picture has come for
/// `patience.stuck` (`patience.first` while `pictures` is false: none has come at all), which
/// is [`Trouble::Quiet`], or when new pictures do come but are all the same one, for
/// `same_for` at least `patience.stuck`, which is [`Trouble::Frozen`]. `quiet_for` is the time
/// since the last new picture of any kind; `same_for` the time since the last picture that
/// differed, `None` while the repeats do not count ([`Pictures`] says when they do).
#[must_use]
pub(crate) fn stuck(
    quiet_for: Duration,
    pictures: bool,
    same_for: Option<Duration>,
    patience: Patience,
) -> Option<Trouble> {
    let wait = if pictures {
        patience.stuck
    } else {
        patience.first
    };
    if quiet_for >= wait {
        Some(Trouble::Quiet)
    } else if same_for.is_some_and(|same| same >= patience.stuck) {
        Some(Trouble::Frozen)
    } else {
        None
    }
}

/// What came out of [`Pictures::take`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum Took {
    /// No new picture since the last look.
    Nothing,
    /// A new picture: the first, the same as the last, or one with nothing on it.
    New,
    /// A new picture that differs from the last one.
    Changed,
}

/// What a watch has seen of one camera's pictures.
#[derive(Debug, Clone, Default)]
pub(crate) struct Pictures {
    /// The stream's picture count at the last look, and when it last grew (or when the watch
    /// began).
    seen: u64,
    new_at: Option<Instant>,
    /// The last picture ([`hash_frame`]), how many new pictures in a row were it, and since
    /// when.
    picture: Option<u64>,
    same: u32,
    same_since: Option<Instant>,
    /// The picture the stream was stuck on when it was opened afresh. Coming back with that very
    /// picture, the camera is taken to look at something that really does not change, and its
    /// repeats do not count until a different picture has come.
    before: Option<u64>,
}

impl Pictures {
    /// Looks at `stream` at `now`. `blank` is a picture with nothing on it (black, a sign on
    /// black), which never counts as the same picture: whether that is trouble is another
    /// watch's to say.
    pub(crate) fn take(&mut self, stream: &dyn CameraStream, blank: bool, now: Instant) -> Took {
        self.new_at.get_or_insert(now);
        let seen = stream.frames_seen();
        if seen == self.seen {
            return Took::Nothing;
        }
        (self.seen, self.new_at) = (seen, Some(now));
        let Some(frame) = stream.latest().filter(|_| !blank) else {
            (self.picture, self.same) = (None, 0);
            return Took::New;
        };
        let picture = hash_frame(&frame);
        if self.picture == Some(picture) {
            self.same = self.same.saturating_add(1);
            return Took::New;
        }
        let first = self.picture.is_none();
        (self.picture, self.same, self.same_since) = (Some(picture), 1, Some(now));
        if first {
            Took::New
        } else {
            self.before = None;
            Took::Changed
        }
    }

    /// How long the picture has been the same one at `now`, once it has come
    /// [`FROZEN_FRAMES`] times in a row: a still room in a strongly compressed stream repeats a
    /// picture for a second or so, and a count as well as a time keeps a slow look from
    /// calling two pictures a freeze.
    fn unchanged_for(&self, now: Instant) -> Option<Duration> {
        self.picture?;
        let since = self.same_since.filter(|_| self.same >= FROZEN_FRAMES)?;
        Some(now.saturating_duration_since(since))
    }

    /// True while the picture has been the same for `patience.stuck`, whether or not that is
    /// taken for a fault.
    pub(crate) fn unchanging(&self, now: Instant, patience: Patience) -> bool {
        self.unchanged_for(now)
            .is_some_and(|same| same >= patience.stuck)
    }

    /// [`stuck`] for this stream at `now`.
    pub(crate) fn stuck(&self, now: Instant, patience: Patience) -> Option<Trouble> {
        let quiet_for = self
            .new_at
            .map_or(Duration::ZERO, |at| now.saturating_duration_since(at));
        let same_for = self
            .unchanged_for(now)
            .filter(|_| self.before != self.picture);
        stuck(quiet_for, self.seen > 0, same_for, patience)
    }

    /// Number of new pictures in a row that were the same one.
    pub(crate) const fn same_frames(&self) -> u32 {
        self.same
    }

    /// True before the stream's first picture.
    pub(crate) const fn none_yet(&self) -> bool {
        self.seen == 0
    }

    /// The stream is being opened afresh for being stuck: if it comes back with the picture it
    /// was stuck on, that picture is left alone until a different one has come.
    pub(crate) fn restarted(&mut self) {
        self.before = self.picture;
    }

    /// The stream watched is gone: the next one is watched from its first picture. What it was
    /// stuck on when it was opened afresh is kept.
    pub(crate) fn forget(&mut self) {
        let before = self.before;
        *self = Self {
            before,
            ..Self::default()
        };
    }

    /// Nobody looked at the stream for a while: its gap and its repeats are counted again from
    /// `now`, so a camera is never blamed for what nobody watched.
    pub(crate) fn unwatched(&mut self, now: Instant) {
        self.new_at = Some(now);
        if self.picture.is_some() {
            (self.same, self.same_since) = (1, Some(now));
        }
    }
}

/// What tells one picture from another: an FNV-1a hash of its size and of about 8192 bytes
/// spread evenly over it (every byte up to 8 KB). Cheap even on 4K pictures.
pub(crate) fn hash_frame(frame: &Frame) -> u64 {
    let mut h: u64 = 0xcbf2_9ce4_8422_2325;
    for b in frame
        .width
        .to_le_bytes()
        .into_iter()
        .chain(frame.height.to_le_bytes())
    {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    let step = (frame.rgba.len() / 8192).max(1);
    for &b in frame.rgba.iter().step_by(step) {
        h ^= u64::from(b);
        h = h.wrapping_mul(0x0100_0000_01b3);
    }
    h ^= frame.rgba.len() as u64;
    h
}

#[cfg(test)]
mod tests {
    use super::*;

    const P: Patience = Patience {
        first: Duration::from_secs(10),
        stuck: Duration::from_secs(3),
    };

    #[test]
    fn the_rule_reads_the_gap_first_and_the_repeats_second() {
        let s = Duration::from_secs;
        assert_eq!(
            stuck(s(9), false, None, P),
            None,
            "a first picture may be slow"
        );
        assert_eq!(stuck(s(10), false, None, P), Some(Trouble::Quiet));
        assert_eq!(stuck(s(3), true, None, P), Some(Trouble::Quiet));
        assert_eq!(stuck(s(3), true, Some(s(9)), P), Some(Trouble::Quiet));
        assert_eq!(stuck(s(0), true, Some(s(2)), P), None);
        assert_eq!(stuck(s(0), true, Some(s(3)), P), Some(Trouble::Frozen));
    }

    #[test]
    fn one_byte_of_noise_is_a_different_picture() {
        let a = Frame::solid(1280, 720, [12, 12, 12, 255]);
        let mut b = a.clone();
        // A byte the sample reaches (the first), changed by one level.
        b.rgba[0] = 13;
        assert_ne!(hash_frame(&a), hash_frame(&b));
        assert_eq!(hash_frame(&a), hash_frame(&a.clone()));
    }
}
