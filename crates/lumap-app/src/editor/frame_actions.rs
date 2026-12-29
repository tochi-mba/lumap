//! Dispatch of panel [`panels::Actions`] into [`LumapApp`] state, dialogs, and output windows.

use super::apply_ffmpeg_path;
use super::{panels, Editor, LumapApp, Pending};
use eframe::egui;
use lumap_core::project::Project;
use lumap_core::words::count;
use lumap_session::state::dropped::{Place, Several};
use std::time::Instant;

impl LumapApp {
    /// Puts an effect on the wall to look at, or takes it off. It goes by itself with the scan
    /// sheet it was tried from, and when the next scan needs the wall.
    fn run_try_out(&mut self, effect: Option<lumap_core::project::RoomEffect>) {
        let scanning = self.scan.as_ref().is_some_and(|s| !s.finished());
        if !self.panels.scan_sheet || scanning {
            self.editor.stop_trying();
            return;
        }
        let Some(effect) = effect else { return };
        let preferred = self.panels.scan_ui.chosen.clone();
        let Some(on) = panels::steps::room::target_projector(&self.editor, preferred.as_deref())
        else {
            return;
        };
        let kind = panels::steps::room::effect_kind(&on, effect);
        match self.editor.try_on_wall(&on, &kind) {
            Ok(true) => {
                self.editor.status = "On your wall to look at. It is not in your show yet.".into();
            }
            Ok(false) => self.editor.status = "Taken off the wall.".into(),
            Err(why) => self.editor.problem(why),
        }
    }

    /// Runs the actions the panels asked for (they cannot borrow the app themselves).
    #[allow(clippy::too_many_lines)]
    pub(super) fn run_actions(&mut self, actions: panels::Actions, ctx: &egui::Context) {
        let actions = self.missing_step(actions, ctx);
        self.run_preference_actions(&actions);
        self.run_camera_actions(&actions);
        self.run_lab_check_actions(&actions, Instant::now());
        self.run_wall_sim_actions(&actions);
        if actions.party {
            self.ask_party();
        }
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
        if actions.first_light {
            self.request(Pending::FirstLight);
        }
        if actions.new_for_displays {
            self.request(Pending::NewForDisplays);
        }
        if let Some(path) = actions.open_path {
            self.request(if actions.continue_last_night {
                Pending::ContinueLastNight(path)
            } else {
                Pending::Open(path)
            });
        }
        if actions.add_media {
            self.add_media_dialog();
        }
        if actions.add_folder {
            self.choose(
                move |dialogs| dialogs.pick_folder(),
                move |app, answer| {
                    if let Some(dir) = answer {
                        app.editor
                            .put_files(&[dir], &Place::Selected, Several::OneAfterAnother);
                    }
                },
            );
        }
        if actions.paste {
            self.paste();
        }
        if actions.add_songs {
            self.choose(
                |d| d.pick_songs(),
                |app, songs| {
                    app.editor.add_songs(&songs);
                },
            );
        }
        if let Some(sid) = actions.relink_source {
            let is_seq_folder = self.editor.project.source(&sid).is_some_and(|s| {
                matches!(
                    &s.kind,
                    lumap_core::project::SourceKind::Sequence { path, .. }
                        if !path.to_ascii_lowercase().ends_with(".gif")
                )
            });
            self.choose(
                move |d| {
                    if is_seq_folder {
                        d.pick_folder()
                    } else {
                        d.pick_media().into_iter().next()
                    }
                },
                move |app, picked| {
                    if let Some(p) = picked {
                        app.editor.relink(&sid, &p);
                    }
                },
            );
        }
        if let Some((sid, is_folder)) = actions.browse_widget_path {
            self.choose(
                move |d| {
                    if is_folder {
                        d.pick_folder()
                    } else {
                        d.pick_text_file()
                    }
                },
                move |app, picked| {
                    if let Some(p) = picked {
                        let rel = app.editor.relative_path(&p);
                        app.editor.edit_source(&sid, |k| {
                            if let lumap_core::project::SourceKind::Widget(cfg) = k {
                                cfg.path = rel;
                            }
                        });
                    }
                },
            );
        }
        if let Some(packs) = actions.export_game_kit {
            self.export_game_kit_dialog(packs);
        }
        if actions.pick_companion_avatar {
            self.pick_companion_avatar_dialog();
        }
        if actions.export_companion_sdk {
            self.export_companion_sdk_dialog();
        }
        if let Some(slot) = actions.pick_companion_rig {
            self.pick_companion_rig_dialog(slot);
        }
        if let Some(open) = actions.companion_push_to_talk {
            self.live.companion_mic.set_push_to_talk(open);
        }
        if let Some(piece_id) = actions.ambient_sound_pick {
            self.choose(
                move |dialogs| dialogs.pick_sound(),
                move |app, answer| {
                    if let Some(path) = answer {
                        let stored = std::path::PathBuf::from(app.editor.relative_path(&path));
                        app.editor.edit_ambient(|p| {
                            if let Some(piece) =
                                p.ambient.pieces.iter_mut().find(|pc| pc.id == piece_id)
                            {
                                let mut ps = piece.sound.take().unwrap_or_else(|| {
                                    lumap_core::project::ambient_sound::PieceSound::new(&stored)
                                });
                                ps.path = stored;
                                piece.sound = Some(ps);
                            }
                        });
                    }
                },
            );
        }
        if let Some(piece_id) = actions.ambient_track_pick {
            self.choose(
                move |dialogs| dialogs.pick_track(),
                move |app, answer| {
                    if let Some(path) = answer {
                        let stored = std::path::PathBuf::from(app.editor.relative_path(&path));
                        app.editor.edit_ambient(|p| {
                            if let Some(piece) =
                                p.ambient.pieces.iter_mut().find(|pc| pc.id == piece_id)
                            {
                                if let Some(sound) = &mut piece.sound {
                                    sound.track = Some(stored);
                                }
                            }
                        });
                    }
                },
            );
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
                    self.editor.party_leaves_the_remote();
                    self.settings.remote_port = port;
                    self.settings.save();
                }
                Err(e) => self.panels.error = Some(e),
            }
        }
        if let Some(role) = actions.rotate_remote_role {
            match self.editor.rotate_remote_role(role) {
                Ok(()) => self.panels.error = None,
                Err(e) => self.panels.error = Some(e),
            }
        }
        if let Some(host) = actions.remote_host {
            self.editor.remote_host = host.parse().ok();
            self.settings.remote_host = host;
            self.settings.save();
        }
        if let Some(mode) = actions.set_ui_mode {
            self.panels.ui_mode = mode;
            self.settings.ui_mode = mode;
            self.settings.save();
        }
        if let Some((comfortable, reduce_motion)) = actions.appearance {
            self.settings.comfortable = comfortable;
            self.settings.reduce_motion = reduce_motion;
            self.settings.save();
            ctx.request_repaint();
        }
        if let Some(size) = actions.set_text_size {
            self.settings.text_size = size;
            self.settings.save();
        }
        if let Some(name) = actions.look {
            if let Some(look) = lumap_core::looks::find(&name) {
                panels::looks::apply_look_everywhere(&mut self.editor, look);
            }
            self.panels.home = false;
            self.panels.workspace = panels::shell::Workspace::Design;
            self.panels.design_tab = panels::DesignTab::Library;
        }
        if actions.create_outputs {
            self.editor.create_outputs_for_monitors_excluding(
                &self.monitors,
                self.editor_monitor.as_deref(),
                true,
            );
            self.panels.home = false;
            self.panels.workspace = panels::shell::Workspace::Rig;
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
                            "Saved spot \"{}\" ({projectors}, {surfaces}{}).",
                            saved.name,
                            if saved.has_scan { " + scan" } else { "" },
                            projectors = count(saved.outputs, "projector"),
                            surfaces = count(saved.surfaces, "surface")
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
            let filename = suggested.clone();
            self.choose(
                move |dialogs| dialogs.save_mapping(&filename),
                move |app, answer| {
                    if let Some(dest) = answer {
                        match crate::mappings::export_to(
                            &app.editor.project,
                            app.editor.path.as_deref(),
                            &dest,
                            &suggested,
                            "",
                            true,
                        ) {
                            Ok(saved) => {
                                app.panels.error = None;
                                app.editor.status =
                                    format!("Exported mapping to {}.", saved.path.display());
                            }
                            Err(e) => app.panels.error = Some(e),
                        }
                    }
                },
            );
        }
        if actions.import_mapping {
            self.choose(
                move |dialogs| dialogs.pick_mapping(),
                move |app, answer| {
                    if let Some(src) = answer {
                        match app.editor.apply_mapping_file(&src) {
                            Ok(_) => {
                                app.panels.error = None;
                                app.panels.workspace = panels::shell::Workspace::Design;
                                app.panels.design_tab = panels::DesignTab::Surfaces;
                                open_placed_outputs(&mut app.editor, &app.monitors);
                            }
                            Err(e) => app.panels.error = Some(e),
                        }
                    }
                },
            );
        }
        if let Some(map_path) = actions.apply_mapping {
            match self.editor.apply_mapping_file(&map_path) {
                Ok(_) => {
                    self.panels.error = None;
                    self.panels.workspace = panels::shell::Workspace::Design;
                    self.panels.design_tab = panels::DesignTab::Surfaces;
                    open_placed_outputs(&mut self.editor, &self.monitors);
                }
                Err(e) => self.panels.error = Some(e),
            }
        }
        if let Some(map_path) = actions.start_from_mapping {
            self.request(Pending::StartFromSpot(map_path));
        }
        if let Some(slug) = actions.delete_mapping {
            let rooms = &self.panels.saved_mappings;
            self.panels.ask_delete_room = rooms.iter().find(|m| m.slug == slug).cloned();
        }
        self.run_room_library_actions(actions.delete_room, actions.bring_back_room);
        if let Some(what) = actions.unused_scans {
            self.run_unused_scans(what);
        }
        if let Some(what) = actions.versions {
            self.run_versions(what, ctx);
        }
        if let Some(answer) = actions.newer_file {
            self.answer_newer_file(answer);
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
            self.panels.workspace = panels::shell::Workspace::Perform;
            self.panels.show_tab = panels::steps::controllers::ShowTab::Control;
            self.editor.selection = super::Selection::None;
            self.editor.extra_selected.clear();
        }
        if actions.open_stage_view {
            self.panels.workspace = panels::shell::Workspace::Rig;
            self.canvas.view = super::canvas::CanvasView::Stage;
        } else if panels::steps::camera::take_open_camera_card(ctx) {
            self.panels.home = false;
            self.panels.workspace = panels::shell::Workspace::Rig;
            self.canvas.view = super::canvas::CanvasView::Projector;
        }
        if actions.clear_selection {
            self.editor.selection = super::Selection::None;
            self.editor.extra_selected.clear();
        }
        if actions.browse_ffmpeg {
            self.choose(
                move |dialogs| dialogs.pick_ffmpeg(),
                move |app, answer| {
                    if let Some(p) = answer {
                        let s = p.to_string_lossy().into_owned();
                        app.panels.ffmpeg_path.clone_from(&s);
                        app.settings.ffmpeg_path.clone_from(&s);
                        app.settings.save();
                        apply_ffmpeg_path(&s);
                        app.refresh_ffmpeg();
                        app.editor.reload_sources();
                    }
                },
            );
        }
        if actions.browse_recordings {
            self.choose(
                move |dialogs| dialogs.pick_folder(),
                move |app, answer| {
                    if let Some(dir) = answer {
                        let s = dir.to_string_lossy().into_owned();
                        app.panels.record_folder.clone_from(&s);
                        app.panels.record_folder_set = Some(s);
                    }
                },
            );
        }
        if let Some(path) = actions.remove_recent {
            self.settings.recent.retain(|p| p != &path);
            self.settings.save();
        }
        if let Some(dir) = actions.open_folder {
            lumap_sources::live_input::os::open_in_file_manager(&dir);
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
            open_placed_outputs(&mut self.editor, &self.monitors);
        }
        if actions.toggle_projectors {
            self.toggle_projector_outputs();
        }
        if actions.quick_play_game {
            if self.editor.show_mode {
                panels::golive::ask_end_show_start_game(
                    ctx,
                    lumap_core::arcade::GameKind::RoomBreaker,
                );
            } else {
                self.panels.home = false;
                self.panels.workspace = panels::shell::Workspace::Interactive;
                self.editor.selection = super::Selection::None;
                self.editor.extra_selected.clear();
                self.editor.start_builtin_game();
                if self.editor.open_outputs.is_empty() {
                    open_placed_outputs(&mut self.editor, &self.monitors);
                }
                if self.editor.open_outputs.is_empty() {
                    self.wall_sim.open = true;
                    self.panels.wall_sim_open = true;
                    self.editor.status =
                        "No projector plugged in - playing Room Breaker in Simulated Wall Mini-Window."
                            .into();
                }
            }
        }
        if actions.quick_open_ambient || panels::steps::ambient::notices::take_ask(ctx) {
            self.panels.home = false;
            self.panels.workspace = panels::shell::Workspace::Ambient;
            self.editor.selection = super::Selection::None;
            self.editor.extra_selected.clear();
        }
        if actions.quick_scan_room {
            self.panels.home = false;
            self.panels.workspace = panels::shell::Workspace::Rig;
            if self.editor.project.outputs.is_empty() {
                self.panels.error =
                    Some("Add a projector in Rig before scanning your room.".into());
            } else if let Err(e) = self.start_scan(super::scan::Kind::Full, None, Instant::now()) {
                self.panels.error = Some(e);
            }
        }
        if let Some(tab) = actions.open_calibration_studio {
            self.panels.home = false;
            self.panels.scan_ui.tab = tab;
            self.panels.scan_sheet = true;
            self.touch_camera_warm(Instant::now());
        }
        if actions.manual_corner_pin {
            self.close_scan();
            self.panels.home = false;
            self.panels.workspace = panels::shell::Workspace::Design;
            self.panels.design_tab = panels::DesignTab::Surfaces;
            let sid = if let Some(s) = self.editor.project.surfaces.first() {
                Some(s.id.clone())
            } else if let Some(proj) = self.editor.project.outputs.first().map(|o| o.id.clone()) {
                self.editor.add_surface_named(&proj, None, None, false).ok()
            } else {
                None
            };
            if let Some(id) = sid {
                self.editor.selection = super::Selection::Surface { id, mask: None };
                self.editor.extra_selected.clear();
            }
            self.editor.status = "Drag the four corners onto your surface.".into();
        }
        if let Some(preset) = actions.ambient_preset {
            self.editor.apply_ambient_preset(preset);
            // Live, the projector windows are already the show's.
            if self.editor.open_outputs.is_empty() && !self.editor.show_mode {
                open_placed_outputs(&mut self.editor, &self.monitors);
            }
        }
        self.run_try_out(actions.try_effect);
        if let Some(effect) = actions.quick_room_effect {
            self.panels.home = false;
            if self.editor.project.outputs.is_empty() {
                self.editor.add_output();
            }
            let preferred = self.panels.scan_ui.chosen.clone();
            self.close_scan();
            if let Some(proj) =
                panels::steps::room::target_projector(&self.editor, preferred.as_deref())
            {
                match panels::steps::room::apply_room_effect(&mut self.editor, &proj, effect) {
                    Ok(_) => {
                        if !self.editor.open_outputs.iter().any(|o| o == &proj) {
                            self.editor.toggle_output_window(&proj);
                        }
                        self.panels.workspace = panels::shell::Workspace::Design;
                        self.panels.design_tab = panels::DesignTab::Library;
                        self.panels.library.filter = panels::steps::content::Filter::RoomEffects;
                        self.arranged_for = Some(panels::shell::Workspace::Design);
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
            let reenabled = asst.enabled && !self.settings.assistant.enabled;
            self.settings.assistant = asst;
            self.settings.save();
            if reenabled {
                self.live.assistant.last_try_ok = true;
            }
        }
        if let Some(key) = actions.claude_key_save {
            self.panels.claude_key_draft.clear();
            self.panels.claude_key_status = Some((true, "Saving Claude key...".into()));
            panels::settings::settings_claude::spawn_save_claude_key(&mut self.panels, key);
        }
        if let Some(draft_key) = actions.claude_key_test {
            let save = !draft_key.trim().is_empty();
            let resolved = if save {
                self.panels.claude_key_draft.clear();
                Some(draft_key)
            } else {
                self.live.assistant.api_key.clone().or_else(|| {
                    std::env::var("ANTHROPIC_API_KEY")
                        .ok()
                        .filter(|k| !k.trim().is_empty())
                })
            };
            if let Some(key) = resolved {
                panels::settings::settings_claude::spawn_test_claude_key(
                    &mut self.panels,
                    key,
                    save,
                );
            } else {
                self.panels.claude_key_status = Some((false, "Enter a Claude key first.".into()));
            }
        }
        if actions.claude_key_forget {
            self.panels.claude_key_draft.clear();
            self.live.assistant.api_key = None;
            self.panels.claude_key_stored = Some(false);
            self.panels.claude_key_status = Some((true, "Claude key removed.".into()));
            panels::settings::settings_claude::spawn_forget_claude_key(&mut self.panels);
        }
        if let Some(playlist_action) = actions.playlist {
            self.run_playlist_action(playlist_action, Instant::now());
        }
        if actions.new_blank {
            // The show that waits behind a party is the one that goes.
            self.end_the_party();
            if self.editor.dirty || self.party.asks() {
                self.panels.leave_home_after_pending = true;
                self.request(Pending::New);
            } else {
                self.perform(Pending::New);
                self.panels.home = false;
                self.set_initial_workspace();
            }
        }
        if let Some(count) = actions.load_demo {
            self.start_from_demo(count);
        }
        if actions.leave_home {
            self.panels.home = false;
            self.set_initial_workspace();
        }
        if let Some(answer) = actions.live_close_answer {
            match answer {
                panels::LiveCloseAnswer::KeepRunning => {
                    self.panels.live_close_open = false;
                    self.panels.live_close_dont_ask = false;
                    self.live.close_of_show = super::live::CloseOfShow::Running;
                }
                panels::LiveCloseAnswer::StopAndClose { dont_ask_again } => {
                    self.agree_to_stop_live_show(ctx, dont_ask_again);
                }
            }
        }
        if let Some(choice) = actions.resolve_pending {
            match choice {
                panels::PendingChoice::Save => {
                    if self.editor.path.is_none() && !self.editor.show_mode {
                        self.save_as_for(true);
                    } else {
                        self.save();
                        // Cancelled Save As or a failed write must never drop the pending work.
                        self.finish_pending_after_save();
                    }
                }
                panels::PendingChoice::Discard => {
                    if let Some(action) = self.editor.resolve_pending(true) {
                        self.perform_without_saving(action);
                    }
                    if std::mem::take(&mut self.panels.leave_home_after_pending) {
                        self.panels.home = false;
                        self.set_initial_workspace();
                    }
                }
                panels::PendingChoice::Cancel => {
                    self.panels.leave_home_after_pending = false;
                    if self.editor.pending == Some(Pending::Close) && self.editor.show_mode {
                        self.live.close_of_show = super::live::CloseOfShow::Running;
                    }
                    self.editor.resolve_pending(false);
                }
            }
        }
    }

    /// Handles the answer from a Save As dialog, optionally finishing any deferred action.
    pub(super) fn save_as_reply(
        &mut self,
        answer: Option<std::path::PathBuf>,
        finish_pending: bool,
    ) {
        if let Some(path) = answer {
            self.save_to(&path);
            if finish_pending {
                self.finish_pending_after_save();
            }
        }
    }

    /// Runs the deferred action once saving cleared `dirty` (cancelled or failed saves keep it).
    pub(super) fn finish_pending_after_save(&mut self) {
        if !self.editor.dirty {
            if let Some(action) = self.editor.resolve_pending(true) {
                self.perform(action);
            }
            if std::mem::take(&mut self.panels.leave_home_after_pending) {
                self.panels.home = false;
                self.set_initial_workspace();
            }
        }
    }

    /// Confirms stopping a live show to close: optionally persists `allow_close_during_show`,
    /// respects active recordings, and runs the unsaved-changes check before closing.
    fn agree_to_stop_live_show(&mut self, ctx: &egui::Context, dont_ask_again: bool) {
        self.panels.live_close_open = false;
        self.panels.live_close_dont_ask = false;
        if dont_ask_again {
            self.settings.allow_close_during_show = true;
            self.settings.save();
        }
        self.live.close_of_show = super::live::CloseOfShow::Agreed;
        if self.record.active() {
            let now = Instant::now();
            self.record.stop(std::time::Duration::ZERO, now);
            self.live.record_next = None;
            self.live.closing = Some(now);
            self.editor.status = "Finishing the recording, then closing.".into();
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
            return;
        }
        if self.party_holds_the_close(ctx) {
            return;
        }
        self.editor.write_kept(f64::INFINITY);
        if !self.editor.dirty {
            self.leave_lights_on();
        }
        self.remember_window_size(ctx, Instant::now(), true);
        if self.editor.dirty {
            if self.editor.pending.is_none() {
                self.editor.pending = Some(Pending::Close);
            }
            ctx.send_viewport_cmd(egui::ViewportCommand::CancelClose);
        } else {
            self.editor.drop_autosave();
            self.close_confirmed = true;
            self.editor.osc = None;
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }
    }

    /// Deletes a saved room once that was confirmed, or brings the one deleted last back.
    fn run_room_library_actions(
        &mut self,
        delete: Option<crate::mappings::SavedMapping>,
        bring_back: bool,
    ) {
        let Some(dir) = crate::mappings::mappings_dir() else {
            return;
        };
        if let Some(room) = delete {
            match crate::mappings::delete_in(&dir, &room.slug) {
                Ok(()) => {
                    self.editor.status = format!(
                        "Deleted the room {}. Menu > Home can bring it back.",
                        room.name
                    );
                    self.panels.deleted_room = Some(room);
                }
                Err(e) => self.panels.error = Some(e),
            }
            self.panels.refresh_mappings();
        }
        if bring_back {
            if let Some(room) = self.panels.deleted_room.take() {
                match crate::mappings::bring_back_in(&dir, &room.slug) {
                    Ok(()) => self.editor.status = format!("The room {} is back.", room.name),
                    Err(e) => self.panels.error = Some(e),
                }
            }
            self.panels.refresh_mappings();
        }
    }

    /// A new show on the projectors and surfaces of the saved room at `path`. The open show
    /// stays, with its phone remote, OSC and MIDI, when the room cannot be read.
    pub(crate) fn start_from_spot(&mut self, path: &std::path::Path) -> bool {
        let cameras = self.editor.cameras.clone();
        let mut fresh = Editor::with_cameras(Project::default(), None, cameras);
        if let Err(e) = fresh.apply_mapping_file(path) {
            self.panels.error = Some(e);
            return false;
        }
        self.record_ends_with_its_show();
        self.reset_placed_check();
        fresh.adopt_services(&mut self.editor);
        self.editor = fresh;
        self.canvas.reset_view();
        self.panels.home = false;
        self.panels.error = None;
        self.panels.workspace = panels::shell::Workspace::Design;
        self.panels.design_tab = panels::DesignTab::Library;
        open_placed_outputs(&mut self.editor, &self.monitors);
        true
    }

    /// Starts from the demo, asking first about a show that is not saved. The demo that is
    /// already open and untouched is only gone to.
    fn start_from_demo(&mut self, count: usize) {
        let already_two_demo = count == 2
            && self.editor.path.is_none()
            && !self.editor.dirty
            && self.editor.project.name == "Two projector demo";
        if already_two_demo {
            self.panels.home = false;
            self.set_initial_workspace();
            return;
        }
        self.request(Pending::Demo(count));
    }

    pub(crate) fn load_demo_show(&mut self, count: usize) {
        self.record_ends_with_its_show();
        let mut proj = lumap_core::project::demo_project();
        if count == 1 {
            proj.name = "One projector demo".into();
            if let Some(first) = proj.outputs.first().cloned() {
                let first_id = first.id.clone();
                proj.outputs = vec![first];
                proj.surfaces.retain(|s| s.output == first_id);
            }
        }
        self.reset_placed_check();
        let cameras = self.editor.cameras.clone();
        let fresh = Editor::with_cameras(proj, None, cameras);
        let mut old = std::mem::replace(&mut self.editor, fresh);
        self.editor.adopt_services(&mut old);
        self.canvas.reset_view();
        self.arranged_for = None;
        self.panels.home = false;
        self.set_initial_workspace();
    }

    fn run_wall_sim_actions(&mut self, actions: &panels::Actions) {
        if actions.toggle_wall_sim {
            self.wall_sim.open = !self.wall_sim.open;
            self.panels.wall_sim_open = self.wall_sim.open;
        }
        if let Some(open) = actions.open_wall_sim {
            self.wall_sim.open = open;
            self.panels.wall_sim_open = open;
        }
        if let Some(mode) = actions.wall_sim_mode {
            self.settings.wall_sim.mode = mode;
            self.wall_sim.open = true;
            self.panels.wall_sim_open = true;
            self.settings.save();
        }
        if actions.wall_sim_toggle_host {
            use crate::settings::WallSimHost;
            self.settings.wall_sim.host = match self.settings.wall_sim.host {
                WallSimHost::EmbeddedPip => WallSimHost::DetachedViewport,
                WallSimHost::DetachedViewport => WallSimHost::EmbeddedPip,
            };
            self.wall_sim.open = true;
            self.panels.wall_sim_open = true;
            self.settings.save();
        }
        if actions.wall_sim_all_projectors {
            self.wall_sim.view = super::wall_sim::WallSimView::AllProjectors(
                panels::steps::map_views::SeenFrom::MainCamera,
            );
            self.wall_sim.open = true;
            self.panels.wall_sim_open = true;
        }
        if actions.dismiss_wall_sim_prompt {
            self.wall_sim.prompt_dismissed_for = Some(super::wall_sim::prompt_project_key(
                self.editor.path.as_deref(),
            ));
        }
    }
}

/// Opens the window of every projector that is on and has a display. Returns how many.
pub(super) fn open_placed_outputs(editor: &mut Editor, monitors: &[super::MonitorInfo]) -> usize {
    editor.settle_displays(monitors, Instant::now());
    let ids: Vec<String> = editor
        .project
        .outputs
        .iter()
        .filter(|o| o.enabled && lumap_session::displays::has_a_display(o, monitors))
        .map(|o| o.id.clone())
        .collect();
    for id in &ids {
        if !editor.open_outputs.contains(id) {
            editor.open_outputs.push(id.clone());
        }
    }
    ids.len()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::editor::panels::FakeDialogs;
    use lumap_core::project::demo_project;

    #[test]
    fn pending_save_as_reply_keeps_work_on_cancel_and_finishes_on_save() {
        let _settings = crate::editor::ui_tests::settings_guard();
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("saved.lumap.toml");
        let mut app = crate::editor::ui_tests::app(Editor::new(demo_project(), None));
        app.editor.dirty = true;
        app.editor.pending = Some(Pending::New);
        app.panels.leave_home_after_pending = true;
        assert!(!app.editor.project.surfaces.is_empty());

        // Cancelling Save As leaves the pending action intact.
        app.save_as_reply(None, true);
        assert!(app.editor.dirty);
        assert_eq!(app.editor.pending, Some(Pending::New));
        assert!(app.panels.leave_home_after_pending);
        assert!(!dest.exists());

        // Answering Save As saves the show and then completes the pending action.
        app.save_as_reply(Some(dest.clone()), true);
        assert!(dest.exists());
        assert_eq!(app.editor.pending, None);
        assert!(!app.panels.leave_home_after_pending);
        assert!(app.editor.project.surfaces.is_empty());
        assert!(!app.panels.home);
    }

    #[test]
    fn pending_save_choice_runs_save_as_when_untitled() {
        let _settings = crate::editor::ui_tests::settings_guard();
        let dir = tempfile::tempdir().unwrap();
        let dest = dir.path().join("untitled-saved.lumap.toml");
        let ctx = egui::Context::default();

        // Cancelled dialog keeps the prompt and unsaved work.
        let mut app = crate::editor::ui_tests::app(Editor::new(demo_project(), None));
        app.editor.dirty = true;
        app.editor.pending = Some(Pending::New);
        app.panels.dialogs = Box::new(FakeDialogs::default());
        app.run_actions(
            panels::Actions {
                resolve_pending: Some(panels::PendingChoice::Save),
                ..panels::Actions::default()
            },
            &ctx,
        );
        assert!(app.editor.dirty);
        assert_eq!(app.editor.pending, Some(Pending::New));

        // Answering dialog saves the file and carries out Pending::New.
        app.panels.dialogs = Box::new(FakeDialogs {
            save: Some(dest.clone()),
            ..FakeDialogs::default()
        });
        app.run_actions(
            panels::Actions {
                resolve_pending: Some(panels::PendingChoice::Save),
                ..panels::Actions::default()
            },
            &ctx,
        );
        assert!(dest.exists());
        assert_eq!(app.editor.pending, None);
        assert!(app.editor.project.surfaces.is_empty());
    }
}
