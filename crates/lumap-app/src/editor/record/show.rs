//! Shows that are recorded by themselves: every live show, or the ones ticked in a playlist.
//!
//! Such a film stays wanted until its show is over. One that cannot begin yet, because the film
//! before it is still being finished or because no camera is there, waits and begins as soon as
//! it can, and says afterwards how much of the show it missed.

use super::{Allowed, Blocked, By, Late, MayStart, NO_CAMERA_YET};
use crate::editor::LumapApp;
use lumap_core::recording::may_start;
use std::time::{Duration, Instant};

/// How often the cameras are listed again while a show waits for one: a list is a program run,
/// and a camera that was just plugged in is worth a few seconds.
const LOOK_AGAIN: Duration = Duration::from_secs(5);

/// A show that is to be recorded and waits for it.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Waits {
    /// When the show began.
    pub began: Instant,
    /// What keeps its film from beginning.
    pub why: Late,
    /// When the cameras were last listed for it.
    looked: Instant,
}

/// Whether what blocks a recording may be over in a moment, so that waiting makes sense.
fn passes(why: Option<Blocked>) -> bool {
    matches!(why, Some(Blocked::Looking | Blocked::NoCamera))
}

impl LumapApp {
    /// A film of every live show a person took live begins and ends with the show. One that a
    /// program took live is not filmed, and that is said once.
    pub(super) fn follow_show(&mut self, every_show: bool, now: Instant) {
        let live = self.editor.show_mode;
        let changed = live != self.live.was_live;
        self.live.was_live = live;
        if changed && live && every_show {
            match may_start(self.editor.live_show_asker()) {
                Ok(may) => self.record_show(may, now),
                Err(why) => {
                    let said = self.editor.status.trim_end_matches('.');
                    self.editor.status = if said.is_empty() {
                        why.into()
                    } else {
                        format!("{said}. {why}")
                    };
                }
            }
        } else if changed && !live && self.record.by() == Some(By::Show) {
            self.record_ask(Allowed::Stop, now);
        }
        // One that never began is over with its show, or when it is no longer asked for.
        let next = self.live.record_next.as_ref();
        let waits = next.is_some_and(|(_, may)| may.ends_with_its_show());
        if waits && !(live && every_show) {
            if let Some(missed) = self.forget_next_recording() {
                self.editor.status = missed;
            }
        }
    }

    /// Records the show that begins now, or as soon as that is possible.
    pub(crate) fn record_show(&mut self, may: MayStart, now: Instant) {
        if !self.record.active() && passes(self.record_blocked()) {
            let show = self.editor.project.name.clone();
            self.live.record_next = Some((show, may));
            self.wait_for(Late::Camera, now);
            self.editor.status = NO_CAMERA_YET.into();
            return;
        }
        self.record_ask(Allowed::Start(may), now);
        if self.live.record_next.is_some() {
            self.wait_for(Late::LastFilm, now);
        } else {
            self.record.show_began(now, Late::Camera);
        }
    }

    fn wait_for(&mut self, why: Late, now: Instant) {
        self.live.record_waits = Some(Waits {
            began: now,
            why,
            looked: now,
        });
    }

    /// True while a show that is to be recorded waits for it.
    pub(crate) fn show_waits(&self) -> bool {
        self.live.record_next.is_some() && self.live.record_waits.is_some()
    }

    /// Starts the recording that waited, once the one before it is finished and, for a show's,
    /// once there is a camera.
    pub(super) fn start_next_recording(&mut self, now: Instant) {
        if self.record.active() || self.live.closing.is_some() {
            return;
        }
        if self.live.record_next.is_none() {
            return;
        }
        if self.live.record_waits.is_some() {
            let blocked = self.record_blocked();
            if passes(blocked) {
                self.look_for_a_camera(now);
                return;
            }
        }
        let Some((_, may)) = self.live.record_next.take() else {
            return;
        };
        let waited = self.live.record_waits.take();
        self.record_ask(Allowed::Start(may), now);
        if !self.record.active() {
            // Nothing of the playlist's to stop when its show ends.
            self.live.playlist.active_recording = false;
        } else if let Some(waits) = waited {
            self.record.show_began(waits.began, waits.why);
        }
    }

    /// A show waits for a camera: what cameras there are is asked again now and then, so that
    /// one plugged in during the show is found without anybody pressing Refresh.
    fn look_for_a_camera(&mut self, now: Instant) {
        let Some(waits) = &mut self.live.record_waits else {
            return;
        };
        waits.why = Late::Camera;
        if now.saturating_duration_since(waits.looked) >= LOOK_AGAIN && !self.camera.looking() {
            waits.looked = now;
            self.camera.refresh();
        }
    }

    /// Lets go of a recording that still waits for its turn. Returns what to tell the user: that
    /// show is not recorded, and why.
    pub(crate) fn forget_next_recording(&mut self) -> Option<String> {
        let (show, _) = self.live.record_next.take()?;
        let why = match self.live.record_waits.take().map(|w| w.why) {
            Some(Late::Camera) => "there was no camera",
            _ => "the recording before it was still being finished",
        };
        Some(format!("{show} was not recorded: {why}."))
    }
}
