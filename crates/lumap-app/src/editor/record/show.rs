//! Shows that are recorded by themselves: every live show, or the ones ticked in a playlist.
//!
//! Such a film stays wanted until its show is over. One that cannot begin yet, because the film
//! before it is still being finished or because no camera is there, waits and begins as soon as
//! it can, and says afterwards how much of the show it missed.

use super::{Ask, Blocked, By, Late, NO_CAMERA_YET};
use crate::editor::LumapApp;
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
    /// A film of every live show begins and ends with the show.
    pub(super) fn follow_show(&mut self, every_show: bool, now: Instant) {
        let live = self.editor.show_mode;
        let changed = live != self.live.was_live;
        self.live.was_live = live;
        if changed && live && every_show {
            self.record_show(By::Show, now);
        } else if changed && !live && self.record.by() == Some(By::Show) {
            self.record_ask(Ask::Stop, By::Show, now);
        }
        // One that never began is over with its show, or when it is no longer asked for.
        let waits = matches!(self.live.record_next, Some((_, By::Show)));
        if waits && !(live && every_show) {
            // Over with its show it was missed; no longer asked for, it was not.
            let said = if live {
                self.forget_next_recording()
            } else {
                self.miss_next_recording()
            };
            if let Some(said) = said {
                self.editor.status = said;
            }
        }
    }

    /// Records the show that begins now, or as soon as that is possible.
    pub(crate) fn record_show(&mut self, by: By, now: Instant) {
        if !self.record.active() && passes(self.record_blocked()) {
            let show = self.editor.project.name.clone();
            self.live.record_next = Some((show, by));
            self.wait_for(Late::Camera, now);
            self.editor.status = NO_CAMERA_YET.into();
            return;
        }
        self.record_ask(Ask::Start, by, now);
        if self.live.record_next.is_some() {
            self.wait_for(Late::LastFilm, now);
        } else if self.record.active() {
            self.record.show_began(now, Late::Camera);
        } else {
            self.show_could_not_start();
        }
    }

    /// A show's recording was to begin by itself and did not: why, on the card and in the pill.
    fn show_could_not_start(&mut self) {
        let last = self.record.last().and_then(|last| last.problem.clone());
        let why = match self.record_blocked() {
            Some(blocked) => blocked.text().trim_end_matches('.').to_string(),
            None => last.unwrap_or_else(|| "the recording did not start".into()),
        };
        self.show_missed(&why);
    }

    /// Keeps why a show was not recorded until somebody has read it.
    pub(super) fn show_missed(&mut self, why: &str) {
        self.panels.record_card.missed = Some(why.to_string());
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
        let Some(by) = self.live.record_next.as_ref().map(|(_, by)| *by) else {
            return;
        };
        if self.live.record_waits.is_some() {
            let blocked = self.record_blocked();
            if passes(blocked) {
                self.look_for_a_camera(now);
                return;
            }
        }
        self.live.record_next = None;
        let waited = self.live.record_waits.take();
        self.record_ask(Ask::Start, by, now);
        if !self.record.active() {
            // Nothing of the playlist's to stop when its show ends.
            self.live.playlist.active_recording = false;
            if waited.is_some() {
                self.show_could_not_start();
            }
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

    /// Lets go of a recording that still waits for its turn, because somebody said so. Returns
    /// what to tell the user: that show is not recorded, and why.
    pub(crate) fn forget_next_recording(&mut self) -> Option<String> {
        let (show, why) = self.drop_next_recording()?;
        Some(format!("{show} was not recorded: {why}."))
    }

    /// [`Self::forget_next_recording`] for one whose show is over before it could begin: that
    /// stays on the card until it was read.
    pub(crate) fn miss_next_recording(&mut self) -> Option<String> {
        let (show, why) = self.drop_next_recording()?;
        self.show_missed(why);
        Some(format!("{show} was not recorded: {why}."))
    }

    fn drop_next_recording(&mut self) -> Option<(String, &'static str)> {
        let (show, _) = self.live.record_next.take()?;
        let why = match self.live.record_waits.take().map(|w| w.why) {
            Some(Late::Camera) => "there was no camera",
            _ => "the recording before it was still being finished",
        };
        Some((show, why))
    }
}
