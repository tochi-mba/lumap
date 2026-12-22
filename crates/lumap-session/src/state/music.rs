//! The show's music and the show that makes itself: the soundtrack's songs, the made show, and
//! the transport that keeps a self-running cue list and its music together.

use super::super::showmaker::{Picked, Report};
use super::av_sync::{
    read_av_sync_mode, write_av_sync_mode, AvSyncInput, ShowAvSyncMode, SOFT_PAUSE_FADE_SECS,
};
use super::new_show::NewShow;
use super::Editor;
use lumap_core::autoshow::{self, Score};
use lumap_core::cues::{part_of, run_seconds, start_times, CueRunner};
use lumap_core::params::{ParamAddress, ParamPatch, ParamValue};
use lumap_core::soundtrack::clock;
use std::path::PathBuf;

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
    /// GO a cue by index. The first cue starts the music; a cue on the show's timeline moves
    /// the music to its place. A pre-show countdown still running ends here.
    pub fn cue_go(&mut self, index: usize, now: f64) -> bool {
        let Some(cue) = self.project.cues.get(index).cloned() else {
            return false;
        };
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
        self.cues.go(&self.project, &cue, index, now);
        // A GO by hand is the show's: a try running now must not stop it when it ends.
        self.note_live_touch();
        self.note_owner_only_cue(&cue);
        self.moments.come_with(&cue);
        self.ambient.activity(now, true);
        self.selected_cue = Some(index);
        self.music_rests = false;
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
        if self.go_guard_holds(now) {
            self.status = format!(
                "GO ignored: pressed again within {:.1} s (the GO guard)",
                self.project.go_guard
            );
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
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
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

    /// Cancels an active pre-show countdown without firing any cue.
    pub fn cancel_countdown(&mut self) {
        self.countdown = None;
    }

    /// Stops the show where it is: the fade, the cues that would follow on and the music. The
    /// look stays as it is; GO carries on with the next cue.
    pub fn cue_stop(&mut self) {
        self.countdown = None;
        self.av_sync.clear_hold();
        self.cues.stop();
        self.moments.come_with_none();
        self.jukebox.stop();
        let now = self.sources.time();
        self.ambient.activity(now, false);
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
        self.music_rests = false;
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
        if !at.is_finite() || !(self.show_running() || self.show_paused()) {
            return false;
        }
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
        } else if !self.jukebox.seek(at, now) && together && !self.music_rests {
            // The music had played out (or never started) and the cues are moved back into
            // it: it starts there, held when the show is.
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
            .flat_map(|cue| cue.values.clone())
            .collect();
        for (address, value) in look {
            if let Ok(address) = ParamAddress::parse(&address) {
                let patch = ParamPatch { address, value };
                if self.project.apply_patch(&patch).is_ok() {
                    self.note_live_values(std::iter::once(&patch));
                }
            }
        }
        let Some(cue) = self.project.cues.get(index).cloned() else {
            return;
        };
        let went = now - (at - times.get(index).copied().unwrap_or(at));
        // The fade of where the show was is over.
        self.cues.stop();
        self.cues.go(&self.project, &cue, index, went);
        self.selected_cue = Some(index);
    }

    /// True while M has muted a live show: the songs, the ambient sound, the room's and the
    /// games' sounds and the companion's voice. It ends with the show and is never saved. A
    /// blackout does not mute: the wall goes dark and the music plays on.
    #[must_use]
    pub fn show_is_muted(&self) -> bool {
        self.show_mode && self.show_muted
    }

    /// Mutes everything lumap plays, or brings it back (M, and *Mute sound* on the live
    /// console). Only in a live show; it changes neither the show file nor the undo list.
    pub fn toggle_show_mute(&mut self) {
        if !self.show_mode {
            return;
        }
        self.show_muted = !self.show_muted;
        let played = self.jukebox.playing();
        self.sync_music_mute();
        self.status = if !self.show_muted {
            "The sound is on again.".into()
        } else if played && !self.jukebox.playing() {
            "Sound muted until the show ends. The music had to stop: press M, then GO a cue to \
             start it again."
                .into()
        } else {
            "Sound muted until the show ends.".into()
        };
        if self.show_muted {
            self.ambient_sound.stop();
        }
    }

    /// Lifts M's mute once the show it was for has ended. A song that ran on in silence is
    /// stopped, so leaving a show never brings its music back: it is silent until somebody plays
    /// something. The cues stay where they are. A song held by a pause stays held.
    pub(super) fn end_show_mute(&mut self) {
        if self.show_mode || !self.show_muted {
            return;
        }
        self.show_muted = false;
        self.music_rests = true;
        if self.jukebox.playing() && (!self.jukebox.paused() || self.jukebox.soft_paused()) {
            self.jukebox.stop();
            self.av_sync.audio_held = false;
            self.status = format!(
                "{}. The sound was muted, so the music has stopped: GO a cue or press Play music \
                 to hear it.",
                self.status.trim_end_matches('.')
            );
        }
        self.jukebox.set_muted(false);
    }

    /// The room's own sounds are silent under a blackout, and while M has muted the show, but
    /// for what a safety alert's rules sound.
    pub(super) fn dark_or_muted(&self) -> bool {
        self.project.blackout || (self.show_is_muted() && !self.safety_alert_acts())
    }

    /// Takes the music down while M has muted the show and brings it back after: over a short
    /// ramp when the player can do that to a song that plays (the music runs on, so it comes
    /// back where the show is). A player that cannot is stopped. The companion stops talking,
    /// unless a safety alert has it speak.
    fn sync_music_mute(&mut self) {
        self.end_show_mute();
        let muted = self.show_is_muted();
        if !self.jukebox.set_muted(muted) {
            self.jukebox.stop();
        }
        let alert = self.safety_alert_is_spoken();
        if muted && !alert && self.companion.voice.is_speaking() {
            self.companion.voice.stop();
        }
    }

    /// Plays the music from its beginning, without the cues, to hear it (and stops it when it
    /// plays).
    pub fn toggle_music(&mut self, now: f64) -> bool {
        if self.jukebox.playing() {
            self.jukebox.stop();
        } else if !self.project.soundtrack.is_empty() {
            self.music_rests = false;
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

    /// Applies the running fade at `at`. Returns how many parameters moved.
    fn apply_fade(&mut self, at: f64) -> usize {
        let patches = self.cues.tick(at);
        self.note_live_values(&patches);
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
        // The why stays up as a problem; the status line then says what the show does now
        // ("Playing on without the music."), not the same sentence a second time.
        if let Some(warning) = sync_step.warning {
            self.problem(warning);
        }
        if let Some(status) = sync_step.status {
            self.status = status;
        }
        if sync_step.clock_frozen {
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
            if index == 0 && !self.music_rests {
                // The list came round again: so does the music.
                self.start_music(0, at);
            }
        }
        moved + self.apply_fade(now)
    }

    /// True while the list runs itself or the music plays.
    pub fn show_running(&self) -> bool {
        self.cues.is_running(&self.project.cues) || self.jukebox.playing()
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

    /// Adds picked files to the soundtrack. They are read in the background (how long, what
    /// they are called) and join the list when that is done. Returns how many were sent off.
    pub fn add_songs(&mut self, files: &[PathBuf]) -> usize {
        if self.show_mode || files.is_empty() {
            return 0;
        }
        let picked = files
            .iter()
            .map(|file| Picked {
                file: file.clone(),
                stored: self.relative_path(file),
            })
            .collect();
        // A song that could not be listened to before is tried again when it is added again.
        self.maker.retry_unheard();
        self.maker.read(picked);
        files.len()
    }

    /// Edit the queue without stopping the transport or interrupting unchanged voices.
    pub(super) fn edit_soundtrack(
        &mut self,
        f: impl FnOnce(&mut lumap_core::soundtrack::Soundtrack),
    ) -> bool {
        if self.show_mode {
            return false;
        }
        let before = self.project.soundtrack.clone();
        let changed = self.edit(|p| {
            f(&mut p.soundtrack);
            p.soundtrack.length = None;
            p.beatmap.retain_songs_of(&p.soundtrack);
        });
        if changed && self.jukebox.replan(&before, &self.project.soundtrack) {
            self.status = self.soundtrack_edit_status();
        }
        changed
    }

    /// Plain-English status line when editing the song list shifted, replaced, or ended what
    /// was playing or paused.
    fn soundtrack_edit_status(&self) -> String {
        if !self.jukebox.playing() {
            return if self.project.soundtrack.is_empty() {
                "Music stopped: no songs left in the list.".into()
            } else {
                "Music stopped: the list now ends before this point in the show.".into()
            };
        }
        let Some(at) = self.jukebox.last_position() else {
            return "Music changed. Continuing from the same point in the show.".into();
        };
        let when = clock(at);
        let song = self
            .project
            .soundtrack
            .track_at(at)
            .and_then(|i| self.project.soundtrack.tracks.get(i))
            .map(lumap_core::soundtrack::Track::label);
        match (self.jukebox.paused(), song) {
            (true, Some(name)) => format!("Music changed. Paused at {when} with {name}."),
            (true, None) => format!("Music changed. Paused at {when} in the show."),
            (false, Some(name)) => {
                format!("Music changed. Continuing with {name} from {when} in the show.")
            }
            (false, None) => format!("Music changed. Continuing from {when} in the show."),
        }
    }

    /// Takes a song off the soundtrack.
    pub fn remove_song(&mut self, index: usize) -> bool {
        index < self.project.soundtrack.tracks.len()
            && self.edit_soundtrack(|s| {
                s.tracks.remove(index);
            })
    }

    /// Moves a song up (`-1`) or down (`+1`) the playing order.
    pub fn move_song(&mut self, index: usize, delta: i32) -> bool {
        let to = index as i64 + i64::from(delta);
        if to < 0 || to as usize >= self.project.soundtrack.tracks.len() || delta == 0 {
            return false;
        }
        index < self.project.soundtrack.tracks.len()
            && self.edit_soundtrack(|s| s.tracks.swap(index, to as usize))
    }

    /// Moves a song directly to `to` in the playing order (drag-to-reorder).
    pub fn move_song_to(&mut self, from: usize, to: usize) -> bool {
        let len = self.project.soundtrack.tracks.len();
        if from >= len || to >= len || from == to {
            return false;
        }
        self.edit_soundtrack(|s| {
            let track = s.tracks.remove(from);
            s.tracks.insert(to, track);
        })
    }

    /// Sets how long one song fades into the next, in seconds.
    pub fn set_crossfade(&mut self, seconds: f64) -> bool {
        seconds.is_finite() && self.edit_soundtrack(|s| s.crossfade = seconds.clamp(0.0, 30.0))
    }

    /// True when the project holds a show that was made (not stored by hand).
    pub fn has_made_show(&self) -> bool {
        self.project.cues.iter().any(|c| autoshow::is_made(&c.id))
    }

    /// Makes the show: `seconds` long, to the soundtrack when there is one. With music the
    /// songs are listened to first, in the background, and the show appears when that is done.
    /// A show that is on is never stopped for it: the new one waits until that is over
    /// ([`Editor::new_show_note`]).
    pub fn make_show(&mut self, seconds: f64) {
        if self.show_mode {
            self.problem("The show is locked live: unlock it to make a new one.");
            return;
        }
        if self.project.soundtrack.is_empty() {
            self.put_in_show(NewShow::new(seconds, None));
        } else if self.project.beatmap.covers(&self.project.soundtrack) {
            // Every song was heard before: what was kept is the score, at once.
            let score = self.project.beatmap.score(&self.project.soundtrack);
            self.put_in_show(NewShow::new(seconds, Some(score)));
        } else {
            // Only to what nobody has listened to yet.
            let (base, kept) = (self.base_dir(), self.kept_of_songs());
            self.maker
                .listen_to_the_rest(&self.project.soundtrack, &base, seconds, kept);
        }
    }

    /// Makes the show after listening to every song again, whatever was heard before (a song
    /// whose file changed, a tempo put right by hand that should be heard afresh).
    pub fn listen_and_make(&mut self, seconds: f64) {
        if self.show_mode || self.project.soundtrack.is_empty() {
            return;
        }
        let base = self.base_dir();
        self.maker.listen(&self.project.soundtrack, &base, seconds);
    }

    /// Takes the made show out again: its layers, looks and cues. Yours stay.
    pub fn clear_show(&mut self) -> bool {
        if self.show_mode || !self.has_made_show() {
            return false;
        }
        self.cue_stop();
        self.edit(|p| {
            autoshow::clear(p);
            p.soundtrack.length = None;
            p.beatmap.made_from = None;
        });
        self.reload_sources();
        self.cues = CueRunner::default();
        self.selected_cue = None;
        self.status = "The made show is gone. Your own surfaces and cues are as they were.".into();
        true
    }

    /// Builds the show into the project as one undo step. The caller has seen to it that none is
    /// on ([`Editor::put_in_show`]); music that plays by itself stops.
    pub(super) fn finish_show(&mut self, seconds: f64, score: Option<&Score>) -> bool {
        let mut draft = self.project.clone();
        draft.soundtrack.length = None;
        let soft = self.soft_surfaces();
        let keep = draft.beatmap.keep_surfaces;
        let made = match autoshow::build_keeping(&mut draft, seconds, score, &soft, keep) {
            Ok(made) => made,
            Err(why) => {
                self.problem(why);
                return false;
            }
        };
        // A show shorter than its music fades the music out where the show ends.
        if !draft.soundtrack.is_empty() && made.seconds < draft.soundtrack.seconds() - 0.5 {
            draft.soundtrack.length = Some(made.seconds);
        }
        // What it was made from, so the editor can tell when the music has changed since.
        draft.beatmap.made_from =
            (!draft.soundtrack.is_empty()).then(|| draft.beatmap.fingerprint(&draft.soundtrack));
        if !self.edit(move |p| *p = draft) {
            return false;
        }
        self.cue_stop();
        self.reload_sources();
        self.cues = CueRunner::default();
        // Nobody stores into second place by accident: a cue is picked first.
        self.selected_cue = None;
        self.status = format!(
            "The show is made: {} long, {} scenes, {} cues. Press GO.",
            clock(made.seconds),
            made.scenes,
            made.cues
        );
        true
    }

    /// The surfaces out of their projector's focus, by its scan: thin looks blur away there.
    pub(super) fn soft_surfaces(&self) -> Vec<String> {
        self.project
            .surfaces
            .iter()
            .filter(|s| {
                self.scans
                    .get(&s.output)
                    .and_then(|scan| crate::scan::surface::seen(&scan, s))
                    .is_some_and(|seen| seen.soft())
            })
            .map(|s| s.id.clone())
            .collect()
    }

    /// Picks up what the show maker has finished: songs that were read join the soundtrack,
    /// and music that was listened to becomes the show. Then the next song nobody has heard is
    /// listened to. While a show is on, or the editor is
    /// locked live, both wait.
    pub fn poll_maker(&mut self) {
        self.put_in_waiting();
        for report in self.maker.poll() {
            match report {
                Report::Songs { tracks, failed } => self.put_in_songs(tracks, &failed),
                Report::Score {
                    score,
                    seconds,
                    failed,
                    beats,
                } => self.put_in_show(NewShow {
                    seconds,
                    score: Some(score),
                    failed,
                    beats,
                }),
                Report::Heard { file, beat } => self.put_in_heard(file, *beat),
            }
        }
        self.listen_on();
    }
}
