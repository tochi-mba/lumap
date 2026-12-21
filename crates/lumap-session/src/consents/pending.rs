//! Unticks left beside the book by a lumap that closed while another held the book's lock.
//!
//! An untick is never lost: a window that closes, or leaves show mode, with an untick it could
//! not write into the book waits the full [`super::LOCK_WAIT`] once more and, if the lock is
//! still held, writes a new small file beside the book naming the show's file and what was
//! turned off, with the time it was turned off (`consents.pending-off.<process>.<time>.toml`).
//! A file is written once and never changed, so no lock is needed to write it: whoever puts it
//! in the book reads it whole and removes exactly what it read.
//!
//! Every later write of the book puts those unticks on it first, under the lock, and every read
//! of the book takes them off what it agrees to before anything is opened. An untick is put on
//! a switch only when the book's last tick of that switch is older than the untick, so a file
//! that could not be removed never takes back a tick made after it. An entry whose show's file
//! cannot be found just now stays, in a new file, until it can. A file that cannot be read
//! turns every switch of every show off until it is gone. Only unticks are ever left this way.

use super::{
    read_book, resolved_key, wait_for_lock, write_book, Change, ConsentBook, ShowConsents,
};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// The start of the name of a file of unticks waiting beside the book.
pub const PREFIX: &str = "consents.pending-off.";

/// One untick waiting: the show's file, the switches turned off, and when.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct Waiting {
    /// The show's file, as the window had it; resolved when the untick is put in the book.
    pub path: PathBuf,
    /// The switches turned off.
    pub off: ShowConsents,
    /// When, in milliseconds since 1970.
    pub at: u64,
}

/// What one file says.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct Offs {
    offs: Vec<Waiting>,
}

/// Every file of waiting unticks beside a book.
#[derive(Debug, Default)]
pub struct Found {
    /// Each file read, with what it says.
    files: Vec<(PathBuf, Vec<Waiting>)>,
    /// The files there that could not be read.
    pub broken: Vec<PathBuf>,
}

impl Found {
    /// True when nothing waits and nothing is broken.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.files.is_empty() && self.broken.is_empty()
    }

    /// Each waiting untick whose show's file can be found now, with its key.
    fn resolved(&self) -> impl Iterator<Item = (String, &Waiting)> {
        self.files
            .iter()
            .flat_map(|(_, offs)| offs)
            .filter_map(|w| resolved_key(&w.path).map(|key| (key, w)))
    }

    /// The sentence for the person when a file of waiting unticks cannot be read.
    #[must_use]
    pub fn broken_sentence(&self) -> Option<String> {
        let names: Vec<String> = self
            .broken
            .iter()
            .filter_map(|p| p.file_name())
            .map(|n| n.to_string_lossy().into_owned())
            .collect();
        let folder = self
            .broken
            .first()
            .and_then(|p| p.parent())
            .map(|d| d.display().to_string())
            .unwrap_or_default();
        (!names.is_empty()).then(|| {
            format!(
                "A file of unticks waiting beside this computer's consents book ({} in {folder}) \
                 could not be read, so camera, microphone and internet permissions stay off for \
                 every show until it is removed.",
                names.join(", ")
            )
        })
    }
}

/// Milliseconds since 1970 now.
#[must_use]
pub fn now_ms() -> u64 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| u64::try_from(d.as_millis()).unwrap_or(u64::MAX))
}

/// Every file of waiting unticks in the settings folder `dir`.
#[must_use]
pub fn waiting(dir: &Path) -> Found {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return Found::default();
    };
    read_listed(
        entries
            .flatten()
            .filter(|e| e.file_name().to_string_lossy().starts_with(PREFIX))
            .map(|e| e.path()),
    )
}

/// Reads each listed file of waiting unticks. One gone since it was listed (another lumap put
/// it in the book and removed it) is not broken: it is skipped.
fn read_listed(paths: impl Iterator<Item = PathBuf>) -> Found {
    let mut found = Found::default();
    for path in paths {
        let text = match std::fs::read_to_string(&path) {
            Ok(text) => Ok(text),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => continue,
            Err(e) => Err(e.to_string()),
        };
        let parsed = text.and_then(|text| toml::from_str::<Offs>(&text).map_err(|e| e.to_string()));
        match parsed {
            Ok(offs) => found.files.push((path, offs.offs)),
            Err(e) => {
                log::warn!(
                    "waiting unticks in {} could not be read: {e}",
                    path.display()
                );
                found.broken.push(path);
            }
        }
    }
    found
}

/// How much newer than an untick a tick must be stamped to win over it. The stamps are this
/// computer's wall clock, which can step back (a time sync, a daylight or zone change); five
/// seconds lets a tie, and the clock stepping back a little between a tick and a later untick,
/// go to the untick, so an untick is never lost to the clock, while a tick a person makes after
/// an untick file that could not be removed is still kept (that takes longer than this).
pub const TICK_WINS_BY_MS: u64 = 5_000;

/// Takes off what `book` agrees to each waiting untick whose show's file can be found, for each
/// switch the book did not tick clearly after the untick was made ([`TICK_WINS_BY_MS`]). A show still on the list of those
/// opened before leaves that list, so its file's yes is not taken as agreed over the untick.
pub fn take_off(book: &mut ConsentBook, found: &Found) {
    for (key, w) in found.resolved() {
        book.opened_before.retain(|k| k != &key);
        let ticked = book.ticked.get(&key);
        let older = |switch: &str| {
            ticked
                .and_then(|t| t.get(switch))
                .is_none_or(|at| *at <= w.at.saturating_add(TICK_WINS_BY_MS))
        };
        let off = w.off.only(older);
        if let Some(agreed) = book.shows.get(&key).cloned() {
            book.set(&key, agreed.without(&off));
        }
    }
}

/// A name for a new file of waiting unticks, never used before by this process.
fn new_file(dir: &Path) -> PathBuf {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let n = NEXT.fetch_add(1, Ordering::Relaxed);
    dir.join(format!(
        "{PREFIX}{}.{}-{n}.toml",
        std::process::id(),
        now_ms()
    ))
}

/// Writes `offs` into a new file in `dir`.
fn write_new(dir: &Path, offs: Vec<Waiting>) -> Result<PathBuf, String> {
    let file = new_file(dir);
    let text = toml::to_string(&Offs { offs }).map_err(|e| e.to_string())?;
    write_book(&file, &text)?;
    Ok(file)
}

/// Leaves what `changes` turned off beside the book in the settings folder `dir`, in a new
/// file, for the next write or read of the book to apply. A tick among them is never left.
/// Returns the file written, or `None` when nothing was turned off.
///
/// # Errors
/// The file could not be written.
pub fn leave(dir: &Path, changes: &[Change]) -> Result<Option<PathBuf>, String> {
    let at = now_ms();
    let offs: Vec<Waiting> = changes
        .iter()
        .map(|c| Waiting {
            path: c.path.clone(),
            off: c.before.without(&c.now),
            at,
        })
        .filter(|w| !w.off.is_empty())
        .collect();
    if offs.is_empty() {
        return Ok(None);
    }
    write_new(dir, offs).map(Some)
}

/// Once the book with `found` put on it is written: removes the files read, keeping in a new
/// file each entry whose show's file could not be found. A file that cannot be removed is
/// harmless: its unticks never take back a tick made after them.
pub fn tidy(dir: &Path, found: &Found) {
    let kept: Vec<Waiting> = found
        .files
        .iter()
        .flat_map(|(_, offs)| offs)
        .filter(|w| resolved_key(&w.path).is_none())
        .cloned()
        .collect();
    if !kept.is_empty() {
        if let Err(e) = write_new(dir, kept) {
            log::warn!("waiting unticks for a show not found now not kept apart: {e}");
            return;
        }
    }
    for (file, _) in &found.files {
        if let Err(e) = std::fs::remove_file(file) {
            log::warn!("{} not removed: {e}", file.display());
        }
    }
}

/// Puts the unticks waiting beside the book in the settings folder `dir` on it, under the
/// lock (waiting at most [`super::LOCK_WAIT`]), and removes their files. Called before a show
/// is opened. Nothing happens when none wait; when the lock is not had or the book cannot be
/// read they stay for the next write, and every read takes them off meanwhile.
pub fn settle(dir: &Path) {
    if waiting(dir).files.is_empty() {
        return;
    }
    let Ok(held) = wait_for_lock(&dir.join(super::LOCK_FILE), super::LOCK_WAIT) else {
        log::warn!("waiting unticks not put on the consents book yet: it is held");
        return;
    };
    let found_book = read_book(dir);
    if found_book.hold {
        return;
    }
    let found = waiting(dir);
    let mut book = found_book.book;
    take_off(&mut book, &found);
    let written = toml::to_string(&book)
        .map_err(|e| e.to_string())
        .and_then(|text| write_book(&dir.join(super::FILE_NAME), &text));
    match written {
        Ok(()) => tidy(dir, &found),
        Err(e) => log::warn!("waiting unticks not put on the consents book yet: {e}"),
    }
    drop(held);
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn a_file_gone_between_the_listing_and_the_read_is_not_broken() {
        let dir = crate::folders::sandbox_root().join("consents-pending-gone");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let gone = dir.join(format!("{PREFIX}1.2-0.toml"));
        let found = read_listed(std::iter::once(gone));
        assert!(found.broken.is_empty() && found.is_empty(), "{found:?}");
        assert_eq!(found.broken_sentence(), None);
    }

    #[test]
    fn the_broken_sentence_names_the_folder() {
        let dir = crate::folders::sandbox_root().join("consents-pending-named");
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let junk = dir.join(format!("{PREFIX}junk.toml"));
        std::fs::write(&junk, "offs = [half").unwrap();
        let said = waiting(&dir).broken_sentence().unwrap();
        assert!(said.contains(&dir.display().to_string()), "{said}");
        assert!(said.contains("junk.toml"), "{said}");
    }
}
