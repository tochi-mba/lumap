//! *Stop all* can be taken back.
//!
//! A stop ends the fade, the cues that would follow, the countdown and the music. What was
//! running is kept: for [`TAKE_BACK_SECONDS`] *Take it back* lets all of it go on from where it
//! was, and after that *Start again from here* starts the show at that place, or at another one
//! picked on the show's position bar. A cue that goes makes both moot.

use super::music::ActiveCountdown;
use super::stage::{StageTarget, WallOwner};
use super::Editor;
use lumap_core::cues::{Cue, CueRunner};
use lumap_core::soundtrack::{clock, Soundtrack};

/// How long a stop can be taken back, in seconds.
pub const TAKE_BACK_SECONDS: f64 = 10.0;

/// The show as a stop left it.
#[derive(Debug, Clone)]
pub(super) struct Stopped {
    /// When it was stopped, on the show clock.
    at: f64,
    /// The cues as they ran, their clock standing at `at`.
    cues: CueRunner,
    /// The room effects' big moments that waited for the fade.
    moments: Vec<String>,
    countdown: Option<ActiveCountdown>,
    /// Where the music was, and whether it was held.
    music: Option<(f64, bool)>,
    /// What the cues and the music were run from: changed since, there is no going back to it.
    list: Vec<Cue>,
    soundtrack: Soundtrack,
    /// Who had the wall.
    owner: WallOwner,
    /// Where *Start again from here* starts, and how long the show is.
    place: Option<(f64, Option<f64>)>,
    /// The cues ran along that place, not the music alone.
    with_cues: bool,
}

impl Editor {
    /// Stops the show as [`Editor::cue_stop`] does, and keeps what ran so that it can be taken
    /// back. Stopping a show that is stopped already changes nothing of that: a button that
    /// sends when it is let go too, or one pressed twice, does not lose it.
    pub fn stop_show(&mut self, now: f64) {
        let running = self.transport(now);
        if running.is_none() && !self.cues.is_fading() && self.countdown.is_none() {
            let before = self.stopped.take();
            self.cue_stop();
            self.stopped = before;
            return;
        }
        let mut cues = self.cues.clone();
        if self.av_sync.cues_held {
            // Held for a film that was loading, not paused by a person.
            cues.resume(now);
        }
        let held = self.jukebox.paused() && !self.jukebox.soft_paused();
        let stopped = Stopped {
            at: now,
            cues,
            moments: self.moments.cued(),
            countdown: self.countdown.clone(),
            music: self.jukebox.position(now).map(|at| (at, held)),
            list: self.project.cues.clone(),
            soundtrack: self.project.soundtrack.clone(),
            owner: self.stage_state().owner,
            place: running.map(|t| (t.elapsed, t.total)),
            with_cues: self.cues_with_music(now),
        };
        self.cue_stop();
        self.status = match stopped.place {
            Some((at, _)) => format!("Stopped at {}.", clock(at)),
            None => "Stopped.".into(),
        };
        self.stopped = Some(stopped);
        self.remote_dirty = true;
    }

    /// The stop, while nothing has been started since.
    fn standing_stop(&self) -> Option<&Stopped> {
        let started = self.show_running() || self.cues.is_fading() || self.countdown.is_some();
        self.stopped.as_ref().filter(|_| !started)
    }

    /// True while *Take it back* can: for [`TAKE_BACK_SECONDS`] after a stop, unless something
    /// was started, a game has the wall, or the cues or the songs were changed since.
    #[must_use]
    pub fn can_take_back_stop(&self, now: f64) -> bool {
        self.standing_stop().is_some_and(|s| {
            let owner = self.stage_state().owner;
            let game = matches!(owner, WallOwner::Arcade | WallOwner::SpoutGame);
            (0.0..=TAKE_BACK_SECONDS).contains(&(now - s.at))
                && (!game || owner == s.owner)
                && self.cues.current == s.cues.current
                && self.project.cues == s.list
                && self.project.soundtrack == s.soundtrack
        })
    }

    /// Takes a stop back: the fade, the cues, the countdown and the music go on from where they
    /// were, as if no time had passed. What was paused is paused again. False when there is
    /// no stop to take back.
    pub fn take_back_stop(&mut self, now: f64) -> bool {
        if !self.can_take_back_stop(now) {
            return false;
        }
        let Some(stopped) = self.stopped.take() else {
            return false;
        };
        if stopped.owner == WallOwner::Show {
            // The ambient scene may have come up in the meantime.
            self.request_stage_owner(StageTarget::Show, "Take back Stop all");
        }
        let waited = now - stopped.at;
        self.av_sync.clear_hold();
        self.cues = stopped.cues;
        self.cues.stood_still(waited);
        self.moments.cue_again(stopped.moments);
        self.countdown = stopped.countdown.map(|mut countdown| {
            countdown.ends_at += waited;
            countdown
        });
        if let Some((at, held)) = stopped.music {
            self.jukebox.play(at, now);
            if held {
                self.jukebox.pause(now);
            }
        }
        // A try running now must not put the show back over this when it ends.
        self.note_live_touch();
        self.ambient.activity(now, true);
        self.status = if self.show_paused() {
            "Taken back. The show is paused where it was.".into()
        } else {
            "Taken back. The show goes on from where it was.".into()
        };
        self.remote_dirty = true;
        self.invalidate_frame_scenes();
        true
    }

    /// Where a stopped show starts again from, and how long the show is when it ends by itself.
    /// `None` when none was stopped, and when it had no place on a timeline.
    #[must_use]
    pub fn stopped_place(&self) -> Option<(f64, Option<f64>)> {
        self.standing_stop()?.place
    }

    /// Moves the place a stopped show starts again from. The wall and the speakers stay as they
    /// are. False when there is none.
    pub(super) fn move_stopped_place(&mut self, at: f64) -> bool {
        let Some((_, total)) = self.stopped_place().filter(|_| at.is_finite()) else {
            return false;
        };
        let at = at.clamp(0.0, total.unwrap_or(f64::MAX));
        if let Some(stopped) = &mut self.stopped {
            stopped.place = Some((at, total));
        }
        self.status = format!("The show will start again at {}.", clock(at));
        true
    }

    /// Starts a stopped show at the place it was stopped, or was moved to since. False when
    /// there is none.
    pub fn start_again_from_stop(&mut self, now: f64) -> bool {
        let Some((at, _)) = self.stopped_place() else {
            return false;
        };
        let with_cues = self.standing_stop().is_some_and(|s| s.with_cues);
        let went = if with_cues {
            self.play_show_from(at, now)
        } else {
            self.play_music_from(at, now)
        };
        if went {
            self.stopped = None;
            self.status = format!("Started again at {}.", clock(at));
            self.remote_dirty = true;
        }
        went
    }
}
