//! The wall held black after lumap stopped without being closed.
//!
//! While a show is live, or Blackout is on, a small file beside this computer's settings says so
//! ([`Mark`], written by [`Keeper`]). A person who closes lumap and answers its question removes
//! it. A crash, a power cut, a restart of the computer or a close that another program may have
//! asked for does not, so a start that finds it holds the wall black
//! ([`Held`], see `state/held_black.rs`) until somebody at the computer brings the light back.
//! The mark is never in a show's file: a show sent to somebody else does not arrive blacked out.
//!
//! Everything here fails towards black: a mark that is there and cannot be read still counts.

use crate::recover::format_time_ago;
use crate::resume::Resumed;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

/// The mark's file, beside `settings.toml`.
pub const FILE: &str = "held-black.toml";

/// A mark this old, in seconds, is asked about.
pub const OLD: u64 = 86_400;

/// How often a mark that stands is written again, so its time is about when lumap stopped.
const REFRESH: Duration = Duration::from_secs(600);

/// How long after the last write a mark may be changed, taken away or tried again after a
/// failure: a Blackout that a controller switches many times a second does not write to the disk
/// each time. A mark last written longer ago than this is taken away at once.
pub const SETTLE: Duration = Duration::from_secs(2);

/// Said on the laptop while the mark cannot be written: the promise is not kept then.
pub const NOT_KEPT: &str = "lumap cannot write to its settings folder. If it stops now, the wall \
                            lights by itself at the next start. Free some disk space, or let \
                            lumap write there.";

/// What was on when lumap stopped.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Why {
    /// Blackout.
    Blackout,
    /// A live show, lit.
    Show,
}

/// What the file says.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct Mark {
    /// What was on.
    pub why: Why,
    /// When lumap last said so, in seconds since 1970; 0 when that is not known.
    pub at: u64,
}

/// What a file that cannot be read stands for.
const UNREADABLE: Mark = Mark {
    why: Why::Show,
    at: 0,
};

/// Where the mark is kept on this computer.
pub fn mark_path() -> Option<PathBuf> {
    crate::settings::settings_path().map(|p| p.with_file_name(FILE))
}

impl Mark {
    /// The mark at `path`; `None` only when there is no file.
    pub fn read(path: &Path) -> Option<Self> {
        let text = match std::fs::read_to_string(path) {
            Ok(text) => text,
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => return None,
            Err(e) => {
                log::warn!("the mark that keeps the wall black cannot be read: {e}");
                return Some(UNREADABLE);
            }
        };
        Some(toml::from_str(&text).unwrap_or_else(|_| {
            log::warn!("the mark that keeps the wall black makes no sense; it still counts");
            UNREADABLE
        }))
    }

    fn write(self, path: &Path) -> Result<(), String> {
        let text = toml::to_string(&self).map_err(|e| e.to_string())?;
        crate::settings::write_whole(path, &text)
    }
}

/// Takes the mark at `path` away.
fn clear(path: &Path) -> Result<(), String> {
    match std::fs::remove_file(path) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(e.to_string()),
        _ => Ok(()),
    }
}

/// A person closed lumap, or nothing was on: the next start owes the wall nothing.
pub fn closed_by_hand(path: Option<&Path>) {
    if let Some(Err(e)) = path.map(clear) {
        log::warn!("the mark that keeps the wall black could not be removed: {e}");
    }
}

/// Keeps the mark as the running lumap is.
#[derive(Debug, Default)]
pub struct Keeper {
    path: Option<PathBuf>,
    on_disk: Option<Why>,
    tried: Option<Instant>,
    failed: bool,
}

impl Keeper {
    /// A keeper of the mark at `path`, where `found` is now. Without a path nothing is kept.
    pub fn new(path: Option<PathBuf>, found: Option<Mark>) -> Self {
        Self {
            path,
            on_disk: found.map(|mark| mark.why),
            ..Self::default()
        }
    }

    /// What to tell the person at the computer: the wall is lit or blacked out, and nothing on
    /// the disk says so.
    #[must_use]
    pub fn trouble(&self) -> Option<&'static str> {
        (self.failed && self.on_disk.is_none()).then_some(NOT_KEPT)
    }

    /// Makes the file say `want` (`None`: no file). A first mark and a Blackout are written before
    /// this returns, however long the disk takes, unless the last write failed; the rest waits
    /// until [`SETTLE`] after the last write. `unix` is the time in seconds since 1970. Returns
    /// how soon to call again when something waits.
    pub fn keep(&mut self, want: Option<Why>, now: Instant, unix: u64) -> Option<Duration> {
        let path = self.path.as_deref()?;
        let wait = match (self.on_disk, want) {
            (None, None) => return None,
            // It is taken off the disk only SETTLE after the last write, so one that flickers is
            // written once in that time.
            (None, Some(_)) | (Some(Why::Show), Some(Why::Blackout)) if !self.failed => {
                Duration::ZERO
            }
            (Some(is), Some(want)) if is == want => REFRESH,
            _ => SETTLE,
        };
        let gone = self
            .tried
            .map_or(wait, |at| now.saturating_duration_since(at));
        if gone < wait {
            return Some(wait.saturating_sub(gone));
        }
        self.tried = Some(now);
        let done = match want {
            Some(why) => Mark { why, at: unix }.write(path),
            None => clear(path),
        };
        match done {
            Ok(()) => {
                self.on_disk = want;
                self.failed = false;
                want.map(|_| REFRESH)
            }
            Err(e) => {
                if !self.failed {
                    log::warn!("the mark that keeps the wall black was not kept: {e}");
                }
                self.failed = true;
                Some(SETTLE)
            }
        }
    }
}

/// Why the wall is held black in this run.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Held {
    /// What was on when lumap stopped.
    pub why: Why,
    /// About when that was, in seconds since 1970; 0 when that is not known.
    pub stopped: u64,
    /// It was more than a day ago, or nobody can say: lumap asks. The wall is black meanwhile.
    pub asks: bool,
}

impl Held {
    /// What a start holds the wall for: the mark that was `found`, or, when there is none (it
    /// could not be written), what a lumap that started itself again was told. `now` is in
    /// seconds since 1970.
    pub fn at_start(found: Option<Mark>, resumed: Option<&Resumed>, now: u64) -> Option<Self> {
        let told = || {
            let why = match resumed? {
                r if r.blackout => Why::Blackout,
                r if r.show => Why::Show,
                _ => return None,
            };
            Some(Mark { why, at: now })
        };
        let mark = found.or_else(told)?;
        Some(Self {
            why: mark.why,
            stopped: mark.at,
            asks: mark.at == 0 || now.saturating_sub(mark.at) >= OLD,
        })
    }

    /// Why the wall is black, and `how` to bring the light back, or the question.
    pub fn says(&self, how: &str, now: u64) -> String {
        let when = format_time_ago(self.stopped, now);
        let why = match self.why {
            _ if self.stopped == 0 => {
                "lumap stopped without being closed, so the wall is black.".to_string()
            }
            Why::Blackout => {
                format!("Blackout was on when lumap stopped {when}, so the wall is still black.")
            }
            Why::Show => {
                format!("The show was running when lumap stopped {when}, so the wall is black.")
            }
        };
        if self.asks {
            format!("{why} Keep it black, or bring the light back?")
        } else {
            format!("{why} {how}")
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    const NOW: u64 = 1_766_400_000;

    #[test]
    fn the_mark_is_written_at_once_and_taken_away_only_once_it_settled() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(FILE);
        let mut keeper = Keeper::new(Some(path.clone()), None);
        let t = Instant::now();
        assert_eq!(keeper.keep(None, t, NOW), None);
        assert!(!path.exists());
        keeper.keep(Some(Why::Blackout), t, NOW);
        let mark = Mark::read(&path).unwrap();
        assert_eq!((mark.why, mark.at), (Why::Blackout, NOW));
        // Off and on again many times a second: the mark stands through it.
        let soon = t + Duration::from_millis(100);
        assert!(keeper.keep(None, soon, NOW).unwrap() <= SETTLE);
        assert!(path.exists());
        // It stands on: its time is kept fresh.
        keeper.keep(Some(Why::Blackout), t + REFRESH, NOW + 600);
        assert_eq!(Mark::read(&path).unwrap().at, NOW + 600);
        // Lifted and left so: gone.
        assert_eq!(keeper.keep(None, t + REFRESH + SETTLE, NOW), None);
        assert!(!path.exists());
    }

    #[test]
    fn a_blackout_in_a_live_show_is_on_the_disk_at_once_and_flickers_onto_it_once() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(FILE);
        let mut keeper = Keeper::new(Some(path.clone()), None);
        let t = Instant::now();
        keeper.keep(Some(Why::Show), t, NOW);
        let soon = t + Duration::from_millis(100);
        keeper.keep(Some(Why::Blackout), soon, NOW + 1);
        assert_eq!(Mark::read(&path).unwrap().why, Why::Blackout);
        keeper.keep(Some(Why::Show), soon + Duration::from_millis(100), NOW + 1);
        assert_eq!(Mark::read(&path).unwrap().why, Why::Blackout, "it waits");
    }

    #[test]
    fn a_mark_that_cannot_be_written_is_said_until_it_is() {
        let dir = tempfile::tempdir().unwrap();
        // A file where the settings folder should be.
        let folder = dir.path().join("settings");
        std::fs::write(&folder, "").unwrap();
        let mut keeper = Keeper::new(Some(folder.join(FILE)), None);
        let t = Instant::now();
        assert_eq!(keeper.trouble(), None);
        assert_eq!(keeper.keep(Some(Why::Show), t, NOW), Some(SETTLE));
        assert_eq!(keeper.trouble(), Some(NOT_KEPT));
        std::fs::remove_file(&folder).unwrap();
        keeper.keep(Some(Why::Show), t + SETTLE, NOW);
        assert_eq!(keeper.trouble(), None);
        assert!(folder.join(FILE).exists());
    }

    #[test]
    fn a_mark_that_cannot_be_read_still_holds_the_wall_and_asks() {
        let dir = tempfile::tempdir().unwrap();
        let path = dir.path().join(FILE);
        assert_eq!(Mark::read(&path), None);
        for text in ["", "not a mark", "why = \"party\"\nat = 5\n"] {
            std::fs::write(&path, text).unwrap();
            let held = Held::at_start(Mark::read(&path), None, NOW).unwrap();
            assert!(held.asks, "{text:?}");
            assert!(held.says("", NOW).starts_with("lumap stopped without"));
        }
        closed_by_hand(Some(&path));
        assert_eq!(Mark::read(&path), None);
    }

    #[test]
    fn a_restart_without_a_mark_goes_by_what_it_was_told() {
        let told = |show, blackout| {
            let resumed = Resumed {
                show,
                blackout,
                ..Resumed::default()
            };
            Held::at_start(None, Some(&resumed), NOW).map(|h| h.why)
        };
        assert_eq!(told(true, false), Some(Why::Show));
        assert_eq!(told(false, true), Some(Why::Blackout));
        assert_eq!(told(false, false), None);
        assert_eq!(Held::at_start(None, None, NOW), None);
    }

    #[test]
    fn a_mark_older_than_a_day_asks_and_a_fresh_one_says_how() {
        let at = |at| {
            let mark = Mark {
                why: Why::Blackout,
                at,
            };
            Held::at_start(Some(mark), None, NOW).unwrap()
        };
        assert_eq!(
            at(NOW - 60).says("Press B.", NOW),
            "Blackout was on when lumap stopped 1 minute ago, so the wall is still black. Press B."
        );
        assert_eq!(
            at(NOW - 3 * OLD).says("Press B.", NOW),
            "Blackout was on when lumap stopped 3 days ago, so the wall is still black. Keep it \
             black, or bring the light back?"
        );
        // A clock that was put back: held all the same, with nothing to ask.
        assert!(!at(NOW + 9 * OLD).asks);
    }
}
