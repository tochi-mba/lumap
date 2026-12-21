//! Authoritative show audio/video sync clock with pre-roll ready barrier and two-way mutual
//! buffer hold.
//!
//! Pure, deterministic state machine with zero I/O so every timing guarantee (audio-driven master
//! clock, pre-roll barrier on `GO`, grace window, 10-15 ms soft-pause micro-fade, live DJ mode,
//! and bounded safety cap) is directly testable without wall-clock sleeps.

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

/// Key in `Project::extra` storing [`ShowAvSyncMode`] (omitted when default `StrictLock`) so
/// `SCHEMA_VERSION` stays unchanged.
pub const AV_SYNC_EXTRA_KEY: &str = "show_av_sync_mode";

/// Bounded wait for active cue video sources to pre-warm on `GO` or cue jump (seconds).
pub const PREROLL_TIMEOUT_SECS: f64 = 2.0;

/// Short grace window before soft-pausing audio when a video buffers in `StrictLock` mode.
pub const VIDEO_STALL_GRACE_SECS: f64 = 0.12;

/// Bounded safety timeout so a permanently broken file reports an error instead of deadlocking.
/// It caps both holds: a video that stops arriving and a song whose player goes silent.
pub const BUFFER_HOLD_TIMEOUT_SECS: f64 = 8.0;

/// Status line once the show has stopped waiting for a song that went silent.
pub const STATUS_WITHOUT_MUSIC: &str = "Playing on without the music.";

/// Micro-fade length (12 ms) applied on soft-pause and soft-resume to avoid audio clicks/pops.
pub const SOFT_PAUSE_FADE_SECS: f64 = 0.012;

/// Target maximum drift between audio and video master clock over long shows (20 ms).
pub const MAX_SYNC_DRIFT_SECS: f64 = 0.02;

/// Status line shown during the pre-roll ready barrier on `GO` / cue jump.
pub const STATUS_PREROLL: &str = "Syncing audio & video...";

/// Policy controlling how the show clock reacts when a video source buffers.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ShowAvSyncMode {
    /// Keep audio and video locked together: pause audio softly while a video buffers.
    #[default]
    StrictLock,
    /// Never pause audio: keep music running smoothly and re-seek video when it recovers.
    NeverPauseAudio,
}

impl ShowAvSyncMode {
    /// Plain-English label for Settings and Show options.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::StrictLock => "Keep audio and video locked (wait on buffer)",
            Self::NeverPauseAudio => "Never pause audio (live DJ)",
        }
    }

    /// Every mode in display order.
    pub const ALL: [Self; 2] = [Self::StrictLock, Self::NeverPauseAudio];

    /// Parses a persisted `snake_case` token, falling back to `StrictLock`.
    #[must_use]
    pub fn from_token(token: &str) -> Self {
        match token.trim() {
            "never_pause_audio" => Self::NeverPauseAudio,
            _ => Self::StrictLock,
        }
    }

    /// Persisted `snake_case` token.
    #[must_use]
    pub const fn token(self) -> &'static str {
        match self {
            Self::StrictLock => "strict_lock",
            Self::NeverPauseAudio => "never_pause_audio",
        }
    }
}

/// Reads [`ShowAvSyncMode`] from `Project::extra`, defaulting to [`ShowAvSyncMode::StrictLock`].
#[must_use]
pub fn read_av_sync_mode(extra: &toml::Table) -> ShowAvSyncMode {
    extra
        .get(AV_SYNC_EXTRA_KEY)
        .and_then(toml::Value::as_str)
        .map_or(ShowAvSyncMode::StrictLock, ShowAvSyncMode::from_token)
}

/// Writes [`ShowAvSyncMode`] into `Project::extra`, removing the key when set to the default.
pub fn write_av_sync_mode(extra: &mut toml::Table, mode: ShowAvSyncMode) {
    match mode {
        ShowAvSyncMode::StrictLock => {
            extra.remove(AV_SYNC_EXTRA_KEY);
        }
        ShowAvSyncMode::NeverPauseAudio => {
            extra.insert(
                AV_SYNC_EXTRA_KEY.to_string(),
                toml::Value::String(mode.token().to_string()),
            );
        }
    }
}

/// Current high-level phase of the A/V sync coordinator.
#[derive(Debug, Clone, PartialEq)]
pub enum AvSyncPhase {
    /// No active show running.
    Idle,
    /// Pre-warming active cue video sources before starting frame 0.
    Preroll {
        /// Sources still waited on.
        waiting_for: Vec<String>,
        /// Wall clock time when pre-roll began.
        started_at: f64,
    },
    /// Audio and video playing in lockstep.
    Locked,
    /// Audio is buffering/underrunning/stalled; show clock and videos hold.
    WaitingForAudio {
        /// Wall clock time when the audio stall started.
        started_at: f64,
    },
    /// Video is buffering past the grace window in `StrictLock`; audio is soft-paused.
    WaitingForVideo {
        /// Source id currently holding the show clock.
        source: String,
        /// Wall clock time when the video stall started.
        started_at: f64,
    },
}

/// Per-frame observations fed into [`AvSyncCoordinator::step`].
#[derive(Debug, Clone)]
pub struct AvSyncInput {
    /// Monotonic frame/wall clock time in seconds.
    pub now: f64,
    /// Configured sync mode.
    pub mode: ShowAvSyncMode,
    /// True while a show/cues or soundtrack is actively playing and not user-paused.
    pub active: bool,
    /// True while the soundtrack player is active (even if soft-paused by this coordinator).
    pub audio_playing: bool,
    /// True when the audio voice reports buffering/underrun/stall while unpaused.
    pub audio_stalled: bool,
    /// Authoritative playback position reported directly by the active audio voice.
    pub audio_position: Option<f64>,
    /// Active cue video source ids currently buffering.
    pub buffering_videos: Vec<String>,
    /// Active cue video sources that reported a fatal playback/probe error `(id, error)`.
    pub failed_videos: Vec<(String, String)>,
}

/// Commands and clock value produced by [`AvSyncCoordinator::step`].
#[derive(Debug, Clone, PartialEq)]
pub struct AvSyncStep {
    /// Authoritative show clock (seconds) for cues, video decoders, and beat-locked visuals.
    pub show_clock: f64,
    /// True when the show master clock is frozen (pre-roll, audio stall, or video stall).
    pub clock_frozen: bool,
    /// True on the edge where audio should be soft-paused with [`SOFT_PAUSE_FADE_SECS`].
    pub soft_pause_audio: bool,
    /// True on the edge where audio should be soft-resumed with [`SOFT_PAUSE_FADE_SECS`].
    pub soft_resume_audio: bool,
    /// When set, align the jukebox timeline origin to this authoritative audio position.
    pub align_audio_to: Option<f64>,
    /// When set, move the song itself (the player) to this place on its timeline: a song that
    /// comes back after the show stopped waiting for it is brought to the show, never the
    /// show back to the song.
    pub seek_audio_to: Option<f64>,
    /// Videos that recovered in `NeverPauseAudio` mode and should re-seek to `show_clock`.
    pub resync_videos: Vec<(String, f64)>,
    /// Plain-English status line to show while syncing or waiting.
    pub status: Option<String>,
    /// Warning when a video fails or exceeds [`BUFFER_HOLD_TIMEOUT_SECS`].
    pub warning: Option<String>,
}

/// Pure coordinator keeping show audio, cues, and active video decoders locked together.
#[derive(Debug, Clone)]
pub struct AvSyncCoordinator {
    phase: AvSyncPhase,
    master_clock: f64,
    last_wall_now: Option<f64>,
    video_stall_since: Option<f64>,
    /// True while audio is currently held by this coordinator (not a user pause).
    pub audio_held: bool,
    /// True while `CueRunner` is currently held by this coordinator (not a user pause).
    pub cues_held: bool,
    /// Snapshot of `SourceSet::time()` captured when entering a hold so video decoders and
    /// beat-locked visuals freeze cleanly without jumping to timeline zero.
    frozen_source_time: Option<f64>,
    /// Videos that failed or tripped the safety timeout for the current cue (never deadlock twice).
    ignored_videos: BTreeSet<String>,
    /// Videos currently buffering in `NeverPauseAudio` mode so recovery triggers a re-seek.
    live_dj_stalled: BTreeSet<String>,
    /// Whether the show has stopped waiting for a song that went silent.
    music: MusicFollow,
}

/// How the show clock follows the music after a long silence.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
enum MusicFollow {
    /// The clock follows the player.
    #[default]
    Following,
    /// The music stalled for longer than [`BUFFER_HOLD_TIMEOUT_SECS`]: the show plays on by
    /// the wall clock and does not wait for it again until it has played once more.
    GivenUp,
    /// The song the show stopped waiting for is playing again, from wherever its player
    /// stopped: the next step that moves the clock keeps the show where it is and moves the
    /// song to it.
    Returning,
}

impl Default for AvSyncCoordinator {
    fn default() -> Self {
        Self {
            phase: AvSyncPhase::Idle,
            master_clock: 0.0,
            last_wall_now: None,
            video_stall_since: None,
            audio_held: false,
            cues_held: false,
            frozen_source_time: None,
            ignored_videos: BTreeSet::new(),
            live_dj_stalled: BTreeSet::new(),
            music: MusicFollow::Following,
        }
    }
}

impl AvSyncCoordinator {
    /// Creates a new idle coordinator.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Current coordinator phase.
    #[must_use]
    pub fn phase(&self) -> &AvSyncPhase {
        &self.phase
    }

    /// Current authoritative show master clock (seconds).
    #[must_use]
    pub fn master_clock(&self) -> f64 {
        self.master_clock
    }

    /// True while the coordinator is holding the show clock for buffering or pre-roll.
    #[must_use]
    pub fn is_holding(&self) -> bool {
        matches!(
            self.phase,
            AvSyncPhase::Preroll { .. }
                | AvSyncPhase::WaitingForAudio { .. }
                | AvSyncPhase::WaitingForVideo { .. }
        )
    }

    /// Short plain-English status string for the current hold phase, if any.
    #[must_use]
    pub fn status_text(&self) -> Option<String> {
        match &self.phase {
            AvSyncPhase::Preroll { .. } => Some(STATUS_PREROLL.to_string()),
            AvSyncPhase::WaitingForAudio { .. } => Some("Waiting for audio...".to_string()),
            AvSyncPhase::WaitingForVideo { source, .. } => Some(format!("Waiting for {source}...")),
            AvSyncPhase::Idle | AvSyncPhase::Locked => None,
        }
    }

    /// Freezes `current_source_time` while a buffer hold or pre-roll barrier is active,
    /// returning the held timestamp to pass to `SourceSet::set_time`. Returns `None` when not
    /// holding so the caller leaves the frame clock untouched.
    pub fn held_source_time(&mut self, current_source_time: f64) -> Option<f64> {
        if self.is_holding() {
            Some(*self.frozen_source_time.get_or_insert(current_source_time))
        } else {
            self.frozen_source_time = None;
            None
        }
    }

    /// Clears sync holds when the user manually stops, pauses, or resumes the show.
    pub fn clear_hold(&mut self) {
        self.phase = AvSyncPhase::Idle;
        self.video_stall_since = None;
        self.audio_held = false;
        self.cues_held = false;
        self.frozen_source_time = None;
        self.live_dj_stalled.clear();
        self.last_wall_now = None;
        self.music = MusicFollow::Following;
    }

    /// Begins a bounded pre-roll ready barrier on `GO` or cue jump so audio and all active
    /// video sources start together at `target_pos`.
    pub fn begin_preroll(&mut self, now: f64, target_pos: f64, active_videos: Vec<String>) {
        self.master_clock = if target_pos.is_finite() {
            target_pos.max(0.0)
        } else {
            0.0
        };
        self.last_wall_now = Some(now);
        self.video_stall_since = None;
        self.audio_held = false;
        self.cues_held = false;
        self.frozen_source_time = None;
        self.ignored_videos.clear();
        self.live_dj_stalled.clear();
        self.music = MusicFollow::Following;
        self.phase = if active_videos.is_empty() {
            AvSyncPhase::Locked
        } else {
            AvSyncPhase::Preroll {
                waiting_for: active_videos,
                started_at: now,
            }
        };
    }

    /// Advances the coordinator by one frame and returns the authoritative clock and actions.
    #[allow(clippy::too_many_lines)]
    pub fn step(&mut self, input: &AvSyncInput) -> AvSyncStep {
        let mut step = AvSyncStep {
            show_clock: self.master_clock,
            clock_frozen: false,
            soft_pause_audio: false,
            soft_resume_audio: false,
            align_audio_to: None,
            seek_audio_to: None,
            resync_videos: Vec::new(),
            status: None,
            warning: None,
        };

        let mut warnings: Vec<String> = Vec::new();
        for (id, err) in &input.failed_videos {
            if self.ignored_videos.insert(id.clone()) {
                warnings.push(format!(
                    "{id} could not keep playing ({err}); continuing without waiting for it."
                ));
            }
        }

        // Pre-roll barrier runs right after GO / cue jump while active video sources warm up.
        if let AvSyncPhase::Preroll {
            waiting_for,
            started_at,
        } = &self.phase
        {
            if !input.active {
                self.clear_hold();
                step.warning = join_warnings(&warnings);
                return step;
            }
            let started_at = *started_at;
            let still_waiting: Vec<String> = waiting_for
                .iter()
                .filter(|id| {
                    !self.ignored_videos.contains(*id) && input.buffering_videos.contains(*id)
                })
                .cloned()
                .collect();
            let elapsed = (input.now - started_at).max(0.0);
            if !still_waiting.is_empty() && elapsed < PREROLL_TIMEOUT_SECS {
                self.phase = AvSyncPhase::Preroll {
                    waiting_for: still_waiting,
                    started_at,
                };
                self.last_wall_now = Some(input.now);
                step.clock_frozen = true;
                step.status = Some(STATUS_PREROLL.to_string());
                if input.audio_playing && !self.audio_held {
                    step.soft_pause_audio = true;
                    self.audio_held = true;
                }
                step.warning = join_warnings(&warnings);
                return step;
            }
            if !still_waiting.is_empty() {
                warnings.push(format!(
                    "Pre-roll timed out waiting for {} after {:.1} s. Starting playback.",
                    still_waiting.join(", "),
                    PREROLL_TIMEOUT_SECS
                ));
            }
            self.phase = AvSyncPhase::Locked;
            self.last_wall_now = Some(input.now);
            if self.audio_held {
                step.soft_resume_audio = true;
                self.audio_held = false;
            }
            step.show_clock = self.master_clock;
            step.warning = join_warnings(&warnings);
            return step;
        }

        if !input.active {
            self.phase = AvSyncPhase::Idle;
            self.video_stall_since = None;
            self.live_dj_stalled.clear();
            self.music = MusicFollow::Following;
            if self.audio_held {
                step.soft_resume_audio = true;
                self.audio_held = false;
            }
            self.last_wall_now = Some(input.now);
            step.warning = join_warnings(&warnings);
            return step;
        }

        // Case A: audio is buffering/underrunning/stalled -> freeze master clock and videos,
        // for at most BUFFER_HOLD_TIMEOUT_SECS: a player that has gone silent for good must not
        // hold the show for ever.
        let given_up = self.music == MusicFollow::GivenUp;
        if !input.audio_stalled && given_up {
            self.music = MusicFollow::Returning;
            step.status = Some("Playing on.".to_string());
        }
        if input.audio_playing
            && input.audio_stalled
            && !self.audio_held
            && self.music != MusicFollow::GivenUp
        {
            let started_at = match &self.phase {
                AvSyncPhase::WaitingForAudio { started_at } => *started_at,
                _ => input.now,
            };
            self.last_wall_now = Some(input.now);
            if (input.now - started_at).max(0.0) < BUFFER_HOLD_TIMEOUT_SECS {
                self.phase = AvSyncPhase::WaitingForAudio { started_at };
                step.clock_frozen = true;
                step.show_clock = self.master_clock;
                step.status = Some("Waiting for audio...".to_string());
                step.warning = join_warnings(&warnings);
                return step;
            }
            self.music = MusicFollow::GivenUp;
            self.phase = AvSyncPhase::Locked;
            warnings.push(format!(
                "The music has not played for {BUFFER_HOLD_TIMEOUT_SECS:.0} s, so the show goes on \
                 without waiting for it. Check the speaker or the song file."
            ));
            step.status = Some(STATUS_WITHOUT_MUSIC.to_string());
        }

        // Filter out permanently failed / timed-out videos so they never deadlock the show.
        let mut stalled: Vec<String> = input
            .buffering_videos
            .iter()
            .filter(|id| !self.ignored_videos.contains(*id))
            .cloned()
            .collect();
        stalled.sort();
        stalled.dedup();

        // Case B: handle video stalls according to configured sync mode.
        match input.mode {
            ShowAvSyncMode::NeverPauseAudio => {
                self.video_stall_since = None;
                if self.audio_held {
                    step.soft_resume_audio = true;
                    self.audio_held = false;
                }
                let recovered: Vec<String> = self
                    .live_dj_stalled
                    .iter()
                    .filter(|id| !stalled.contains(*id) && !self.ignored_videos.contains(*id))
                    .cloned()
                    .collect();
                for id in stalled {
                    self.live_dj_stalled.insert(id);
                }
                self.phase = AvSyncPhase::Locked;
                self.advance_clock(input, &mut step);
                for id in recovered {
                    self.live_dj_stalled.remove(&id);
                    step.resync_videos.push((id, step.show_clock));
                }
                step.warning = join_warnings(&warnings);
                return step;
            }
            ShowAvSyncMode::StrictLock => {
                self.live_dj_stalled.clear();
                if stalled.is_empty() {
                    self.video_stall_since = None;
                    if self.audio_held {
                        step.soft_resume_audio = true;
                        self.audio_held = false;
                        self.phase = AvSyncPhase::Locked;
                        self.last_wall_now = Some(input.now);
                        step.show_clock = self.master_clock;
                        step.status = Some("Playing on.".to_string());
                        step.warning = join_warnings(&warnings);
                        return step;
                    }
                } else {
                    let since = *self.video_stall_since.get_or_insert(input.now);
                    let waited = (input.now - since).max(0.0);
                    if waited >= BUFFER_HOLD_TIMEOUT_SECS {
                        for id in &stalled {
                            self.ignored_videos.insert(id.clone());
                        }
                        warnings.push(format!(
                            "Stopped waiting for {} after {:.0} s. Continuing the show.",
                            stalled.join(", "),
                            BUFFER_HOLD_TIMEOUT_SECS
                        ));
                        self.video_stall_since = None;
                        self.phase = AvSyncPhase::Locked;
                        if self.audio_held {
                            step.soft_resume_audio = true;
                            self.audio_held = false;
                        }
                        self.last_wall_now = Some(input.now);
                        self.advance_clock(input, &mut step);
                        step.warning = join_warnings(&warnings);
                        return step;
                    }
                    if waited >= VIDEO_STALL_GRACE_SECS {
                        let source = stalled[0].clone();
                        self.phase = AvSyncPhase::WaitingForVideo {
                            source: source.clone(),
                            started_at: since,
                        };
                        self.last_wall_now = Some(input.now);
                        step.clock_frozen = true;
                        step.show_clock = self.master_clock;
                        step.status = Some(format!("Waiting for {source}..."));
                        if input.audio_playing && !self.audio_held {
                            step.soft_pause_audio = true;
                            self.audio_held = true;
                        }
                        step.warning = join_warnings(&warnings);
                        return step;
                    }
                }
            }
        }

        // Healthy playback: advance master clock using authoritative audio position when available.
        let was_waiting_audio = matches!(self.phase, AvSyncPhase::WaitingForAudio { .. });
        self.phase = AvSyncPhase::Locked;
        if was_waiting_audio {
            self.last_wall_now = Some(input.now);
            step.status = Some("Playing on.".to_string());
        }
        self.advance_clock(input, &mut step);
        step.warning = join_warnings(&warnings);
        step
    }

    fn advance_clock(&mut self, input: &AvSyncInput, step: &mut AvSyncStep) {
        // A song the show stopped waiting for stands still: the wall clock leads until it plays.
        if input.audio_playing && !self.audio_held && self.music != MusicFollow::GivenUp {
            if let Some(audio_pos) = input.audio_position.filter(|p| p.is_finite()) {
                if self.music == MusicFollow::Returning {
                    // Its player comes back where it stopped, the whole outage behind the
                    // show and the cues: the show stays, and the song is moved to it.
                    self.music = MusicFollow::Following;
                    self.advance_by_wall(input, step);
                    if (audio_pos - self.master_clock).abs() > MAX_SYNC_DRIFT_SECS {
                        step.seek_audio_to = Some(self.master_clock);
                    }
                    return;
                }
                let target = audio_pos.max(0.0);
                if (target - self.master_clock).abs() > MAX_SYNC_DRIFT_SECS {
                    step.align_audio_to = Some(target);
                }
                self.master_clock = target;
                self.last_wall_now = Some(input.now);
                step.show_clock = self.master_clock;
                return;
            }
        }
        self.advance_by_wall(input, step);
    }

    fn advance_by_wall(&mut self, input: &AvSyncInput, step: &mut AvSyncStep) {
        let dt = self
            .last_wall_now
            .map_or(0.0, |prev| (input.now - prev).max(0.0));
        self.master_clock += dt;
        self.last_wall_now = Some(input.now);
        step.show_clock = self.master_clock;
    }
}

fn join_warnings(warnings: &[String]) -> Option<String> {
    if warnings.is_empty() {
        None
    } else {
        Some(warnings.join(" "))
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
#[path = "av_sync_tests.rs"]
mod tests;
