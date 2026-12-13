//! Per-frame tick, rendering, window sync, and modal/dialog action dispatch.

use super::{apply_ffmpeg_path, canvas, outputs, pace, panels, stage, Editor, LumapApp, Pending};
use eframe::egui;
use lumap_core::project::Project;
use std::path::PathBuf;
use std::time::{Duration, Instant};

impl LumapApp {
    /// Advances the clock, the sources and every controller. Returns the show clock.
    fn tick(&mut self, ctx: &egui::Context, now: Instant) -> f64 {
        self.editor
            .sources
            .set_time(now.duration_since(self.started).as_secs_f64());
        self.editor.sources.sync(&self.editor.project);
        self.sync_ambient_room_light(now);
        let _library = self.panels.step == panels::shell::Step::Content && !self.editor.show_mode;
        if !self.scan_running() {
            self.editor.poll_sources(false);
        }
        let sources = &self.editor.project.sources;
        self.panels
            .thumbs
            .retain(|id| sources.iter().any(|s| s.id == id));
        if self
            .power_checked_at
            .is_none_or(|at| now.saturating_duration_since(at) >= Duration::from_secs(2))
        {
            self.power_checked_at = Some(now);
            self.last_power_reading = if self.settings.power.mode == crate::settings::PowerMode::Off
            {
                lumap_sources::live_input::device_status::Reading::unknown()
            } else {
                lumap_sources::live_input::device_status::latest_power_reading()
            };
        }
        self.editor.power = crate::settings::evaluate_power(
            &self.settings.power,
            &self.last_power_reading,
            Some(&self.editor.game.gamepad_state),
        );
        let clock = self.editor.sources.time();
        if self.editor.poll_osc() > 0 {
            ctx.request_repaint();
        }
        self.editor.poll_midi(clock);
        self.editor.poll_companion_mic(&mut self.live.companion_mic);
        let live_ro = !self.editor.wall_can_be_borrowed();
        let next_asst = Some(
            self.live
                .assistant
                .phone_snapshot(&self.settings.assistant, live_ro),
        );
        if self.editor.remote_assistant != next_asst {
            self.editor.remote_assistant = next_asst;
            self.editor.remote_dirty = true;
        }
        self.editor.poll_remote(clock);
        for cmd in std::mem::take(&mut self.editor.pending_phone_assistant) {
            match cmd {
                lumap_control::web::RemoteCommand::AssistantAsk(prompt) => {
                    self.live
                        .assistant
                        .start_run(&self.editor, &self.settings.assistant, prompt);
                }
                lumap_control::web::RemoteCommand::AssistantApprove { id, allow } => {
                    if let Some(pending) = &self.live.assistant.pending_approval {
                        if pending.id == id {
                            if allow && pending.uses_photo && !self.settings.assistant.allow_photos
                            {
                                self.live.assistant.decide_approval(false, live_ro);
                                self.editor.status = "Blocked photo approval from phone: enable 'Allow sending room photos' on desktop.".into();
                            } else {
                                self.live.assistant.decide_approval(allow, live_ro);
                            }
                        }
                    }
                }
                lumap_control::web::RemoteCommand::AssistantStop => {
                    self.live.assistant.stop();
                }
                _ => {}
            }
        }
        if self.editor.tick_show(clock) > 0 || self.editor.show_busy() {
            let ms = if self.editor.power.cap_30fps && !self.editor.show_mode {
                33
            } else {
                16
            };
            ctx.request_repaint_after(Duration::from_millis(ms));
        }
        self.editor.write_kept(clock);
        clock
    }

    /// Fonts and visuals before anything is laid out; idempotent, so the launcher's own call
    /// does no harm.
    fn ensure_themed(&mut self, ctx: &egui::Context) {
        if !self.themed {
            crate::theme::apply(ctx);
            self.themed = true;
        }
    }

    /// The start page, with the windows it can open.
    fn home_frame(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, now: Instant) {
        let mut actions = panels::Actions::default();
        let check = self.updater.check_ui(self.update_moment(now));
        let banner = self.update_banner(now);
        let current_show = (!self.editor.project.name.trim().is_empty()
            || self.editor.path.is_some()
            || !self.editor.project.surfaces.is_empty())
        .then(|| {
            let n = self.editor.project.name.trim();
            if n.is_empty() {
                "current show".to_string()
            } else {
                n.to_string()
            }
        });
        panels::start_page(
            ui,
            &panels::StartPageCtx {
                monitors: &self.monitors,
                settings: &self.settings,
                current_show: current_show.as_deref(),
                check: &check,
                banner: &banner,
            },
            &mut self.panels,
            &mut actions,
        );
        panels::settings_window(ctx, &mut self.panels, &self.settings, &mut actions, &check);
        panels::dialogs(ctx, &mut self.editor, &mut self.panels, &mut actions);
        panels::command_palette::palette_modal(
            ctx,
            &mut self.editor,
            &mut self.canvas,
            &mut self.panels,
            &mut actions,
        );
        let plugin = self.lab.plugin_handle();
        super::lab::presenter::paint_ring(ctx, &mut self.panels.lab.presenter, &plugin, now);
        panels::lab_progress::overlay(ctx, &mut self.panels, &mut actions, now);
        panels::follow_wizard::overlay(ctx, &mut self.panels, &mut actions);
        panels::shell::toasts(ctx, &self.editor, &mut self.panels, now);
        self.run_actions(actions, ctx);
    }

    /// The four-step editor: top bar, coach line, status bar, the step's panels and the canvas.
    fn editor_frame(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, now: Instant, clock: f64) {
        self.arrange_for_step();
        self.canvas.hovered_feature = None;
        let step = self.panels.step;
        let mut actions = panels::Actions::default();
        let readiness = self.editor.readiness();
        panels::shell::top_bar(
            ui,
            &mut self.editor,
            &mut self.panels,
            &self.settings,
            &readiness,
            &mut actions,
        );
        panels::shell::coach(
            ui,
            &mut self.editor,
            &mut self.panels,
            &readiness,
            self.monitors.len(),
            &mut actions,
        );
        let banner = self.update_banner(now);
        let check = self.updater.check_ui(self.update_moment(now));
        let keeping_room = self.start_up.is_keeping_room(self.editor.path.as_deref());
        panels::status_bar(
            ui,
            &panels::StatusBarCtx {
                editor: &self.editor,
                canvas: &self.canvas,
                pace: &self.pace,
                now,
                banner: &banner,
                moved: &self.live.moved,
                keeping_room,
            },
            &mut actions,
        );
        self.canvas.focus.pause_simulation =
            self.editor.power.pause_previews && !self.editor.show_mode;
        match step {
            panels::shell::Step::Setup => {
                panels::steps::setup::projector_list(
                    ui,
                    &mut self.editor,
                    &self.monitors,
                    &mut self.camera,
                    &mut self.panels,
                    &mut actions,
                );
            }
            panels::shell::Step::Map => {
                panels::steps::map::layers_panel(
                    ui,
                    &mut self.editor,
                    &self.canvas,
                    &mut self.panels,
                    &mut actions,
                );
            }
            panels::shell::Step::Content => {
                panels::steps::content::library(
                    ui,
                    &mut self.editor,
                    &mut self.panels,
                    &mut self.canvas,
                    &mut actions,
                );
            }
            panels::shell::Step::Show => {
                panels::steps::show::cue_list(
                    ui,
                    &mut self.editor,
                    &mut self.panels,
                    &mut actions,
                    clock,
                );
            }
        }
        panels::inspector(
            ui,
            &mut self.editor,
            &self.monitors,
            &mut self.camera,
            &mut self.panels,
            &mut self.canvas.companion,
            &mut actions,
        );
        panels::assistant::show(
            ui,
            &mut self.editor,
            &mut self.live.assistant,
            &mut self.settings,
            &mut actions,
        );
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(crate::theme::CANVAS_BG))
            .show(ui, |ui| {
                panels::shell::canvas_toolbar(
                    ui,
                    &mut self.editor,
                    &mut self.canvas,
                    &mut self.panels,
                    &mut actions,
                    step,
                );
                if self.scan_running() {
                    let avail = ui.available_rect_before_wrap();
                    self.canvas.last_rect = Some(avail);
                    ui.allocate_rect(avail, egui::Sense::hover());
                    ui.painter()
                        .rect_filled(avail, 0.0, crate::theme::CANVAS_BG);
                } else if self.canvas.is_stage() {
                    stage::show(
                        ui,
                        &mut self.editor,
                        &mut self.canvas,
                        &self.monitors,
                        self.surface_format,
                    );
                } else {
                    canvas::show(ui, &mut self.editor, &mut self.canvas, self.surface_format);
                }
            });
        if step == panels::shell::Step::Map {
            panels::steps::map::action_bar(ctx, &mut self.editor, &self.canvas, &self.panels);
        }
        if matches!(
            step,
            panels::shell::Step::Map | panels::shell::Step::Content
        ) {
            panels::steps::content::canvas_drop(ctx, &mut self.editor, &self.canvas);
        }
        panels::golive::sheet(
            ctx,
            &mut self.editor,
            &mut self.panels,
            &self.monitors,
            self.live.drift.as_deref(),
            &self.live.placed_reports,
            self.live.auto_placed.is_some(),
            &self.pace,
            &mut actions,
        );
        self.scan_sheet(ctx, &mut actions);
        panels::settings_window(ctx, &mut self.panels, &self.settings, &mut actions, &check);
        panels::dialogs(ctx, &mut self.editor, &mut self.panels, &mut actions);
        panels::command_palette::palette_modal(
            ctx,
            &mut self.editor,
            &mut self.canvas,
            &mut self.panels,
            &mut actions,
        );
        let plugin = self.lab.plugin_handle();
        super::lab::presenter::paint_ring(ctx, &mut self.panels.lab.presenter, &plugin, now);
        panels::lab_progress::overlay(ctx, &mut self.panels, &mut actions, now);
        panels::follow_wizard::overlay(ctx, &mut self.panels, &mut actions);
        panels::shell::toasts(ctx, &self.editor, &mut self.panels, now);
        self.run_actions(actions, ctx);
        self.drop_hover = ctx.input(|i| !i.raw.hovered_files.is_empty());
        if self.drop_hover {
            panels::drop_overlay(ctx);
        }
    }

    /// One frame of the whole application: input, panels, canvas, output windows.
    pub fn frame(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        self.ensure_themed(&ctx);
        self.heartbeat.beat();
        let now = Instant::now();
        if let Some((level, line)) = self.pace.begin(now, self.editor.show_mode) {
            log::log!(level, "{line}");
        }
        let clock = self.tick(&ctx, now);
        self.pace.done(pace::Part::Show, Instant::now());
        self.update_tick(now);
        self.tick_camera(&ctx, now);
        self.panels.camera_hold = self.live.camera_hold;
        self.panels.camera_busy = self.live.camera_busy;
        self.panels.room_light = self.editor.room_light;
        self.panels.glare_reports = self.live.glare_reports.clone();
        self.panels.moved_alert = self.live.moved_alert.clone();
        self.live.assistant.tick();
        self.tick_playlist(now);
        self.pace.done(pace::Part::Camera, Instant::now());
        self.keep_awake();
        self.journal_changes();
        self.editor.maybe_autosave(now);
        self.hold_close_for_recording(&ctx, now);
        self.handle_close_request(&ctx);
        self.handle_dropped_files(&ctx);
        self.handle_shortcuts(&ctx);
        let title = self.editor.title();
        if title != self.last_title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.last_title = title;
        }
        self.pace.done(pace::Part::Upkeep, Instant::now());

        self.editor.frame_scenes = Some(std::collections::HashMap::new());
        if self.editor.show_mode {
            let mut actions = panels::Actions::default();
            panels::show_mode_screen(
                ui,
                &mut self.editor,
                &mut self.panels,
                &self.pace,
                &mut actions,
                now,
            );
            // System close confirmations and the shortcuts sheet still render during show mode.
            if self.editor.pending.is_some() || self.panels.help {
                panels::dialogs(&ctx, &mut self.editor, &mut self.panels, &mut actions);
            }
            self.run_actions(actions, &ctx);
        } else if self.panels.home {
            self.home_frame(ui, &ctx, now);
        } else {
            self.editor_frame(ui, &ctx, now, clock);
        }
        self.pace.done(pace::Part::Panels, Instant::now());
        outputs::show_output_windows(
            &ctx,
            &mut self.editor,
            &self.monitors,
            self.surface_format,
            &mut self.wall,
            self.canvas.handles.snap,
            if self.canvas.show_grid {
                self.canvas.grid_divisions
            } else {
                0
            },
        );
        self.editor.frame_scenes = None;
        self.pace.done(pace::Part::Windows, Instant::now());
        self.persist_settings();
        self.run_start_up();
        if self.close_confirmed {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }

        // Keep live sources, identify flashes and the show-mode status fresh without
        // spinning when idle.
        let frame_ms = if self.editor.power.cap_30fps && !self.editor.show_mode {
            33
        } else {
            16
        };
        if (self.editor.sources.has_live() && !self.panels.home)
            || self.editor.show_mode
            || self.editor.identify_until.is_some()
            || self.scan.is_some()
            || self.editor.reveal.is_some()
            || self.live.beacon.is_some()
            || self.vision.is_some()
            || self.record.active()
            || (self.live.gamepad.is_some() && self.editor.game.gamepad_state.connected)
        {
            ctx.request_repaint_after(Duration::from_millis(frame_ms));
        } else if self.live.gamepad.is_some() {
            ctx.request_repaint_after(Duration::from_millis(500));
        }
        // A camera opens, and is tried again, on a thread of its own, and the hub only hears
        // of it when a frame asks: keep frames coming while one is wanted and not yet running.
        if let Some(soon) = self.camera.look_again(now) {
            ctx.request_repaint_after(soon);
        }
    }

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
        if actions.show_unreached {
            self.canvas.view = canvas::CanvasView::Projector;
            self.canvas.show_unreached = true;
        }
    }

    /// Runs the actions the panels asked for (they cannot borrow the app themselves).
    fn run_actions(&mut self, actions: panels::Actions, ctx: &egui::Context) {
        let _ = ctx;
        self.run_preference_actions(&actions);
        self.run_camera_actions(&actions);
        self.run_lab_check_actions(&actions, Instant::now());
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
        if actions.new_keep_outputs {
            self.request(Pending::NewKeepOutputs);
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
        if actions.export_stage_kit {
            self.export_stage_kit_dialog();
        }
        if actions.pick_companion_avatar {
            self.pick_companion_avatar_dialog();
        }
        if actions.export_companion_sdk {
            self.export_companion_sdk_dialog();
        }
        if let Some(piece_id) = actions.ambient_sound_pick {
            if let Some(path) = self.panels.dialogs.pick_sound() {
                let stored = std::path::PathBuf::from(self.editor.relative_path(&path));
                self.editor.edit_ambient(|p| {
                    if let Some(piece) = p.ambient.pieces.iter_mut().find(|pc| pc.id == piece_id) {
                        let mut ps = piece.sound.take().unwrap_or_else(|| {
                            lumap_core::project::ambient_sound::PieceSound::new(&stored)
                        });
                        ps.path = stored;
                        piece.sound = Some(ps);
                    }
                });
            }
        }
        if let Some(piece_id) = actions.ambient_track_pick {
            if let Some(path) = self.panels.dialogs.pick_track() {
                let stored = std::path::PathBuf::from(self.editor.relative_path(&path));
                self.editor.edit_ambient(|p| {
                    if let Some(piece) = p.ambient.pieces.iter_mut().find(|pc| pc.id == piece_id) {
                        if let Some(sound) = &mut piece.sound {
                            sound.track = Some(stored);
                        }
                    }
                });
            }
        }
        if let Some(piece_id) = actions.ambient_sound_preview {
            let base = self.editor.base_dir();
            if let Err(e) =
                self.editor
                    .ambient_sound
                    .preview_once(&self.editor.project, &piece_id, &base)
            {
                self.panels.error = Some(e);
            }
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
        if let Some(lan) = actions.osc_lan {
            if lan != self.settings.osc_lan {
                self.settings.osc_lan = lan;
                self.settings.save();
            }
        }
        if let Some(port) = actions.osc_port {
            match self
                .editor
                .set_osc_port_with_bind(port, self.settings.osc_lan)
            {
                Ok(()) => {
                    self.panels.error = None;
                    if port == 0 || self.editor.osc.is_some() {
                        self.settings.osc_port = port;
                        self.settings.save();
                    }
                }
                Err(e) => self.panels.error = Some(e),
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
            self.editor.create_outputs_for_monitors_excluding(
                &self.monitors,
                self.editor_monitor.as_deref(),
                true,
            );
            self.panels.home = false;
            self.panels.step = panels::shell::Step::Setup;
        }
        if let Some((name, note, include_scans)) = actions.save_mapping {
            if let Some(dir) = crate::mappings::mappings_dir() {
                match crate::mappings::save_in(
                    &dir,
                    &self.editor.project,
                    self.editor.path.as_deref(),
                    &name,
                    &note,
                    include_scans,
                ) {
                    Ok(saved) => {
                        self.panels.error = None;
                        self.panels.refresh_mappings();
                        self.editor.status = format!(
                            "Saved spot \"{}\" ({} projector(s), {} surface(s){}).",
                            saved.name,
                            saved.outputs,
                            saved.surfaces,
                            if saved.has_scan { " + scan" } else { "" }
                        );
                    }
                    Err(e) => self.panels.error = Some(e),
                }
            }
        }
        if actions.export_mapping {
            let suggested = if self.editor.project.name.trim().is_empty() {
                "room-spot".to_string()
            } else {
                self.editor.project.name.clone()
            };
            if let Some(dest) = self.panels.dialogs.save_mapping(&suggested) {
                match crate::mappings::export_to(
                    &self.editor.project,
                    self.editor.path.as_deref(),
                    &dest,
                    &suggested,
                    "",
                    true,
                ) {
                    Ok(saved) => {
                        self.panels.error = None;
                        self.editor.status =
                            format!("Exported mapping to {}.", saved.path.display());
                    }
                    Err(e) => self.panels.error = Some(e),
                }
            }
        }
        if actions.import_mapping {
            if let Some(src) = self.panels.dialogs.pick_mapping() {
                match self.editor.apply_mapping_file(&src) {
                    Ok(_) => {
                        self.panels.error = None;
                        self.panels.step = panels::shell::Step::Map;
                        open_placed_outputs(&mut self.editor, &self.monitors);
                    }
                    Err(e) => self.panels.error = Some(e),
                }
            }
        }
        if let Some(map_path) = actions.apply_mapping {
            match self.editor.apply_mapping_file(&map_path) {
                Ok(_) => {
                    self.panels.error = None;
                    self.panels.step = panels::shell::Step::Map;
                    open_placed_outputs(&mut self.editor, &self.monitors);
                }
                Err(e) => self.panels.error = Some(e),
            }
        }
        if let Some(map_path) = actions.start_from_mapping {
            let cameras = self.editor.cameras.clone();
            let mut fresh = Editor::with_cameras(Project::default(), None, cameras);
            fresh.adopt_services(&mut self.editor);
            match fresh.apply_mapping_file(&map_path) {
                Ok(_) => {
                    self.record_ends_with_its_show();
                    self.editor = fresh;
                    self.canvas.reset_view();
                    self.panels.home = false;
                    self.panels.error = None;
                    self.panels.step = panels::shell::Step::Content;
                    open_placed_outputs(&mut self.editor, &self.monitors);
                }
                Err(e) => self.panels.error = Some(e),
            }
        }
        if let Some(slug) = actions.delete_mapping {
            if let Some(dir) = crate::mappings::mappings_dir() {
                if let Err(e) = crate::mappings::delete_in(&dir, &slug) {
                    self.panels.error = Some(e);
                } else {
                    self.panels.refresh_mappings();
                    self.editor.status = format!("Removed saved spot \"{slug}\".");
                }
            }
        }
        if actions.rescan_displays {
            self.rescan_displays = true;
            self.editor.status = "Rescanning displays…".into();
        }
        if actions.toggle_snap {
            self.canvas.handles.snap = !self.canvas.handles.snap;
        }
        if actions.reset_zoom {
            self.canvas.reset_view();
        }
        if actions.open_control_tab {
            self.panels.step = panels::shell::Step::Show;
            self.panels.show_tab = panels::steps::controllers::ShowTab::Control;
            self.editor.selection = super::Selection::None;
            self.editor.extra_selected.clear();
        }
        if actions.clear_selection {
            self.editor.selection = super::Selection::None;
            self.editor.extra_selected.clear();
        }
        if actions.browse_ffmpeg {
            if let Some(p) = self.panels.dialogs.pick_ffmpeg() {
                let s = p.to_string_lossy().into_owned();
                self.panels.ffmpeg_path.clone_from(&s);
                self.settings.ffmpeg_path = s.clone();
                self.settings.save();
                apply_ffmpeg_path(&s);
                self.refresh_ffmpeg();
                self.editor.reload_sources();
            }
        }
        if actions.browse_recordings {
            if let Some(dir) = self.panels.dialogs.pick_folder() {
                let s = dir.to_string_lossy().into_owned();
                self.panels.record_folder.clone_from(&s);
                self.panels.record_folder_set = Some(s);
            }
        }
        if let Some(path) = actions.remove_recent {
            self.settings.recent.retain(|p| p != &path);
            self.settings.save();
        }
        if let Some(dir) = actions.open_folder {
            open_in_file_manager(&dir);
        }
        if actions.open_settings {
            self.panels.settings_open = true;
        }
        if let Some(proj) = actions.open_output {
            if self.editor.project.output(&proj).is_some()
                && !self.editor.open_outputs.iter().any(|o| o == &proj)
            {
                self.editor.toggle_output_window(&proj);
            }
        }
        if actions.open_placed_outputs {
            self.open_placed_output_windows();
        }
        if actions.toggle_projectors {
            self.toggle_projector_outputs();
        }
        if actions.quick_play_game {
            self.panels.home = false;
            self.panels.step = panels::shell::Step::Show;
            self.panels.show_tab = panels::steps::controllers::ShowTab::Interactive;
            self.editor.selection = super::Selection::None;
            self.editor.extra_selected.clear();
            self.editor.start_builtin_game();
            if self.editor.open_outputs.is_empty() {
                self.open_placed_output_windows();
            }
        }
        if actions.quick_open_ambient {
            self.panels.home = false;
            self.panels.step = panels::shell::Step::Show;
            self.panels.show_tab = panels::steps::controllers::ShowTab::Room;
            self.editor.selection = super::Selection::None;
            self.editor.extra_selected.clear();
        }
        if actions.quick_scan_room {
            self.panels.home = false;
            self.panels.step = panels::shell::Step::Setup;
            if !self.editor.project.outputs.is_empty() {
                let first = self.editor.project.outputs[0].id.clone();
                if let Err(e) =
                    self.start_scan(super::scan::Kind::Full, Some(&first), Instant::now())
                {
                    self.panels.error = Some(e);
                }
            }
        }
        if let Some(preset) = actions.ambient_preset {
            self.editor.apply_ambient_preset(preset);
            if self.editor.open_outputs.is_empty() {
                self.open_placed_output_windows();
            }
        }
        if let Some(effect) = actions.quick_room_effect {
            let preferred = self.panels.scan_ui.chosen.clone();
            self.close_scan();
            if let Some(proj) =
                panels::steps::room::target_projector(&self.editor, preferred.as_deref())
            {
                match panels::steps::room::apply_room_effect(&mut self.editor, &proj, effect) {
                    Ok(_) => {
                        self.panels.step = panels::shell::Step::Content;
                        self.panels.library.filter = panels::steps::content::Filter::RoomEffects;
                    }
                    Err(e) => self.panels.error = Some(e),
                }
            }
        }
        if let Some(power) = actions.power_settings {
            self.settings.power = power;
            self.settings.save();
            self.power_checked_at = None;
        }
        if actions.assistant_toggle {
            self.live.assistant.open = !self.live.assistant.open;
        }
        if let Some(proj) = actions.fix_scan_with_claude {
            self.close_scan();
            self.live
                .assistant
                .start_fix_scan(&self.editor, &self.settings.assistant, &proj);
        }
        if let Some(asst) = actions.assistant_settings {
            self.settings.assistant = asst;
            self.settings.save();
        }
        if let Some(playlist_action) = actions.playlist {
            self.run_playlist_action(playlist_action, Instant::now());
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

fn open_placed_outputs(editor: &mut Editor, monitors: &[super::MonitorInfo]) -> usize {
    let ids: Vec<String> = editor
        .project
        .outputs
        .iter()
        .filter(|o| o.enabled && super::displays::placed_on(o, monitors).is_some())
        .map(|o| o.id.clone())
        .collect();
    for id in &ids {
        if !editor.open_outputs.contains(id) {
            editor.open_outputs.push(id.clone());
        }
    }
    ids.len()
}

fn open_in_file_manager(dir: &std::path::Path) {
    #[cfg(target_os = "windows")]
    let _ = std::process::Command::new("explorer").arg(dir).spawn();
    #[cfg(target_os = "macos")]
    let _ = std::process::Command::new("open").arg(dir).spawn();
    #[cfg(all(unix, not(target_os = "macos")))]
    let _ = std::process::Command::new("xdg-open").arg(dir).spawn();
}
