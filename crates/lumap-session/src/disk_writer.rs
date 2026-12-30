//! Single ordered background writer thread for autosaves, kept live rig settings, the room
//! ambient file, and the manual-override file.
//!
//! Taking a snapshot on the draw thread and handing it to one FIFO writer thread ensures a slow
//! disk or antivirus scanner never stalls a projector frame, while preserving strict ordering so
//! a delete (`drop_autosave` after a save) never overtakes an earlier write to the same path.
//! On close or drop, the thread finishes every queued write before exiting so the last save is
//! never lost or left half-written.

use crate::autosave;
use crate::state::ambient_room::RoomAmbient;
use crate::state::keep::AmbientKeep;
use lumap_core::params::ParamPatch;
use lumap_core::project::Project;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{mpsc, Arc, Mutex, PoisonError};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

/// Status line shown while closing waits longer than [`CLOSE_SAVING_AFTER`] for the writer.
pub const SAVING_STATUS: &str = "Saving...";

/// Wait threshold before closing shows [`SAVING_STATUS`].
pub const CLOSE_SAVING_AFTER: Duration = Duration::from_millis(500);

/// Status line for a failed safety-copy write, always naming a next step.
#[must_use]
pub fn safety_copy_failed_status(reason: &str) -> String {
    format!("Could not save a safety copy: {reason}. Check the disk has room, then press Ctrl+S.")
}

/// Callback replacing [`autosave::write`].
pub type WriteAutosaveHook = Arc<dyn Fn(&Project, &Path, &str) -> Result<(), String> + Send + Sync>;

/// Callback replacing [`autosave::remove`].
pub type RemoveFileHook = Arc<dyn Fn(&Path) + Send + Sync>;

/// Callback replacing atomic TOML file writes for the room and override files.
pub type WriteFileHook = Arc<dyn Fn(&Path, &str) -> Result<(), String> + Send + Sync>;

/// Optional test/injection callbacks so slow-writer and failure tests drive the real session
/// autosave and close paths without touching global state.
#[derive(Clone, Default)]
pub struct WriteHooks {
    /// Replaces [`autosave::write`] when present.
    pub write_autosave: Option<WriteAutosaveHook>,
    /// Replaces [`autosave::remove`] when present.
    pub remove_file: Option<RemoveFileHook>,
    /// Replaces atomic TOML file writes for the room and override files when present.
    pub write_file: Option<WriteFileHook>,
}

impl std::fmt::Debug for WriteHooks {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("WriteHooks")
            .field("write_autosave", &self.write_autosave.is_some())
            .field("remove_file", &self.remove_file.is_some())
            .field("write_file", &self.write_file.is_some())
            .finish()
    }
}

/// One queued autosave write.
#[derive(Debug)]
pub struct AutosaveJob {
    /// Snapshot ready for disk (already sanitized and private-stripped).
    pub project: Box<Project>,
    /// Target autosave file path.
    pub target: PathBuf,
    /// Writer id marking this editor's safety copies.
    pub writer_id: String,
    /// Open show's path (`None` for an untitled draft).
    pub show_path: Option<PathBuf>,
    /// True when `target` already sits inside lumap's fallback safety-copy folder.
    pub in_fallback: bool,
    /// Optional fallback path to write in lumap's settings folder if `target` fails.
    pub fallback: Option<PathBuf>,
    /// Older fallback/aside files owned by this editor to remove after `target` succeeds.
    pub cleanup: Vec<PathBuf>,
    /// Timestamp when the autosave was queued.
    pub queued_at: Instant,
    /// True when queued from `autosave_now` (ambient/rule edit, may run in show mode).
    pub immediate: bool,
}

/// One queued live rig-settings update (`state/keep.rs`).
#[derive(Debug)]
pub struct KeepJob {
    /// Show file path.
    pub path: PathBuf,
    /// Optional autosave beside `path` to patch alongside the show file.
    pub auto: PathBuf,
    /// Projector settings changed live.
    pub patches: Vec<ParamPatch>,
    /// Ambient scene snapshot when changed live.
    pub ambient: Option<AmbientKeep>,
    /// Automation rules snapshot when changed live.
    pub rules: Option<Vec<lumap_core::rules::Rule>>,
    /// Project snapshot at enqueue time, used to clear `dirty` when file matches memory.
    pub matches_project: Box<Project>,
}

/// One queued room ambient write (`ambient-room.toml`).
#[derive(Debug)]
pub struct RoomJob {
    /// Target room file path.
    pub path: PathBuf,
    /// Captured room ambient scene.
    pub room: Box<RoomAmbient>,
}

/// One queued manual-override write or delete (`ambient-override.toml`).
#[derive(Debug)]
pub struct OverrideJob {
    /// Target override file path.
    pub path: PathBuf,
    /// TOML contents to write, or `None` to remove the file.
    pub contents: Option<String>,
}

/// Ordered work item executed on the single writer thread.
#[derive(Debug)]
pub enum WriteJob {
    /// Write an autosave (and fallback if primary fails), then clean up superseded files.
    Autosave(AutosaveJob),
    /// Remove a file in FIFO order (never overtakes an earlier write).
    RemoveFile(PathBuf),
    /// Remove a file in FIFO order only when its autosave mark matches `expected_mark`.
    RemoveOwned {
        /// Target file path.
        path: PathBuf,
        /// Autosave mark that must match (either this editor's id or an adopted mark).
        expected_mark: Option<String>,
    },
    /// Apply live rig changes into the show file and any autosave beside it.
    Keep(KeepJob),
    /// Write the room ambient file.
    Room(RoomJob),
    /// Write or remove the manual-override file.
    Override(OverrideJob),
    /// FIFO barrier signalling that every prior job has finished.
    Flush(mpsc::Sender<()>),
}

/// Outcome sent back from the writer thread to the editor.
#[derive(Debug)]
pub enum WriteOutcome {
    /// An autosave write succeeded.
    AutosaveOk {
        /// Written autosave file path.
        target: PathBuf,
        /// Open show's path (`None` for an untitled draft).
        show_path: Option<PathBuf>,
        /// True when `target` is inside lumap's fallback folder.
        in_fallback: bool,
        /// Timestamp when the write was queued.
        queued_at: Instant,
        /// True when queued from `autosave_now`.
        immediate: bool,
    },
    /// An autosave write failed.
    AutosaveFailed {
        /// Open show's path (`None` for an untitled draft).
        show_path: Option<PathBuf>,
        /// System error text for the primary target.
        reason: String,
        /// True when a fallback safety copy succeeded in lumap's own folder.
        using_fallback: bool,
        /// Path of the fallback safety copy, if written.
        fallback_path: Option<PathBuf>,
        /// Timestamp when the write was queued.
        queued_at: Instant,
        /// True when queued from `autosave_now`.
        immediate: bool,
    },
    /// A queued `write_kept` update succeeded.
    KeepOk {
        /// Show file path.
        path: PathBuf,
        /// Number of projector settings kept.
        patch_count: usize,
        /// Whether the ambient scene was kept.
        ambient: bool,
        /// Whether the automation rules were kept.
        rules: bool,
        /// Whether the resulting file matches the enqueued project snapshot.
        matches_editor: bool,
    },
    /// A queued `write_kept` update failed.
    KeepFailed {
        /// Show file path.
        path: PathBuf,
        /// Changes restored to `Kept` so nothing is lost.
        patches: Vec<ParamPatch>,
        /// Whether ambient was marked dirty.
        ambient: bool,
        /// Whether rules were marked dirty.
        rules: bool,
        /// Error text.
        reason: String,
    },
    /// A queued room ambient file write failed.
    RoomFailed {
        /// Error text.
        reason: String,
    },
    /// A queued manual-override file write succeeded.
    OverrideOk,
    /// A queued manual-override file write failed.
    OverrideFailed {
        /// Error text.
        reason: String,
    },
}

struct WorkerState {
    tx: Option<mpsc::Sender<WriteJob>>,
    rx_out: mpsc::Receiver<WriteOutcome>,
    handle: Option<JoinHandle<()>>,
    hooks: WriteHooks,
}

/// Lazily spawned handle to one ordered FIFO background writer thread.
pub struct DiskWriter {
    state: Mutex<Option<WorkerState>>,
    pending: Arc<AtomicUsize>,
    hooks: Mutex<WriteHooks>,
}

impl Default for DiskWriter {
    fn default() -> Self {
        Self::new()
    }
}

impl std::fmt::Debug for DiskWriter {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("DiskWriter")
            .field("pending", &self.pending.load(Ordering::SeqCst))
            .finish_non_exhaustive()
    }
}

impl DiskWriter {
    /// Creates an idle writer handle; the OS thread spawns on the first queued job.
    #[must_use]
    pub fn new() -> Self {
        Self {
            state: Mutex::new(None),
            pending: Arc::new(AtomicUsize::new(0)),
            hooks: Mutex::new(WriteHooks::default()),
        }
    }

    /// Replaces the write/remove hooks used by future worker threads (or updates the active one
    /// after flushing). Intended for slow-writer and error tests.
    pub fn set_hooks(&self, hooks: WriteHooks) {
        self.flush();
        let has_autosave = hooks.write_autosave.is_some();
        let has_remove = hooks.remove_file.is_some();
        let has_write = hooks.write_file.is_some();
        *self.hooks.lock().unwrap_or_else(PoisonError::into_inner) = hooks;
        let mut guard = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(worker) = guard.as_mut() {
            if worker.hooks.write_autosave.is_some() != has_autosave
                || worker.hooks.remove_file.is_some() != has_remove
                || worker.hooks.write_file.is_some() != has_write
                || has_autosave
                || has_remove
                || has_write
            {
                worker.tx.take();
                if let Some(h) = worker.handle.take() {
                    let _ = h.join();
                }
                *guard = None;
            }
        }
    }

    /// True while at least one queued job has not finished yet.
    #[must_use]
    pub fn busy(&self) -> bool {
        self.pending.load(Ordering::SeqCst) > 0
    }

    /// Queues a job on the single FIFO writer thread, spawning it on first use.
    pub fn enqueue(&self, job: WriteJob) {
        let mut guard = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let worker = guard.get_or_insert_with(|| {
            let hooks = self
                .hooks
                .lock()
                .unwrap_or_else(PoisonError::into_inner)
                .clone();
            spawn_worker(Arc::clone(&self.pending), hooks)
        });
        if let Some(tx) = &worker.tx {
            self.pending.fetch_add(1, Ordering::SeqCst);
            if tx.send(job).is_err() {
                self.pending.fetch_sub(1, Ordering::SeqCst);
            }
        }
    }

    /// Queues an ordered file removal (never overtakes an earlier write).
    pub fn remove(&self, path: PathBuf) {
        self.enqueue(WriteJob::RemoveFile(path));
    }

    /// Queues an ordered removal that executes only if the file's autosave mark matches
    /// `expected_mark` at the moment the writer thread reaches this job.
    pub fn remove_owned(&self, path: PathBuf, expected_mark: Option<String>) {
        self.enqueue(WriteJob::RemoveOwned {
            path,
            expected_mark,
        });
    }

    /// Drains all completed outcomes currently waiting from the writer thread.
    #[must_use]
    pub fn poll_outcomes(&self) -> Vec<WriteOutcome> {
        let guard = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        let Some(worker) = guard.as_ref() else {
            return Vec::new();
        };
        let mut out = Vec::new();
        while let Ok(item) = worker.rx_out.try_recv() {
            out.push(item);
        }
        out
    }

    /// Blocks until every job queued before this call has finished.
    pub fn flush(&self) {
        let rx = {
            let mut guard = self.state.lock().unwrap_or_else(PoisonError::into_inner);
            let Some(worker) = guard.as_mut() else {
                return;
            };
            let Some(tx) = &worker.tx else {
                return;
            };
            let (done_tx, done_rx) = mpsc::channel();
            self.pending.fetch_add(1, Ordering::SeqCst);
            if tx.send(WriteJob::Flush(done_tx)).is_err() {
                self.pending.fetch_sub(1, Ordering::SeqCst);
                return;
            }
            done_rx
        };
        let _ = rx.recv();
    }
}

impl Drop for DiskWriter {
    fn drop(&mut self) {
        let mut guard = self.state.lock().unwrap_or_else(PoisonError::into_inner);
        if let Some(mut worker) = guard.take() {
            worker.tx.take();
            if let Some(handle) = worker.handle.take() {
                let _ = handle.join();
            }
        }
    }
}

fn spawn_worker(pending: Arc<AtomicUsize>, hooks: WriteHooks) -> WorkerState {
    let (tx, rx) = mpsc::channel::<WriteJob>();
    let (tx_out, rx_out) = mpsc::channel::<WriteOutcome>();
    let worker_hooks = hooks.clone();
    let handle = std::thread::Builder::new()
        .name("lumap-disk-writer".into())
        .spawn(move || {
            let doing = lumap_core::flight::thread("disk writer", "waiting");
            while let Ok(job) = rx.recv() {
                match job {
                    WriteJob::Flush(done) => {
                        pending.fetch_sub(1, Ordering::SeqCst);
                        let _ = done.send(());
                    }
                    other => {
                        run_job(other, &doing, &tx_out, &worker_hooks);
                        pending.fetch_sub(1, Ordering::SeqCst);
                    }
                }
                doing.now("waiting");
            }
        })
        .ok();
    WorkerState {
        tx: handle.is_some().then_some(tx),
        rx_out,
        handle,
        hooks,
    }
}

fn run_job(
    job: WriteJob,
    doing: &lumap_core::flight::Doing,
    tx_out: &mpsc::Sender<WriteOutcome>,
    hooks: &WriteHooks,
) {
    match job {
        WriteJob::Autosave(j) => {
            doing.now("writing autosave");
            let outcome = run_autosave(j, hooks);
            let _ = tx_out.send(outcome);
        }
        WriteJob::RemoveFile(path) => {
            doing.now("removing file");
            run_remove(&path, hooks);
        }
        WriteJob::RemoveOwned {
            path,
            expected_mark,
        } => {
            doing.now("removing file");
            if autosave::written_by(&path) == expected_mark {
                run_remove(&path, hooks);
            }
        }
        WriteJob::Keep(j) => {
            doing.now("writing live settings");
            let outcome = run_keep(j, hooks);
            let _ = tx_out.send(outcome);
        }
        WriteJob::Room(j) => {
            doing.now("writing room file");
            if let Some(err) = run_room(&j, hooks) {
                let _ = tx_out.send(WriteOutcome::RoomFailed { reason: err });
            }
        }
        WriteJob::Override(j) => {
            doing.now("writing override file");
            let outcome = match run_override(j, hooks) {
                Ok(()) => WriteOutcome::OverrideOk,
                Err(reason) => WriteOutcome::OverrideFailed { reason },
            };
            let _ = tx_out.send(outcome);
        }
        WriteJob::Flush(done) => {
            let _ = done.send(());
        }
    }
}

fn run_remove(path: &Path, hooks: &WriteHooks) {
    if let Some(hook) = &hooks.remove_file {
        hook(path);
    } else {
        autosave::remove(path);
    }
}

fn write_autosave_file(
    project: &Project,
    path: &Path,
    writer_id: &str,
    hooks: &WriteHooks,
) -> Result<(), String> {
    if let Some(hook) = &hooks.write_autosave {
        hook(project, path, writer_id)
    } else {
        autosave::write(project, path, writer_id).map_err(|e| e.to_string())
    }
}

fn run_autosave(job: AutosaveJob, hooks: &WriteHooks) -> WriteOutcome {
    match write_autosave_file(&job.project, &job.target, &job.writer_id, hooks) {
        Ok(()) => {
            for old in &job.cleanup {
                run_remove(old, hooks);
            }
            WriteOutcome::AutosaveOk {
                target: job.target,
                show_path: job.show_path,
                in_fallback: job.in_fallback,
                queued_at: job.queued_at,
                immediate: job.immediate,
            }
        }
        Err(reason) => {
            let (using_fallback, fallback_path) = if job.in_fallback {
                (false, None)
            } else if let Some(fb) = job.fallback {
                match write_autosave_file(&job.project, &fb, &job.writer_id, hooks) {
                    Ok(()) => (true, Some(fb)),
                    Err(fb_err) => {
                        log::warn!("fallback autosave also failed: {fb_err}");
                        (false, None)
                    }
                }
            } else {
                (false, None)
            };
            WriteOutcome::AutosaveFailed {
                show_path: job.show_path,
                reason,
                using_fallback,
                fallback_path,
                queued_at: job.queued_at,
                immediate: job.immediate,
            }
        }
    }
}

fn run_keep(job: KeepJob, hooks: &WriteHooks) -> WriteOutcome {
    let put_into = |file: &Path| -> Result<Project, String> {
        let mut show = Project::load(file).map_err(|e| e.to_string())?;
        show.take_private();
        for patch in &job.patches {
            if let Err(e) = show.apply_patch(patch) {
                log::warn!("not kept in the show: {e}");
            }
        }
        if let Some(amb) = &job.ambient {
            amb.apply_to(&mut show);
        }
        if let Some(rules) = &job.rules {
            show.rules.clone_from(rules);
        }
        if let Some(hook) = &hooks.write_autosave {
            let mark = autosave::written_by(file).unwrap_or_default();
            hook(&show, file, &mark)?;
        } else {
            autosave::save_keeping_mark(&show, file).map_err(|e| e.to_string())?;
        }
        Ok(show)
    };
    let written = put_into(&job.path);
    if job.auto.is_file() {
        if let Err(e) = put_into(&job.auto) {
            log::warn!("what was changed live is not in the autosave: {e}");
        }
    }
    match written {
        Ok(show) => WriteOutcome::KeepOk {
            path: job.path,
            patch_count: job.patches.len(),
            ambient: job.ambient.is_some(),
            rules: job.rules.is_some(),
            matches_editor: show == *job.matches_project,
        },
        Err(reason) => WriteOutcome::KeepFailed {
            path: job.path,
            patches: job.patches,
            ambient: job.ambient.is_some(),
            rules: job.rules.is_some(),
            reason,
        },
    }
}

fn run_room(job: &RoomJob, hooks: &WriteHooks) -> Option<String> {
    let result = if let Some(hook) = &hooks.write_file {
        toml::to_string_pretty(&job.room)
            .map_err(|e| e.to_string())
            .and_then(|raw| hook(&job.path, &raw))
    } else {
        job.room.save_to_path(&job.path)
    };
    result.err()
}

fn run_override(job: OverrideJob, hooks: &WriteHooks) -> Result<(), String> {
    if let Some(raw) = job.contents {
        if let Some(hook) = &hooks.write_file {
            hook(&job.path, &raw)
        } else {
            crate::settings::write_whole(&job.path, &raw)
        }
    } else {
        if let Some(hook) = &hooks.remove_file {
            hook(&job.path);
        } else {
            let _ = std::fs::remove_file(&job.path);
        }
        Ok(())
    }
}
