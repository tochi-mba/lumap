//! A GIF or a folder of pictures opened on a thread of its own, so opening a show (or adding
//! one to a running show) never holds the wall still while a long GIF is decoded.
//!
//! [`SequenceSource::open`] decodes a whole GIF, or the first pictures of a folder, before it
//! returns. Here that happens on a thread, the way a photo opens ([`crate::still`]): until it
//! is ready the surface keeps what it showed (nothing, for a show just opened), and a file
//! that will not open shows the magenta "missing" picture and says why. What the show asks of
//! it meanwhile (its playback, a new rate, a seek) is kept and given to it when it arrives. A
//! render without a window ([`crate::SourceSet::open`]) never comes here.

use crate::late::{Hold, Late};
use crate::sequence::SequenceSource;
use crate::{Frame, FrameSource, Standby};
use lumap_core::project::{Playback, SourceKind};
use std::path::Path;
use std::sync::Arc;

/// A picture sequence opening on a thread of its own (see [`SequenceSource::open_background`]).
pub struct LateSequence {
    late: Late<SequenceSource>,
    /// The playback the show asks for now, given to the sequence when it arrives.
    playback: Playback,
    /// The settings the show changed while it opened (a new rate), given to it when it arrives.
    kind: Option<SourceKind>,
    /// Where the show sent the playhead while it opened.
    seek: Option<f64>,
}

impl SequenceSource {
    /// Starts opening the GIF or folder at `path` on a thread and returns at once.
    #[must_use]
    pub fn open_background(path: &Path, fps: f64, playback: Playback) -> LateSequence {
        LateSequence::open(path, fps, playback, None)
    }
}

impl LateSequence {
    /// Opens on a thread, waiting for `hold` there before it decodes.
    pub(crate) fn open(path: &Path, fps: f64, playback: Playback, hold: Option<Hold>) -> Self {
        let late = Late::spawn(
            "picture sequence",
            "lumap-sequence",
            path,
            hold,
            move |file| SequenceSource::open(file, fps, playback),
        );
        Self {
            late,
            playback,
            kind: None,
            seek: None,
        }
    }

    /// Gives the sequence that just arrived what the show asked of it while it opened.
    fn catch_up(&mut self) {
        let (playback, kind, seek) = (self.playback, self.kind.take(), self.seek.take());
        let Some(seq) = self.late.ready_mut() else {
            return;
        };
        seq.set_playback(&playback);
        if let Some(kind) = kind {
            seq.configure(&kind);
        }
        if let Some(at) = seek {
            seq.seek(at);
        }
    }

    /// True while it is still opening.
    #[must_use]
    pub fn is_opening(&self) -> bool {
        self.late.is_waiting()
    }
}

impl FrameSource for LateSequence {
    /// Nothing while it opens (the surface keeps its last picture), then its pictures, or the
    /// missing picture when it would not open.
    fn frame(&mut self, t: f64) -> Option<Arc<Frame>> {
        if self.late.settle() {
            self.catch_up();
        }
        if let Some(seq) = self.late.ready_mut() {
            return seq.frame(t);
        }
        self.late.missing().map(Arc::clone)
    }

    /// Asked again every frame until it arrives; then as the sequence says.
    fn is_live(&self) -> bool {
        self.late.is_waiting() || self.late.ready().is_some_and(FrameSource::is_live)
    }

    /// Never rests while it opens, so it is looked at until it arrives.
    fn rests(&self) -> bool {
        self.late.ready().is_some_and(FrameSource::rests)
    }

    fn set_playback(&mut self, playback: &Playback) {
        self.playback = *playback;
        if let Some(seq) = self.late.ready_mut() {
            seq.set_playback(playback);
        }
    }

    fn configure(&mut self, kind: &SourceKind) {
        match self.late.ready_mut() {
            Some(seq) => seq.configure(kind),
            None => self.kind = Some(kind.clone()),
        }
    }

    fn seek(&mut self, seconds: f64) -> Option<f64> {
        if let Some(seq) = self.late.ready_mut() {
            return seq.seek(seconds);
        }
        let at = if seconds.is_finite() {
            seconds.max(0.0)
        } else {
            0.0
        };
        self.seek = Some(at);
        Some(at)
    }

    fn playhead(&self) -> Option<(f64, Option<f64>)> {
        match self.late.ready() {
            Some(seq) => seq.playhead(),
            None => Some((self.seek.unwrap_or(0.0), None)),
        }
    }

    fn standby(&self) -> Option<Standby> {
        self.late.is_waiting().then_some(Standby::Starting)
    }

    fn is_buffering(&self) -> bool {
        self.late.is_waiting()
    }

    fn buffer_error(&self) -> Option<&str> {
        self.late.why()
    }
}

#[cfg(test)]
#[allow(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::float_cmp,
    clippy::field_reassign_with_default
)]
#[path = "sequence_late_tests.rs"]
mod tests;
