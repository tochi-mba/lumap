//! Clock-driven turn state machine for the AI Companion.
//!
//! Tracks what the companion is doing right after a person talks or types to it:
//! acknowledging at once (`Heard`), thinking out loud only when a reply actually takes time
//! (`Thinking`), acting on a surface (`Doing`), speaking answers sentence by sentence (`Speaking`),
//! asking before an irreversible change (`AskedYou`), and returning cleanly to `Idle` while
//! restoring whatever mood the show had before.

use super::CompanionMood;

/// How long the immediate nod/gaze beat lasts before `Thinking` begins.
pub const HEARD_BEAT_SECS: f64 = 0.4;
/// Delay before emitting at most one short spoken filler during `Thinking`.
pub const FILLER_AFTER_SECS: f64 = 2.5;
/// Delay before surfacing the current real tool step inside `Thinking`.
pub const STEP_AFTER_SECS: f64 = 6.0;
/// Delay before warning that the current request is taking too long.
pub const SLOW_AFTER_SECS: f64 = 20.0;

/// Line shown when a request stalls beyond [`SLOW_AFTER_SECS`].
pub const SLOW_WARNING: &str = "This is slow. Say stop, or wait.";

const FILLERS: &[&str] = &["Let me look.", "Checking.", "One moment.", "Looking now."];

/// Current phase of one companion conversation turn.
#[derive(Debug, Clone, PartialEq)]
pub enum CompanionTurn {
    /// Resting between turns with the companion's base mood.
    Idle,
    /// Waiting while the person is actively speaking into the mic or phone.
    Listening,
    /// Acknowledging a just-received prompt on the very next frame.
    Heard {
        /// Monotonic timestamp (seconds) when the prompt arrived.
        since: f64,
    },
    /// Waiting on the AI / Co-Pilot / remote model after a prompt arrived.
    Thinking {
        /// Monotonic timestamp (seconds) when the turn began.
        since: f64,
        /// True once this turn has passed [`FILLER_AFTER_SECS`].
        spoke_filler: bool,
        /// Latest real tool/progress step label, if any.
        step: Option<String>,
        /// True once this turn has passed [`SLOW_AFTER_SECS`].
        slow_warned: bool,
    },
    /// Carrying out a visible action on the stage.
    Doing {
        /// Plain-language description of the step being carried out.
        what: String,
        /// Optional normalised `[x, y]` target on the projector wall to look toward.
        target: Option<[f32; 2]>,
    },
    /// Actively delivering the answer (bubble and/or voice).
    Speaking,
    /// Asking the user to confirm before running an action.
    AskedYou {
        /// Question shown in the bubble while waiting.
        question: String,
        /// Monotonic timestamp (seconds) when the question expires back to `Idle`.
        until: f64,
    },
}

/// Visual and spoken side effects produced by advancing [`TurnState`] to a monotonic timestamp.
#[derive(Debug, Clone, PartialEq)]
#[allow(clippy::struct_excessive_bools)] // independent per-frame UI effect flags
pub struct TurnEffects {
    /// Effective mood to show on the wall for this frame.
    pub mood: CompanionMood,
    /// Optional non-repeating short spoken filler to emit now.
    pub speak_filler: Option<&'static str>,
    /// Text to display in the bubble when driven by the turn state (`Thinking` step/slow warning
    /// or `AskedYou` question).
    pub bubble_text: Option<String>,
    /// True while three thinking dots should appear instead of an empty bubble.
    pub show_dots: bool,
    /// True during the brief `Heard` acknowledgement nod.
    pub nod: bool,
    /// True when the eyes should look slightly up and away in thought.
    pub eyes_up_away: bool,
    /// Normalized `[x, y]` point on the wall to look toward, when overridden by `Heard` / `Doing`.
    pub gaze_target: Option<[f32; 2]>,
    /// True when `AskedYou` just timed out and any temporary question bubble should clear.
    pub expired: bool,
}

/// Pure clock-driven companion turn controller preserving the show's hand-set `base_mood`.
#[derive(Debug, Clone, PartialEq)]
pub struct TurnState {
    /// Current turn phase.
    pub turn: CompanionTurn,
    /// Hand-set mood restored whenever the turn returns to [`CompanionTurn::Idle`].
    pub base_mood: CompanionMood,
    /// True when the request stays local (quick local actions skip spoken fillers).
    pub local: bool,
    /// True when voice output is muted for this turn/show.
    pub muted: bool,
    /// Normalized `[x, y]` position of the person speaking, when known.
    pub speaker_pos: Option<[f32; 2]>,
    filler_cursor: usize,
    filler_spoken_in_turn: bool,
}

impl Default for TurnState {
    fn default() -> Self {
        Self {
            turn: CompanionTurn::Idle,
            base_mood: CompanionMood::Neutral,
            local: false,
            muted: false,
            speaker_pos: None,
            filler_cursor: 0,
            filler_spoken_in_turn: false,
        }
    }
}

impl TurnState {
    /// Records the user's chosen resting mood to restore when turns finish.
    pub fn set_base_mood(&mut self, mood: CompanionMood) {
        self.base_mood = mood;
    }

    /// Enters `Listening` while the user holds talk / mic open.
    pub fn start_listening(&mut self, speaker_pos: Option<[f32; 2]>) {
        self.speaker_pos = speaker_pos.or(self.speaker_pos);
        self.turn = CompanionTurn::Listening;
    }

    /// Begins a turn as soon as a prompt arrives: enters `Heard` so the very next frame nods
    /// and turns toward the speaker.
    pub fn hear(&mut self, now: f64, local: bool, muted: bool, speaker_pos: Option<[f32; 2]>) {
        self.local = local;
        self.muted = muted;
        self.speaker_pos = speaker_pos;
        self.filler_spoken_in_turn = false;
        self.turn = CompanionTurn::Heard { since: now };
    }

    /// Records the latest real step label while waiting in `Heard` or `Thinking`.
    pub fn set_step(&mut self, now: f64, step: impl Into<String>) {
        let step = step.into();
        let already_spoke_filler = self.filler_spoken_in_turn;
        match &mut self.turn {
            CompanionTurn::Heard { since } => {
                self.turn = CompanionTurn::Thinking {
                    since: *since,
                    spoke_filler: already_spoke_filler,
                    step: Some(step),
                    slow_warned: false,
                };
            }
            CompanionTurn::Thinking {
                step: current_step, ..
            } => {
                *current_step = Some(step);
            }
            _ => {
                self.turn = CompanionTurn::Thinking {
                    since: now,
                    spoke_filler: already_spoke_filler,
                    step: Some(step),
                    slow_warned: false,
                };
            }
        }
    }

    /// Transitions to acting on a wall surface or target.
    pub fn doing(&mut self, what: impl Into<String>, target: Option<[f32; 2]>) {
        self.turn = CompanionTurn::Doing {
            what: what.into(),
            target,
        };
    }

    /// Transitions to speaking the answer.
    pub fn start_speaking(&mut self) {
        self.turn = CompanionTurn::Speaking;
    }

    /// Transitions to asking the user for approval before proceeding.
    pub fn ask_you(&mut self, question: impl Into<String>, until: f64) {
        self.turn = CompanionTurn::AskedYou {
            question: question.into(),
            until,
        };
    }

    /// Ends the turn (on completion, error, stop, or expiry) and returns to `Idle`, yielding
    /// the preserved `base_mood`.
    pub fn finish(&mut self) -> CompanionMood {
        self.turn = CompanionTurn::Idle;
        self.local = false;
        self.filler_spoken_in_turn = false;
        self.base_mood
    }

    /// Advances time-driven turn effects strictly from monotonic clock `now`.
    pub fn tick(&mut self, now: f64) -> TurnEffects {
        let speaker_pos = self.speaker_pos;
        match &mut self.turn {
            CompanionTurn::Idle => Self::plain(self.base_mood, None),
            CompanionTurn::Listening => Self::plain(CompanionMood::Listening, speaker_pos),
            CompanionTurn::Heard { since } => {
                let since = *since;
                if now - since < HEARD_BEAT_SECS {
                    return TurnEffects {
                        nod: true,
                        ..Self::plain(CompanionMood::Listening, speaker_pos)
                    };
                }
                self.turn = CompanionTurn::Thinking {
                    since,
                    spoke_filler: self.filler_spoken_in_turn,
                    step: None,
                    slow_warned: false,
                };
                if let CompanionTurn::Thinking {
                    since,
                    spoke_filler,
                    step,
                    slow_warned,
                } = &mut self.turn
                {
                    let local = self.local;
                    let muted = self.muted;
                    Self::advance_thinking(
                        now,
                        local,
                        muted,
                        &mut self.filler_spoken_in_turn,
                        &mut self.filler_cursor,
                        *since,
                        spoke_filler,
                        step.as_deref(),
                        slow_warned,
                    )
                } else {
                    Self::plain(self.base_mood, None)
                }
            }
            CompanionTurn::Thinking {
                since,
                spoke_filler,
                step,
                slow_warned,
            } => {
                let local = self.local;
                let muted = self.muted;
                Self::advance_thinking(
                    now,
                    local,
                    muted,
                    &mut self.filler_spoken_in_turn,
                    &mut self.filler_cursor,
                    *since,
                    spoke_filler,
                    step.as_deref(),
                    slow_warned,
                )
            }
            CompanionTurn::Doing { target, .. } => Self::plain(CompanionMood::Happy, *target),
            CompanionTurn::Speaking => Self::plain(CompanionMood::Speaking, speaker_pos),
            CompanionTurn::AskedYou { question, until } => {
                if now >= *until {
                    self.turn = CompanionTurn::Idle;
                    TurnEffects {
                        expired: true,
                        ..Self::plain(self.base_mood, None)
                    }
                } else {
                    TurnEffects {
                        bubble_text: Some(question.clone()),
                        ..Self::plain(CompanionMood::Alert, speaker_pos)
                    }
                }
            }
        }
    }

    fn plain(mood: CompanionMood, gaze_target: Option<[f32; 2]>) -> TurnEffects {
        TurnEffects {
            mood,
            speak_filler: None,
            bubble_text: None,
            show_dots: false,
            nod: false,
            eyes_up_away: false,
            gaze_target,
            expired: false,
        }
    }

    #[allow(clippy::too_many_arguments)]
    fn advance_thinking(
        now: f64,
        local: bool,
        muted: bool,
        filler_spoken_in_turn: &mut bool,
        filler_cursor: &mut usize,
        since: f64,
        spoke_filler: &mut bool,
        step: Option<&str>,
        slow_warned: &mut bool,
    ) -> TurnEffects {
        let elapsed = (now - since).max(0.0);
        let mut speak_filler = None;
        if elapsed >= FILLER_AFTER_SECS && !*spoke_filler {
            *spoke_filler = true;
            *filler_spoken_in_turn = true;
            if !local && !muted {
                let line = FILLERS[*filler_cursor % FILLERS.len()];
                *filler_cursor = filler_cursor.wrapping_add(1);
                speak_filler = Some(line);
            }
        }
        let bubble_text = if elapsed >= SLOW_AFTER_SECS {
            *slow_warned = true;
            Some(SLOW_WARNING.to_string())
        } else if elapsed >= STEP_AFTER_SECS {
            step.map(str::trim)
                .filter(|s| !s.is_empty())
                .map(ToOwned::to_owned)
        } else {
            None
        };
        TurnEffects {
            speak_filler,
            show_dots: bubble_text.is_none(),
            bubble_text,
            eyes_up_away: true,
            ..Self::plain(CompanionMood::Thinking, None)
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;

    #[test]
    fn heard_nods_immediately_and_thinking_paces_fillers_steps_and_slow_warning() {
        let mut ts = TurnState::default();
        ts.set_base_mood(CompanionMood::Happy);
        let idle = ts.tick(0.0);
        assert_eq!(idle.mood, CompanionMood::Happy);
        assert!(!idle.show_dots);

        ts.start_listening(Some([0.2, 0.4]));
        let listening = ts.tick(1.0);
        assert_eq!(listening.mood, CompanionMood::Listening);
        assert_eq!(listening.gaze_target, Some([0.2, 0.4]));

        ts.hear(10.0, false, false, Some([0.25, 0.5]));

        // Frame 0: Heard nods and looks at the speaker right away.
        let e0 = ts.tick(10.05);
        assert!(e0.nod);
        assert_eq!(e0.gaze_target, Some([0.25, 0.5]));
        assert_eq!(e0.speak_filler, None);

        // Enters Thinking without filler before 2.5 s.
        let e1 = ts.tick(10.5);
        assert!(e1.show_dots);
        assert!(e1.eyes_up_away);
        assert_eq!(e1.mood, CompanionMood::Thinking);
        assert_eq!(e1.speak_filler, None);

        let e2 = ts.tick(12.49);
        assert_eq!(e2.speak_filler, None);

        // At 2.5 s, emits one spoken filler and never repeats it on later ticks.
        let e3 = ts.tick(12.5);
        let first_filler = e3.speak_filler.expect("filler at 2.5 s");
        assert_eq!(ts.tick(13.0).speak_filler, None);

        // Step status appears at 6.0 s, and slow line at 20.0 s.
        ts.set_step(13.5, "Reading room photo");
        assert_eq!(ts.tick(15.9).bubble_text, None);
        assert_eq!(
            ts.tick(16.0).bubble_text.as_deref(),
            Some("Reading room photo")
        );
        assert!(!ts.tick(16.0).show_dots);
        assert_eq!(ts.tick(30.0).bubble_text.as_deref(), Some(SLOW_WARNING));

        // Finishing restores Happy base_mood rather than clobbering to Neutral.
        assert_eq!(ts.finish(), CompanionMood::Happy);
        assert_eq!(ts.turn, CompanionTurn::Idle);
        assert_eq!(ts.tick(31.0).mood, CompanionMood::Happy);

        // Next turn does not repeat the same filler twice in a row.
        ts.hear(40.0, false, false, None);
        ts.set_step(40.1, "Checking wall");
        let second_filler = ts.tick(42.6).speak_filler.expect("second filler");
        assert_ne!(first_filler, second_filler);
        assert_eq!(ts.tick(46.2).bubble_text.as_deref(), Some("Checking wall"));
    }

    #[test]
    fn doing_speaking_and_set_step_from_idle_behave_cleanly() {
        let mut ts = TurnState::default();
        ts.set_step(5.0, "Direct step");
        assert_eq!(ts.tick(11.1).bubble_text.as_deref(), Some("Direct step"));

        ts.doing("Moving globe", Some([0.8, 0.3]));
        let doing = ts.tick(12.0);
        assert_eq!(doing.mood, CompanionMood::Happy);
        assert_eq!(doing.gaze_target, Some([0.8, 0.3]));

        ts.start_speaking();
        assert_eq!(ts.tick(12.5).mood, CompanionMood::Speaking);
        assert_eq!(ts.finish(), CompanionMood::Neutral);
    }

    #[test]
    fn at_most_one_filler_is_spoken_per_turn_across_doing_and_set_step() {
        let mut ts = TurnState::default();
        ts.hear(0.0, false, false, None);
        assert!(ts.tick(3.0).speak_filler.is_some());
        ts.doing("Trying the shelf", Some([0.5, 0.5]));
        ts.set_step(4.0, "Second step");
        assert_eq!(ts.tick(8.0).speak_filler, None);
        assert_eq!(ts.finish(), CompanionMood::Neutral);
    }

    #[test]
    fn filler_is_skipped_for_local_requests_or_muted_shows() {
        let mut local_turn = TurnState::default();
        local_turn.hear(0.0, true, false, None);
        assert_eq!(local_turn.tick(3.0).speak_filler, None);

        let mut muted_turn = TurnState::default();
        muted_turn.hear(0.0, false, true, None);
        assert_eq!(muted_turn.tick(3.0).speak_filler, None);
    }

    #[test]
    fn asked_you_uses_alert_mood_and_restores_base_mood_on_expiry() {
        let mut ts = TurnState::default();
        ts.set_base_mood(CompanionMood::Sleepy);
        ts.ask_you("Allow moving surface left?", 15.0);
        let e = ts.tick(12.0);
        assert_eq!(e.mood, CompanionMood::Alert);
        assert_eq!(e.bubble_text.as_deref(), Some("Allow moving surface left?"));

        let expired = ts.tick(15.0);
        assert!(expired.expired);
        assert_eq!(expired.mood, CompanionMood::Sleepy);
        assert_eq!(ts.turn, CompanionTurn::Idle);
    }
}
