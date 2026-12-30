//! Coach guidance banner, canvas status toolbar, active ambient wall bar, and toast stack.

use super::super::canvas::CanvasState;
use super::super::Editor;
use super::shell::Workspace;
use super::{Actions, PanelState};
use eframe::egui::{self, RichText};
use std::time::{Duration, Instant};

/// The coach line under the top bar: workspace context guidance and a one-click helper action.
pub fn coach(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    r: &crate::editor::state::Readiness,
    monitors: usize,
    current_output: Option<&str>,
    actions: &mut Actions,
) {
    if state.coach_dismissed {
        return;
    }
    let ws = state.workspace;
    egui::Panel::top("lumap-coach")
        .frame(
            egui::Frame::new()
                .fill(crate::theme::INK)
                .inner_margin(egui::Margin::symmetric(12, 6)),
        )
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(format!("{} guide", ws.label()))
                        .small()
                        .color(crate::theme::SIGNAL),
                );
                ui.add(egui::Label::new(RichText::new(ws.coach(r)).weak()).wrap());
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let hide = ui
                        .small_button("×")
                        .on_hover_text("Hide tips bar (re-open via Menu → Show coach bar)");
                    hide.widget_info(|| {
                        egui::WidgetInfo::labeled(egui::Role::Button, true, "Hide coach bar")
                    });
                    if hide.clicked() {
                        state.coach_dismissed = true;
                    }
                    if ws.done(r) {
                        if let Some(next) = ws.next() {
                            if crate::theme::primary_button(ui, &format!("Open {}", next.label()))
                                .clicked()
                            {
                                state.workspace = next;
                            }
                        }
                        return;
                    }
                    match ws {
                        // The projectors' own card has the buttons once there is one.
                        Workspace::Rig if r.setup_done() => {}
                        Workspace::Rig if monitors > 1 => {
                            if super::with_term_description(
                                ui.button("Use every display"),
                                "Use every display",
                            )
                            .clicked()
                            {
                                actions.create_outputs = true;
                            }
                        }
                        Workspace::Rig => {
                            if ui.button("Add projector").clicked() {
                                editor.add_output();
                            }
                        }
                        Workspace::Design if !r.map_done() => {
                            if let Some(out) = current_output
                                .filter(|o| editor.project.output(o).is_some())
                                .map(str::to_string)
                                .or_else(|| editor.project.outputs.first().map(|o| o.id.clone()))
                            {
                                if ui.button("Add your first surface").clicked() {
                                    editor.add_surface(&out);
                                }
                            }
                        }
                        Workspace::Design => {
                            let goes = super::file_sheet::goes_where(editor);
                            if ui.button("Add your media…").on_hover_text(goes).clicked() {
                                actions.add_media = true;
                            }
                        }
                        // Nothing here has to be done first, so the way on is always open.
                        Workspace::Ambient | Workspace::Interactive => {
                            if let Some(next) = ws.next() {
                                if ui.button(format!("Open {}", next.label())).clicked() {
                                    state.workspace = next;
                                }
                            }
                        }
                        Workspace::Perform => {}
                    }
                });
            });
        });
}

/// The toolbar above the canvas: unified projector/room/stage view bar across every workspace,
/// plus the bar that says what is on the wall.
pub fn canvas_toolbar(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    canvas: &mut CanvasState,
    state: &mut PanelState,
    actions: &mut Actions,
    ws: Workspace,
) {
    super::steps::map::toolbar(ui, editor, canvas, state, actions, ws);
    active_wall_mode_bar_in(ui, editor, Some(state), ws);
    wall_sim_prompt_bar(ui, state, actions);
    // With the scan's sheet open the offer stands there, where the news is.
    if !state.scan_sheet {
        super::missing::offer(ui, state.missing.as_ref(), editor.show_mode);
    }
}

/// What is on the wall and why, with the button for what stands in its way.
pub fn wall_line(ui: &mut egui::Ui, editor: &mut Editor) {
    use crate::editor::state::wall_says::{WallFix, WallTone};
    let says = editor.stage.says.clone();
    if says.line.is_empty() {
        crate::editor::display_ask::show(ui, editor);
        crate::editor::room_ask::show(ui, editor);
        return;
    }
    let color = match says.tone {
        WallTone::Fine => crate::theme::TEXT,
        WallTone::Notice => crate::theme::WARNING,
        WallTone::Trouble => crate::theme::LIVE,
    };
    ui.label(RichText::new(&says.line).color(color));
    if !says.why.is_empty() {
        ui.label(RichText::new(&says.why).color(crate::theme::MUTED));
    }
    for fix in says.fix.into_iter().chain(says.also) {
        // The way out of a Set up tool is a full-size button: it is looked for in the dark.
        let pressed = if fix == WallFix::TakeOffTool {
            ui.button(fix.label())
                .on_hover_text("Your show comes back as it was (Esc)")
                .clicked()
        } else {
            ui.small_button(fix.label()).clicked()
        };
        if pressed {
            editor.fix_wall(fix);
        }
    }
    super::steps::patterns::card_buttons(ui, editor);
    last_night_note(ui, editor);
    crate::editor::display_ask::show(ui, editor);
    crate::editor::room_ask::show(ui, editor);
}

/// The line about the wall on the start page, which has no canvas to say it above: only while a
/// Set up tool is up, for its way out.
pub fn tool_line(ui: &mut egui::Ui, editor: &mut Editor) {
    if !editor.tool_stage_active() {
        return;
    }
    egui::Panel::top("lumap-home-tool").show(ui, |ui| {
        ui.horizontal_wrapped(|ui| wall_line(ui, editor));
    });
}

/// What *Put last night's show back on the wall* did, beside the line about the wall until
/// somebody presses its button or opens another show.
fn last_night_note(ui: &mut egui::Ui, editor: &mut Editor) {
    use lumap_session::resume_note::LAST_NIGHT_DONE;
    let Some(note) = &editor.stage.last_night else {
        return;
    };
    let color = if note.needs_doing() {
        crate::theme::WARNING
    } else {
        crate::theme::TEXT
    };
    ui.label(RichText::new(note.line()).color(color));
    // The position check found a projector moved: two photos put its picture back.
    if note.verdicts.iter().any(|v| v.moved == Some(true)) {
        let back = crate::theme::primary_button(ui, crate::editor::put_back::PUT_BACK)
            .on_hover_text(crate::editor::put_back::PUT_BACK_HOW);
        if crate::theme::named(back, "Put it back: last night").clicked() {
            editor.stage.put_back_asked = true;
        }
    }
    if ui
        .small_button(LAST_NIGHT_DONE)
        .on_hover_text("Take this note about last night's show away")
        .clicked()
    {
        editor.stage.last_night = None;
    }
}

/// One line, always here: what is on the wall and why, then the buttons that change it.
#[cfg(test)]
fn active_wall_mode_bar(ui: &mut egui::Ui, editor: &mut Editor, ws: Workspace) {
    active_wall_mode_bar_in(ui, editor, None, ws);
}

/// Turns off evening wind-down and clears its schedule if the schedule is currently keeping it on.
pub(super) fn turn_off_wind_down(editor: &mut Editor) {
    let was_enabled = editor.project.night_mode.enabled;
    let was_active = editor.night_status().active;
    if was_active && !was_enabled && editor.project.night_mode.schedule_enabled {
        editor.edit_night_mode("Turn off wind-down", |cfg| {
            cfg.enabled = false;
            cfg.schedule_enabled = false;
        });
        editor.set_night_mode(false);
        return;
    }
    if was_enabled {
        editor.set_night_mode(false);
        if editor.night_status().active && editor.project.night_mode.schedule_enabled {
            editor.edit_night_mode("Turn off wind-down", |cfg| {
                cfg.enabled = false;
                cfg.schedule_enabled = false;
            });
        }
    }
}

#[allow(clippy::too_many_lines)]
fn active_wall_mode_bar_in(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: Option<&mut PanelState>,
    ws: Workspace,
) {
    use crate::editor::state::stage::WallOwner;
    let stage = editor.stage_state();
    let night_on = editor.night_status().active || editor.project.night_mode.enabled;
    egui::Frame::new()
        .fill(crate::theme::RAISED)
        .stroke(egui::Stroke::new(1.0, crate::theme::LINE))
        .corner_radius(egui::CornerRadius::same(6))
        .inner_margin(egui::Margin::symmetric(8, 4))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                wall_line(ui, editor);
                if night_on {
                    crate::theme::pill_tone(
                        ui,
                        "Evening wind-down on",
                        crate::theme::PillTone::Warning,
                    );
                    if ui
                        .small_button("Turn off wind-down")
                        .on_hover_text("Restore full brightness and neutral colour on the wall")
                        .clicked()
                    {
                        turn_off_wind_down(editor);
                    }
                }
                if let Some(st) = state {
                    super::looks_wrong::trigger_button(ui, st);
                }
                if stage.owner == WallOwner::Arcade {
                    super::steps::arcade_banner::show(ui, editor, ws);
                } else if (stage.owner == WallOwner::SpoutGame || editor.project.game.enabled)
                    && ui
                        .small_button("Stop game mode")
                        .on_hover_text("Leave external Spout Game Mode and show normal surfaces")
                        .clicked()
                {
                    editor.toggle_game_mode(false);
                }
                if stage.owner == WallOwner::Ambient
                    && ui
                        .small_button("Hide ambient")
                        .on_hover_text("Dismiss the ambient preview so edited surfaces show (A)")
                        .clicked()
                {
                    editor.ambient_show(false);
                }
                if stage.wall_held {
                    if crate::theme::primary_button(ui, super::output_pill::PUSH)
                        .on_hover_text("Publish your latest canvas edits onto the projector")
                        .clicked()
                    {
                        editor.push_to_wall();
                    }
                    if ui
                        .small_button(super::param_menu::hold_label(true))
                        .on_hover_text("Guests keep seeing this picture while you change things")
                        .clicked()
                    {
                        editor.set_wall_held(false);
                    }
                }
            });
        });
}

fn wall_sim_prompt_bar(ui: &mut egui::Ui, state: &PanelState, actions: &mut Actions) {
    if !state.wall_sim_prompt {
        return;
    }
    egui::Frame::new()
        .fill(crate::theme::PANEL)
        .stroke(egui::Stroke::new(
            1.0,
            crate::theme::SIGNAL.linear_multiply(0.5),
        ))
        .inner_margin(egui::Margin::symmetric(10, 4))
        .show(ui, |ui| {
            ui.horizontal_wrapped(|ui| {
                crate::theme::pill_tone(ui, "Projector unplugged", crate::theme::PillTone::Warning);
                ui.label(
                    RichText::new(
                        "Preview your show on the scanned wall without a physical projector.",
                    )
                    .small()
                    .color(crate::theme::TEXT),
                );
                if crate::theme::primary_button(ui, "Open Practice wall").clicked() {
                    actions.open_wall_sim = Some(true);
                }
                if ui.small_button("Dismiss").clicked() {
                    actions.dismiss_wall_sim_prompt = true;
                }
            });
        });
}

/// A message in the corner.
#[derive(Debug, Clone)]
pub struct Toast {
    /// What it says.
    pub text: String,
    /// When it appeared.
    pub born: Instant,
}

/// How long an information toast stays.
pub const TOAST_LIFE: Duration = Duration::from_secs(4);

/// Puts what the editor could not do where it stays until it is closed. The same words in the
/// status line do not come up a second time as news.
fn take_problem(editor: &mut Editor, state: &mut PanelState) {
    if let Some(problem) = editor.problem.take() {
        if editor.status == problem {
            state.last_status.clone_from(&problem);
            state.status_seen = true;
        }
        state.error = Some(problem);
    }
}

/// Turns status changes into toasts, drops expired ones, and draws them with the error (which
/// stays until dismissed) at the bottom.
pub fn toasts(
    ctx: &egui::Context,
    editor: &mut Editor,
    state: &mut PanelState,
    actions: &mut Actions,
    now: Instant,
) {
    take_problem(editor, state);
    if crate::editor::flight::report_done(
        &mut state.report,
        &mut state.toasts,
        &mut state.error,
        now,
    ) {
        // Look again soon: nothing else may draw a frame until the report is saved.
        ctx.request_repaint_after(Duration::from_millis(100));
    }
    if !state.status_seen {
        state.last_status.clone_from(&editor.status);
        state.status_seen = true;
    } else if editor.status != state.last_status {
        state.last_status.clone_from(&editor.status);
        if !editor.status.is_empty() {
            state.toasts.push(Toast {
                text: editor.status.clone(),
                born: now,
            });
        }
    }
    state
        .toasts
        .retain(|t| now.duration_since(t.born) < TOAST_LIFE);
    let excess = state.toasts.len().saturating_sub(3);
    state.toasts.drain(..excess);
    let autosave_fail = editor.autosave_notice().map(|f| f.notice.clone());
    if state.toasts.is_empty() && state.error.is_none() && autosave_fail.is_none() {
        return;
    }
    let max_toast_w = (ctx.content_rect().width() - 32.0).clamp(220.0, 400.0);
    egui::Area::new(egui::Id::unique("lumap-toasts"))
        .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -40.0))
        .interactable(state.error.is_some() || autosave_fail.is_some())
        .show(ctx, |ui| {
            ui.set_max_width(max_toast_w);
            if let Some(notice) = autosave_fail {
                autosave_notice_card(ui, editor, actions, &notice, now);
            }
            error_toast(ui, state, Some(actions));
            for t in &state.toasts {
                crate::theme::toast_frame(false).show(ui, |ui| {
                    ui.add(egui::Label::new(&t.text).wrap());
                });
                ui.add_space(6.0);
            }
        });
    if !state.toasts.is_empty() {
        ctx.request_repaint_after(Duration::from_millis(500));
    }
}

/// Persistent notice when the show's folder cannot receive safety copies (hidden in live show).
fn autosave_notice_card(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    actions: &mut Actions,
    notice: &str,
    now: Instant,
) {
    use lumap_session::autosave::{SAVE_SOMEWHERE_ELSE_LABEL, TRY_AGAIN_LABEL};
    crate::theme::toast_frame(true).show(ui, |ui| {
        ui.add(egui::Label::new(RichText::new(notice).color(crate::theme::WARNING)).wrap());
        ui.horizontal_wrapped(|ui| {
            if ui.small_button(SAVE_SOMEWHERE_ELSE_LABEL).clicked() {
                actions.save_as = true;
            }
            if ui.small_button(TRY_AGAIN_LABEL).clicked() {
                editor.retry_autosave_now(now);
            }
        });
    });
    ui.add_space(6.0);
}

/// The error, when there is one, until it is dismissed.
fn error_toast(ui: &mut egui::Ui, state: &mut PanelState, actions: Option<&mut Actions>) {
    let Some(e) = state.error.clone() else {
        return;
    };
    crate::theme::toast_frame(true).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            crate::theme::pill_tone(ui, "Error", crate::theme::PillTone::Danger);
            if e.contains("in Rig") || e.contains("Add a projector") {
                if let Some(act) = actions {
                    let is_camera = e.to_ascii_lowercase().contains("camera");
                    let hint = if is_camera {
                        "Open Rig to check your camera setup"
                    } else {
                        "Open Rig stage view to add or place a projector"
                    };
                    if ui.small_button("Go to Rig").on_hover_text(hint).clicked() {
                        if is_camera {
                            ui.ctx().data_mut(|d| {
                                d.insert_temp(egui::Id::unique("lumap-open-camera-card"), true);
                            });
                        } else {
                            act.open_stage_view = true;
                        }
                        state.error = None;
                    }
                }
            }
            if ui.small_button("Dismiss").clicked() {
                state.error = None;
            }
        });
        ui.add(egui::Label::new(RichText::new(&e).color(crate::theme::DANGER_FG)).wrap());
    });
    ui.add_space(6.0);
}

/// The error over a live show's console. Its status line says everything else.
pub fn live_error(ctx: &egui::Context, editor: &mut Editor, state: &mut PanelState) {
    take_problem(editor, state);
    if state.error.is_none() {
        return;
    }
    let most = (ctx.content_rect().width() - 32.0).clamp(220.0, 400.0);
    egui::Area::new(egui::Id::unique("lumap-live-error"))
        .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -40.0))
        .show(ctx, |ui| {
            ui.set_max_width(most);
            error_toast(ui, state, None);
        });
}

#[cfg(test)]
mod tests {
    use super::Workspace;
    use crate::editor::state::Readiness;

    #[test]
    fn workspaces_number_name_and_chain() {
        assert_eq!(Workspace::ALL.map(Workspace::number), [1, 2, 3, 4, 5]);
        assert_eq!(
            Workspace::ALL.map(Workspace::label),
            ["Rig", "Design", "Ambient", "Interactive", "Perform"]
        );
        assert_eq!(Workspace::Rig.next(), Some(Workspace::Design));
        assert_eq!(Workspace::Interactive.next(), Some(Workspace::Perform));
        assert_eq!(Workspace::Perform.next(), None);
        assert_eq!(Workspace::default(), Workspace::Design);
    }

    #[test]
    fn the_initial_workspace_follows_readiness_and_workspaces_coach() {
        let none = Readiness::default();
        assert_eq!(Workspace::initial(&none), Workspace::Rig);
        let with_proj = Readiness {
            projectors: 1,
            ..Readiness::default()
        };
        assert_eq!(Workspace::initial(&with_proj), Workspace::Design);
        // Starting with a show's own projectors is no reason to tick the rig: the demo has two.
        assert!(!Workspace::Rig.done(&with_proj));
        let all = Readiness {
            projectors: 1,
            projectors_placed: 1,
            projectors_open: 1,
            surfaces: 1,
            surfaces_with_content: 1,
            cues: 1,
        };
        for ws in [Workspace::Rig, Workspace::Design, Workspace::Perform] {
            assert!(!ws.done(&none));
            assert!(ws.done(&all));
            assert_ne!(ws.coach(&none), ws.coach(&all), "{ws:?}");
        }
    }

    #[test]
    fn wall_mode_bar_never_duplicates_blackout_and_uses_unified_hold_and_send() {
        use egui_kittest::kittest::Queryable as _;
        use lumap_core::project::demo_project;

        let mut editor = super::super::super::Editor::new(demo_project(), None);
        editor.project.blackout = true;
        editor.set_wall_held(true);
        let mut h = egui_kittest::Harness::builder()
            .with_size(egui::vec2(800.0, 200.0))
            .build_ui_state(
                |ui, ed: &mut super::super::super::Editor| {
                    if ui.ctx().cumulative_frame_nr() == 0 {
                        crate::theme::apply(ui.ctx());
                        ui.ctx().request_repaint();
                        return;
                    }
                    super::active_wall_mode_bar(ui, ed, Workspace::Design);
                },
                editor,
            );
        h.run_steps(2);
        assert!(h.query_by_label(super::super::output_pill::PUSH).is_some());
        assert!(h.query_by_label("Let it follow again").is_some());
        assert!(h
            .query_by_label(super::super::shell::END_BLACKOUT)
            .is_none());
        assert!(h.query_by_label("Blackout").is_none());
    }

    #[test]
    fn go_to_rig_routes_camera_errors_to_camera_card_and_projector_errors_to_stage() {
        use egui_kittest::kittest::Queryable as _;

        let mut h = egui_kittest::Harness::builder()
            .with_size(egui::vec2(640.0, 200.0))
            .build_ui_state(
                |ui, (state, actions): &mut (super::PanelState, super::Actions)| {
                    if ui.ctx().cumulative_frame_nr() == 0 {
                        crate::theme::apply(ui.ctx());
                        ui.ctx().request_repaint();
                        return;
                    }
                    super::error_toast(ui, state, Some(actions));
                },
                (
                    super::PanelState {
                        error: Some("No camera picture: pick a camera in Rig.".into()),
                        ..super::PanelState::default()
                    },
                    super::Actions::default(),
                ),
            );
        h.run_steps(2);
        h.get_by_label("Go to Rig").click();
        h.run_steps(2);
        assert!(!h.state().1.open_stage_view);
        assert_eq!(
            h.ctx
                .data(|d| d.get_temp::<bool>(egui::Id::unique("lumap-open-camera-card"))),
            Some(true)
        );

        h.ctx
            .data_mut(|d| d.remove::<bool>(egui::Id::unique("lumap-open-camera-card")));
        h.state_mut().0.error = Some("Add a projector in Rig first.".into());
        h.run_steps(2);
        h.get_by_label("Go to Rig").click();
        h.run_steps(2);
        assert!(h.state().1.open_stage_view);
    }
}
