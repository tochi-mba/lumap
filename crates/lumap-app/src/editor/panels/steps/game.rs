//! Step 4, Show: the Game Mode card. Play a built-in room game (Room Breaker, Light Chase)
//! right on your mapped surfaces, or export the Complete Game Kit for Unity, Godot and other engines
//! over Spout + OSC.

use super::super::super::state::game::GamePhase;
use super::super::super::Editor;
use super::super::{draft_field, Actions, PanelState};
use eframe::egui::{self, RichText};
use lumap_core::arcade::{ArcadeHud, GameKind};
use lumap_sources::game_sfx::SfxRoute;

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

    // Starting or restarting the game lets go of the focus so Space/Arrows drive it cleanly.
    builtin_section(ui, editor, actions);
    ui.add_space(6.0);
    super::gamepad_ui::widget(ui, editor, actions);
    ui.add_space(6.0);
    ui.separator();
    ui.add_space(4.0);
    external_section(ui, editor, state);
}

/// The built-in games' launcher and, while one plays, its controls and live score.
fn builtin_section(ui: &mut egui::Ui, editor: &mut Editor, actions: &mut Actions) {
    if let Some(hud) = editor
        .builtin_game_hud()
        .filter(|_| editor.builtin_game_active())
    {
        let title = hud.game.title();
        ui.horizontal_wrapped(|ui| {
            if hud.waiting_launch {
                let (label, hover) = match hud.game {
                    GameKind::RoomBreaker => (
                        "Launch ball",
                        "Launch the ball from the paddle (Space or Enter)",
                    ),
                    GameKind::LightChase => (START_ROUND, "Start the clock (Space or Enter)"),
                };
                if crate::theme::primary_button(ui, label)
                    .on_hover_text(hover)
                    .clicked()
                {
                    editor.launch_builtin_game();
                    editor.game.release_focus = true;
                }
            }
            if crate::theme::danger_button(ui, "Stop game")
                .on_hover_text(format!("Stop {title} (or press Esc)"))
                .clicked()
            {
                editor.stop_builtin_game();
                return;
            }
            if ui
                .button("Restart game")
                .on_hover_text("Reset the score and start again (R)")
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
            .show(ui, |ui| score_card(ui, &hud));
    } else {
        launcher(ui, editor, actions);
    }
    sfx_volume(ui, editor);
    difficulty_row(ui, editor);
}

/// The running game's score and what the player is to do next.
fn score_card(ui: &mut egui::Ui, hud: &ArcadeHud) {
    ui.horizontal_wrapped(|ui| {
        let lead = match (hud.game, hud.rival_score) {
            (GameKind::LightChase, Some(p2)) => format!("P1 {}  P2 {p2}", hud.score),
            (GameKind::LightChase, None) => format!("Caught {}", hud.score),
            (GameKind::RoomBreaker, _) => format!("Score {}", hud.score),
        };
        ui.label(
            RichText::new(lead)
                .family(crate::theme::strong_family())
                .color(crate::theme::SIGNAL),
        );
        if let Some(secs) = hud.seconds_left {
            ui.label(RichText::new(format!("{}:{:02} left", secs / 60, secs % 60)).small());
        } else {
            ui.label(RichText::new(format!("Wave {}", hud.wave)).small());
            ui.label(RichText::new(format!("Lives {}", hud.lives)).small());
        }
        ui.label(
            RichText::new(format!("Best {}", hud.high_score))
                .weak()
                .small(),
        );
    });
    let prompt = match hud.game {
        GameKind::LightChase if hud.game_over => "Time! Press R or Restart game for another round",
        GameKind::RoomBreaker if hud.game_over => "Game over — press R or Restart game",
        GameKind::RoomBreaker if hud.waiting_launch => "Press Space to launch ball",
        GameKind::LightChase if hud.waiting_launch => {
            "Press Space to start: a pad in the Player 2 seat joins the race"
        }
        GameKind::RoomBreaker if hud.door_unlocked => "Door unlocked! Hit the door to advance",
        GameKind::RoomBreaker => "A/D or Arrows to steer · Camera hand/light supported",
        GameKind::LightChase => {
            "Arrows, WASD, the stick or the canvas move your ring · the pad buzzes as you close in"
        }
    };
    ui.label(RichText::new(prompt).weak().small());
}

/// How hard Room Breaker plays.
pub const DIFFICULTY: &str = "Room Breaker difficulty";

/// The difficulty picker (`/game/difficulty`), kept with the show. Changing it while the game
/// plays starts it again at wave 1.
fn difficulty_row(ui: &mut egui::Ui, editor: &mut Editor) {
    use lumap_core::arcade::Difficulty;
    let current = editor.project.game.difficulty;
    let mut chosen = current;
    egui::ComboBox::from_label(DIFFICULTY)
        .selected_text(current.label())
        .show_ui(ui, |ui| {
            for d in Difficulty::ALL {
                ui.selectable_value(&mut chosen, d, d.label());
            }
        })
        .response
        .on_hover_text(
            "Chill: a slow ball, a wide paddle, five lives and a faint line where the ball will \
             land. Normal: as Room Breaker always played. Arcade: faster, a narrower paddle. \
             In Light Chase: how fast the light runs and how near you must get to catch it.",
        );
    if chosen != current {
        editor.game_settings(|g| g.difficulty = chosen);
    }
}

/// Starts Room Breaker.
pub const PLAY_ROOM_BREAKER: &str = "Play Room Breaker";
/// Starts Light Chase.
pub const PLAY_LIGHT_CHASE: &str = "Play Light Chase";
/// Starts a Light Chase round's clock.
pub const START_ROUND: &str = "Start round";
/// Switches Game Mode (Spout) on from the launcher.
pub const CONNECT_OWN_GAME: &str = "Connect your own game";
/// The game sound effects' loudness.
pub const SFX_VOLUME: &str = "Game sound volume";

/// The Arcade launcher: a tile for each built-in game with its Play button, then one for your
/// own game over Spout.
fn launcher(ui: &mut egui::Ui, editor: &mut Editor, actions: &mut Actions) {
    ui.horizontal_wrapped(|ui| {
        for kind in GameKind::ALL {
            tile(ui, kind.title(), kind.blurb(), |ui| {
                play_button(ui, editor, actions, kind);
            });
        }
        tile(
            ui,
            "Your own game",
            "Unity or another engine, drawn on your walls over Spout.",
            |ui| connect_button(ui, editor),
        );
    });
}

/// One game in the launcher: its name, a line about it, and its button.
fn tile(ui: &mut egui::Ui, name: &str, blurb: &str, button: impl FnOnce(&mut egui::Ui)) {
    egui::Frame::new()
        .fill(crate::theme::RAISED)
        .stroke(egui::Stroke::new(1.0, crate::theme::LINE))
        .corner_radius(egui::CornerRadius::same(6))
        .inner_margin(egui::Margin::same(8))
        .show(ui, |ui| {
            ui.set_width(190.0);
            ui.vertical(|ui| {
                ui.label(RichText::new(name).family(crate::theme::strong_family()));
                ui.label(RichText::new(blurb).weak().small());
                ui.add_space(4.0);
                button(ui);
            });
        });
}

fn play_button(ui: &mut egui::Ui, editor: &mut Editor, actions: &mut Actions, kind: GameKind) {
    let (label, hover) = match kind {
        GameKind::RoomBreaker => (
            PLAY_ROOM_BREAKER,
            "Launch the built-in room-aware breakout game across your mapped walls, portals, \
             and doors",
        ),
        GameKind::LightChase => (
            PLAY_LIGHT_CHASE,
            "Chase a light across your mapped surfaces; the controller buzzes as you close in, \
             and a second pad races you",
        ),
    };
    if crate::theme::primary_button(ui, label)
        .on_hover_text(hover)
        .clicked()
    {
        // Starting it lets go of the keyboard focus, so Space and the arrows reach the game.
        editor.start_room_game(kind);
        if editor.open_outputs.is_empty() {
            actions.open_placed_outputs = true;
        }
    }
}

fn connect_button(ui: &mut egui::Ui, editor: &mut Editor) {
    let on = editor.project.game.enabled;
    let resp = ui
        .add_enabled(!on, egui::Button::new(CONNECT_OWN_GAME))
        .on_hover_text("Show the picture your game sends over Spout across your surfaces")
        .on_disabled_hover_text(
            "Game Mode (Spout) is already on: switch it off under For game developers",
        );
    if resp.clicked() {
        editor.toggle_game_mode(true);
    }
}

/// How loud the game's sound effects are, beside whichever launcher or score shows.
fn sfx_volume(ui: &mut egui::Ui, editor: &mut Editor) {
    ui.horizontal(|ui| {
        let label = ui.label(RichText::new(SFX_VOLUME).small());
        let mut volume = editor.game.sfx_volume;
        let muted = editor.game.sfx_muted;
        if ui
            .add_enabled(
                !muted,
                egui::Slider::new(&mut volume, 0.0..=1.0).show_value(false),
            )
            .labelled_by(label.id)
            .on_hover_text(
                "How loud the built-in games' sound effects play, apart from the show's sound",
            )
            .on_disabled_hover_text("Game sound is muted: Mute SFX in the bar over the canvas")
            .changed()
        {
            editor.set_game_sfx_volume(volume);
        }
    });
    ui.horizontal_wrapped(|ui| {
        let current = editor.game.sfx_route;
        let mut chosen = current;
        egui::ComboBox::from_label(SFX_ROUTE)
            .selected_text(current.label())
            .show_ui(ui, |ui| {
                for route in SfxRoute::ALL {
                    ui.selectable_value(&mut chosen, route, route.label());
                }
            })
            .response
            .on_hover_text(
                "Play the game's short sound effects on the room's speakers, or on the \
                 controller's own speaker. The controller needs to be plugged in by USB: over \
                 Bluetooth Windows gives it no speaker to play on.",
            );
        if chosen != current {
            editor.set_game_sfx_route(chosen);
        }
    });
    if let Some(note) = editor.game.sfx_route_note.clone() {
        ui.label(RichText::new(note).weak().small());
    }
}

/// Chooses where the game's sound effects play.
pub const SFX_ROUTE: &str = "Game sounds";

/// The fold the game-engine controls live in: open in Studio mode, closed in Starter.
pub const DEV_SECTION: &str = "For game developers";
/// Takes a game's picture over Spout and maps it across the room.
pub const SPOUT_TOGGLE: &str = "Show a game's picture on the walls (Spout)";
/// Sends the camera's zones, points and hands to the game.
pub const STREAM_VISION: &str = "Send what the camera sees to the game (OSC)";

/// External game engines (Unity and the like): one plain line, then the controls in a fold.
fn external_section(ui: &mut egui::Ui, editor: &mut Editor, state: &mut PanelState) {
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
        external_body(ui, editor, state);
    });
}

/// External game engine (Unity / Godot over Spout, the Complete Game Kit, Vision OSC) controls.
#[allow(clippy::too_many_lines)]
fn external_body(ui: &mut egui::Ui, editor: &mut Editor, state: &mut PanelState) {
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
        super::game_kit::open_button(ui, state);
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
        super::game_dev_ui::feed_readout(ui, editor);
    }

    if let Some(dir) = &standing.last_export {
        ui.label(
            RichText::new(format!("Game kit saved to {}", dir.display()))
                .weak()
                .small(),
        );
    }
    super::game_dev_ui::auto_sync(ui, editor);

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
    super::game_dev_ui::sender_picker(ui, editor);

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
    super::game_dev_ui::monitor(ui, editor);
}
