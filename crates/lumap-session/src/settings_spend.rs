//! What the assistant spent today, written into the settings file from a thread of its own, and
//! the one gate every writer of the settings file goes through.
//!
//! [`super::Settings::save_to`] (the frame's whole-file save) and [`merge_into`] (the spend
//! writer's thread) both write their temporary file outside the gate and take it only to look
//! at the file and put theirs in its place, so the frame never waits for more than a read and a
//! rename. Both refuse a file this run holds ([`super::salvage::held`]): the spend of a held
//! run goes to a small side file instead ([`SIDE_FILE`]), which the next start reads
//! ([`take_side`]), the larger spend of the same day winning.
//!
//! A file is replaced only by renaming over it, never by removing it first: a file another
//! program holds open would be removed once it let go, and the next start would find no
//! settings at all. A rename that fails leaves the file as it was; the spend writer tries
//! again, and the next save does the rest.

use super::{salvage, Settings};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Mutex, MutexGuard, PoisonError};

static NEXT_TMP_SEQ: AtomicU64 = AtomicU64::new(1);

/// Every writer of the settings file holds this while it reads the file it is about to replace
/// and while it renames its own over it.
static GATE: Mutex<()> = Mutex::new(());

/// Takes [`GATE`].
pub(super) fn gate() -> MutexGuard<'static, ()> {
    GATE.lock().unwrap_or_else(PoisonError::into_inner)
}

/// The side file beside the settings file that keeps the day's spend while the settings file
/// is held.
pub const SIDE_FILE: &str = "spend.toml";

/// The file the spend writer writes before it replaces the settings file with it.
const ASIDE: &str = "settings.toml.spend";

/// How often the writer starts again when the settings file changed under it.
const TRIES: usize = 3;

/// What the assistant has spent on one day.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Spend {
    /// The local epoch day.
    pub day: u64,
    /// US dollars spent on that day.
    pub usd: f64,
}

impl Spend {
    /// Whether `self`, the newest spend handed over, should replace `kept`: on the same day
    /// only when more was spent, so a spend never goes back and a daily limit holds after a
    /// restart; on another day always, earlier or later, so a day left from a clock once set
    /// forward does not stop every later spend being written.
    #[must_use]
    pub fn replaces(self, kept: Self) -> bool {
        self.day != kept.day || self.usd > kept.usd
    }

    fn of(settings: &Settings) -> Self {
        Self {
            day: settings.assistant.today_day,
            usd: settings.assistant.today_cost_usd,
        }
    }
}

/// How a spend was kept.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kept {
    /// Written into the settings file.
    Written,
    /// The settings file already has as much or more for that day: nothing was written.
    AlreadyThere,
    /// The settings file is held in this run: written to the side file.
    Side,
}

/// Why a spend was not kept.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum NotKept {
    /// The settings file cannot be read as settings: it is left alone, and trying again will
    /// not help (the frame's next whole save carries the spend).
    Unreadable(String),
    /// The disk refused (a file another program has open, say): worth trying again shortly.
    Failed(String),
}

/// Writes `text` to the temporary file for `path`, flushed to the disk. Its path.
pub(super) fn write_temp(path: &Path, text: &str) -> Result<PathBuf, String> {
    use std::io::Write;
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let file_name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("settings.toml");
    let seq = NEXT_TMP_SEQ.fetch_add(1, Ordering::Relaxed);
    let tmp = path.with_file_name(format!(".{file_name}.{}.{seq}.tmp", std::process::id()));
    let mut f = std::fs::OpenOptions::new()
        .write(true)
        .create(true)
        .truncate(true)
        .open(&tmp)
        .map_err(|e| e.to_string())?;
    if let Err(e) = f.write_all(text.as_bytes()).and_then(|()| f.sync_all()) {
        let _ = std::fs::remove_file(&tmp);
        return Err(e.to_string());
    }
    Ok(tmp)
}

/// Puts the temporary file `tmp` in the place of `path` by renaming it over `path` (which
/// replaces it on every platform lumap runs on); `tmp` is gone either way. When the rename
/// fails, `path` is left exactly as it was: it is never removed to make room.
pub(super) fn place(tmp: &Path, path: &Path) -> Result<(), String> {
    place_with(tmp, path, |from, to| std::fs::rename(from, to))
}

/// [`place`] with the rename passed in: tests make it fail, as a file another program holds
/// open does on Windows.
pub(super) fn place_with(
    tmp: &Path,
    path: &Path,
    rename: impl FnOnce(&Path, &Path) -> std::io::Result<()>,
) -> Result<(), String> {
    rename(tmp, path).map_err(|e| {
        let _ = std::fs::remove_file(tmp);
        format!("cannot replace {}: {e}", path.display())
    })
}

/// The bytes at `path`, or `None` when there is no file.
fn read(path: &Path) -> Result<Option<Vec<u8>>, String> {
    match std::fs::read(path) {
        Ok(bytes) => Ok(Some(bytes)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(e.to_string()),
    }
}

/// Settings from a file's bytes, read the way the start reads them ([`salvage::decode`]); a
/// file salvage would have to drop keys from is not merged into.
fn decode(bytes: &[u8]) -> Result<Settings, NotKept> {
    let (text, replaced) = salvage::decode(bytes);
    if replaced {
        return Err(NotKept::Unreadable(
            "the settings file holds bytes that are not text".into(),
        ));
    }
    toml::from_str(&text).map_err(|e| NotKept::Unreadable(e.to_string()))
}

/// Puts `spend` into the settings file at `path`, keeping everything else in it as it is on
/// the disk (`fallback` when there is no file yet). Never writes a held file (the spend goes to
/// the side file) and never a spend lower than the file's for the same day. When the file
/// changed while this wrote its own, it starts again from the new file.
pub fn merge_into(path: &Path, spend: Spend, fallback: &Settings) -> Result<Kept, NotKept> {
    let aside = path.with_file_name(ASIDE);
    for _ in 0..TRIES {
        if salvage::held(path) {
            return write_side(path, spend).map(|()| Kept::Side);
        }
        let before = read(path).map_err(NotKept::Failed)?;
        let mut settings = match &before {
            Some(bytes) => decode(bytes)?,
            None => fallback.clone(),
        };
        if before.is_some() && !spend.replaces(Spend::of(&settings)) {
            return Ok(Kept::AlreadyThere);
        }
        settings.assistant.today_day = spend.day;
        settings.assistant.today_cost_usd = spend.usd;
        let text = toml::to_string_pretty(&settings).map_err(|e| NotKept::Failed(e.to_string()))?;
        let tmp = write_temp(&aside, &text).map_err(NotKept::Failed)?;
        let gate = gate();
        if salvage::held(path) {
            drop(gate);
            let _ = std::fs::remove_file(&tmp);
            return write_side(path, spend).map(|()| Kept::Side);
        }
        if read(path).map_err(NotKept::Failed)? != before {
            drop(gate);
            let _ = std::fs::remove_file(&tmp);
            continue;
        }
        place(&tmp, path).map_err(NotKept::Failed)?;
        drop(gate);
        // The settings file has it now: a side file left from a held run is spent.
        let _ = std::fs::remove_file(side_path(path));
        return Ok(Kept::Written);
    }
    Err(NotKept::Failed(
        "the settings file kept changing while it was being written".into(),
    ))
}

fn side_path(settings_path: &Path) -> PathBuf {
    settings_path.with_file_name(SIDE_FILE)
}

/// The spend kept in the side file beside `settings_path`, if there is one that can be read.
#[must_use]
pub fn read_side(settings_path: &Path) -> Option<Spend> {
    let bytes = std::fs::read(side_path(settings_path)).ok()?;
    let (text, _) = salvage::decode(&bytes);
    toml::from_str::<Spend>(&text)
        .ok()
        .filter(|s| s.usd.is_finite() && s.usd >= 0.0)
}

/// Writes `spend` to the side file beside `settings_path`, unless it already has as much or
/// more for that day ([`Spend::replaces`]).
pub fn write_side(settings_path: &Path, spend: Spend) -> Result<(), NotKept> {
    if read_side(settings_path).is_some_and(|kept| !spend.replaces(kept)) {
        return Ok(());
    }
    let text = toml::to_string(&spend).map_err(|e| NotKept::Failed(e.to_string()))?;
    super::write_whole(&side_path(settings_path), &text).map_err(NotKept::Failed)
}

/// Takes the side file's spend into `settings` at the start of the run after a held one: only
/// a side file whose day is no earlier than the settings' and no later than `today`, and on the
/// settings' own day only when more was spent. A day in the future (a clock that was set
/// forward) is never taken, or today would look like a day nothing was spent on.
pub fn take_side(settings: &mut Settings, settings_path: &Path, today: u64) {
    let kept = Spend::of(settings);
    let usable = |side: &Spend| {
        side.day <= today && (side.day > kept.day || (side.day == kept.day && side.usd > kept.usd))
    };
    if let Some(side) = read_side(settings_path).filter(usable) {
        settings.assistant.today_day = side.day;
        settings.assistant.today_cost_usd = side.usd;
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "settings_spend_tests.rs"]
mod tests;
