//! Writing `phones.json` outside the store's lock.
//!
//! A change to the store is serialised under its lock into a [`Snapshot`] numbered by a
//! sequence the lock also guards, so a later snapshot always has a higher number. The file is
//! then written after the lock is let go, under a second lock ([`Saver`]) that only writers
//! take: a reader of the store (the editor's frame listing the phones, a request checking a
//! token) never waits on the disk. A snapshot older than the one already on disk is dropped, so
//! two saves that race leave the newer.
//!
//! A sequence number, not one writer thread: the write stays on the thread that made the
//! change, so a change is on disk when its call returns (what a restart reads, and what the
//! tests read straight after), and there is no thread to start, feed and stop with the server.

use std::path::{Path, PathBuf};
use std::sync::{Mutex, PoisonError};

/// The store's file as it was at one change, and that change's number.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct Snapshot {
    pub(super) seq: u64,
    pub(super) path: PathBuf,
    pub(super) json: String,
}

/// Writes snapshots in order of their number, never an older over a newer.
#[derive(Debug, Default)]
pub(super) struct Saver {
    /// The number of the snapshot last written, or attempted.
    written: Mutex<u64>,
}

impl Saver {
    /// Writes `snap` unless a newer one has been written already. Returns whether it wrote.
    pub(super) fn save(&self, snap: Option<Snapshot>) -> bool {
        let Some(snap) = snap else {
            return false;
        };
        let mut written = self.written.lock().unwrap_or_else(PoisonError::into_inner);
        if snap.seq <= *written {
            return false;
        }
        *written = snap.seq;
        if let Err(err) = write_whole_restricted(&snap.path, &snap.json) {
            log::warn!("phones: write {}: {err}", snap.path.display());
        }
        true
    }

    /// Holds the writers' lock for as long as the returned guard lives (a test's stand-in for
    /// a slow disk).
    #[cfg(test)]
    pub(super) fn hold(&self) -> std::sync::MutexGuard<'_, u64> {
        self.written.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

/// Writes `text` to `path` whole (a temporary file renamed over it), readable by the owner
/// only.
pub(super) fn write_whole_restricted(path: &Path, text: &str) -> Result<(), String> {
    if let Some(dir) = path.parent() {
        std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    }
    let name = path
        .file_name()
        .and_then(|n| n.to_str())
        .unwrap_or("phones.json");
    let tmp = path.with_file_name(format!(".{name}.{}.tmp", std::process::id()));
    std::fs::write(&tmp, text.as_bytes()).map_err(|e| {
        let _ = std::fs::remove_file(&tmp);
        e.to_string()
    })?;
    crate::platform::restrict_owner_only(&tmp);
    if std::fs::rename(&tmp, path).is_err() {
        let _ = std::fs::remove_file(path);
        std::fs::rename(&tmp, path).map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            e.to_string()
        })?;
    }
    crate::platform::restrict_owner_only(path);
    Ok(())
}
