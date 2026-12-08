//! What the panels asked for, carried out: they cannot borrow the app themselves, so they
//! fill [`panels::Actions`] and the app runs it after the frame's UI.

use super::{apply_ffmpeg_path, panels, LumapApp, Pending};
use eframe::egui;
use std::time::Instant;

impl LumapApp {
    /// The actions that change lumap's own preferences: updates and the start page.
    fn run_preference_actions(&mut self, actions: &panels::Actions) {
        if let Some(mode) = actions.update_mode {
            self.settings.update.mode = mode;
            self.settings.save();
        }
        if let Some(request) = actions.update {
            if request == crate::update::Request::Install {
                self.request(Pending::InstallUpdate);
            } else {
                if let Some(message) = self.updater.request(
                    &mut self.settings.update,
                    request,
                    crate::update::now_unix(),
                ) {
                    self.editor.status = message;
                }
                self.settings.save();
            }
        }
        if let Some(show) = actions.start_page {
            self.settings.skip_welcome = !show;
            self.settings.save();
        }
    }

    /// The camera actions the panels asked for.
    fn run_camera_actions(&mut self, actions: &panels::Actions) {
        let now = Instant::now();
        self.run_scan_action(actions, now);
        if actions.scan_cancel {
            self.cancel_scan();
        }
        if actions.scan_retry || actions.scan_accept {
            if let Some(s) = &mut self.scan {
                if actions.scan_retry {
                    s.retry();
                } else {
                    s.accept();
                }
            }
            self.live.outcome = None;
        }
        if actions.scan_close {
            self.close_scan();
        }
        if actions.measured_blends {
            let n = self.use_measured_blends();
            self.editor.status = format!("Measured blends on {n} edge(s).");
        }
        if actions.review_found {
            self.review_found();
        }
    }

    /// Runs the actions the panels asked for (they cannot borrow the app themselves).
    pub(super) fn run_actions(&mut self, actions: panels::Actions, ctx: &egui::Context) {
        let _ = ctx;
        self.run_preference_actions(&actions);
        self.run_camera_actions(&actions);
        if actions.save {
            self.save();
        }
        if actions.save_as {
            self.save_as();
        }
        if actions.open {
            self.open_dialog();
        }
        if actions.new {
            self.request(Pending::New);
        }
        if let Some(path) = actions.open_path {
            self.request(Pending::Open(path));
        }
        if actions.add_media {
            self.add_media_dialog();
        }
        if actions.add_folder {
            if let Some(dir) = self.panels.dialogs.pick_folder() {
                self.editor.add_files(&[dir]);
            }
        }
        if actions.add_songs {
            let songs = self.panels.dialogs.pick_songs();
            self.editor.add_songs(&songs);
        }
        if let Some(path) = actions.ffmpeg_path {
            if path != self.settings.ffmpeg_path {
                self.settings.ffmpeg_path.clone_from(&path);
                self.settings.save();
                apply_ffmpeg_path(&path);
                self.refresh_ffmpeg();
                self.editor.reload_sources();
            }
        }
        if let Some(port) = actions.midi_port {
            let r = self
                .editor
                .set_midi_port((!port.is_empty()).then_some(port.as_str()));
            if let Err(e) = r {
                self.panels.error = Some(e);
            } else {
                self.panels.error = None;
                self.settings.midi_port = port;
                self.settings.save();
            }
        }
        if let Some(target) = actions.feedback {
            match self.editor.set_feedback(&target) {
                Ok(()) => {
                    self.panels.error = None;
                    self.settings.osc_feedback = target;
                    self.settings.save();
                }
                Err(e) => self.panels.error = Some(e),
            }
        }
        if let Some(port) = actions.osc_port {
            self.editor.set_osc_port(port);
            if port == 0 || self.editor.osc.is_some() {
                self.settings.osc_port = port;
                self.settings.save();
            }
        }
        if let Some(port) = actions.remote_port {
            match self.editor.set_remote_port(port) {
                Ok(()) => {
                    self.panels.error = None;
                    self.settings.remote_port = port;
                    self.settings.save();
                }
                Err(e) => self.panels.error = Some(e),
            }
        }
        if let Some(name) = actions.look {
            if let Some(look) = lumap_core::looks::find(&name) {
                panels::looks::apply_look_everywhere(&mut self.editor, look);
            }
            self.panels.home = false;
            self.panels.step = panels::shell::Step::Content;
        }
        if actions.create_outputs {
            self.editor
                .create_outputs_for_monitors(&self.monitors, true);
            self.panels.home = false;
            self.panels.step = panels::shell::Step::Setup;
        }
        if actions.leave_home {
            self.panels.home = false;
            self.go_to_first_open_step();
        }
        if let Some(choice) = actions.resolve_pending {
            match choice {
                panels::PendingChoice::Save => {
                    self.save();
                    // Cancelled Save As or a failed write must never drop the pending work.
                    if !self.editor.dirty {
                        if let Some(action) = self.editor.resolve_pending(true) {
                            self.perform(action);
                        }
                    }
                }
                panels::PendingChoice::Discard => {
                    if let Some(action) = self.editor.resolve_pending(true) {
                        self.perform(action);
                    }
                }
                panels::PendingChoice::Cancel => {
                    self.editor.resolve_pending(false);
                }
            }
        }
    }
}
