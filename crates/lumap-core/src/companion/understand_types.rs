//! Data types and short-term conversation state for [`super::understand`].

use super::super::ambient::{AmbientOp, AmbientRequest};
use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// How long short-term conversation context stays fresh (2 minutes).
pub const CONTEXT_TTL: Duration = Duration::from_mins(2);
/// Maximum number of unparsed phrases kept in memory for optional inspection.
pub const MAX_FAILED_PHRASES: usize = 64;

/// Local in-memory ring buffer of [`Understood::NotMine`] phrases (never written to disk).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct FailedPhraseLog {
    entries: VecDeque<String>,
}

impl FailedPhraseLog {
    /// Creates an empty ring buffer of unrecognized phrases.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Records a trimmed non-empty phrase, evicting the oldest entry if full.
    pub fn record(&mut self, phrase: &str) {
        let clean = phrase.trim();
        if clean.is_empty() {
            return;
        }
        if self.entries.len() >= MAX_FAILED_PHRASES {
            self.entries.pop_front();
        }
        self.entries.push_back(clean.to_string());
    }

    /// Returns recently recorded unparsed phrases from oldest to newest.
    #[must_use]
    pub fn recent(&self) -> Vec<&str> {
        self.entries.iter().map(String::as_str).collect()
    }

    /// Returns the number of stored unparsed phrases.
    #[must_use]
    pub fn len(&self) -> usize {
        self.entries.len()
    }

    /// Returns `true` if no unparsed phrases are stored.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.entries.is_empty()
    }

    /// Clears all stored unparsed phrases.
    pub fn clear(&mut self) {
        self.entries.clear();
    }
}

/// Which slot an open clarification question is asking the person to choose.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ClarifyTarget {
    /// Surface or wall slot for a command.
    Place,
    /// Destination surface or wall slot for a move command.
    TargetPlace,
    /// Ambient piece identifier on a wall.
    Piece,
    /// Catalog item kind (e.g., globe vs. clock) to place.
    Choice,
}

/// What we were about to do before asking a clarification question.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PendingAction {
    /// Complete a parsed ambient piece operation once the missing slot is clarified.
    Ambient {
        /// Original ambient request missing its clarified slot.
        req: AmbientRequest,
        /// Whether the target position was anchored near a memory pin.
        near_pin: bool,
    },
    /// Finish pinning a memory note once the destination surface is chosen.
    AddPin {
        /// Note text to pin.
        text: String,
        /// Optional countdown duration in minutes.
        timer_minutes: Option<u32>,
    },
    /// Move the companion once the destination surface is chosen.
    GoToSurface,
}

/// An open clarification question saved in [`TalkContext`] for follow-up turns.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OpenQuestion {
    /// Question prompt shown or spoken to the user.
    pub message: String,
    /// Candidate surface or item labels offered for disambiguation.
    pub candidates: Vec<String>,
    /// Which slot is being clarified.
    pub target: ClarifyTarget,
    /// Action resumed once the user answers.
    pub pending: PendingAction,
}

/// Summary of the most recent local turn, used for `"the other one"` and `"put it back"`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum LastTurnKind {
    /// Last command placed an ambient piece on a surface.
    Put {
        /// Identifier of the placed piece.
        piece_id: String,
        /// Surface where the piece was placed.
        surface: String,
        /// Alternate candidate surfaces considered during resolution.
        candidates: Vec<String>,
    },
    /// Last command moved an ambient piece from one surface to another.
    Moved {
        /// Identifier of the moved piece.
        piece_id: String,
        /// Prior surface before the move.
        from_surface: String,
        /// Destination surface after the move.
        to_surface: String,
        /// Alternate candidate surfaces considered during resolution.
        candidates: Vec<String>,
    },
    /// Last command moved the companion onto another surface.
    CompanionMoved {
        /// Destination surface if moved onto a specific wall.
        to_surface: Option<String>,
        /// Alternate candidate surfaces considered during resolution.
        candidates: Vec<String>,
    },
    /// Any other completed local intent.
    Other,
}

/// Short-term conversation memory (expires after [`CONTEXT_TTL`]).
#[derive(Debug, Clone, Default)]
pub struct TalkContext {
    /// Name or identifier of the piece or note mentioned last.
    pub last_thing: Option<String>,
    /// Surface identifier referenced in the previous turn.
    pub last_surface: Option<String>,
    /// Pending disambiguation question awaiting a short reply.
    pub open_question: Option<OpenQuestion>,
    /// Outcome summary from the previous completed turn.
    pub last_turn: Option<LastTurnKind>,
    /// Timestamp when this context was last updated.
    pub updated_at: Option<Instant>,
    /// Optional elapsed age override for deterministic unit tests.
    pub age_override: Option<Duration>,
}

impl TalkContext {
    /// Returns `true` if the saved short-term context has not expired yet.
    #[must_use]
    pub fn is_fresh(&self) -> bool {
        self.age_override.map_or_else(
            || self.updated_at.is_some_and(|t| t.elapsed() <= CONTEXT_TTL),
            |age| age <= CONTEXT_TTL,
        )
    }

    /// Resets all short-term conversation context to empty.
    pub fn expire(&mut self) {
        *self = Self::default();
    }

    /// Stores or clears the active clarification prompt and refreshes [`Self::updated_at`].
    pub fn set_question(&mut self, q: &UnclearQuestion) {
        if !self.is_fresh() {
            self.expire();
        }
        self.open_question.clone_from(&q.question);
        self.updated_at = Some(Instant::now());
        self.age_override = None;
    }

    /// Records a completed [`LocalIntent`] into short-term conversation history.
    pub fn record_intent(
        &mut self,
        intent: &LocalIntent,
        prev_surface: Option<&str>,
        candidates: Vec<String>,
    ) {
        if !self.is_fresh() {
            self.expire();
        }
        self.open_question = None;
        self.updated_at = Some(Instant::now());
        self.age_override = None;
        self.last_turn = Some(match intent {
            LocalIntent::Ambient { op, .. } => match op {
                AmbientOp::Put {
                    choice, surface, ..
                } => {
                    self.last_thing = Some(choice.name.clone());
                    self.last_surface = Some(surface.clone());
                    LastTurnKind::Put {
                        piece_id: choice.name.clone(),
                        surface: surface.clone(),
                        candidates,
                    }
                }
                AmbientOp::Move { piece, surface, .. } => {
                    self.last_thing = Some(piece.clone());
                    let from = prev_surface
                        .or(self.last_surface.as_deref())
                        .unwrap_or(surface)
                        .to_string();
                    self.last_surface = Some(surface.clone());
                    LastTurnKind::Moved {
                        piece_id: piece.clone(),
                        from_surface: from,
                        to_surface: surface.clone(),
                        candidates,
                    }
                }
                AmbientOp::Remove { pieces } => {
                    if let Some(first) = pieces.first() {
                        self.last_thing = Some(first.clone());
                    }
                    LastTurnKind::Other
                }
                AmbientOp::Replace { choice, .. } => {
                    self.last_thing = Some(choice.name.clone());
                    LastTurnKind::Other
                }
                AmbientOp::Set { piece, .. } => {
                    self.last_thing = Some(piece.clone());
                    LastTurnKind::Other
                }
                AmbientOp::Show | AmbientOp::Hide => LastTurnKind::Other,
            },
            LocalIntent::AddMemoryPin { text, surface, .. } => {
                self.last_thing = Some(text.clone());
                self.last_surface = Some(surface.clone());
                LastTurnKind::Other
            }
            LocalIntent::CompanionMove(CompanionMoveTarget::Surface(s)) => {
                self.last_surface = Some(s.clone());
                LastTurnKind::CompanionMoved {
                    to_surface: Some(s.clone()),
                    candidates,
                }
            }
            LocalIntent::PinHere {
                surface: Some(s), ..
            } => {
                self.last_surface = Some(s.clone());
                LastTurnKind::Other
            }
            _ => LastTurnKind::Other,
        });
    }
}

/// Where the companion should move.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CompanionMoveTarget {
    /// Walk beside the viewer or nearest active surface.
    BesideUser,
    /// Move to a specific named surface ID.
    Surface(String),
    /// Return to the companion's home position.
    Home,
}

/// Brightness change requested for the ambient wall.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum BrightnessChange {
    /// Raise the ambient wall brightness by a step.
    Brighter,
    /// Lower the ambient wall brightness by a step.
    Dimmer,
    /// Set an explicit normalized brightness (`0.0..=1.0`).
    Set(f64),
}

/// Every offline room/companion intent produced by [`super::understand`].
#[derive(Debug, Clone, PartialEq)]
pub enum LocalIntent {
    /// Add, replace, move, hide, or remove an ambient piece.
    Ambient {
        /// Parsed ambient operation.
        op: AmbientOp,
        /// Optional memory pin phrase used as a placement anchor.
        near_pin: Option<String>,
    },
    /// Swap the surfaces or positions of two ambient pieces.
    SwapPieces {
        /// First ambient piece identifier.
        a_id: String,
        /// Second ambient piece identifier.
        b_id: String,
    },
    /// Pin a spatial memory note onto a mapped wall.
    AddMemoryPin {
        /// Target surface identifier.
        surface: String,
        /// Note text to display on the wall.
        text: String,
        /// Optional nearby memory pin to anchor beside.
        near_pin: Option<String>,
        /// Optional countdown timer in minutes.
        timer_minutes: Option<u32>,
    },
    /// Remove or dismiss a matching memory pin.
    RemoveMemoryPin {
        /// Search phrase matching the pin to remove.
        query: String,
    },
    /// Move content away from a named memory pin.
    AvoidPin {
        /// Pin phrase to keep clear of.
        pin_phrase: String,
    },
    /// Start a wall timer piece or reminder.
    StartTimer {
        /// Timer duration in seconds.
        duration_secs: u64,
        /// Display label for the timer.
        label: String,
        /// Optional surface identifier where the timer should appear.
        surface: Option<String>,
    },
    /// Adjust ambient wall brightness.
    Brightness(BrightnessChange),
    /// Quiet the companion's autonomous speech for an optional duration.
    Quiet {
        /// Duration in minutes, or indefinite if `None`.
        minutes: Option<u32>,
    },
    /// End quiet/muted state and let the companion speak again.
    WakeUp,
    /// Turn Focus / Do Not Disturb mode on or off.
    Focus {
        /// Whether Focus mode should be enabled.
        enabled: bool,
    },
    /// Turn Evening wind-down on or off.
    Evening {
        /// Whether Evening wind-down should be enabled.
        enabled: bool,
    },
    /// Move the companion onto a target surface or back home.
    CompanionMove(CompanionMoveTarget),
    /// Pin or unpin Follower screens on a surface.
    PinHere {
        /// Whether Follower screens should be pinned.
        pinned: bool,
        /// Optional surface identifier to pin onto.
        surface: Option<String>,
    },
    /// Direct the companion's gaze toward a target or user.
    LookAtMe {
        /// Optional surface or direction hint.
        target: Option<String>,
    },
    /// Display and speak a literal line via the companion.
    SayLiteral {
        /// Verbatim text for the companion to say.
        text: String,
    },
    /// Undo the most recent offline companion action(s).
    Undo {
        /// Undo everything from tonight rather than just the last step.
        all: bool,
    },
    /// Speak and show the current local time.
    WhatTimeIsIt,
    /// Summarize offline room commands the companion understands.
    WhatCanYouDo,
    /// Stop active timer alerts, motion, or speech.
    Stop,
}

/// Clarification question returned when a room request is ambiguous.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnclearQuestion {
    /// Human-readable prompt asking which option was meant.
    pub message: String,
    /// Candidate surface or item labels to choose between.
    pub candidates: Vec<String>,
    /// Structured follow-up state stored for multi-turn confirmation.
    pub question: Option<OpenQuestion>,
}

/// Outcome of [`super::understand`].
#[derive(Debug, Clone, PartialEq)]
pub enum Understood {
    /// Unambiguous local room intent ready to execute immediately.
    Do(LocalIntent),
    /// Ambiguous local command needing user clarification.
    Ask(UnclearQuestion),
    /// Not a recognized local room command; forward to an AI provider if configured.
    NotMine,
}
