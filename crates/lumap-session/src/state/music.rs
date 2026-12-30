//! The show's music and the show that makes itself: the soundtrack's songs, the made show, and
//! the transport that keeps a self-running cue list and its music together.

use super::av_sync::{
    read_av_sync_mode, write_av_sync_mode, AvSyncInput, ShowAvSyncMode, SOFT_PAUSE_FADE_SECS,
};
use super::Editor;
use lumap_core::cues::{part_of, run_seconds, start_times};
use lumap_core::params::{ParamAddress, ParamPatch, ParamValue};
use std::collections::HashSet;
use std::sync::{Mutex, OnceLock};

#[path = "music_maker.rs"]
mod music_maker;
#[path = "music_stop.rs"]
mod music_stop;

pub(in crate::state) fn drop_session(session_id: u64) {
    music_stop::drop_session(session_id);
}

/// Sessions currently holding a cue resumed without its music (kept outside `Editor` fields so
/// `state/mod.rs` stays unchanged, matching `music_stop`).
fn resumed_silent_sessions() -> &'static Mutex<HashSet<u64>> {
    static SESSIONS: OnceLock<Mutex<HashSet<u64>>> = OnceLock::new();
    SESSIONS.get_or_init(|| Mutex::new(HashSet::new()))
}

/// The most cues that follow on in one frame: a list of zero-second follow-ons that loops must
/// not hold the frame for ever.
const MOST_FOLLOWS: usize = 64;
/// Cues and music within this many seconds of each other on the timeline run together: a
/// scrub moves both.
const TOGETHER: f64 = 2.5;
/// The crossfade a soundtrack starts with, in seconds.
pub const CROSSFADE: f64 = 4.0;

/// Active pre-show countdown waiting to fire `target_cue`.
#[derive(Debug, Clone, PartialEq)]
pub struct ActiveCountdown {
    /// Cue index to trigger when `ends_at` arrives.
    pub target_cue: usize,
    /// Show-clock instant when the countdown expires and fires GO.
    pub ends_at: f64,
    /// Total configured duration in seconds.
    pub total: f64,
    /// Message displayed on projector outputs during the countdown.
    pub message: String,
}

/// Where a running show is, for the transport line.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Transport {
    /// Seconds into the show.
    pub elapsed: f64,
    /// How long the show lasts, when it ends by itself.
    pub total: Option<f64>,
    /// The song sounding.
    pub song: Option<String>,
    /// Seconds until the next cue goes by itself; `None` while the show waits for GO.
    pub next_in: Option<f64>,
}

impl Editor {
    /// Marks this session as holding a resumed cue whose music waits for explicit GO or Play.
    pub(crate) fn mark_resumed_silent(&self) {
        if let Ok(mut set) = resumed_silent_sessions().lock() {
            set.insert(self.session_id);
        }
    }

    /// Clears the resumed-without-music hold when the user explicitly starts or stops playback.
    pub(crate) fn clear_resumed_silent(&self) {
        if let Ok(mut set) = resumed_silent_sessions().lock() {
            set.remove(&self.session_id);
        }
    }

    /// True while a resumed cue keeps the show active without starting its music.
    pub(crate) fn is_resumed_silent(&self) -> bool {
        resumed_silent_sessions()
            .lock()
            .is_ok_and(|set| set.contains(&self.session_id))
    }

    /// GO a cue by index. The first cue starts the music; a cue on the show's timeline moves
    /// the music to its place. A pre-show countdown still running ends here.
    pub fn cue_go(&mut self, index: usize, now: f64) -> bool {
        let Some(cue) = self.project.cues.get(index).cloned() else {
            return false;
        };
        self.clear_resumed_silent();
        music_stop::note_clock(self.session_id, now);
        music_stop::clear(self.session_id);
        // However the cue was asked for (by name, Back, the list), the show has started: a
        // countdown still running would otherwise fire its own cue at zero, over this one.
        if self.countdown.take().is_some() {
            self.remote_dirty = true;
        }
        self.request_stage_owner(super::stage::StageTarget::Show, &cue.name);
        // By its number: a cue's name is often a song's.
        log::info!(
            event = lumap_core::flight::CUE_GO,
            cue = index + 1,
            of = self.project.cues.len();
            "GO: cue {} of {}",
            index + 1,
            self.project.cues.len()
        );
        music_maker::note_made_show_start(self, &cue.id);
        self.cues.go(&self.project, &cue, index, now);
        self.send_cue_feedback();
        // A GO by hand is the show's: a try running now must not stop it when it ends.
        self.note_live_touch();
        self.note_owner_only_cue(&cue);
        self.moments.come_with(&cue);
        self.ambient.activity(now, true);
        self.selected_cue = Some(index);
        self.start_music(index, now);
        // A GO ends a pause: music the cue leaves as it is plays on with it.
        self.jukebox.resume(now);
        // Pre-warm active cue video sources so audio and surface films start together on frame 0.
        let target_pos = start_times(&self.project.cues)
            .get(index)
            .copied()
            .unwrap_or(0.0);
        let active_videos = self.active_cue_video_sources();
        if !active_videos.is_empty() {
            self.sources.prewarm_sources(&active_videos, target_pos);
        }
        let buffering = self.sources.buffering_among(&active_videos);
        self.av_sync.begin_preroll(now, target_pos, buffering);
        if self.av_sync.is_holding() {
            self.status = super::av_sync::STATUS_PREROLL.into();
        }
        self.dispatch_rule_event(
            lumap_core::rules::RuleEvent::CueGo {
                id: cue.id,
                name: cue.name,
            },
            now,
        );
        self.invalidate_frame_scenes();
        true
    }

    /// GO a cue by id.
    pub fn cue_go_id(&mut self, id: &str, now: f64) -> bool {
        match self.project.cues.iter().position(|c| c.id == id) {
            Some(i) => self.cue_go(i, now),
            None => false,
        }
    }

    /// The id of the cue a live show has on the wall: not one that was stopped or paused, nor
    /// one the ambient scene or a game has taken over from.
    pub fn cue_on_the_wall(&self) -> Option<&str> {
        let on = self.show_mode && self.cues.since.is_some() && self.cues.paused.is_none();
        let cue = self.project.cues.get(self.cues.current.filter(|_| on)?)?;
        (self.stage_state().owner == super::stage::WallOwner::Show).then_some(cue.id.as_str())
    }

    /// GO the next cue (Space).
    pub fn cue_go_next(&mut self, now: f64) -> Option<usize> {
        let index = self.cues.next_stop(&self.project.cues)?;
        self.cue_go(index, now).then_some(index)
    }

    /// True while a GO at `now` would be ignored: the show has a GO guard and the last GO was
    /// less than that long ago.
    #[must_use]
    pub fn go_guard_holds(&self, now: f64) -> bool {
        let guard = self.project.go_guard;
        guard > 0.0 && self.last_go.is_some_and(|at| now >= at && now - at < guard)
    }

    /// GO: the next cue (`index` `None`) or one cue. Arms the optional pre-show countdown on
    /// the first GO if configured, skips to immediate GO if a countdown is already running, or
    /// fires the cue immediately otherwise. A GO of the next cue inside the show's GO guard
    /// after the last one is a doubled press: it is ignored, and the status line says so.
    pub fn cue_go_with_countdown(&mut self, index: Option<usize>, now: f64) -> bool {
        if index.is_some() {
            return self.go_or_count(index, now);
        }
        // Space after Pause resumes instead of skipping to the next part.
        if self.cues.paused.is_some() || (self.jukebox.paused() && self.cues.waiting.is_none()) {
            return self.resume_show(now);
        }
        if self.go_guard_holds(now) {
            self.status = "GO ignored: pressed twice".into();
            return false;
        }
        let went = self.go_or_count(None, now);
        if went {
            self.last_go = Some(now);
        }
        went
    }

    /// Back: fades to the part of the show before the live one, or to the start of this one when
    /// it has run for a while ([`lumap_core::cues::CueRunner::back_stop`]), with that cue's own
    /// fade. False at the start of the first part and when no cue has gone.
    pub fn cue_back(&mut self, now: f64) -> bool {
        self.countdown = None;
        if let Some(index) = self.cues.back_stop(&self.project.cues, now) {
            return self.cue_go(index, now);
        }
        self.status = "Back: already at the first cue".into();
        false
    }

    /// The cue GO runs now: the one a countdown waits for, else the next.
    #[must_use]
    pub fn next_go(&self) -> Option<usize> {
        let waits_for = self.countdown.as_ref().map(|cd| cd.target_cue);
        waits_for
            .or_else(|| self.cues.next_stop(&self.project.cues))
            .filter(|i| *i < self.project.cues.len())
    }

    /// Whole seconds left of a running countdown, as the desktop's GO counts them.
    #[must_use]
    pub fn countdown_seconds(&self, now: f64) -> Option<u32> {
        let (left, ..) = self.countdown_remaining(now)?;
        Some(left.ceil().clamp(1.0, 3600.0) as u32)
    }

    /// Runs GO or Back for a phone whose button named the cue `expect`. When it would run
    /// another cue by now, or `skips` a countdown the button did not tell of (or the other way
    /// round), nothing changes and the refusal says what the button does now.
    pub(super) fn run_expected_cue(
        &mut self,
        back: bool,
        expect: &str,
        skips: bool,
        now: f64,
    ) -> Result<bool, String> {
        use lumap_core::command::{Actor, Command, CommandEnvelope};
        let word = if back { "Back" } else { "GO" };
        let runs = if back {
            self.cues.back_stop(&self.project.cues, now)
        } else {
            self.next_go()
        };
        let Some(cue) = runs.and_then(|i| self.project.cues.get(i)) else {
            return Err(if back {
                "Back did nothing: there is no cue before this one now.".into()
            } else {
                "GO did nothing: the last cue has already gone.".into()
            });
        };
        let name = if cue.name.trim().is_empty() {
            &cue.id
        } else {
            &cue.name
        };
        if cue.id != expect {
            return Err(format!(
                "{word} did nothing: it would now run {name}. Press {word} again if you want that."
            ));
        }
        if !back && self.countdown.is_some() != skips {
            return Err(if skips {
                format!("GO did nothing: the countdown is over. Press GO again to run {name}.")
            } else {
                format!("The countdown to {name} is already running. Press GO again to skip it.")
            });
        }
        let command = if back {
            Command::SetParam {
                address: "/cue/back".into(),
                value: ParamValue::Bool(true),
            }
        } else {
            Command::GoCue { id: None }
        };
        self.dispatch(CommandEnvelope::new(Actor::PhoneRemote, command), now)
            .map(|o| o.changed)
    }

    fn go_or_count(&mut self, index: Option<usize>, now: f64) -> bool {
        if let Some(cd) = self.countdown.take() {
            return self.cue_go(index.unwrap_or(cd.target_cue), now);
        }
        let target = match index.or_else(|| self.cues.next_stop(&self.project.cues)) {
            Some(i) if i < self.project.cues.len() => i,
            _ => return false,
        };
        let cfg = self.project.countdown.clone();
        if cfg.enabled
            && cfg.seconds.is_finite()
            && cfg.seconds > 0.0
            && self.cues.current.is_none()
        {
            self.request_stage_owner(super::stage::StageTarget::Show, "Countdown");
            let secs = cfg.seconds.clamp(1.0, 120.0);
            self.countdown = Some(ActiveCountdown {
                target_cue: target,
                ends_at: now + secs,
                total: secs,
                message: if cfg.message.trim().is_empty() {
                    "Show starting".to_string()
                } else {
                    cfg.message.trim().to_string()
                },
            });
            self.remote_dirty = true;
            return true;
        }
        self.cue_go(target, now)
    }

    /// Remaining seconds, total duration, and message for an active pre-show countdown.
    #[must_use]
    pub fn countdown_remaining(&self, now: f64) -> Option<(f64, f64, &str)> {
        self.countdown
            .as_ref()
            .map(|cd| ((cd.ends_at - now).max(0.0), cd.total, cd.message.as_str()))
    }

    /// The countdown the projectors show at `now`: the show's own pre-show countdown, else a
    /// setlist's countdown to its next show. Seconds left, seconds in all, and what to say.
    #[must_use]
    pub fn wall_countdown(&self, now: f64) -> Option<(f64, f64, &str)> {
        self.countdown_remaining(now).or_else(|| {
            self.setlist_countdown
                .as_ref()
                .map(|(left, total, message)| (left.max(0.0), *total, message.as_str()))
        })
    }

    /// Cancels an active pre-show countdown without firing any cue, and clears the GO guard so a
    /// deliberate GO straight after cancelling is not ignored as a double press.
    pub fn cancel_countdown(&mut self) {
        self.countdown = None;
        self.last_go = None;
    }

    /// Stops the show where it is: the fade, the cues that would follow on and the music. The
    /// look stays as it is; GO carries on with the next cue.
    pub fn cue_stop(&mut self) {
        self.clear_resumed_silent();
        music_stop::record_stop(self);
        self.countdown = None;
        self.av_sync.clear_hold();
        self.cues.stop();
        self.send_cue_feedback();
        self.moments.come_with_none();
        self.jukebox.stop();
        self.ambient.activity(self.sources.time(), false);
        music_maker::restore_own_opacities_on_stop(self);
        self.remote_dirty = true;
        self.invalidate_frame_scenes();
    }

    /// Configured show A/V sync mode (persisted in `Project::extra`, default `StrictLock`).
    #[must_use]
    pub fn show_av_sync_mode(&self) -> ShowAvSyncMode {
        read_av_sync_mode(&self.project.extra)
    }

    /// Updates the show A/V sync mode without bumping `SCHEMA_VERSION`.
    pub fn set_show_av_sync_mode(&mut self, mode: ShowAvSyncMode) -> bool {
        if self.show_av_sync_mode() == mode {
            return false;
        }
        self.edit(|p| write_av_sync_mode(&mut p.extra, mode))
    }

    /// Active visible video source ids that participate in show A/V sync and pre-roll.
    fn active_cue_video_sources(&self) -> Vec<String> {
        let mut ids: Vec<String> = self
            .project
            .surfaces
            .iter()
            .filter(|s| s.visible && s.opacity > 0.0)
            .filter(|s| {
                self.project.source(&s.source).is_some_and(|src| {
                    matches!(src.kind, lumap_core::project::SourceKind::Video { .. })
                })
            })
            .map(|s| s.source.clone())
            .collect();
        ids.sort();
        ids.dedup();
        ids
    }

    /// True while the show is paused, or waits for GO at the end of a part that asks for it: its
    /// cues and its music stand still.
    #[must_use]
    pub fn show_paused(&self) -> bool {
        self.cues.paused.is_some() || self.cues.waiting.is_some() || self.jukebox.paused()
    }

    /// Pauses the running show where it is: the fade stands still, nothing follows on and the
    /// music is held. False when nothing runs, and when it is paused already.
    pub fn pause_show(&mut self, now: f64) -> bool {
        let runs = self.show_running() || self.cues.is_fading();
        let sync_held = self.av_sync.audio_held || self.av_sync.cues_held;
        if (self.show_paused() && !sync_held) || !runs {
            return false;
        }
        self.av_sync.clear_hold();
        music_stop::note_clock(self.session_id, now);
        self.cues.pause(now);
        self.jukebox.pause(now);
        self.status = "Paused. Resume carries on from here.".into();
        self.remote_dirty = true;
        self.invalidate_frame_scenes();
        true
    }

    /// Lets a paused show run on from where it was paused, and sends a show that waits for GO
    /// on to its next cue. False when it is not paused.
    pub fn resume_show(&mut self, now: f64) -> bool {
        if self.cues.waiting.is_some() {
            return self.cue_go_next(now).is_some();
        }
        self.av_sync.clear_hold();
        music_stop::note_clock(self.session_id, now);
        let cues = self.cues.resume(now);
        let music = self.jukebox.resume(now);
        if cues || music {
            self.status = "Playing on.".into();
            self.remote_dirty = true;
            self.invalidate_frame_scenes();
        }
        cues || music
    }

    /// Pauses the running show, or lets a paused one run on. True when it did either.
    pub fn toggle_pause(&mut self, now: f64) -> bool {
        if self.show_paused() {
            self.resume_show(now)
        } else {
            self.pause_show(now)
        }
    }

    /// Moves the running show to `at` seconds on its timeline, playing or paused: the scrub.
    /// The cue that is live at that time goes as if it had gone when it was due (from the look
    /// the cues before it left, so the picture is the one of that moment), and the music moves to
    /// the same place. Music that plays without the cues is moved alone. False when nothing
    /// runs.
    pub fn seek_show(&mut self, at: f64, now: f64) -> bool {
        if !at.is_finite() {
            return false;
        }
        if !(self.show_running() || self.show_paused()) {
            return self.seek_stopped_show(at, now);
        }
        music_stop::note_clock(self.session_id, now);
        let paused = self.show_paused();
        let total = self.transport(now).and_then(|t| t.total);
        let at = at.clamp(0.0, total.unwrap_or(f64::MAX));
        // The cues move with the scrub when they are on the show's timeline and, if music
        // plays, at the same place as it: music played by itself to hear it is moved alone.
        let list_at = self.cues.place(&self.project.cues, now);
        let together = match (list_at, self.jukebox.position(now)) {
            (Some(list), Some(music)) => (list - music).abs() <= TOGETHER,
            (Some(_), None) => true,
            (None, _) => false,
        };
        if together {
            self.put_cues_at(at, now);
            if paused {
                self.cues.pause(now);
            }
        }
        if at >= self.project.soundtrack.seconds() {
            self.jukebox.stop();
        } else if !self.jukebox.seek(at, now) && together {
            // The music had played out (or never started) and the cues are moved back into
            // it: it starts there, held when the show is.
            self.clear_resumed_silent();
            self.jukebox.play(at, now);
            if paused {
                self.jukebox.pause(now);
            }
        }
        if !paused && together {
            let active_videos = self.active_cue_video_sources();
            if !active_videos.is_empty() {
                self.sources.prewarm_sources(&active_videos, at);
            }
            let buffering = self.sources.buffering_among(&active_videos);
            self.av_sync.begin_preroll(now, at, buffering);
        }
        self.remote_dirty = true;
        self.invalidate_frame_scenes();
        true
    }

    /// Puts the cues `at` seconds into the show's timeline at clock time `now`: the one that is
    /// live then goes as if it had gone when it was due, from the look the cues before it left.
    pub(super) fn put_cues_at(&mut self, at: f64, now: f64) {
        let times = start_times(&self.project.cues);
        let index = times.iter().rposition(|start| *start <= at).unwrap_or(0);
        // A hit only lights its flash: the look under it is its part's.
        let before = index.checked_sub(1);
        let part = before.and_then(|i| part_of(&self.project.cues, i));
        let look: Vec<_> = self.project.cues[part.or(before).unwrap_or(index)..index]
            .iter()
            .flat_map(|cue| {
                let each = cue.values.clone().into_iter();
                each.map(|(address, value)| (cue.id.clone(), address, value))
            })
            .collect();
        for (id, address, value) in look {
            if let Ok(address) = ParamAddress::parse(&address) {
                let patch = ParamPatch { address, value };
                if self.project.apply_patch(&patch).is_ok() {
                    self.note_cue_values(&id, std::slice::from_ref(&patch));
                }
            }
        }
        let Some(cue) = self.project.cues.get(index).cloned() else {
            return;
        };
        let went = now - (at - times.get(index).copied().unwrap_or(at));
        // The fade of where the show was is over (leave the music playing for the scrub's seek).
        self.cues.stop();
        music_stop::clear(self.session_id);
        self.cues.go(&self.project, &cue, index, went);
        self.send_cue_feedback();
        self.selected_cue = Some(index);
    }

    /// Sends `/cue/active` and `/cue/next` (cue id, or empty string when none) to the OSC
    /// feedback destination whenever the active or next cue changes.
    pub(super) fn send_cue_feedback(&self) {
        let Some(fb) = &self.feedback else {
            return;
        };
        let active = self
            .cues
            .since
            .and(self.cues.current)
            .and_then(|i| self.project.cues.get(i))
            .map_or("", |c| c.id.as_str());
        let next = self
            .cues
            .next_stop(&self.project.cues)
            .and_then(|i| self.project.cues.get(i))
            .map_or("", |c| c.id.as_str());
        fb.send_text("/cue/active", active);
        fb.send_text("/cue/next", next);
    }

    /// Takes the music down for a blackout and brings it back after it: over a short ramp when
    /// the player can do that to a song that plays (the music runs on, so it comes back where
    /// the show is). A player that cannot is stopped, as it always was.
    pub(super) fn sync_music_mute(&mut self) {
        if !self.jukebox.set_muted(self.project.blackout) {
            self.jukebox.stop();
        }
    }

    /// Plays the music from its beginning, without the cues, to hear it (and stops it when it
    /// plays).
    pub fn toggle_music(&mut self, now: f64) -> bool {
        if self.jukebox.playing() {
            self.jukebox.stop();
        } else if !self.project.soundtrack.is_empty() {
            self.clear_resumed_silent();
            self.jukebox.play(0.0, now);
        }
        self.jukebox.playing()
    }

    /// Puts the music where cue `index` is on the show's timeline. The first cue always starts
    /// it; a cue the list does not run itself up to leaves it playing as it is. Music that
    /// plays is moved there without a gap, not started again.
    fn start_music(&mut self, index: usize, now: f64) {
        if self.project.soundtrack.is_empty() {
            return;
        }
        let (at, timed) = match start_times(&self.project.cues).get(index) {
            Some(at) => (*at, true),
            None if index == 0 => (0.0, false),
            None => return,
        };
        if at < self.project.soundtrack.seconds() {
            if !(timed && self.jukebox.seek(at, now)) {
                self.jukebox.play(at, now);
            }
        } else {
            self.jukebox.stop();
        }
    }

    pub(super) fn apply_fade_pub(&mut self, at: f64) -> usize {
        self.apply_fade(at)
    }

    /// Applies the running fade at `at`. Returns how many parameters moved.
    fn apply_fade(&mut self, at: f64) -> usize {
        let patches = self.cues.tick(at);
        let live = self.cues.current.and_then(|i| self.project.cues.get(i));
        if let Some(id) = live.map(|c| c.id.clone()) {
            self.note_cue_values(&id, &patches);
        } else {
            self.note_live_values(&patches);
        }
        let mut n = 0;
        for patch in &patches {
            if self.project.apply_patch(patch).is_ok() {
                n += 1;
                if let Some(fb) = &self.feedback {
                    fb.send(patch);
                }
            }
        }
        if !self.cues.is_fading() {
            self.call_cued_moments();
        }
        n
    }

    /// Advances the show: the music, the cues that follow on by themselves and the running
    /// fade (and picks up what the show maker has finished). Returns how many parameters moved.
    ///
    /// A cue that follows on goes at the time it was due, not at the frame that noticed, so a
    /// long list never drifts from its music; and when a song turns out to be heard later than
    /// it was asked for, the cues wait for it.
    pub fn tick_cues(&mut self, now: f64) -> usize {
        music_stop::note_clock(self.session_id, now);
        self.poll_maker();
        if self.countdown.as_ref().is_some_and(|cd| now >= cd.ends_at) {
            if let Some(cd) = self.countdown.take() {
                self.cue_go(cd.target_cue, now);
            }
        }
        let base = self.base_dir();
        let sync_mode = self.show_av_sync_mode();
        self.jukebox
            .set_strict_sync(sync_mode == ShowAvSyncMode::StrictLock);
        self.jukebox.set_volume(self.project.music_volume);
        self.sync_music_mute();
        if let Some(wait) = self.jukebox.tick(&self.project.soundtrack, &base, now) {
            self.cues.delay(wait);
        }
        if let Some(why) = self.jukebox.trouble.take() {
            self.problem(why);
        }
        let user_paused = (self.cues.paused.is_some() && !self.av_sync.cues_held)
            || (self.jukebox.paused() && !self.jukebox.soft_paused());
        let active = (self.cues.is_running(&self.project.cues)
            || self.cues.is_fading()
            || self.jukebox.playing())
            && !user_paused
            && self.cues.waiting.is_none();
        let active_videos = if active {
            self.active_cue_video_sources()
        } else {
            Vec::new()
        };
        let buffering_videos = self.sources.buffering_among(&active_videos);
        let failed_videos = self.sources.failed_among(&active_videos);
        let sync_step = self.av_sync.step(&AvSyncInput {
            now,
            mode: sync_mode,
            active,
            audio_playing: self.jukebox.playing(),
            audio_stalled: self.jukebox.is_buffering(),
            audio_position: self.jukebox.authoritative_position(),
            buffering_videos,
            failed_videos,
        });
        if self.apply_av_sync_step(sync_step, now) {
            return 0;
        }
        let mut moved = 0;
        // The cue it waits after no longer asks for it.
        if self.cues.waiting.is_some() && !self.cues.waits_next(&self.project.cues) {
            self.cues.run_on(now);
            self.jukebox.resume(now);
        }
        for _ in 0..MOST_FOLLOWS {
            let Some(index) = self.cues.follow_due(&self.project.cues, now) else {
                if self.cues.wait_if_due(&self.project.cues, now) {
                    self.jukebox.pause(now);
                    self.status = "The show waits here for GO.".into();
                    self.remote_dirty = true;
                }
                break;
            };
            let at = self.cues.follow_at(&self.project.cues).unwrap_or(now);
            let Some(cue) = self.project.cues.get(index).cloned() else {
                break;
            };
            moved += self.apply_fade(at);
            self.go_noting_owner_only(&cue, index, at);
            if index == 0 && !self.is_resumed_silent() {
                // The list came round again: so does the music.
                self.start_music(0, at);
            }
        }
        moved + self.apply_fade(now)
    }

    /// Applies one AV-sync step; returns true when the cue clock stays frozen this tick.
    fn apply_av_sync_step(&mut self, sync_step: super::av_sync::AvSyncStep, now: f64) -> bool {
        if sync_step.soft_pause_audio {
            self.jukebox.soft_pause(now, SOFT_PAUSE_FADE_SECS);
        }
        if sync_step.soft_resume_audio {
            self.jukebox.soft_resume(now, SOFT_PAUSE_FADE_SECS);
        }
        if sync_step.clock_frozen {
            if !self.av_sync.cues_held && self.cues.paused.is_none() {
                self.cues.pause(now);
                self.av_sync.cues_held = true;
            }
        } else if self.av_sync.cues_held {
            self.cues.resume(now);
            self.av_sync.cues_held = false;
        }
        if let Some(pos) = sync_step.align_audio_to {
            self.jukebox.sync_origin_to(pos, now);
        }
        if let Some(pos) = sync_step.seek_audio_to {
            self.jukebox.seek(pos, now);
        }
        for (id, pos) in sync_step.resync_videos {
            let _ = self.sources.seek(&id, pos);
        }
        // The why stays up as a problem; the status line then says what the show does now.
        if let Some(warning) = sync_step.warning {
            self.problem(warning);
        }
        if let Some(status) = sync_step.status {
            self.status = status;
        }
        sync_step.clock_frozen
    }

    /// True while the list runs itself, the music plays, or a resumed cue holds the show active
    /// without starting its music.
    pub fn show_running(&self) -> bool {
        self.cues.is_running(&self.project.cues)
            || self.jukebox.playing()
            || (self.is_resumed_silent() && self.cues.current.is_some())
    }

    /// Where the running show is at `now`; `None` when nothing runs by itself.
    pub fn transport(&self, now: f64) -> Option<Transport> {
        let cues = &self.project.cues;
        let music = self.jukebox.position(now);
        if !self.cues.is_running(cues) && music.is_none() {
            return None;
        }
        let on_list = self.cues.place(cues, now);
        let soundtrack = &self.project.soundtrack;
        let total = match (run_seconds(cues), soundtrack.is_empty()) {
            (Some(list), false) => Some(list.max(soundtrack.seconds())),
            (Some(list), true) => Some(list),
            (None, false) => Some(soundtrack.seconds()),
            (None, true) => None,
        };
        Some(Transport {
            elapsed: music.or(on_list).unwrap_or(0.0),
            total,
            song: music
                .and_then(|t| soundtrack.track_at(t))
                .and_then(|i| soundtrack.tracks.get(i))
                .map(lumap_core::soundtrack::Track::label),
            next_in: self
                .cues
                .follow_in(cues, now)
                .filter(|_| self.cues.waiting.is_none()),
        })
    }
}
