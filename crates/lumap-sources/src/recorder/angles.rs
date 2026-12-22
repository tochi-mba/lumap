//! Other cameras filming a take beside the show's camera.
//!
//! The show's camera claims the take (`<show> - take NN.mp4`); each other camera chosen to film
//! it gets a writer of its own on a thread of its own, the same writer as the show's camera
//! (`super::writer`), into `<show> - take NN - <camera>.mp4` in the same folder. They start as
//! soon as the take is claimed and stop with it.
//!
//! The cameras run on clocks of their own and start at different moments, so when the take is
//! over each film is lined up with the show's camera's: by the projectors' sync flash
//! ([`super::multicam::SYNC_FLASH_CODE`]) when one was shown and every film saw it, else by
//! when each film's first picture was due. What is found is kept beside each film as
//! `<film>.sync.json` ([`Sync`]), for the beat cut ([`super::montage`]).

use super::alive::Vital;
use super::multicam::detect_flash_start_frame;
use super::writer::{lock, Outcome, Shared};
use crate::record::FPS;
use serde_json::{json, Value};
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// What a film's sync is called after it: `<film>.sync.json`.
pub const SUFFIX: &str = ".sync.json";
/// The flash is looked for from this long before it was shown...
const BEFORE: f64 = 0.25;
/// ...to this long after: a camera that lags shows it late.
const AFTER: f64 = 7.0;
/// How long the projectors' sync flash lasts.
pub const FLASH: Duration = Duration::from_millis(500);

/// How one camera's film of a take lines up with the show's camera's.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Sync {
    /// The second of this film the sync flash starts at, when it was seen.
    pub flash: Option<f64>,
    /// A moment `t` seconds into the show's camera's film is `t + offset` seconds into this
    /// one.
    pub offset: f64,
}

impl Sync {
    /// Where the sync of `film` is kept.
    #[must_use]
    pub fn path_for(film: &Path) -> PathBuf {
        let stem = film.file_stem().unwrap_or(film.as_os_str());
        let mut name = stem.to_os_string();
        name.push(SUFFIX);
        film.with_file_name(name)
    }

    /// Keeps it beside `film`.
    pub fn write(&self, film: &Path) -> std::io::Result<()> {
        std::fs::write(Self::path_for(film), self.json())
    }

    /// What is kept beside the film.
    #[must_use]
    pub fn json(&self) -> String {
        json!({ "flash": self.flash, "offset": self.offset }).to_string()
    }

    /// The sync kept beside `film`, when there is one that can be read.
    #[must_use]
    pub fn read(film: &Path) -> Option<Self> {
        let text = std::fs::read_to_string(Self::path_for(film)).ok()?;
        let value: Value = serde_json::from_str(&text).ok()?;
        let offset = value.get("offset")?.as_f64().filter(|o| o.is_finite())?;
        let flash = value
            .get("flash")
            .and_then(Value::as_f64)
            .filter(|f| f.is_finite());
        Some(Self { flash, offset })
    }

    /// What the takes browser says of it: `flash at 1.20 s, +0.33 s` or `no flash found`.
    #[must_use]
    pub fn text(&self) -> String {
        match self.flash {
            Some(flash) => format!("flash at {flash:.2} s, {:+.2} s", self.offset),
            None => "no flash found".into(),
        }
    }
}

/// When a film's first slot was due, and the brightness of its first slots.
pub type First = (Instant, Vec<f64>);

/// Another camera's film of a take, once the take is over.
#[derive(Debug, Clone, PartialEq)]
pub struct AngleFilm {
    /// The camera's name.
    pub camera: String,
    /// Its film.
    pub file: PathBuf,
    /// How it lines up with the show's camera's film.
    pub sync: Sync,
}

/// Where the sync flash starts in a film whose first slot was due at `t0` and whose first
/// slots were `lumas` bright, when the projectors showed it at `shown`: looked for around that
/// moment only, so the show's own changes of light before or after are not taken for it.
#[must_use]
pub fn flash_in(lumas: &[f64], t0: Instant, shown: Instant) -> Option<f64> {
    let per = f64::from(FPS);
    let at = if shown >= t0 {
        shown.duration_since(t0).as_secs_f64()
    } else {
        -t0.duration_since(shown).as_secs_f64()
    };
    let from = ((at - BEFORE).max(0.0) * per) as usize;
    let to = (((at + AFTER).max(0.0) * per) as usize).min(lumas.len());
    if to <= from {
        return None;
    }
    let found = detect_flash_start_frame(&lumas[from..to])?;
    Some((from + found) as f64 / per)
}

/// How far behind the projectors a camera runs, told by the sync flash in its film.
#[must_use]
pub fn lag_of(film: &First, shown: Option<Instant>) -> Option<Duration> {
    let shown = shown?;
    let flash = flash_in(&film.1, film.0, shown)?;
    (film.0 + Duration::from_secs_f64(flash)).checked_duration_since(shown)
}

/// How a film lines up with the show's camera's: by the sync flash when both saw it, else by
/// when their first slots were due. `film` and `main` are each film's first slot and first
/// slots' brightness; `shown` is when the projectors showed the flash, if they did.
#[must_use]
pub fn sync_of(film: &First, main: Option<&First>, shown: Option<Instant>) -> Sync {
    let flash = shown.and_then(|at| flash_in(&film.1, film.0, at));
    let Some(main) = main else {
        return Sync { flash, offset: 0.0 };
    };
    let main_flash = shown.and_then(|at| flash_in(&main.1, main.0, at));
    let offset = match (flash, main_flash) {
        (Some(here), Some(there)) => here - there,
        // A film that started later is that much behind the show's camera's.
        _ if film.0 >= main.0 => -film.0.duration_since(main.0).as_secs_f64(),
        _ => main.0.duration_since(film.0).as_secs_f64(),
    };
    Sync { flash, offset }
}

/// Another camera filming the take under way.
pub(super) struct AngleJob {
    /// The camera's name, as its film is named.
    pub camera: String,
    pub shared: Arc<Shared>,
    pub thread: Option<JoinHandle<()>>,
    /// What was seen of its writer since it was told to stop.
    pub vital: Vital,
}

impl AngleJob {
    /// True once its writer is over, or was given up.
    pub fn ended(&self) -> bool {
        self.vital.dead() || self.thread.as_ref().is_none_or(JoinHandle::is_finished)
    }

    /// True once its film is being written.
    pub fn rolling(&self) -> bool {
        lock(&self.shared.report).file.is_some()
    }

    /// Waits for its thread, which is over, and says how its film went: the film and its first
    /// slots, when it made one, and how it ended. One that was given up is not waited for, and
    /// has no finished film: what there is of it is among the files of how it ended.
    pub fn collect(&mut self) -> (Option<(PathBuf, First)>, Outcome) {
        let thread = self.thread.take();
        if self.vital.dead() {
            let so_far = lock(&self.shared.report).so_far.clone();
            let problem = Some(super::NOT_FINISHED.into());
            return (None, Outcome { problem, ..so_far });
        }
        if let Some(thread) = thread {
            let _ = thread.join();
        }
        let mut report = lock(&self.shared.report);
        let outcome = report.outcome.clone().unwrap_or_else(|| Outcome {
            problem: Some("its recorder stopped unexpectedly".into()),
            ..Outcome::default()
        });
        let film = outcome.files.first().cloned().zip(report.first.take());
        (film, outcome)
    }
}

/// Unique names for the cameras chosen to film: a name taken already gets ` 2`, ` 3`...
#[must_use]
pub fn unique(names: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::with_capacity(names.len());
    for name in names {
        let base = name.trim();
        let base = if base.is_empty() { "camera" } else { base };
        let taken = |n: &str, out: &[String]| out.iter().any(|o| o.eq_ignore_ascii_case(n));
        let mut pick = base.to_string();
        let mut n = 2;
        while taken(&pick, &out) || pick.eq_ignore_ascii_case(super::takes::CUT) {
            pick = format!("{base} {n}");
            n += 1;
        }
        out.push(pick);
    }
    out
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// The brightness of `n` slots, dark but for the flash's first bright bit from `at`.
    fn lumas(n: usize, at: usize) -> Vec<f64> {
        (0..n)
            .map(|i| {
                if (at..at + 3).contains(&i) {
                    230.0
                } else {
                    20.0
                }
            })
            .collect()
    }

    #[test]
    fn the_flash_is_looked_for_around_the_moment_it_was_shown() {
        let t0 = Instant::now();
        let shown = t0 + Duration::from_secs(2);
        // Seen 0.4 s after it was shown (the camera lags).
        let seen = lumas(600, 72);
        assert_eq!(flash_in(&seen, t0, shown), Some(72.0 / 30.0));
        // A change of light long before it is not taken for it.
        let mut early = seen.clone();
        early[10..13].fill(230.0);
        assert_eq!(flash_in(&early, t0, shown), Some(72.0 / 30.0));
        // Shown before this film started: looked for from its start.
        let late_start = t0 + Duration::from_millis(500);
        assert_eq!(flash_in(&lumas(600, 3), late_start, t0), Some(3.0 / 30.0));
        // Nothing to see, or nothing kept that far in.
        assert_eq!(flash_in(&vec![20.0; 600], t0, shown), None);
        assert_eq!(flash_in(&seen[..30], t0, shown), None);
        assert_eq!(
            flash_in(&seen, t0 + Duration::from_mins(1), t0),
            None,
            "shown long before the film began"
        );
    }

    #[test]
    fn a_film_lines_up_by_the_flash_and_else_by_when_it_started() {
        let t0 = Instant::now();
        let shown = t0 + Duration::from_secs(1);
        let main = (t0, lumas(600, 36));
        // Started 0.2 s later, on a camera that lags 0.1 s less: the flash is 0.3 s earlier.
        let side = (t0 + Duration::from_millis(200), lumas(600, 27));
        let sync = sync_of(&side, Some(&main), Some(shown));
        assert_eq!(sync.flash, Some(27.0 / 30.0));
        assert!((sync.offset - (-0.3)).abs() < 1e-9, "{sync:?}");
        assert_eq!(sync.text(), "flash at 0.90 s, -0.30 s");
        // No flash shown: by when each started.
        let sync = sync_of(&side, Some(&main), None);
        assert_eq!(sync.flash, None);
        assert!((sync.offset - (-0.2)).abs() < 1e-9);
        assert_eq!(sync.text(), "no flash found");
        let earlier = (t0, lumas(600, 36));
        let late_main = (t0 + Duration::from_millis(500), lumas(600, 20));
        let sync = sync_of(&earlier, Some(&late_main), None);
        assert!((sync.offset - 0.5).abs() < 1e-9);
        // The show's camera itself.
        let own = sync_of(&main, None, Some(shown));
        assert_eq!(
            own,
            Sync {
                flash: Some(36.0 / 30.0),
                offset: 0.0
            }
        );
    }

    #[test]
    fn a_film_s_sync_is_kept_beside_it() {
        let dir = tempfile::tempdir().unwrap();
        let film = dir.path().join("Dream - take 01 - Side.mp4");
        assert_eq!(
            Sync::path_for(&film),
            dir.path().join("Dream - take 01 - Side.sync.json")
        );
        assert_eq!(Sync::read(&film), None);
        let sync = Sync {
            flash: Some(1.5),
            offset: -0.25,
        };
        sync.write(&film).unwrap();
        assert_eq!(Sync::read(&film), Some(sync));
        let none = Sync {
            flash: None,
            offset: 0.5,
        };
        none.write(&film).unwrap();
        assert_eq!(Sync::read(&film), Some(none));
        std::fs::write(Sync::path_for(&film), "{\"flash\": 1}").unwrap();
        assert_eq!(Sync::read(&film), None, "no offset");
        std::fs::write(Sync::path_for(&film), "not json").unwrap();
        assert_eq!(Sync::read(&film), None);
    }

    #[test]
    fn cameras_get_names_of_their_own() {
        let names: Vec<String> = ["Side", "side", " ", "cut", "Side 2", "Top"]
            .iter()
            .map(|s| (*s).to_string())
            .collect();
        assert_eq!(
            unique(&names),
            vec!["Side", "side 2", "camera", "cut 2", "Side 2 2", "Top"]
        );
    }
}
