//! Writing `phones.json` outside the store's lock.
//!
//! A change to the store is serialised under its lock into a [`Snapshot`] numbered by a
//! sequence the lock also guards, so a later snapshot always has a higher number. The file is
//! then written after the lock is let go, under a second lock (the writers' lock) that only
//! writers take: a reader of the store (the editor's frame listing the phones, a request
//! checking a token) never waits on the disk. A snapshot older than the one already on disk is
//! dropped, so two saves that race leave the newer.
//!
//! Two ways to write. [`Saver::save`] writes on the calling thread, so a change made by a
//! request is on disk when its call returns (what a restart reads, and what the tests read
//! straight after). [`Saver::save_soon`] hands the snapshot to a writer thread of the store's
//! own and returns at once: the owner's buttons at the computer use it, so the editor's frame
//! never waits on the disk or on the writers' lock. Only the newest handed-over snapshot is
//! kept (it holds every change before it), the same sequence rule decides whether it is
//! written, [`Saver::finish`] waits a bounded time for it (closing lumap), and a write that
//! fails is kept for [`Saver::take_trouble`] to say.

use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, PoisonError};
use std::time::{Duration, Instant};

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
    shared: Arc<Shared>,
}

#[derive(Debug, Default)]
struct Shared {
    /// The writers' lock: the number of the snapshot last written, or attempted.
    written: Mutex<u64>,
    /// What the writer thread has still to do.
    queue: Mutex<Queue>,
    /// Wakes the writer thread for a new snapshot, and [`Saver::finish`] when it is done.
    changed: Condvar,
}

#[derive(Debug, Default)]
struct Queue {
    /// The newest snapshot handed over and not yet taken by the writer thread.
    next: Option<Snapshot>,
    /// True while the writer thread writes one.
    busy: bool,
    /// True once the writer thread runs.
    started: bool,
    /// True when the store has gone: the thread writes what is left and stops.
    stop: bool,
    /// What went wrong at the last failed write, until it is said.
    trouble: Option<String>,
}

impl Saver {
    /// Writes `snap` on this thread unless a newer one has been written already. Returns
    /// whether it wrote.
    pub(super) fn save(&self, snap: Option<Snapshot>) -> bool {
        self.shared.write(snap)
    }

    /// Hands `snap` to the writer thread and returns without waiting for the disk or the
    /// writers' lock. A newer snapshot not yet written replaces an older one.
    pub(super) fn save_soon(&self, snap: Option<Snapshot>) {
        let Some(snap) = snap else {
            return;
        };
        let mut q = self.shared.lock_queue();
        if q.next.as_ref().is_none_or(|old| old.seq < snap.seq) {
            q.next = Some(snap);
        }
        if !q.started {
            let shared = Arc::clone(&self.shared);
            let spawned = std::thread::Builder::new()
                .name("lumap-phones-save".into())
                .spawn(move || shared.run());
            if spawned.is_err() {
                // No thread to be had: written here, as before, rather than not at all.
                let snap = q.next.take();
                drop(q);
                self.shared.write(snap);
                return;
            }
            q.started = true;
        }
        drop(q);
        self.shared.changed.notify_all();
    }

    /// Waits up to `timeout` for every snapshot handed to the writer thread to be written.
    /// Returns whether it was.
    pub(super) fn finish(&self, timeout: Duration) -> bool {
        let end = Instant::now() + timeout;
        let mut q = self.shared.lock_queue();
        while q.next.is_some() || q.busy {
            let left = end.saturating_duration_since(Instant::now());
            if left.is_zero() {
                return false;
            }
            q = match self.shared.changed.wait_timeout(q, left) {
                Ok((g, _)) => g,
                Err(p) => p.into_inner().0,
            };
        }
        true
    }

    /// What went wrong at the last failed write since this was last asked, if anything.
    pub(super) fn take_trouble(&self) -> Option<String> {
        self.shared.lock_queue().trouble.take()
    }

    /// Holds the writers' lock for as long as the returned guard lives (a test's stand-in for
    /// a slow disk).
    #[cfg(test)]
    pub(super) fn hold(&self) -> MutexGuard<'_, u64> {
        self.shared
            .written
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
    }
}

impl Drop for Saver {
    fn drop(&mut self) {
        self.shared.lock_queue().stop = true;
        self.shared.changed.notify_all();
    }
}

impl Shared {
    fn lock_queue(&self) -> MutexGuard<'_, Queue> {
        self.queue.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// Writes `snap` unless a newer one has been written already; a failure is logged and
    /// kept to be said. Returns whether it wrote.
    fn write(&self, snap: Option<Snapshot>) -> bool {
        let Some(snap) = snap else {
            return false;
        };
        let mut written = self.written.lock().unwrap_or_else(PoisonError::into_inner);
        if snap.seq <= *written {
            return false;
        }
        *written = snap.seq;
        let result = write_whole_restricted(&snap.path, &snap.json);
        drop(written);
        if let Err(err) = result {
            log::warn!("phones: write {}: {err}", snap.path.display());
            self.lock_queue().trouble = Some(format!(
                "lumap could not save its list of phones to {}: {err}. A phone added, \
                 renamed or removed may be as it was before when lumap starts again.",
                snap.path.display()
            ));
        }
        true
    }

    /// The writer thread: writes each snapshot handed over, until the store has gone and
    /// nothing is left.
    fn run(&self) {
        loop {
            let mut q = self.lock_queue();
            while q.next.is_none() && !q.stop {
                q = self.changed.wait(q).unwrap_or_else(PoisonError::into_inner);
            }
            let Some(snap) = q.next.take() else {
                return;
            };
            q.busy = true;
            drop(q);
            self.write(Some(snap));
            self.lock_queue().busy = false;
            self.changed.notify_all();
        }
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
    // Owner-only from the moment it exists, before the phones' keys are in it.
    crate::platform::create_owner_only(&tmp)
        .and_then(|mut f| {
            use std::io::Write;
            f.write_all(text.as_bytes())
        })
        .map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            e.to_string()
        })?;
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
