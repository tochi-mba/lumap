//! Step 4, Show: the Game Mode card. Play the built-in Room Breaker arcade game right on
//! your mapped surfaces, or export a Stage Kit for Unity and external engines over Spout + OSC.

use super::super::super::state::game::GamePhase;
use super::super::super::Editor;
use super::super::{draft_field, Actions, PanelState};
use eframe::egui::{self, RichText};

/// What the pill on the Game Mode card says, and whether it is lit.
pub fn pill(editor: &Editor) -> (String, bool) {
    match editor.game_standing().phase {
        GamePhase::Live => ("Live".into(), true),
        GamePhase::Waiting => ("Waiting".into(), false),
        GamePhase::Fallback => ("Fallback".into(), false),
        GamePhase::Off => ("Off".into(), false),
    }
}

/// The Game Mode card body.
pub fn card(ui: &mut egui::Ui, editor: &mut Editor, state: &mut PanelState, actions: &mut Actions) {
    ui.label(
        RichText::new(
            "Play directly on your mapped walls, or connect a Unity / external game over Spout.",
        )
        .weak()
        .small(),
    );
    ui.add_space(4.0);

    // Clicking "Play Room Breaker" surrenders focus so Space/Arrows drive the game cleanly.
    builtin_section(ui, editor, actions);
    ui.add_space(6.0);
    super::gamepad_ui::widget(ui, editor, actions);
    ui.add_space(6.0);
    ui.separator();
    ui.add_space(4.0);
    external_section(ui, editor, state, actions);
}

/// Built-in Room Breaker launcher and live HUD.
fn builtin_section(ui: &mut egui::Ui, editor: &mut Editor, actions: &mut Actions) {
    if let Some(hud) = editor
        .builtin_game_hud()
        .filter(|_| editor.builtin_game_active())
    {
        ui.horizontal_wrapped(|ui| {
            if hud.waiting_launch
                && crate::theme::primary_button(ui, "Launch ball")
                    .on_hover_text("Launch the ball from the paddle (Space or Enter)")
                    .clicked()
            {
                if let Some(fid) = ui.ctx().memory(egui::Memory::focused) {
                    ui.ctx().memory_mut(|m| m.surrender_focus(fid));
                }
                editor.launch_builtin_game();
            }
            if crate::theme::danger_button(ui, "Stop game")
                .on_hover_text("Stop Room Breaker (or press Esc)")
                .clicked()
            {
                editor.stop_builtin_game();
                return;
            }
            if ui
                .button("Restart game")
                .on_hover_text("Reset score and start Wave 1 (R)")
                .clicked()
            {
                editor.restart_builtin_game();
            }
        });
        ui.add_space(4.0);
        egui::Frame::new()
            .fill(crate::theme::RAISED)
            .corner_radius(egui::CornerRadius::same(6))
            .inner_margin(egui::Margin::same(8))
            .show(ui, |ui| {
                ui.horizontal_wrapped(|ui| {
                    ui.label(
                        RichText::new(format!("Score {}", hud.score))
                            .family(crate::theme::strong_family())
                            .color(crate::theme::SIGNAL),
                    );
                    ui.label(RichText::new(format!("Wave {}", hud.wave)).small());
                    ui.label(RichText::new(format!("Lives {}", hud.lives)).small());
                    ui.label(
                        RichText::new(format!("Best {}", hud.high_score))
                            .weak()
                            .small(),
                    );
                });
                let prompt = if hud.game_over {
                    "Game over — press R or Restart game"
                } else if hud.waiting_launch {
                    "Press Space to launch ball"
                } else if hud.door_unlocked {
                    "Door unlocked! Hit the door to advance"
                } else {
                    "A/D or Arrows to steer · Camera hand/light supported"
                };
                ui.label(RichText::new(prompt).weak().small());
            });
    } else {
        ui.horizontal_wrapped(|ui| {
            if crate::theme::primary_button(ui, "Play Room Breaker")
                .on_hover_text(
                    "Launch the built-in room-aware breakout game across your mapped walls, \
                     portals, and doors",
                )
                .clicked()
            {
                if let Some(fid) = ui.ctx().memory(egui::Memory::focused) {
                    ui.ctx().memory_mut(|m| m.surrender_focus(fid));
                }
                editor.start_builtin_game();
                if editor.open_outputs.is_empty() {
                    actions.open_placed_outputs = true;
                }
            }
        });
        ui.label(
            RichText::new("Built-in arcade mode: bricks on walls, warp portals, unlockable door.")
                .weak()
                .small(),
        );
    }
}

/// The fold the game-engine controls live in: open in Studio mode, closed in Starter.
pub const DEV_SECTION: &str = "For game developers";
/// Takes a game's picture over Spout and maps it across the room.
pub const SPOUT_TOGGLE: &str = "Show a game's picture on the walls (Spout)";
/// Writes the room's layout for a game engine.
pub const STAGE_KIT: &str = "Export the room for game engines (Stage Kit)...";
/// Sends the camera's zones, points and hands to the game.
pub const STREAM_VISION: &str = "Send what the camera sees to the game (OSC)";

/// External game engines (Unity and the like): one plain line, then the controls in a fold.
fn external_section(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    ui.label(
        RichText::new(
            "Making your own game in Unity or another engine? It can draw on your walls and \
             hear what the room's camera sees.",
        )
        .weak()
        .small(),
    );
    let mode = state.ui_mode;
    super::super::studio_section(ui, "game-developers", DEV_SECTION, mode, |ui| {
        external_body(ui, editor, state, actions);
    });
}

/// External game engine (Unity / Spout + Stage Kit + Vision OSC) controls.
#[allow(clippy::too_many_lines)]
fn external_body(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    let standing = editor.game_standing();
    let cfg = editor.project.game.clone();
    let mut enabled = cfg.enabled;
    ui.horizontal_wrapped(|ui| {
        if ui
            .checkbox(&mut enabled, SPOUT_TOGGLE)
            .on_hover_text(
                "Your game sends its picture over Spout (a Windows way for apps to share \
                 video); lumap maps it across your surfaces",
            )
            .changed()
        {
            editor.toggle_game_mode(enabled);
        }
        if ui
            .button(STAGE_KIT)
            .on_hover_text(
                "Writes stage.json (where every surface is) and stage_template.png, so a Unity \
                 or other game lines its picture up with your room",
            )
            .clicked()
        {
            actions.export_stage_kit = true;
        }
    });

    if cfg.enabled && !standing.builtin_active {
        match standing.phase {
            GamePhase::Live => {
                let count = if cfg.surface_id.is_some() {
                    1
                } else {
                    editor.project.surfaces.len()
                };
                ui.colored_label(
                    crate::theme::SIGNAL,
                    format!(
                        "Receiving Spout \"{}\" across {count} surface(s).",
                        standing.sender
                    ),
                );
            }
            GamePhase::Fallback => {
                ui.label(
                    RichText::new(format!(
                        "Waiting for \"{}\": Ambient Mode is covering the wall.",
                        standing.sender
                    ))
                    .weak()
                    .small(),
                );
            }
            GamePhase::Waiting => {
                let msg = if standing.spout_available {
                    format!("Waiting for Spout sender \"{}\"…", standing.sender)
                } else {
                    "Spout receiver is active on Windows builds with the spout feature.".to_string()
                };
                ui.label(RichText::new(msg).weak().small());
            }
            GamePhase::Off => {}
        }
    }

    if let Some(dir) = &standing.last_export {
        ui.label(
            RichText::new(format!("Stage Kit saved to {}", dir.display()))
                .weak()
                .small(),
        );
    }

    ui.add_space(4.0);
    egui::Grid::new("lumap-game-settings")
        .num_columns(2)
        .spacing(egui::vec2(12.0, 4.0))
        .show(ui, |ui| {
            let sender_label = ui.label("Spout sender");
            let (resp, done) = draft_field(
                ui,
                &mut state.draft,
                "game-spout-sender",
                &cfg.spout_sender,
                140.0,
                lumap_core::game::DEFAULT_SPOUT_SENDER,
            );
            resp.labelled_by(sender_label.id)
                .on_hover_text("Exact Spout sender name published by your game");
            if let Some(sender) = done {
                editor.game_settings(|g| g.spout_sender = sender);
            }
            ui.end_row();

            let surface_label = ui.label("Game surface");
            let mut chosen = cfg.surface_id.clone();
            let chosen_text = chosen
                .as_deref()
                .unwrap_or("All surfaces (stage)")
                .to_string();
            egui::ComboBox::from_id_salt("lumap-game-surface")
                .selected_text(chosen_text)
                .width(140.0)
                .show_ui(ui, |ui| {
                    ui.selectable_value(&mut chosen, None, "All surfaces (stage)");
                    for s in &editor.project.surfaces {
                        ui.selectable_value(&mut chosen, Some(s.id.clone()), &s.id);
                    }
                })
                .response
                .labelled_by(surface_label.id)
                .on_hover_text("Map the full stage across all surfaces, or pick one surface");
            if chosen != cfg.surface_id {
                editor.game_settings(|g| g.surface_id = chosen);
            }
            ui.end_row();

            let osc_label = ui.label("Vision OSC port");
            let mut port = cfg.osc_port;
            if ui
                .add(egui::DragValue::new(&mut port).range(0..=65535))
                .labelled_by(osc_label.id)
                .on_hover_text(
                    "UDP port on localhost where lumap sends /lumap/zone and /lumap/point",
                )
                .changed()
            {
                editor.game_settings(|g| g.osc_port = port);
            }
            ui.end_row();
        });

    let mut fallback = cfg.fallback_to_ambient;
    if ui
        .checkbox(&mut fallback, "Fallback to Ambient when game closes")
        .on_hover_text("Show Ambient Mode instead of black if the game exits or disconnects")
        .changed()
    {
        editor.game_settings(|g| g.fallback_to_ambient = fallback);
    }

    let mut keep_focus = cfg.keep_game_focus;
    if ui
        .checkbox(&mut keep_focus, "Keep game window focused")
        .on_hover_text("Prevent projector output windows from stealing keyboard or gamepad focus")
        .changed()
    {
        editor.game_settings(|g| g.keep_game_focus = keep_focus);
    }

    let mut stream_vision = cfg.stream_vision;
    if ui
        .checkbox(&mut stream_vision, STREAM_VISION)
        .on_hover_text(
            "Tells the game where people and hands are, as OSC messages: /lumap/zone/*, \
             /lumap/point/0 and /lumap/hand/0, to the Vision OSC port",
        )
        .changed()
    {
        editor.game_settings(|g| g.stream_vision = stream_vision);
    }
}
