//! Content from a file that cannot be shown: what its surface shows meanwhile, and how it comes
//! back.
//!
//! The wall never shows an error. A photo, a film or a picture sequence that will not open, or
//! that stops in the middle, gives no picture of its own: its surface keeps the last good one
//! ([`crate::SourceSet`] keeps a source's last picture), and with none it is not drawn, so what
//! is under it shows. Why it is not there is said by [`FrameSource::buffer_error`], for the
//! editor and the person running the show.
//!
//! [`Mending`] is every such source, from the moment it is opened. While its content is in
//! trouble it looks at the file now and then, on a thread (a network drive that is gone can
//! hold a look for many seconds), and opens it again when it is worth it: at once when the file
//! came back or changed, at the next few looks when it played before, and otherwise once a
//! minute. The new one takes over when it has a picture, so the surface goes from what it kept
//! straight to that; a film goes on from where it stopped.

use crate::late::Hold;
use crate::{video, Frame, FrameSource, SourceError, Standby};
use lumap_core::project::{Playback, SourceKind};
use std::path::{Path, PathBuf};
use std::sync::mpsc::{sync_channel, Receiver, TryRecvError};
use std::sync::Arc;
use std::time::SystemTime;

/// Seconds between one look at the file and the next, the last of them from then on: the
/// pauses a camera that is gone is tried again with.
const LOOKS: [f64; 3] = [2.0, 4.0, 8.0];

/// How long the very file that would not open is left before it is opened again: long enough
/// that a broken photo in a room that is always on costs nothing, and still there for what was
/// wrong elsewhere (ffmpeg was missing, another program held the file). For a JPEG missing its
/// end mark, this is also how long it must sit unchanged before lumap shows it anyway, since
/// half a photo is better than none once a copy is clearly no longer running.
const SAME_FILE: f64 = 60.0;

/// How often a film that played is opened again at the next look before it waits as long as a
/// file that never opened: a decoder that was killed comes straight back, and a film with a
/// broken middle does not start an ffmpeg every few seconds for ever.
const SOON: u32 = 3;

/// The file as a look found it: how long it is and when it was last written.
type Stamp = (u64, Option<SystemTime>);

fn stamp(path: &Path) -> Option<Stamp> {
    let file = std::fs::metadata(path).ok()?;
    Some((file.len(), file.modified().ok()))
}

/// Content that gives no picture, only the reason.
pub(crate) struct Refused(pub String);

impl FrameSource for Refused {
    fn frame(&mut self, _t: f64) -> Option<Arc<Frame>> {
        None
    }

    fn buffer_error(&self) -> Option<&str> {
        Some(&self.0)
    }
}

/// How the content of a file is opened on a thread of its own.
pub(crate) struct Opener {
    /// The source it is for, for the log.
    pub id: String,
    /// The file or folder, resolved.
    pub path: PathBuf,
    /// The ffmpeg tools for a film: the ones lumap finds when `None`.
    pub tools: Option<video::Tools>,
    /// Waited for before a picture is decoded (a test's).
    pub hold: Option<Hold>,
}

impl Opener {
    /// Starts opening `kind` and returns its source at once; `None` for content with no file.
    pub(crate) fn open(&self, kind: &SourceKind, allow_half: bool) -> Option<Box<dyn FrameSource>> {
        Some(match kind {
            SourceKind::Video { playback, .. } => {
                let tools = self.tools.clone();
                Box::new(video::VideoSource::open_background(
                    tools.unwrap_or_else(video::Tools::from_env),
                    &self.path,
                    *playback,
                ))
            }
            SourceKind::Image { .. } => {
                Box::new(crate::still::StillSource::open_held_allowing_half(
                    &self.path,
                    self.hold.clone(),
                    allow_half,
                ))
            }
            SourceKind::Sequence { fps, playback, .. } => {
                Box::new(crate::sequence_late::LateSequence::open(
                    &self.path,
                    *fps,
                    *playback,
                    self.hold.clone(),
                ))
            }
            _ => return None,
        })
    }
}

/// What is known of content that cannot be shown.
struct Trouble {
    /// Why, in words for a person.
    why: String,
    /// The file when it was last opened or looked at; `None` when it was not there.
    file: Option<Stamp>,
    /// `file` is known: a look has answered, or the file was known to be missing.
    known: bool,
    /// Looks begun, and when the next one is due.
    looks: usize,
    next_look: f64,
    /// When it was last opened.
    opened: f64,
    /// A look under way.
    looking: Option<Receiver<Option<Stamp>>>,
    /// The content being opened again.
    again: Option<Box<dyn FrameSource>>,
}

/// The content of a file, which comes back by itself after it could not be shown.
#[allow(clippy::struct_excessive_bools)] // each is a fact of its own
pub(crate) struct Mending {
    source: Box<dyn FrameSource>,
    kind: SourceKind,
    opener: Opener,
    /// It was refused when it was asked for, which is in the log already.
    said: bool,
    /// It was refused because its file was not there.
    missing: bool,
    /// It has given a picture.
    played: bool,
    /// How many times it has been opened again, and when it last came back. Trouble within a
    /// minute of that is the same trouble: a film that breaks at one spot is not new each time.
    tries: u32,
    back: f64,
    /// It came back while nothing showed it, and nobody has been given its picture yet.
    owed: bool,
    trouble: Option<Trouble>,
}

impl Mending {
    /// `source`, just opened as `kind`.
    pub(crate) fn new(source: Box<dyn FrameSource>, kind: SourceKind, opener: Opener) -> Self {
        Self {
            source,
            kind,
            opener,
            said: false,
            missing: false,
            played: false,
            tries: 0,
            back: 0.0,
            owed: false,
            trouble: None,
        }
    }

    /// What stands in for content that would not open because of `error`.
    pub(crate) fn refused(error: &SourceError, kind: SourceKind, opener: Opener) -> Self {
        let missing = !opener.path.exists();
        let why = if missing {
            gone(&opener.path)
        } else {
            error.to_string()
        };
        let mut mending = Self::new(Box::new(Refused(why)), kind, opener);
        mending.said = true;
        mending.missing = missing;
        mending
    }

    fn failed(&self) -> bool {
        self.source.buffer_error().is_some()
    }

    /// Begins a trouble when the content has just failed, and forgets one that has passed.
    fn notice(&mut self, t: f64) {
        let Some(why) = self.source.buffer_error() else {
            self.trouble = None;
            return;
        };
        if self.trouble.is_none() {
            if !(0.0..SAME_FILE).contains(&(t - self.back)) {
                self.tries = 0;
            }
            if !self.said {
                let id = self.opener.id.as_str();
                log::warn!(event = lumap_core::flight::SOURCE_FAILED, source = id; "source {id:?}: {why}");
            }
            self.trouble = Some(Trouble {
                why: why.to_string(),
                file: None,
                known: self.missing,
                looks: 0,
                next_look: t,
                opened: t,
                looking: None,
                again: None,
            });
        }
    }

    /// Looks after content in trouble at frame-clock time `t`, without waiting. Once it is
    /// mended `source` is the new one, and this is its first picture.
    fn tend(&mut self, t: f64) -> Option<Arc<Frame>> {
        self.notice(t);
        let trouble = self.trouble.as_mut()?;
        // The clock went back (a new show): the pauses are counted from here.
        trouble.next_look = trouble.next_look.min(t + LOOKS[LOOKS.len() - 1]);
        trouble.opened = trouble.opened.min(t);
        if let Some(again) = &mut trouble.again {
            if let Some(picture) = again.frame(t) {
                log::info!("source {:?} can be shown again", self.opener.id);
                self.source = trouble.again.take()?;
                self.trouble = None;
                self.said = false;
                self.missing = false;
                self.played = true;
                self.back = t;
                return Some(picture);
            }
            if let Some(why) = again.buffer_error() {
                trouble.why = why.to_string();
                trouble.again = None;
            }
            return None;
        }
        if let Some(look) = &trouble.looking {
            let file = match look.try_recv() {
                Ok(file) => file,
                Err(TryRecvError::Empty) => return None,
                Err(TryRecvError::Disconnected) => trouble.file,
            };
            trouble.looking = None;
            if let Some(allow_half) = self.worth_opening(t, file) {
                self.open_again(t, allow_half);
            }
        } else if t >= trouble.next_look {
            trouble.next_look = t + LOOKS[trouble.looks.min(LOOKS.len() - 1)];
            trouble.looks += 1;
            let (tx, rx) = sync_channel(1);
            let path = self.opener.path.clone();
            let _ = std::thread::Builder::new()
                .name("lumap-file-look".into())
                .spawn(move || {
                    let _ = tx.send(stamp(&path));
                });
            trouble.looking = Some(rx);
        }
        None
    }

    /// Notes the file as a look found it, and says whether to open it again now (`Some(true)`
    /// when a half-copied JPEG has sat unchanged for [`SAME_FILE`] and should be shown anyway).
    fn worth_opening(&mut self, t: f64, file: Option<Stamp>) -> Option<bool> {
        let Some(trouble) = &mut self.trouble else {
            return None;
        };
        let changed = trouble.known && file != trouble.file;
        let soon = self.played && self.tries < SOON;
        let stale = trouble.known && t - trouble.opened >= SAME_FILE;
        let again_anyway = soon || stale;
        let allow_half = !changed && stale && trouble.why.contains(crate::sequence::HALF_COPIED);
        trouble.known = true;
        trouble.file = file;
        if file.is_none() {
            trouble.why = gone(&self.opener.path);
        }
        (file.is_some() && (changed || again_anyway)).then_some(allow_half)
    }

    /// Starts opening the file again, a film from where it stopped.
    fn open_again(&mut self, t: f64, allow_half: bool) {
        let mut again = self.opener.open(&self.kind, allow_half);
        if let (Some(again), true, Some((at, _))) =
            (&mut again, self.played, self.source.playhead())
        {
            again.seek(at);
        }
        self.tries += 1;
        if let Some(trouble) = &mut self.trouble {
            trouble.opened = t;
            trouble.again = again;
        }
    }

    /// The content in use and the one being opened, for what the show asks of both.
    fn each(&mut self, mut ask: impl FnMut(&mut dyn FrameSource)) {
        ask(self.source.as_mut());
        if let Some(again) = self.trouble.as_mut().and_then(|t| t.again.as_mut()) {
            ask(again.as_mut());
        }
    }
}

/// What a person is told of a file that is not there.
fn gone(path: &Path) -> String {
    format!("the file {} is missing", path.display())
}

impl FrameSource for Mending {
    /// Its picture; in trouble, the last one a film had, or nothing.
    fn frame(&mut self, t: f64) -> Option<Arc<Frame>> {
        self.owed = false;
        let picture = self.source.frame(t);
        if self.failed() {
            return self.tend(t).or(picture);
        }
        self.trouble = None;
        self.played |= picture.is_some();
        picture
    }

    fn is_live(&self) -> bool {
        self.owed
            || self.source.is_live()
            || self.trouble.as_ref().is_some_and(|t| t.again.is_some())
    }

    /// In trouble it rests while nothing shows it, and is still looked after.
    fn rests(&self) -> bool {
        self.failed() || self.source.rests()
    }

    fn rest(&mut self, t: f64) {
        self.source.rest(t);
        if self.failed() && self.tend(t).is_some() {
            self.owed = true;
        }
    }

    fn set_playback(&mut self, playback: &Playback) {
        if let Some(mine) = self.kind.playback_mut() {
            *mine = *playback;
        }
        self.each(|s| s.set_playback(playback));
    }

    fn configure(&mut self, kind: &SourceKind) {
        self.kind = kind.clone();
        self.each(|s| s.configure(kind));
    }

    fn standby(&self) -> Option<Standby> {
        match self.buffer_error() {
            Some(why) => Some(Standby::Retrying(why.to_string())),
            None => self.source.standby(),
        }
    }

    /// Never late while it has nothing to be late with.
    fn behind(&self) -> f64 {
        if self.failed() {
            0.0
        } else {
            self.source.behind()
        }
    }

    /// Not while it is opened again after a failure: a show that plays on without it must not
    /// stop to wait for it.
    fn is_buffering(&self) -> bool {
        !self.failed() && self.source.is_buffering()
    }

    fn buffer_error(&self) -> Option<&str> {
        let why = self.source.buffer_error()?;
        Some(self.trouble.as_ref().map_or(why, |t| t.why.as_str()))
    }

    fn seek(&mut self, seconds: f64) -> Option<f64> {
        let at = self.source.seek(seconds);
        if let Some(again) = self.trouble.as_mut().and_then(|t| t.again.as_mut()) {
            again.seek(seconds);
        }
        at
    }

    fn playhead(&self) -> Option<(f64, Option<f64>)> {
        self.source.playhead()
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
#[path = "mend_tests.rs"]
mod tests;
