//! What a repair leaves behind: its scan follows Undo and Redo of its one step, and the scan
//! folder is written only when the show file on disk goes with it.
//!
//! Each repair's step is tagged in the history ([`lumap_core::undo::History::tagged`]), so
//! the scan in place is decided by where that step is, not by comparing surfaces: undo it, and
//! the scan it replaced (the very one, not one made again) comes back; undo an older edit after
//! it and nothing more changes; redo it and the carried scan is back. A scan and surfaces that
//! disagreed would make the next check move the surfaces twice.
//!
//! The folder is written when the show has no unsaved edits (it was saved with the repair, or
//! after it), or when it has no file at all (its scans wait in a folder of their own that goes
//! with it when it is first saved). Otherwise the write waits for the next save, so that
//! closing without saving leaves the folder and the show file as they were together. One
//! writer a folder, the newest request winning: two writes never mix their files.

use super::super::scan::ScanData;
use super::super::LumapApp;
use lumap_core::project::Project;
use lumap_core::undo::{History, Tagged};
use lumap_vision::Rgba;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};

/// One repair: the scan it carried, with its colour photo, and its step in the history.
struct Repair {
    step: u64,
    scan: Arc<ScanData>,
    photo: Rgba,
}

/// One projector's repairs, followed through the history.
pub(crate) struct Kept {
    projector: String,
    /// The scan before the oldest repair still followed, with its colour photo.
    base: (Arc<ScanData>, Rgba),
    /// Repairs, oldest first.
    repairs: Vec<Repair>,
    /// The scan in its folder now: the one the show file on disk goes with.
    written: Arc<ScanData>,
}

impl Kept {
    /// Where `scan` is among the scans followed: `0` the base, `k` the `k`th repair.
    fn place(&self, scan: &Arc<ScanData>) -> Option<usize> {
        if Arc::ptr_eq(&self.base.0, scan) {
            return Some(0);
        }
        self.repairs
            .iter()
            .position(|r| Arc::ptr_eq(&r.scan, scan))
            .map(|i| i + 1)
    }

    /// Forgets the repairs that can never come back, and makes the base of those that can
    /// never be undone.
    fn tidy(&mut self, history: &History<Project>) {
        // Undone and then dropped by a newer edit: it, and every later one, never come back.
        if let Some(gone) = self.repairs.iter().position(|r| {
            matches!(
                history.tagged(r.step),
                Tagged::Forgotten { done: false } | Tagged::Unknown
            )
        }) {
            self.repairs.truncate(gone);
        }
        // Fallen off the oldest end of the history: done for good.
        while self
            .repairs
            .first()
            .is_some_and(|r| history.tagged(r.step) == (Tagged::Forgotten { done: true }))
        {
            let r = self.repairs.remove(0);
            self.base = (r.scan, r.photo);
        }
    }

    /// The scan the history says is in place: the newest repair whose step is done, else the
    /// base. Its place and the scan.
    fn wanted(&self, history: &History<Project>) -> (usize, Arc<ScanData>) {
        self.repairs
            .iter()
            .enumerate()
            .rev()
            .find(|(_, r)| history.tagged(r.step) == Tagged::Done)
            .map_or_else(
                || (0, Arc::clone(&self.base.0)),
                |(i, r)| (i + 1, Arc::clone(&r.scan)),
            )
    }

    /// The colour photo of the scan at `place`.
    fn photo(&self, place: usize) -> &Rgba {
        place
            .checked_sub(1)
            .and_then(|i| self.repairs.get(i))
            .map_or(&self.base.1, |r| &r.photo)
    }
}

impl LumapApp {
    /// Takes in a repair of `projector`: `old` is the scan it worked from (in place until
    /// now), `carried` the scan it put in place, and `step` its tagged undo step (`None` when
    /// it changed nothing in the show: a camera move with no anchored surface, which nothing
    /// can undo).
    pub(super) fn keep_repair(
        &mut self,
        projector: &str,
        old: (Arc<ScanData>, Rgba),
        carried: (Arc<ScanData>, Rgba),
        step: Option<u64>,
    ) {
        let kept = &mut self.live.put_back.kept;
        let at = kept.iter().position(|k| k.projector == projector);
        let i = match at {
            Some(i) if kept[i].place(&old.0).is_some() => i,
            _ => {
                if let Some(i) = at {
                    kept.remove(i);
                }
                kept.push(Kept {
                    projector: projector.to_string(),
                    written: Arc::clone(&old.0),
                    base: old,
                    repairs: Vec::new(),
                });
                kept.len() - 1
            }
        };
        let k = &mut kept[i];
        if let Some(step) = step {
            // A redo of an older repair is gone with the new step.
            k.repairs
                .retain(|r| self.editor.history.tagged(r.step) == Tagged::Done);
            k.repairs.push(Repair {
                step,
                scan: carried.0,
                photo: carried.1,
            });
        } else {
            // Nothing to undo: the carried scan is the one the show goes with from now on.
            k.repairs.clear();
            k.base = carried;
        }
    }

    /// Keeps every repair's scan in step with Undo and Redo of its step, and writes it to its
    /// folder when the show file on disk goes with it. Call it every frame.
    pub(super) fn keep_repairs(&mut self) {
        let mut kept = std::mem::take(&mut self.live.put_back.kept);
        kept.retain_mut(|k| {
            // As it was put in: turned with the camera's picture since, it is still that scan.
            let Some(now) = self.editor.scans.as_taken(&k.projector) else {
                return false;
            };
            // Scanned again, or re-aligned another way: what was followed is history.
            let Some(at) = k.place(&now) else {
                return false;
            };
            k.tidy(&self.editor.history);
            let (place, want) = k.wanted(&self.editor.history);
            let moved = !Arc::ptr_eq(&now, &want);
            if moved {
                self.editor.scans.put_shared(Arc::clone(&want));
            }
            if !Arc::ptr_eq(&k.written, &want) {
                if self.editor.path.is_none() || !self.editor.dirty {
                    let photo = k.photo(place).clone();
                    self.live.put_back.writer.write(Arc::clone(&want), photo);
                    k.written = Arc::clone(&want);
                } else if moved {
                    let how = if place < at { "Undo" } else { "Redo" };
                    self.editor.status =
                        format!("{}'s scan followed {how}. Save to keep it.", k.projector);
                }
            }
            !(k.repairs.is_empty() && Arc::ptr_eq(&k.written, &want))
        });
        self.live.put_back.kept = kept;
    }
}

/// One folder being written: the newest write waiting for the thread writing it.
#[derive(Default)]
struct Folder {
    next: Option<(Arc<ScanData>, Rgba)>,
}

/// Writes scans to their folders on threads of their own (PNG writing takes a while at 1080p),
/// one thread a folder at a time: a write asked for while another is under way waits for it,
/// and only the newest waiting one is written.
#[derive(Default, Clone)]
pub(crate) struct ScanWriter {
    /// The folders being written, each with what waits to be written next.
    folders: Arc<Mutex<HashMap<PathBuf, Folder>>>,
}

fn lock<T>(m: &Mutex<T>) -> MutexGuard<'_, T> {
    m.lock().unwrap_or_else(PoisonError::into_inner)
}

impl ScanWriter {
    /// Writes `scan` with its colour `photo` into its folder, after any write of that folder
    /// under way. Never waits. A scan with no folder (or one gone) is kept in memory only.
    pub(crate) fn write(&self, scan: Arc<ScanData>, photo: Rgba) {
        if scan.folder.as_os_str().is_empty() || !scan.folder.exists() {
            return;
        }
        let folder = scan.folder.clone();
        let mut folders = lock(&self.folders);
        let busy = folders.contains_key(&folder);
        folders.entry(folder.clone()).or_default().next = Some((scan, photo));
        drop(folders);
        if busy {
            // The thread writing it takes this one next.
            return;
        }
        let shared = Arc::clone(&self.folders);
        let folder_for_thread = folder.clone();
        let spawned = std::thread::Builder::new()
            .name("lumap-scan-writer".into())
            .spawn(move || {
                struct FolderGuard {
                    shared: Arc<Mutex<HashMap<PathBuf, Folder>>>,
                    folder: PathBuf,
                }
                impl Drop for FolderGuard {
                    fn drop(&mut self) {
                        lock(&self.shared).remove(&self.folder);
                    }
                }
                let _guard = FolderGuard {
                    shared: Arc::clone(&shared),
                    folder: folder_for_thread,
                };
                loop {
                    let mut folders = lock(&shared);
                    let Some(job) = folders.get_mut(&_guard.folder).and_then(|f| f.next.take())
                    else {
                        return;
                    };
                    drop(folders);
                    if let Err(e) = job.0.save(&job.1) {
                        log::warn!("put it back: the scan was not saved: {e}");
                    }
                }
            });
        if let Err(e) = spawned {
            lock(&self.folders).remove(&folder);
            log::warn!("put it back: could not start scan writer thread: {e}");
        }
    }

    /// True while nothing is being written or waits to be.
    #[cfg(test)]
    pub(crate) fn idle(&self) -> bool {
        lock(&self.folders).is_empty()
    }
}
