//! Multi-show playlists: play several `.lumap.toml` shows in sequence with optional per-show
//! gaps and countdowns, resume from any entry, opt-in per-entry recording (off by default), and
//! return to the ambient scene at the end.

use serde::{Deserialize, Serialize};
use std::path::Path;

mod edits;
mod setlist;
pub use edits::{FIRST_ALREADY, IS_ON, LAST_ALREADY, PAST_THE_ONE_ON};
pub use setlist::{setlist_file_name, with_setlist_extension, SETLIST_EXTENSION};

/// Default gap (seconds) between one show finishing and the next entry starting.
pub const DEFAULT_GAP_SECONDS: f64 = 5.0;

fn default_true() -> bool {
    true
}

fn default_gap() -> f64 {
    DEFAULT_GAP_SECONDS
}

/// One show in a [`Playlist`].
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct PlaylistEntry {
    /// Path to a `.lumap.toml` project file.
    pub path: String,
    /// Optional human display label (falls back to file stem when empty).
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub label: String,
    /// Quiet seconds to wait after this show finishes before starting the next show.
    #[serde(default = "default_gap")]
    pub gap_seconds: f64,
    /// Optional countdown seconds before launching this entry.
    #[serde(default)]
    pub countdown_seconds: f64,
    /// Whether to record this entry through the camera (`false` by default: nothing recorded
    /// unless asked).
    #[serde(default)]
    pub record: bool,
}

impl PlaylistEntry {
    /// Creates a new entry with `record = false`, a 5 s gap, and no countdown.
    #[must_use]
    pub fn new(path: impl Into<String>) -> Self {
        Self {
            path: path.into(),
            label: String::new(),
            gap_seconds: DEFAULT_GAP_SECONDS,
            countdown_seconds: 0.0,
            record: false,
        }
    }

    /// Display label (its own `label`, or the show file's stem).
    #[must_use]
    pub fn display_name(&self) -> String {
        let trimmed = self.label.trim();
        if !trimmed.is_empty() {
            return trimmed.to_string();
        }
        let stem = Path::new(&self.path)
            .file_name()
            .and_then(|n| n.to_str())
            .map_or(self.path.as_str(), |n| {
                n.trim_end_matches(".toml").trim_end_matches(".lumap")
            });
        if stem.is_empty() {
            self.path.clone()
        } else {
            stem.to_string()
        }
    }

    /// Clamps gap and countdown into safe finite bounds.
    pub fn sanitise(&mut self) {
        self.gap_seconds = if self.gap_seconds.is_finite() {
            self.gap_seconds.clamp(0.0, 3600.0)
        } else {
            DEFAULT_GAP_SECONDS
        };
        self.countdown_seconds = if self.countdown_seconds.is_finite() {
            self.countdown_seconds.clamp(0.0, 600.0)
        } else {
            0.0
        };
    }
}

/// Ordered list of shows to play in a row.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Playlist {
    /// Optional title.
    #[serde(default)]
    pub name: String,
    /// Ordered show entries.
    #[serde(default)]
    pub entries: Vec<PlaylistEntry>,
    /// When true (the default), show ambient scene after the last entry ends.
    #[serde(default = "default_true")]
    pub return_to_ambient: bool,
}

impl Default for Playlist {
    fn default() -> Self {
        Self {
            name: String::new(),
            entries: Vec::new(),
            return_to_ambient: true,
        }
    }
}

impl Playlist {
    /// Serialises to plain TOML.
    pub fn to_toml(&self) -> Result<String, toml::ser::Error> {
        toml::to_string_pretty(self)
    }

    /// Loads from plain TOML and clamps numeric fields.
    pub fn from_toml(text: &str) -> Result<Self, toml::de::Error> {
        let mut parsed: Self = toml::from_str(text)?;
        for entry in &mut parsed.entries {
            entry.sanitise();
        }
        Ok(parsed)
    }

    /// Appends `entry` at the end.
    pub fn add_entry(&mut self, mut entry: PlaylistEntry) {
        entry.sanitise();
        self.entries.push(entry);
    }

    /// Removes entry at `index` when in bounds.
    pub fn remove_entry(&mut self, index: usize) -> bool {
        if index < self.entries.len() {
            self.entries.remove(index);
            true
        } else {
            false
        }
    }

    /// Moves entry `index` one slot earlier.
    pub fn move_up(&mut self, index: usize) -> bool {
        if index > 0 && index < self.entries.len() {
            self.entries.swap(index - 1, index);
            true
        } else {
            false
        }
    }

    /// Moves entry `index` one slot later.
    pub fn move_down(&mut self, index: usize) -> bool {
        if index + 1 < self.entries.len() {
            self.entries.swap(index, index + 1);
            true
        } else {
            false
        }
    }
}

/// Live state of a [`PlaylistRunner`].
#[derive(Debug, Clone, PartialEq, Default)]
pub enum PlaylistPhase {
    /// Stopped / not running.
    #[default]
    Idle,
    /// Counting down before opening & starting `index`.
    Countdown {
        /// Target entry index.
        index: usize,
        /// Seconds remaining.
        remaining: f64,
    },
    /// Show `index` is open and playing.
    Playing {
        /// Active entry index.
        index: usize,
    },
    /// A show plays that was taken off the list while it was on.
    PlayingRemoved {
        /// The entry that comes after it (the length of the list: none does).
        next_index: usize,
        /// The quiet seconds the show asked for after it.
        gap_seconds: f64,
    },
    /// Resting between shows before moving on to `next_index`.
    Gap {
        /// Next entry index.
        next_index: usize,
        /// Seconds remaining.
        remaining: f64,
    },
    /// Completed the last entry.
    Finished,
}

impl PlaylistPhase {
    /// True while actively stepping through a playlist.
    #[must_use]
    pub const fn is_active(&self) -> bool {
        matches!(
            self,
            Self::Countdown { .. }
                | Self::Playing { .. }
                | Self::PlayingRemoved { .. }
                | Self::Gap { .. }
        )
    }
}

/// Side effect requested by [`PlaylistRunner`] on the host app.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PlaylistCommand {
    /// Open `path`, launch its cue list, and record ONLY if `record == true`.
    LoadAndPlay {
        /// Entry index.
        index: usize,
        /// Show path.
        path: String,
        /// Opt-in recording flag (`false` unless explicitly requested).
        record: bool,
    },
    /// Playlist ended: stop any active recording and return the room to Ambient.
    ReturnToAmbient,
}

/// Pure, clock-driven state machine coordinating a multi-show [`Playlist`].
#[derive(Debug, Clone, Default)]
pub struct PlaylistRunner {
    /// Current playlist definition.
    pub playlist: Playlist,
    /// Execution phase.
    pub phase: PlaylistPhase,
}

impl PlaylistRunner {
    /// Creates a runner around `playlist`.
    #[must_use]
    pub fn new(playlist: Playlist) -> Self {
        Self {
            playlist,
            phase: PlaylistPhase::Idle,
        }
    }

    /// Starts (or resumes) playback from `index`.
    pub fn start_from(&mut self, index: usize) -> Option<PlaylistCommand> {
        let entry = self.playlist.entries.get_mut(index)?;
        entry.sanitise();
        if entry.countdown_seconds > 0.0 {
            self.phase = PlaylistPhase::Countdown {
                index,
                remaining: entry.countdown_seconds,
            };
            None
        } else {
            self.phase = PlaylistPhase::Playing { index };
            Some(PlaylistCommand::LoadAndPlay {
                index,
                path: entry.path.clone(),
                record: entry.record,
            })
        }
    }

    /// Stops playback immediately and returns to [`PlaylistPhase::Idle`].
    pub fn stop(&mut self) {
        self.phase = PlaylistPhase::Idle;
    }

    /// Skips the current countdown, gap, or active show and advances to the next entry (or ends).
    pub fn skip_next(&mut self) -> Option<PlaylistCommand> {
        let next = match self.phase {
            PlaylistPhase::Countdown { index, .. }
            | PlaylistPhase::Gap {
                next_index: index, ..
            } => {
                // Skip straight into loading this target entry (bypassing any remaining timer).
                if let Some(entry) = self.playlist.entries.get(index) {
                    self.phase = PlaylistPhase::Playing { index };
                    return Some(PlaylistCommand::LoadAndPlay {
                        index,
                        path: entry.path.clone(),
                        record: entry.record,
                    });
                }
                self.playlist.entries.len()
            }
            PlaylistPhase::Playing { index } => index + 1,
            PlaylistPhase::PlayingRemoved { next_index, .. } => next_index,
            PlaylistPhase::Idle | PlaylistPhase::Finished => return None,
        };
        if next < self.playlist.entries.len() {
            self.start_from(next)
        } else {
            self.finish()
        }
    }

    /// Advances timers and transitions cleanly once `current_show_finished` becomes true.
    pub fn tick(&mut self, dt: f64, current_show_finished: bool) -> Option<PlaylistCommand> {
        let dt = if dt.is_finite() && dt > 0.0 { dt } else { 0.0 };
        match self.phase {
            PlaylistPhase::Countdown { index, remaining } => {
                let left = remaining - dt;
                if left <= 0.0 {
                    let entry = self.playlist.entries.get(index)?;
                    self.phase = PlaylistPhase::Playing { index };
                    Some(PlaylistCommand::LoadAndPlay {
                        index,
                        path: entry.path.clone(),
                        record: entry.record,
                    })
                } else {
                    self.phase = PlaylistPhase::Countdown {
                        index,
                        remaining: left,
                    };
                    None
                }
            }
            PlaylistPhase::Playing { index } if current_show_finished => {
                let gap = self
                    .playlist
                    .entries
                    .get(index)
                    .map_or(0.0, |e| e.gap_seconds.max(0.0));
                self.after_a_show(index + 1, gap)
            }
            PlaylistPhase::PlayingRemoved {
                next_index,
                gap_seconds,
            } if current_show_finished => self.after_a_show(next_index, gap_seconds),
            PlaylistPhase::Gap {
                next_index,
                remaining,
            } => {
                let left = remaining - dt;
                if next_index >= self.playlist.entries.len() {
                    // What was waited for has been taken off the list, and it was the last.
                    self.finish()
                } else if left <= 0.0 {
                    self.start_from(next_index)
                } else {
                    self.phase = PlaylistPhase::Gap {
                        next_index,
                        remaining: left,
                    };
                    None
                }
            }
            PlaylistPhase::Playing { .. }
            | PlaylistPhase::PlayingRemoved { .. }
            | PlaylistPhase::Idle
            | PlaylistPhase::Finished => None,
        }
    }

    /// A show has ended: rests `gap` seconds before the entry at `next`, or ends the setlist.
    fn after_a_show(&mut self, next: usize, gap: f64) -> Option<PlaylistCommand> {
        if next >= self.playlist.entries.len() {
            return self.finish();
        }
        if gap > 0.0 {
            self.phase = PlaylistPhase::Gap {
                next_index: next,
                remaining: gap,
            };
            return None;
        }
        self.start_from(next)
    }

    fn finish(&mut self) -> Option<PlaylistCommand> {
        self.phase = PlaylistPhase::Finished;
        self.playlist
            .return_to_ambient
            .then_some(PlaylistCommand::ReturnToAmbient)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    #[test]
    fn playlist_toml_round_trips_and_defaults_record_off() {
        let mut pl = Playlist {
            name: "Evening Gala".into(),
            return_to_ambient: true,
            entries: Vec::new(),
        };
        let mut first = PlaylistEntry::new("shows/opening.lumap.toml");
        first.label = "Opening".into();
        first.countdown_seconds = 3.0;
        let mut second = PlaylistEntry::new("shows/finale.lumap.toml");
        second.gap_seconds = 0.0;
        second.record = true;
        pl.add_entry(first);
        pl.add_entry(second);

        assert!(!pl.entries[0].record, "recording must default to off");
        let text = pl.to_toml().unwrap();
        let back = Playlist::from_toml(&text).unwrap();
        assert_eq!(back, pl);
        assert_eq!(back.entries[1].display_name(), "finale");
    }

    #[test]
    fn runner_plays_shows_with_countdown_and_gaps_resumes_and_returns_to_ambient() {
        let mut pl = Playlist::default();
        let mut e0 = PlaylistEntry::new("a.lumap.toml");
        e0.gap_seconds = 2.0;
        let mut e1 = PlaylistEntry::new("b.lumap.toml");
        e1.countdown_seconds = 1.5;
        e1.gap_seconds = 0.0;
        e1.record = true;
        let e2 = PlaylistEntry::new("c.lumap.toml");
        pl.add_entry(e0);
        pl.add_entry(e1);
        pl.add_entry(e2);

        let mut runner = PlaylistRunner::new(pl);
        assert_eq!(
            runner.start_from(0),
            Some(PlaylistCommand::LoadAndPlay {
                index: 0,
                path: "a.lumap.toml".into(),
                record: false,
            })
        );
        // Show 0 still running -> no command.
        assert_eq!(runner.tick(0.5, false), None);
        // Show 0 ends -> enters 2 s gap.
        assert_eq!(runner.tick(0.1, true), None);
        assert!(matches!(
            runner.phase,
            PlaylistPhase::Gap { next_index: 1, .. }
        ));
        // Gap completes -> enters 1.5 s countdown for entry 1.
        assert_eq!(runner.tick(2.1, false), None);
        assert!(matches!(
            runner.phase,
            PlaylistPhase::Countdown { index: 1, .. }
        ));
        // Countdown finishes -> starts entry 1 with record = true.
        assert_eq!(
            runner.tick(1.6, false),
            Some(PlaylistCommand::LoadAndPlay {
                index: 1,
                path: "b.lumap.toml".into(),
                record: true,
            })
        );
        // Stop and resume directly from entry 2.
        runner.stop();
        assert_eq!(runner.phase, PlaylistPhase::Idle);
        assert_eq!(
            runner.start_from(2),
            Some(PlaylistCommand::LoadAndPlay {
                index: 2,
                path: "c.lumap.toml".into(),
                record: false,
            })
        );
        // Final show finishes -> returns to ambient.
        assert_eq!(
            runner.tick(0.1, true),
            Some(PlaylistCommand::ReturnToAmbient)
        );
        assert_eq!(runner.phase, PlaylistPhase::Finished);
    }

    #[test]
    fn move_and_skip_helpers_maintain_order_and_finish_cleanly() {
        let mut pl = Playlist::default();
        pl.add_entry(PlaylistEntry::new("one.lumap.toml"));
        pl.add_entry(PlaylistEntry::new("two.lumap.toml"));
        assert!(pl.move_down(0));
        assert_eq!(pl.entries[0].path, "two.lumap.toml");
        assert!(pl.move_up(1));
        assert_eq!(pl.entries[0].path, "one.lumap.toml");

        let mut runner = PlaylistRunner::new(pl);
        runner.start_from(0);
        // Skip show 0 -> enters 5s gap to show 1? Wait: skip_next advances to start_from(1).
        assert_eq!(
            runner.skip_next(),
            Some(PlaylistCommand::LoadAndPlay {
                index: 1,
                path: "two.lumap.toml".into(),
                record: false,
            })
        );
        assert_eq!(runner.skip_next(), Some(PlaylistCommand::ReturnToAmbient));
    }
}
