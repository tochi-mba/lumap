//! Connects [`crate::disk_writer::DiskWriter`] outcomes back to [`Editor`].

use super::Editor;
use crate::autosave;
use crate::disk_writer::{safety_copy_failed_status, WriteOutcome};
use lumap_core::words::count;
use std::path::Path;
use std::time::Instant;

impl Editor {
    /// True while any queued background write or delete has not finished yet.
    #[must_use]
    pub fn disk_writer_busy(&self) -> bool {
        self.disk_writer.busy()
    }

    /// Drains all finished background write outcomes and updates autosave backoff, dead-folder
    /// marks, notices, and the status line.
    pub fn poll_disk_writer(&mut self, now: Instant) {
        let outcomes = self.disk_writer.poll_outcomes();
        for outcome in outcomes {
            match outcome {
                WriteOutcome::AutosaveOk {
                    target,
                    show_path,
                    in_fallback,
                    queued_at,
                    immediate,
                } => self.on_autosave_ok(
                    target,
                    show_path.as_deref(),
                    in_fallback,
                    queued_at,
                    immediate,
                ),
                WriteOutcome::AutosaveFailed {
                    show_path,
                    reason,
                    using_fallback,
                    fallback_path,
                    queued_at,
                    immediate,
                } => self.on_autosave_failed(
                    show_path.as_deref(),
                    &reason,
                    using_fallback,
                    fallback_path,
                    queued_at,
                    immediate,
                ),
                WriteOutcome::KeepOk {
                    path,
                    patch_count,
                    ambient,
                    rules,
                    matches_editor,
                } => self.on_keep_ok(&path, patch_count, ambient, rules, matches_editor),
                WriteOutcome::KeepFailed {
                    path,
                    patches,
                    ambient,
                    rules,
                    reason,
                } => self.on_keep_failed(&path, patches, ambient, rules, &reason),
                WriteOutcome::RoomFailed { reason } => {
                    log::warn!("ambient room: {reason}");
                    self.status = format!("The room's ambient scene could not be kept: {reason}");
                }
                WriteOutcome::OverrideOk => {
                    self.presence.takeover_save_warned = false;
                }
                WriteOutcome::OverrideFailed { reason } => {
                    if !self.presence.takeover_save_warned {
                        self.presence.takeover_save_warned = true;
                        log::warn!("ambient override save: {reason}");
                    }
                }
            }
        }
        let _ = now;
    }

    /// Flushes any debounced manual-override write, waits for every queued job on the writer
    /// thread to finish, and applies all returned outcomes.
    pub fn flush_disk_writer(&mut self) {
        self.flush_takeover_save();
        self.disk_writer.flush();
        self.poll_disk_writer(Instant::now());
    }

    /// Queues any debounced writes before closing starts waiting on the background writer thread.
    pub fn prepare_close_flush(&mut self) {
        self.flush_takeover_save();
    }

    fn on_autosave_ok(
        &mut self,
        auto: std::path::PathBuf,
        show_path: Option<&Path>,
        in_fallback: bool,
        queued_at: Instant,
        immediate: bool,
    ) {
        // Ignore stale completions for a show that is no longer open.
        if show_path != self.path.as_deref() {
            return;
        }
        if immediate {
            self.autosaved = Some(auto);
            self.autosave.mark_saved(queued_at);
            return;
        }
        if in_fallback {
            let folder_name = auto
                .parent()
                .and_then(Path::file_name)
                .map_or(autosave::FALLBACK_DIR_NAME, |n| {
                    n.to_str().unwrap_or(autosave::FALLBACK_DIR_NAME)
                });
            if self.autosave.mark_recovered(queued_at) {
                log::info!(
                    event = lumap_core::flight::AUTOSAVE_SAVED,
                    draft = false;
                    "autosave recovered in {folder_name}"
                );
            }
            self.status = autosave::safety_copy_autosaved_notice(folder_name);
            self.autosaved = Some(auto);
            self.last_autosaved_project = self.pending_autosave_project.take();
            crate::scan::takes::written(self);
            return;
        }
        if let Some(path) = self.path.as_deref() {
            self.kept.mark_folder_alive(path);
        }
        let recovered = self.autosave.mark_recovered(queued_at);
        if recovered {
            log::info!(
                event = lumap_core::flight::AUTOSAVE_SAVED,
                draft = self.path.is_none();
                "autosave recovered"
            );
            self.status = autosave::SAVED_STATUS.into();
        } else {
            log::info!(
                event = lumap_core::flight::AUTOSAVE_SAVED,
                draft = self.path.is_none();
                "the show was saved by itself"
            );
        }
        if let Some(before) = self.autosaved.replace(auto) {
            let aside = self.path.as_deref().is_some_and(|p| {
                autosave::is_replaced(p, &before) || autosave::is_other(p, &before)
            });
            if aside && self.autosaved.as_ref() != Some(&before) && self.wrote_autosave(&before) {
                self.disk_writer.remove(before);
            }
        }
        self.last_autosaved_project = self.pending_autosave_project.take();
        crate::scan::takes::written(self);
    }

    fn on_autosave_failed(
        &mut self,
        show_path: Option<&Path>,
        reason: &str,
        using_fallback: bool,
        fallback_path: Option<std::path::PathBuf>,
        queued_at: Instant,
        immediate: bool,
    ) {
        if show_path != self.path.as_deref() {
            return;
        }
        self.last_autosaved_project = None;
        self.pending_autosave_project = None;
        if immediate {
            self.status = safety_copy_failed_status(reason);
            return;
        }
        if let Some(path) = show_path {
            self.kept.mark_folder_dead(path);
        }
        self.autosaved.clone_from(&fallback_path);
        let notice = if using_fallback {
            autosave::FALLBACK_NOTICE
        } else {
            autosave::BOTH_FAILED_NOTICE
        };
        match self
            .autosave
            .record_failure(queued_at, notice.into(), using_fallback, fallback_path)
        {
            autosave::FailureEvent::Started => {
                log::warn!(
                    event = lumap_core::flight::AUTOSAVE_FAILED,
                    why = reason,
                    fallback = using_fallback;
                    "autosave failed, backing off: {reason}"
                );
                self.problem(notice);
            }
            autosave::FailureEvent::ReachedMax => {
                log::warn!(
                    event = lumap_core::flight::AUTOSAVE_FAILED,
                    wait_secs = autosave::MAX_BACKOFF.as_secs();
                    "autosave wait reached maximum (5 min): {reason}"
                );
            }
            autosave::FailureEvent::Waiting => {}
        }
        self.status = safety_copy_failed_status(reason);
    }

    fn on_keep_ok(
        &mut self,
        path: &Path,
        patch_count: usize,
        ambient: bool,
        rules: bool,
        matches_editor: bool,
    ) {
        self.kept.mark_folder_alive(path);
        log::info!(
            "kept {settings}{}{} changed live in {}",
            if ambient {
                " and the ambient scene"
            } else {
                ""
            },
            if rules { " and the rules" } else { "" },
            path.display(),
            settings = count(patch_count, "projector setting")
        );
        if matches_editor && self.path.as_deref() == Some(path) {
            self.dirty = false;
            self.drop_autosave();
        }
    }

    fn on_keep_failed(
        &mut self,
        path: &Path,
        patches: Vec<lumap_core::params::ParamPatch>,
        ambient: bool,
        rules: bool,
        reason: &str,
    ) {
        self.kept.mark_folder_dead(path);
        if self.path.as_deref() == Some(path) {
            self.kept.restore_failed(patches, ambient, rules);
            self.stash_left_show(None);
        }
        self.status = format!("what was changed live was not saved: {reason}");
        log::warn!("{}", self.status);
    }
}
