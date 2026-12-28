//! Per-frame tick, rendering, window sync, and modal/dialog action dispatch.

use super::{canvas, outputs, pace, panels, stage, LumapApp, Pending};
use eframe::egui;
use lumap_core::words::count;
use std::time::{Duration, Instant};

#[path = "frame_live.rs"]
mod frame_live;

/// A part of one frame that takes this long is written to the log once it is over.
const SLOW_PART: Duration = Duration::from_secs(2);

impl LumapApp {
    /// Advances the clock, the sources and every controller. Returns the show clock.
    fn tick(&mut self, ctx: &egui::Context, now: Instant) -> f64 {
        self.move_show_clock(now);
        self.editor.tick_look_moments(now);
        self.editor.sync_live_sources();
        let optical = self.optical_scan_active();
        self.part("drawing the content");
        if !optical {
            self.sync_ambient_room_light(now);
        }
        if !optical || self.lab.photographing_live_show() {
            if self.lab.photographing_live_show() {
                self.editor.poll_sources_now(false);
            } else {
                self.editor.enable_content_thread();
                self.editor.poll_sources(false);
            }
        }
        self.part("the battery and the rules");
        let sources = &self.editor.project.sources;
        self.panels
            .thumbs
            .retain(|id| sources.iter().any(|s| s.id == id));
        let open = &self.editor.sources;
        self.panels.thumbs.mark_live(|id| open.is_live(id));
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
        self.feed_rules(now);
        let clock = self.editor.sources.time();
        self.part("OSC, games and MIDI");
        self.poll_file(ctx);
        panels::steps::game_kit::film_kit::choose_requested(self, ctx);
        self.poll_handed(ctx);
        self.attach_input_wakes(ctx);
        self.poll_osc_and_game_dev(ctx, now);
        self.editor.poll_midi(clock);
        self.part("the companion's microphone and the phone remote");
        self.editor.poll_companion_mic(&mut self.live.companion_mic);
        let live_ro = !self.editor.wall_can_be_borrowed();
        let can_undo = self.live.assistant.can_undo(&self.editor);
        let next_asst = Some(self.live.assistant.phone_snapshot(
            &self.settings.assistant,
            live_ro,
            can_undo,
        ));
        if self.editor.remote_assistant != next_asst {
            self.editor.remote_assistant = next_asst;
            self.editor.remote_dirty = true;
        }
        super::batch7_sync::tick_batch7(
            ctx,
            &mut self.editor,
            &self.monitors,
            self.editor_monitor.as_deref(),
            clock,
        );
        self.editor.poll_remote(clock);
        self.part("notifications and the phone's questions");
        let feed = lumap_sources::live_input::notices::SystemFeed;
        if self.editor.pump_system_notices(&feed, clock) > 0 {
            ctx.request_repaint();
        }
        self.answer_phone_assistant(live_ro);
        self.part("the cues, the music and the ambient scene");
        if self.editor.tick_show(clock) > 0 || self.editor.show_busy() {
            self.ask_for_a_frame(ctx, now, false);
        }
        self.part("writing live changes to the show's file");
        self.editor.write_kept(clock);
        clock
    }

    /// Does what the phone remote asked of the assistant: a question, an answer to something it
    /// wants to do, stop and undo. `live_ro` is true while the wall may not be borrowed.
    fn answer_phone_assistant(&mut self, live_ro: bool) {
        for cmd in std::mem::take(&mut self.editor.pending_phone_assistant) {
            match cmd {
                lumap_control::web::RemoteCommand::AssistantAsk(prompt) => {
                    self.live
                        .assistant
                        .start_run(&self.editor, &self.settings.assistant, prompt);
                }
                // A card's answer is taken only with who gave it, and only the owner's.
                answer @ lumap_control::web::RemoteCommand::Asked { .. } => {
                    let Some((id, allow)) =
                        lumap_session::state::copilot_card::copilot_card_answer(&answer)
                    else {
                        continue;
                    };
                    if let Some(pending) = &self.live.assistant.pending_approval {
                        if pending.id == id {
                            if allow && pending.uses_photo && !self.settings.assistant.allow_photos
                            {
                                self.live.assistant.decide_approval(false, live_ro);
                                self.editor.status = "Blocked photo approval from phone: enable 'Allow sending room photos' on desktop.".into();
                            } else if let Err(why) = self.live.assistant.decide_approval_from(
                                allow,
                                live_ro,
                                lumap_session::state::copilot_card::YesFrom::Away,
                            ) {
                                // One of lumap's own controls: the card waits for the computer.
                                self.editor.status = why;
                                self.editor.remote_dirty = true;
                            }
                        }
                    }
                }
                // A bare answer cannot say who gave it, so it never answers the card.
                lumap_control::web::RemoteCommand::AssistantApprove { .. } => {
                    lumap_session::state::copilot_card::CARD_ANSWER_REFUSED
                        .clone_into(&mut self.editor.status);
                }
                lumap_control::web::RemoteCommand::AssistantStop => {
                    self.live.assistant.stop();
                }
                lumap_control::web::RemoteCommand::AssistantUndo => {
                    self.live
                        .assistant
                        .undo_from_phone(&mut self.editor, live_ro);
                }
                _ => {}
            }
        }
    }

    /// Says what the frame does from here on (for the freeze log), and logs the part this ends
    /// when it held everything up: a freeze that ends leaves how long it was, and which
    /// content has been slowest to draw.
    pub(super) fn part(&self, next: &'static str) {
        let (ended, took) = self.heartbeat.doing(next);
        if ended.is_empty() || took < SLOW_PART {
            return;
        }
        let slowest: Vec<String> = self
            .editor
            .sources
            .heaviest_sources(3)
            .into_iter()
            .map(|(id, ms)| format!("{id} {ms:.0} ms"))
            .collect();
        log::warn!(
            "lumap held still for {:.1} s in {ended}; slowest content lately: {}",
            took.as_secs_f32(),
            if slowest.is_empty() {
                "none".to_string()
            } else {
                slowest.join(", ")
            }
        );
    }

    fn attach_input_wakes(&self, ctx: &egui::Context) {
        for wake in [
            self.editor.osc.as_ref().map(|s| &s.wake),
            self.editor.midi.as_ref().map(|s| &s.wake),
            self.editor.remote.as_ref().map(|s| &s.wake),
        ]
        .into_iter()
        .flatten()
        {
            wake.attach(|| {
                let ctx = ctx.clone();
                Box::new(move || ctx.request_repaint())
            });
        }
    }

    fn poll_osc_and_game_dev(&mut self, ctx: &egui::Context, now: Instant) {
        let applied = self.editor.poll_osc();
        if applied > 0 {
            panels::steps::controllers::count_osc(ctx, applied);
        }
        // What a frame did not get to runs in the next one, without waiting for more to come.
        if applied > 0 || self.editor.bus.osc_waiting() > 0 {
            ctx.request_repaint();
        }
        self.editor.game_dev_tick(now);
    }

    /// Fonts and visuals before anything is laid out; idempotent, so the launcher's own call
    /// does no harm.
    fn ensure_themed(&mut self, ctx: &egui::Context) {
        if !self.themed {
            crate::theme::apply(ctx);
            self.themed = true;
        }
        self.size_the_text(ctx);
        crate::theme::appearance(ctx, self.settings.comfortable, self.settings.reduce_motion);
        self.editor.hold_lights_still(self.settings.reduce_motion);
        self.editor.game.calm = self.settings.reduce_motion;
    }

    /// The start page, with the windows it can open.
    fn home_frame(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, now: Instant) {
        let mut actions = panels::Actions::default();
        let check = self.updater.check_ui(self.update_moment(now));
        let banner = self.update_banner(now);
        let is_fresh_demo = self.editor.path.is_none()
            && !self.editor.dirty
            && self.editor.project.name == "Two projector demo";
        let current_show = (!is_fresh_demo
            && (!self.editor.project.name.trim().is_empty()
                || self.editor.path.is_some()
                || !self.editor.project.surfaces.is_empty()))
        .then(|| {
            let n = self.editor.project.name.trim();
            if n.is_empty() {
                "current show".to_string()
            } else {
                n.to_string()
            }
        });
        panels::shell::tool_line(ui, &mut self.editor);
        panels::start_page(
            ui,
            &panels::StartPageCtx {
                monitors: &self.monitors,
                editor_monitor: self.editor_monitor.as_deref(),
                settings: &self.settings,
                current_show: current_show.as_deref(),
                check: &check,
                banner: &banner,
                progress: if current_show.is_some() {
                    [
                        !self.editor.project.outputs.is_empty(),
                        !self.editor.scans.ready().is_empty(),
                        self.editor
                            .project
                            .surfaces
                            .iter()
                            .any(|s| !s.source.is_empty()),
                    ]
                } else {
                    [false; 3]
                },
                party_refused: self.editor.party_refused(),
            },
            &mut self.panels,
            &mut actions,
        );
        self.web_pages(ctx);
        self.sync_speaker_panel_state();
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
        panels::shell::toasts(ctx, &mut self.editor, &mut self.panels, &mut actions, now);
        self.run_actions(actions, ctx);
    }

    fn sync_speaker_panel_state(&mut self) {
        self.panels.live_show_active = self.editor.show_mode || self.editor.show_running();
        self.panels.quiet_hours_active = self.editor.is_focus_active()
            || self.editor.night_status().active
            || self.editor.is_quiet();
        self.panels.ambient_sound_level = self.editor.project.ambient.sound_level as f32;
    }

    /// The five-workspace studio editor: 40px top bar, optional coach strip, status bar, workspace
    /// rails, center canvas, and slide-over Lumap Co-Pilot drawer.
    #[allow(clippy::too_many_lines)]
    fn editor_frame(&mut self, ui: &mut egui::Ui, ctx: &egui::Context, now: Instant, clock: f64) {
        self.arrange_for_workspace();
        self.canvas.preview = None;
        let post_hint = self.panels.info_hint.take();
        let mut actions = panels::Actions::default();
        let readiness = self.editor.readiness();
        panels::shell::top_bar(
            ui,
            &mut self.editor,
            &mut self.panels,
            &self.settings,
            &readiness,
            &self.monitors,
            self.editor_monitor.as_deref(),
            &mut actions,
        );
        let current_output = panels::steps::map::current_projector(&self.editor, &self.canvas);
        panels::shell::coach(
            ui,
            &mut self.editor,
            &mut self.panels,
            &readiness,
            self.monitors.len(),
            current_output.as_deref(),
            &mut actions,
        );
        super::windows_back_ui::strip(ui, &mut self.editor);
        let ws = self.panels.workspace;
        let active_hint = self.panels.info_hint.clone().or(post_hint);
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
                workspace: ws,
                selection: &self.editor.selection,
                info_hint: active_hint.as_deref(),
                cpu: self.flight.drawing_on_cpu(),
            },
            &mut actions,
        );
        let lighter_key = egui::Id::unique("lumap.lighter_source");
        if let Some(id) = ctx.data_mut(|d| {
            let v = d.get_temp::<String>(lighter_key);
            if v.is_some() {
                d.remove::<String>(lighter_key);
            }
            v
        }) {
            self.editor.sources.acknowledge_late(&id);
            let mut label = id.clone();
            let mut lowered_fps = None;
            if let Some(src) = self.editor.project.sources.iter_mut().find(|s| s.id == id) {
                match &mut src.kind {
                    lumap_core::project::SourceKind::Generator { pattern, .. } => {
                        label = pattern.label().to_string();
                    }
                    lumap_core::project::SourceKind::Screen(share) => {
                        if !share.called.is_empty() {
                            label.clone_from(&share.called);
                        }
                        if share.fps > 15 {
                            share.fps = (share.fps / 2).max(15);
                            lowered_fps = Some(share.fps);
                        }
                    }
                    _ => {}
                }
            }
            self.editor.status = if let Some(fps) = lowered_fps {
                self.editor.dirty = true;
                self.editor.sources.sync(&self.editor.project);
                format!("{label}: lowered capture rate to {fps} fps.")
            } else if self.editor.show_mode {
                format!("{label} is slow here; live show kept running safely.")
            } else {
                self.editor.power.cap_30fps = true;
                format!("{label} is slow here; capped preview rate to 30 fps to lighten load.")
            };
        }
        self.panels.info_hint = None;
        self.canvas.focus.pause_simulation =
            self.editor.power.pause_previews && !self.editor.show_mode;
        let optical = self.optical_scan_active();
        if self.panels.scan_sheet && optical {
            egui::CentralPanel::default()
                .frame(egui::Frame::NONE.fill(crate::theme::CANVAS_BG))
                .show(ui, |ui| {
                    let avail = ui.available_rect_before_wrap();
                    self.canvas.last_rect = Some(avail);
                });
        } else {
            self.editor_workspace_panels(ui, ctx, ws, clock, optical, &mut actions);
        }
        panels::assistant::show(
            ui,
            &mut self.editor,
            &mut self.live.assistant,
            &mut self.settings,
            &mut actions,
        );
        if ws == panels::shell::Workspace::Design && !(self.panels.scan_sheet && optical) {
            panels::steps::map::action_bar(ctx, &mut self.editor, &self.canvas);
            panels::steps::content::canvas_drop(ctx, &mut self.editor, &self.canvas);
        }
        let scan_again = self.live.put_back.said_scan_again(&self.editor);
        panels::golive::sheet(
            ctx,
            &mut self.editor,
            &mut self.panels,
            &self.monitors,
            self.editor_monitor.as_deref(),
            self.live.drift.as_deref(),
            &self.live.placed_reports,
            self.live.auto_placed.is_some(),
            &scan_again,
            &self.pace,
            &self.camera,
            self.flight.drawing_on_cpu(),
            &mut actions,
        );
        panels::steps::try_hand::window(ctx, &mut self.editor, &mut self.panels);
        panels::looks_wrong::window(
            ctx,
            &mut self.editor,
            &mut self.panels,
            &mut panels::looks_wrong::LooksWrongCtx {
                monitors: &self.monitors,
                editor_monitor: self.editor_monitor.as_deref(),
                pace: &self.pace,
                hub: &mut self.camera,
                placed: &self.live.placed_reports,
                placed_checking: self.live.auto_placed.is_some(),
                drift: self.live.drift.as_deref(),
                moved: &self.live.moved,
            },
            &mut actions,
        );
        self.web_pages(ctx);
        panels::steps::screens_picker::show_picker_window(
            ctx,
            &mut self.editor,
            &self.monitors,
            self.editor_monitor.as_deref(),
            &mut self.panels.thumbs,
        );
        self.scan_sheet(ctx, &mut actions);
        self.sync_speaker_panel_state();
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
        panels::shell::toasts(ctx, &mut self.editor, &mut self.panels, &mut actions, now);
        self.show_wall_sim(ctx, now, &mut actions);
        self.run_actions(actions, ctx);
        panels::confirm_delete::show_delete_projector(ctx, &mut self.editor);
        panels::file_sheet::ask(ctx, &mut self.editor, &mut self.files.ask);
    }

    fn editor_workspace_panels(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        ws: panels::shell::Workspace,
        clock: f64,
        optical: bool,
        actions: &mut panels::Actions,
    ) {
        if ws == panels::shell::Workspace::Perform {
            panels::steps::bus::safety_bus(
                ui,
                &mut self.editor,
                &mut self.panels,
                &panels::steps::bus::BusCtx {
                    hub: &self.camera,
                    format: self.surface_format,
                    monitors: &self.monitors,
                },
                actions,
                clock,
            );
        }
        let design = ws == panels::shell::Workspace::Design;
        let compact = design && ctx.content_rect().width() < 960.0;
        let show_both = !self.panels.hide_library_rail && !self.panels.hide_inspector;
        let prefer_right = self.panels.compact_inspector
            || matches!(self.editor.selection, super::Selection::Surface { .. })
                && self.panels.design_tab == panels::DesignTab::Surfaces;
        if !design || !self.panels.hide_library_rail && (!compact || !show_both || !prefer_right) {
            self.editor_left_rail(ui, ctx, ws, clock, actions);
        }
        if !design || !self.panels.hide_inspector && (!compact || !show_both || prefer_right) {
            let current_output = panels::steps::map::current_projector(&self.editor, &self.canvas);
            let rect = panels::inspector(
                ui,
                &mut self.editor,
                &self.monitors,
                &mut self.camera,
                &mut self.panels,
                &mut self.canvas.companion,
                (
                    current_output.as_deref(),
                    self.settings.design_rail_widths[1],
                ),
                actions,
            );
            if design && !compact {
                self.remember_rail_width(ctx, rect, 1);
            }
        }
        let revision = self.panels.layout_revision;
        self.files.canvas = None;
        egui::CentralPanel::default()
            .frame(egui::Frame::NONE.fill(crate::theme::CANVAS_BG))
            .show(ui, |ui| {
                panels::shell::canvas_toolbar(
                    ui,
                    &mut self.editor,
                    &mut self.canvas,
                    &mut self.panels,
                    actions,
                    ws,
                );
                self.files.canvas = (!optical).then(|| ui.available_rect_before_wrap());
                if optical {
                    let avail = ui.available_rect_before_wrap();
                    self.canvas.last_rect = Some(avail);
                    ui.allocate_rect(avail, egui::Sense::hover());
                    ui.painter()
                        .rect_filled(avail, 0.0, crate::theme::CANVAS_BG);
                } else if self.canvas.is_stage() && self.editor.game.pads.placing.is_none() {
                    stage::show(
                        ui,
                        &mut self.editor,
                        &mut self.canvas,
                        &self.monitors,
                        self.editor_monitor.as_deref(),
                        self.surface_format,
                        actions,
                    );
                } else {
                    if self.editor.game.pads.placing.is_some() {
                        // The click that places a lamp lands on a projector's picture.
                        self.canvas.show_projector();
                    }
                    canvas::show(
                        ui,
                        &mut self.editor,
                        &mut self.canvas,
                        self.surface_format,
                        actions,
                    );
                }
            });
        if self.panels.layout_revision != revision {
            self.settings.design_rail_widths = [0.0; 2];
            self.settings.save();
        }
    }

    /// Save a width when a pointer release lands on the resize edge. Layout clamps never write preferences.
    fn remember_rail_width(&mut self, ctx: &egui::Context, rect: egui::Rect, index: usize) {
        let edge = if index == 0 {
            rect.right()
        } else {
            rect.left()
        };
        let released = ctx.input(|input| {
            input.pointer.button_released(egui::PointerButton::Primary)
                && input
                    .pointer
                    .interact_pos()
                    .is_some_and(|pos| (pos.x - edge).abs() < 8.0 && rect.y_range().contains(pos.y))
        });
        let width = rect.width().round();
        if released && (self.settings.design_rail_widths[index] - width).abs() >= 1.0 {
            self.settings.design_rail_widths[index] = width;
            self.settings.save();
        }
    }

    fn editor_left_rail(
        &mut self,
        ui: &mut egui::Ui,
        ctx: &egui::Context,
        ws: panels::shell::Workspace,
        clock: f64,
        actions: &mut panels::Actions,
    ) {
        let vp_w = ctx.content_rect().width();
        match ws {
            panels::shell::Workspace::Rig => {
                panels::steps::setup::projector_list(
                    ui,
                    &mut self.editor,
                    &self.monitors,
                    &mut self.camera,
                    &mut self.panels,
                    actions,
                );
            }
            panels::shell::Workspace::Design => {
                let max = (vp_w * 0.36).max(190.0);
                let preferred = self.settings.design_rail_widths[0];
                let width = if preferred.is_finite() && preferred > 0.0 {
                    preferred
                } else {
                    (vp_w * 0.22).clamp(165.0, 300.0)
                };
                let rail = egui::Panel::left(("lumap-design-left", self.panels.layout_revision))
                    .default_size(width.clamp(155.0, max))
                    .size_range(155.0..=max)
                    .show(ui, |ui| {
                        ui.horizontal(|ui| {
                            let surf_active = self.panels.design_tab == panels::DesignTab::Surfaces;
                            if crate::theme::choice(ui, surf_active, "Surfaces").clicked() {
                                self.panels.design_tab = panels::DesignTab::Surfaces;
                            }
                            let lib_active = self.panels.design_tab == panels::DesignTab::Library;
                            if panels::with_term_description(
                                crate::theme::choice(ui, lib_active, "Library"),
                                "Library",
                            )
                            .clicked()
                            {
                                self.panels.design_tab = panels::DesignTab::Library;
                            }
                        });
                        ui.separator();
                        match self.panels.design_tab {
                            panels::DesignTab::Surfaces => panels::steps::map::layers_contents(
                                ui,
                                &mut self.editor,
                                &self.canvas,
                                &mut self.panels,
                                actions,
                            ),
                            panels::DesignTab::Library => panels::steps::content::library_contents(
                                ui,
                                &mut self.editor,
                                &mut self.panels,
                                &mut self.canvas,
                                actions,
                            ),
                        }
                    });
                let compact_left = ctx.content_rect().width() < 960.0;
                if !compact_left {
                    self.remember_rail_width(ctx, rail.response.rect, 0);
                }
            }
            panels::shell::Workspace::Ambient | panels::shell::Workspace::Interactive => {
                self.left_sidebar_mode_card(ui, vp_w, ws, actions);
            }
            panels::shell::Workspace::Perform => {
                panels::steps::show::cue_list(
                    ui,
                    &mut self.editor,
                    &self.canvas,
                    &mut self.panels,
                    actions,
                    clock,
                );
            }
        }
    }

    fn left_sidebar_mode_card(
        &mut self,
        ui: &mut egui::Ui,
        vp_w: f32,
        ws: panels::shell::Workspace,
        actions: &mut panels::Actions,
    ) {
        let is_ambient = ws == panels::shell::Workspace::Ambient;
        egui::Panel::left("lumap-left")
            .default_size((vp_w * 0.22).clamp(155.0, 300.0))
            .size_range(150.0..=(vp_w * 0.36).max(190.0))
            .show(ui, |ui| {
                ui.spacing_mut().slider_width = (ui.available_width()
                    * if is_ambient { 0.36 } else { 0.42 })
                .clamp(64.0, 140.0);
                ui.heading(if is_ambient {
                    "Between shows"
                } else {
                    "Interactive mode"
                });
                ui.add_space(4.0);
                egui::ScrollArea::vertical()
                    .id_salt(if is_ambient {
                        "lumap-ambient-left-scroll"
                    } else {
                        "lumap-interactive-left-scroll"
                    })
                    .show(ui, |ui| {
                        if is_ambient {
                            let (pill, on) = panels::steps::ambient::pill(&self.editor);
                            panels::steps::controllers::card(
                                ui,
                                "Ambient scene",
                                &pill,
                                on,
                                |ui| {
                                    panels::steps::ambient::card(ui, &mut self.editor, actions);
                                },
                            );
                        } else {
                            let (pill, on) = panels::steps::game::pill(&self.editor);
                            panels::steps::controllers::card(ui, "Game Mode", &pill, on, |ui| {
                                panels::steps::game::card(
                                    ui,
                                    &mut self.editor,
                                    &mut self.panels,
                                    actions,
                                );
                            });
                        }
                    });
            });
    }

    /// One frame of the whole application: input, panels, canvas, output windows.
    #[allow(clippy::too_many_lines)]
    pub fn frame(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        self.ensure_themed(&ctx);
        // Before anything takes a key out of the frame, and live as much as while editing.
        self.note_person_at_the_computer(&ctx);
        self.heartbeat.beat();
        self.part("the show's settings reaching its content");
        let now = Instant::now();
        if let Some((level, line)) = self.pace.begin(now, self.editor.show_mode) {
            log::log!(level, "{line}");
        }
        self.flight_frame(now);
        let clock = self.tick(&ctx, now);
        super::shortcuts::live_keys::sync_live_sound_mute(&ctx, self);
        super::web_page_ui::say_whose_hands(&ctx, &mut self.editor);
        self.pace.done(pace::Part::Show, Instant::now());
        self.part("the updater");
        self.update_tick(now);
        self.part("the camera, scans, vision and the companion");
        self.tick_camera(&ctx, now);
        self.part("the simulator and what the panels are told");
        self.tell_the_panels();
        self.sync_wall_sim_runtime(now);
        self.part("the Co-Pilot's steps");
        self.tick_copilot(now, clock);
        self.part("the playlist, the journal and autosave");
        self.tick_playlist(now);
        self.tick_the_party();
        if self.editor.midi.is_some()
            || self.editor.midi_wanted().is_some()
            || !self.editor.project.midi.mappings.is_empty()
        {
            self.panels.poll_midi_ports(now);
            panels::steps::midi::reconnect(&mut self.editor, &mut self.panels);
        }
        self.pace.done(pace::Part::Camera, Instant::now());
        self.keep_awake();
        self.journal_changes();
        self.editor.maybe_autosave(now);
        // Asked to close: so it is, unless one of these says to wait.
        self.closing
            .set(ctx.input(|i| i.viewport().close_requested()));
        if !self.hold_close_of_a_live_show(&ctx, now) {
            self.hold_close_for_recording(&ctx, now);
            self.handle_close_request(&ctx);
        }
        self.remember_window_size(&ctx, Instant::now(), false);
        self.handle_dropped_files(&ctx);
        let revealed = self.skip_reveal_by_key(&ctx);
        self.handle_shortcuts(&ctx);
        panels::confirm_delete::maybe_reopen_undone_projector(&ctx, &mut self.editor);
        let title = self.editor.title();
        if title != self.last_title {
            ctx.send_viewport_cmd(egui::ViewportCommand::Title(title.clone()));
            self.last_title = title;
        }
        self.pace.done(pace::Part::Upkeep, Instant::now());

        self.tick_tool(&ctx, now);
        self.editor.stage.says = super::state::wall_says::wall_says(&self.editor, &self.monitors);
        self.part("the panels");
        self.editor.frame_scenes = Some(std::collections::HashMap::new());
        self.editor.begin_edge_glow();
        self.party_strip(ui);
        if self.editor.show_mode {
            // Its thread draws pictures: not during a show.
            self.panels.versions = None;
            self.live_frame(ui, &ctx, now, clock);
        } else if self.panels.first_light.is_some() {
            self.first_light_frame(ui, &ctx, now);
        } else if self.panels.home {
            self.home_frame(ui, &ctx, now);
        } else {
            self.editor_frame(ui, &ctx, now, clock);
        }
        self.party_sheets(&ctx);
        panels::show_mode::osc_refused_ui::window(&ctx, &mut self.editor);
        self.file_overlay(&ctx);
        self.skip_reveal_by_click(&ctx, revealed, now);
        self.pace.done(pace::Part::Panels, Instant::now());
        self.part("the projector windows");
        // The edge pointed at in the library glows on the wall, unless the wall is needed.
        let needed = self.editor.open_outputs.is_empty() || self.optical_scan_active();
        if let Some(soon) = self.editor.settle_edge_glow(now, needed) {
            ctx.request_repaint_after(soon);
        }
        if !self.editor.open_outputs.is_empty() {
            self.textures.hold(&ctx);
        }
        self.recheck_beams_after_ui();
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
        // Freed with the main window's own pass, once it has been painted.
        self.textures.release(&ctx);
        self.editor.frame_scenes = None;
        self.flight_pictures(Instant::now());
        self.pace.done(pace::Part::Windows, Instant::now());
        self.part("saving the settings");
        self.keep_window_phones();
        self.persist_settings();
        self.run_start_up();
        if self.close_confirmed {
            self.finish_spend();
            self.record_last_night(true);
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
        }

        self.ask_for_the_next_frame(&ctx, now);
        // The event loop ends this one, once the picture has been shown.
        self.part("showing the picture");
    }

    /// Asks for the frame after the one that began at `started`. `full_rate` ignores the 30 a
    /// second that saving power allows outside a show.
    ///
    /// A minimised window is given ten frames a second at most, whatever it asks for, and the
    /// projector windows are drawn inside its frames. So while the editor is minimised the frame
    /// is asked for through a projector's window, which brings the editor's frame with it.
    fn ask_for_a_frame(&mut self, ctx: &egui::Context, started: Instant, full_rate: bool) {
        self.show_clock.expect_a_frame();
        let eco = self.editor.power.cap_30fps && !self.editor.show_mode && !full_rate;
        let frame = pace::frame_for_hz(self.flight.max_refresh_hz(), eco);
        let wait = pace::next_frame_in(started, Instant::now(), frame);
        ctx.request_repaint_after(wait);
        if ctx.input(|i| i.viewport().minimized == Some(true)) {
            if let Some(window) = self.wall.values().find_map(|w| w.window) {
                ctx.request_repaint_after_for(wait, window);
            }
        }
    }

    /// Says when the next frame is wanted.
    fn ask_for_the_next_frame(&mut self, ctx: &egui::Context, now: Instant) {
        // Keep live sources, identify flashes, optical scans and the show-mode status fresh
        // without spinning when idle. Bypass 30 fps cap while any optical scan is active so
        // stripe cadence stays fast.
        let optical = self.optical_scan_active();
        if (self.editor.sources.has_live() && !self.panels.home)
            || self.editor.sources.has_pending_content()
            || self.editor.show_mode
            || optical
            || self.editor.identify_until.is_some()
            || self.scan.is_some()
            || self.editor.reveal.is_some()
            || self.vision.is_some()
            || self.live.desk.is_some()
            || self.live.people.is_some()
            || !self.editor.beams.is_empty()
            || self.record.active()
            || self.wall_sim.open
            || self.editor.scans.any_loading()
            || (self.live.gamepad.is_some() && !self.editor.game.pads.pads.is_empty())
        {
            self.ask_for_a_frame(ctx, now, optical);
        } else if self.live.gamepad.is_some() {
            ctx.request_repaint_after(Duration::from_millis(500));
        }
        if !self.panels.home && !self.editor.content_trouble().is_empty() {
            ctx.request_repaint_after(super::trouble_marks::LOOK_AGAIN);
        }
        // A camera opens, and is tried again, on a thread of its own, and the hub only hears
        // of it when a frame asks: keep frames coming while one is wanted and not yet running.
        if let Some(soon) = self.camera.look_again(now) {
            ctx.request_repaint_after(soon);
        }
    }

    fn sync_wall_sim_runtime(&mut self, now: Instant) {
        self.panels.wall_sim_open = self.wall_sim.open;
        self.panels.wall_sim_prompt =
            super::wall_sim::should_prompt_wall_sim(&self.editor, &self.monitors, &self.wall_sim);
        if self.wall_sim.open && self.live.gamepad.is_none() {
            let _ = self.resolve_lighting(now);
        }
    }

    /// The actions that change lumap's own preferences: updates and the start page.
    pub(super) fn run_preference_actions(&mut self, actions: &panels::Actions) {
        if let Some(mode) = actions.update_mode {
            self.settings.update.mode = mode;
            self.settings.save();
        }
        if let Some(request) = actions.update {
            if request == crate::update::Request::Install {
                self.request(Pending::InstallUpdate);
            } else {
                let moment = self.update_moment(Instant::now());
                if let Some(message) = self.updater.request(
                    &mut self.settings.update,
                    request,
                    moment,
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
        if let Some(allow) = actions.allow_close_during_show {
            self.settings.allow_close_during_show = allow;
            self.settings.save();
        }
    }

    /// The camera actions the panels asked for.
    pub(super) fn run_camera_actions(&mut self, actions: &panels::Actions) {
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
            self.editor.status = format!("Measured blends on {edges}.", edges = count(n, "edge"));
        }
        if actions.review_found {
            self.review_found();
        }
        if actions.dress_mapped {
            self.dress_mapped();
        }
        if actions.show_unreached {
            self.canvas.view = canvas::CanvasView::Projector;
            self.canvas.show_unreached = true;
        }
    }
}
