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
                        Workspace::Rig if monitors > 1 => {
                            if ui.button("One projector per display").clicked() {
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
                            if ui.button("Add your media…").clicked() {
                                actions.add_media = true;
                            }
                        }
                        Workspace::Ambient | Workspace::Interactive | Workspace::Perform => {}
                    }
                });
            });
        });
}

/// The toolbar above the canvas: unified projector/room/stage view bar across every workspace,
/// plus a high-contrast Active Wall Mode Bar whenever Game Mode, Ambient, or Blackout owns the wall.
pub fn canvas_toolbar(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    canvas: &mut CanvasState,
    state: &mut PanelState,
    actions: &mut Actions,
    ws: Workspace,
) {
    super::steps::map::toolbar(ui, editor, canvas, state, actions, ws);
    active_wall_mode_bar(ui, editor);
    wall_sim_prompt_bar(ui, state, actions);
}

#[allow(clippy::too_many_lines)]
fn active_wall_mode_bar(ui: &mut egui::Ui, editor: &mut Editor) {
    use crate::editor::state::stage::WallOwner;
    let stage = editor.stage_state();
    let show_bar = matches!(
        stage.owner,
        WallOwner::Arcade | WallOwner::SpoutGame | WallOwner::Ambient
    ) || stage.wall_held
        || stage.blackout;
    if !show_bar {
        return;
    }
    egui::Frame::new()
        .fill(crate::theme::RAISED)
        .stroke(egui::Stroke::new(1.0, crate::theme::LINE))
        .corner_radius(egui::CornerRadius::same(6))
        .inner_margin(egui::Margin::symmetric(8, 4))
        .show(ui, |ui| {
            ui.set_width(ui.available_width());
            ui.horizontal_wrapped(|ui| {
                if stage.owner == WallOwner::Arcade {
                    crate::theme::pill_tone(ui, "Room Breaker", crate::theme::PillTone::Signal);
                    if let Some(hud) = editor.builtin_game_hud() {
                        ui.label(
                            RichText::new(format!(
                                "{} pts · W{} · {} lives",
                                hud.score, hud.wave, hud.lives
                            ))
                            .small(),
                        );
                        if hud.waiting_launch
                            && crate::theme::primary_button(ui, "Launch")
                                .on_hover_text("Launch the ball from the paddle (Space or Enter)")
                                .clicked()
                        {
                            if let Some(fid) = ui.ctx().memory(egui::Memory::focused) {
                                ui.ctx().memory_mut(|m| m.surrender_focus(fid));
                            }
                            editor.launch_builtin_game();
                        }
                    }
                    if ui
                        .small_button("Restart")
                        .on_hover_text("Reset Room Breaker to Wave 1 (R)")
                        .clicked()
                    {
                        editor.restart_builtin_game();
                    }
                    if ui
                        .small_button("Exit game")
                        .on_hover_text("Leave Room Breaker and return to normal surfaces (Esc)")
                        .clicked()
                    {
                        editor.stop_builtin_game();
                    }
                    ui.label(
                        RichText::new("Space/Enter launch · A/D or Arrows steer · Esc stop")
                            .weak()
                            .small(),
                    );
                } else if stage.owner == WallOwner::SpoutGame || editor.project.game.enabled {
                    crate::theme::pill_tone(
                        ui,
                        "Game Mode (Spout)",
                        crate::theme::PillTone::Signal,
                    );
                    if ui
                        .small_button("Stop game mode")
                        .on_hover_text("Leave external Spout Game Mode and show normal surfaces")
                        .clicked()
                    {
                        editor.toggle_game_mode(false);
                    }
                }
                if stage.owner == WallOwner::Ambient {
                    crate::theme::pill_tone(ui, "Ambient on wall", crate::theme::PillTone::Signal);
                    if ui
                        .small_button("Hide ambient")
                        .on_hover_text("Dismiss the ambient preview so edited surfaces show (A)")
                        .clicked()
                    {
                        editor.ambient_show(false);
                    }
                }
                if stage.wall_held {
                    crate::theme::pill_tone(ui, "Wall held", crate::theme::PillTone::Live);
                    if crate::theme::primary_button(ui, "Push to wall")
                        .on_hover_text("Publish your latest canvas edits onto the projector")
                        .clicked()
                    {
                        editor.push_to_wall();
                    }
                    if ui
                        .small_button("Resume live")
                        .on_hover_text("Release Hold Wall so canvas edits stream live")
                        .clicked()
                    {
                        editor.set_wall_held(false);
                    }
                }
                if stage.blackout {
                    crate::theme::pill_tone(ui, "BLACKOUT", crate::theme::PillTone::Live);
                    if ui
                        .small_button("Exit blackout")
                        .on_hover_text("Restore projector output (B)")
                        .clicked()
                    {
                        let now = editor.sources.time();
                        editor.toggle_blackout(now);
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
                if crate::theme::primary_button(ui, "Open Wall Sim").clicked() {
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

/// Turns status changes into toasts, drops expired ones, and draws them with the error (which
/// stays until dismissed) at the bottom.
pub fn toasts(ctx: &egui::Context, editor: &Editor, state: &mut PanelState, now: Instant) {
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
    if state.toasts.is_empty() && state.error.is_none() {
        return;
    }
    let max_toast_w = (ctx.content_rect().width() - 32.0).clamp(220.0, 400.0);
    egui::Area::new(egui::Id::unique("lumap-toasts"))
        .anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -40.0))
        .interactable(state.error.is_some())
        .show(ctx, |ui| {
            ui.set_max_width(max_toast_w);
            if let Some(e) = state.error.clone() {
                crate::theme::toast_frame(true).show(ui, |ui| {
                    ui.horizontal(|ui| {
                        crate::theme::pill_tone(ui, "Error", crate::theme::PillTone::Danger);
                        if ui.small_button("Dismiss").clicked() {
                            state.error = None;
                        }
                    });
                    ui.add(
                        egui::Label::new(RichText::new(&e).color(crate::theme::DANGER_FG)).wrap(),
                    );
                });
                ui.add_space(6.0);
            }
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
        let all = Readiness {
            projectors: 1,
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
}
