//! Unticks left beside the book by a lumap that closed while another held the book's lock.
//!
//! An untick is never lost: a window that closes, or leaves show mode, with an untick it could
//! not write into the book waits the full [`super::LOCK_WAIT`] once more and, if the lock is
//! still held, writes a small file of its own beside the book naming what was turned off
//! (`consents.pending-off.<process>.toml`). Every later write of the book puts those unticks on
//! it first, under the lock, and then removes the files; every read of the book takes them off
//! what it agrees to before anything is opened. Only unticks are ever left this way: a file
//! here can turn a switch off, never on.

use super::{read_book, wait_for_lock, write_book, Change, ConsentBook, ShowConsents};
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::path::{Path, PathBuf};

/// The start of the name of a file of unticks waiting beside the book.
pub const PREFIX: &str = "consents.pending-off.";

/// What one file of waiting unticks says: for each show, by [`super::show_key`], the switches
/// that were turned off.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
struct Offs {
    shows: BTreeMap<String, ShowConsents>,
}

/// Every file of waiting unticks in the settings folder `dir`, and all they turn off together.
/// A file that cannot be read is left where it is and turns nothing off.
pub(super) fn waiting(dir: &Path) -> (Vec<PathBuf>, BTreeMap<String, ShowConsents>) {
    let mut files = Vec::new();
    let mut offs: BTreeMap<String, ShowConsents> = BTreeMap::new();
    let Ok(entries) = std::fs::read_dir(dir) else {
        return (files, offs);
    };
    for entry in entries.flatten() {
        let name = entry.file_name().to_string_lossy().into_owned();
        let path = entry.path();
        let toml = path
            .extension()
            .is_some_and(|ext| ext.eq_ignore_ascii_case("toml"));
        if !name.starts_with(PREFIX) || !toml {
            continue;
        }
        let Ok(text) = std::fs::read_to_string(&path) else {
            continue;
        };
        let Ok(these) = toml::from_str::<Offs>(&text) else {
            log::warn!("waiting unticks in {} could not be read", path.display());
            continue;
        };
        for (key, off) in these.shows {
            let all = offs.entry(key).or_default();
            *all = all.and(&off);
        }
        files.push(path);
    }
    (files, offs)
}

/// Takes `offs` off what `book` agrees to. A show still on the list of those opened before
/// leaves that list, so its file's yes is not taken as agreed over the untick.
pub(super) fn take_off(book: &mut ConsentBook, offs: &BTreeMap<String, ShowConsents>) {
    for (key, off) in offs {
        book.opened_before.retain(|k| k != key);
        if let Some(agreed) = book.shows.get(key).cloned() {
            book.set(key, agreed.without(off));
        }
    }
}

/// What `changes` turned off, show by show (what each turned on is left out).
fn offs_of(changes: &[Change]) -> Offs {
    let mut offs = Offs::default();
    for change in changes {
        let off = change.before.without(&change.now);
        if off.is_empty() {
            continue;
        }
        let key = super::show_key(&change.path);
        let all = offs.shows.entry(key).or_default();
        *all = all.and(&off);
    }
    offs
}

/// Leaves what `changes` turned off beside the book in the settings folder `dir`, in this
/// process's own file, for the next write or read of the book to apply. A tick among them is
/// never left. Returns the file written, or `None` when nothing was turned off.
///
/// # Errors
/// The file could not be written.
pub fn leave(dir: &Path, changes: &[Change]) -> Result<Option<PathBuf>, String> {
    let offs = offs_of(changes);
    if offs.shows.is_empty() {
        return Ok(None);
    }
    let file = dir.join(format!("{PREFIX}{}.toml", std::process::id()));
    // A file this process left before is added to, never replaced.
    let mut all = std::fs::read_to_string(&file)
        .ok()
        .and_then(|text| toml::from_str::<Offs>(&text).ok())
        .unwrap_or_default();
    for (key, off) in offs.shows {
        let these = all.shows.entry(key).or_default();
        *these = these.and(&off);
    }
    let text = toml::to_string(&all).map_err(|e| e.to_string())?;
    write_book(&file, &text)?;
    Ok(Some(file))
}

/// Puts the unticks waiting beside the book in the settings folder `dir` on it, under the
/// lock (waiting at most [`super::LOCK_WAIT`]), and removes their files. Called before a show
/// is opened. Nothing happens when none wait; when the lock is not had or the book cannot be
/// read they stay for the next write, and every read takes them off meanwhile.
pub fn settle(dir: &Path) {
    if waiting(dir).0.is_empty() {
        return;
    }
    let Ok(held) = wait_for_lock(&dir.join(super::LOCK_FILE), super::LOCK_WAIT) else {
        log::warn!("waiting unticks not put on the consents book yet: it is held");
        return;
    };
    let found = read_book(dir);
    if found.hold {
        return;
    }
    let (files, offs) = waiting(dir);
    let mut book = found.book;
    take_off(&mut book, &offs);
    let written = toml::to_string(&book)
        .map_err(|e| e.to_string())
        .and_then(|text| write_book(&dir.join(super::FILE_NAME), &text));
    drop(held);
    match written {
        Ok(()) => remove(&files),
        Err(e) => log::warn!("waiting unticks not put on the consents book yet: {e}"),
    }
}

/// Removes the files of unticks now in the book.
pub(super) fn remove(files: &[PathBuf]) {
    for file in files {
        if let Err(e) = std::fs::remove_file(file) {
            log::warn!("{} not removed: {e}", file.display());
        }
    }
}
