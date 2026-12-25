//! The beat cut's place in the app: finding the show's takes, deleting one, making a cut on its
//! thread and telling the panel how it goes.
//!
//! The recording folders may be on a disk that stopped answering, so they are never read on the
//! frame loop: the takes are listed, and a take is deleted, on one thread at a time
//! ([`BeatCut`]) through a [`takes::Scanner`] seam tests can stand in for, and each frame only
//! asks how it went. A later ask waits for the thread under way and replaces any ask already
//! waiting. When that thread has not answered for [`NOT_ANSWERING_AFTER`] the panel says so; it
//! is left where it is and never joined, and the next ask (*Look for takes again*) starts a
//! fresh thread.

use super::files::clean_name;
use super::montage::Montage;
use super::takes::{self, Listed, Scanner};
use crate::editor::panels::steps::record_cut::{CutAsk, Reading, Removal};
use crate::editor::LumapApp;
use std::path::PathBuf;
use std::sync::Arc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// How long the takes are looked for before the panel says the recording folder is not
/// answering.
pub(crate) const NOT_ANSWERING_AFTER: Duration = Duration::from_secs(5);

/// The beat cut's work off the frame loop: the cut being made, and the one thread that reads
/// the recording folders.
pub(crate) struct BeatCut {
    /// The beat cut being made, if one is.
    pub(crate) montage: Option<Montage>,
    /// Lists the takes, on the scan thread.
    scanner: Scanner,
    /// How long the scan thread may take before the panel says the folder is not answering.
    limit: Duration,
    /// The scan thread under way.
    pending: Option<Pending>,
    /// What was asked while it runs, started once it returns.
    next: Option<Job>,
}

impl Default for BeatCut {
    fn default() -> Self {
        Self::with_scanner(takes::on_disk())
    }
}

impl BeatCut {
    /// The takes listed by `scanner` (a test's stand-in for the disk).
    pub(crate) fn with_scanner(scanner: Scanner) -> Self {
        Self {
            montage: None,
            scanner,
            limit: NOT_ANSWERING_AFTER,
            pending: None,
            next: None,
        }
    }

    /// The same, saying the folder is not answering after `limit` (a test's short wait).
    #[cfg(test)]
    pub(crate) fn with_limit(mut self, limit: Duration) -> Self {
        self.limit = limit;
        self
    }

    /// True while a scan thread is under way (one that stopped answering included).
    #[cfg(test)]
    pub(crate) fn scanning(&self) -> bool {
        self.pending.is_some()
    }
}

/// What the scan thread is asked to do.
enum Job {
    /// List the takes.
    List,
    /// Delete a take, then list the takes.
    Delete(Removal),
}

/// The scan thread under way.
struct Pending {
    thread: JoinHandle<Found>,
    /// When it started.
    since: Instant,
    /// The take it deletes, by name, if it deletes one.
    deleting: Option<String>,
}

/// What the scan thread found.
struct Found {
    /// The take it deleted, by name, and the files removed or why they were not.
    deleted: Option<(String, Result<Vec<PathBuf>, String>)>,
    /// The takes listed after.
    takes: Vec<Listed>,
}

/// The scan thread's work: the delete, if one was asked, then the list.
fn run(job: Job, scanner: &Scanner, folders: &[PathBuf], show: &str) -> Found {
    let deleted = match job {
        Job::List => None,
        Job::Delete(r) => Some((
            r.take.name(),
            takes::delete(&r.take, r.with_cut, &r.busy).map_err(|e| e.to_string()),
        )),
    };
    Found {
        deleted,
        takes: scanner(folders, show),
    }
}

impl LumapApp {
    /// The takes browser's part of a frame: what the panel asked for, how the scan thread and
    /// the cut being made are coming along.
    pub(crate) fn tick_cut(&mut self) {
        let now = Instant::now();
        if let Some(removal) = self.panels.cut.remove.take() {
            self.ask_takes(Job::Delete(removal), now);
        }
        match self.panels.cut.ask.take() {
            Some(CutAsk::Scan) => self.ask_takes(Job::List, now),
            Some(CutAsk::Make) => self.make_cut(),
            Some(CutAsk::Cancel) => {
                if let Some(job) = &self.beat_cut.montage {
                    job.cancel();
                    self.editor.status = "Cancelling the beat cut.".into();
                }
            }
            None => {}
        }
        self.poll_takes(now);
        let Some(job) = &self.beat_cut.montage else {
            return;
        };
        let progress = job.progress();
        let over = job.over();
        self.panels.cut.progress = Some(progress.clone());
        if over {
            self.editor.status = progress.text();
            self.beat_cut.montage = None;
            // The cut is listed with its take now.
            self.ask_takes(Job::List, now);
        }
    }

    /// Asks the scan thread for `job`: started now when none is under way or the one under
    /// way stopped answering (it is left and never joined), else kept for when it returns. A
    /// delete waiting is not replaced by a list, which follows every delete anyway.
    fn ask_takes(&mut self, job: Job, now: Instant) {
        let cut = &mut self.beat_cut;
        let job = match (cut.next.take(), job) {
            (Some(Job::Delete(waiting)), Job::List) => Job::Delete(waiting),
            (_, job) => job,
        };
        if cut
            .pending
            .as_ref()
            .is_some_and(|p| now.duration_since(p.since) < cut.limit)
        {
            cut.next = Some(job);
            return;
        }
        if let Some(name) = cut.pending.take().and_then(|p| p.deleting) {
            self.panels.cut.note = Some(format!(
                "lumap cannot tell whether {name} was deleted: the recording folder stopped \
                 answering."
            ));
        }
        self.start_takes(job, now);
    }

    /// Starts the scan thread on `job`.
    fn start_takes(&mut self, job: Job, now: Instant) {
        let folders = self.record_plan(None).folders;
        let show = clean_name(&self.editor.project.name);
        let scanner = Arc::clone(&self.beat_cut.scanner);
        let deleting = match &job {
            Job::Delete(r) => Some(r.take.name()),
            Job::List => None,
        };
        let thread = std::thread::Builder::new()
            .name("lumap-takes-scan".into())
            .spawn(move || run(job, &scanner, &folders, &show));
        match thread {
            Ok(thread) => {
                self.beat_cut.pending = Some(Pending {
                    thread,
                    since: now,
                    deleting,
                });
                self.panels.cut.looking = Reading::Looking;
            }
            Err(e) => {
                log::warn!("cannot start the thread that lists the takes: {e}");
                self.panels.cut.note = Some(format!(
                    "lumap could not read the recording folders: it could not start a thread \
                     for it ({e})."
                ));
            }
        }
    }

    /// How the scan thread is coming along: once it returns, the delete's note and the takes
    /// it found go to the panel, and what was asked meanwhile starts.
    fn poll_takes(&mut self, now: Instant) {
        let Some(pending) = &self.beat_cut.pending else {
            self.panels.cut.looking = Reading::Idle;
            return;
        };
        if !pending.thread.is_finished() {
            let late = now.duration_since(pending.since) >= self.beat_cut.limit;
            self.panels.cut.looking = if late {
                Reading::NotAnswering
            } else {
                Reading::Looking
            };
            return;
        }
        let Some(pending) = self.beat_cut.pending.take() else {
            return;
        };
        match pending.thread.join() {
            Ok(found) => {
                if let Some((name, result)) = found.deleted {
                    self.panels.cut.note = Some(match result {
                        Ok(files) => {
                            let note = format!("{name} is deleted ({} files).", files.len());
                            self.panels.cut.deleted.extend(files);
                            note
                        }
                        Err(e) => format!("{name} was not deleted: {e}."),
                    });
                }
                self.panels.cut.set_takes(found.takes);
            }
            Err(_) => {
                self.panels.cut.note = Some(
                    "lumap stopped looking for takes: its thread stopped unexpectedly.".into(),
                );
            }
        }
        self.panels.cut.looking = Reading::Idle;
        if let Some(job) = self.beat_cut.next.take() {
            self.start_takes(job, now);
        }
    }

    /// Starts making the planned cut, unless something stands in the way.
    fn make_cut(&mut self) {
        if self.beat_cut.montage.is_some() {
            return;
        }
        if self.on_air() {
            self.editor.status = "The beat cut waits until the show and its recording end.".into();
            return;
        }
        let plan = match self.panels.cut.plan.clone() {
            Some(Ok(plan)) => plan,
            Some(Err(why)) => {
                self.editor.status = why.text().into();
                return;
            }
            None => return,
        };
        match Montage::start(self.record.encoders(), plan) {
            Ok(job) => {
                self.editor.status = "Making the beat cut.".into();
                self.panels.cut.progress = Some(job.progress());
                self.beat_cut.montage = Some(job);
            }
            Err(e) => {
                self.editor.status = format!("lumap could not start the beat cut ({e}).");
            }
        }
    }
}
