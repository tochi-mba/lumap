//! Step 4, Show: the Game Mode card. Play a built-in room game ([`GameKind`])
//! right on your mapped surfaces, or export the Complete Game Kit for Unity, Godot and other engines
//! over Spout + OSC.

use super::super::super::state::game::GamePhase;
use super::super::super::Editor;
use super::super::{draft_field, missing, Actions, PanelState};
use eframe::egui::{self, RichText};
use lumap_core::arcade::{most_players, ArcadeHud, GameKind, NightMode};
use lumap_core::library::{self, Item, Kind};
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
    // Starting or restarting the game lets go of the focus so Space/Arrows drive it cleanly.
    builtin_section(ui, editor, state, actions);
    super::own_game::section(ui, editor, state, actions);
    ui.add_space(6.0);
    super::gamepad_ui::widget(ui, editor, actions);
    ui.add_space(6.0);
    ui.separator();
    ui.add_space(4.0);
    external_section(ui, editor, state);
}

/// Who is there, then the games to choose from or, while one plays, its buttons and its score.
fn builtin_section(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    super::game_launcher::people(ui, editor, &mut state.films);
    ui.add_space(4.0);
    if let Some(hud) = editor
        .builtin_game_hud()
        .filter(|_| editor.builtin_game_active())
    {
        running(ui, editor, &hud);
    } else {
        super::game_launcher::tiles(ui, editor, &mut state.films, actions);
        rounds_row(ui, editor);
        best_scores(ui, editor);
    }
    let mode = state.ui_mode;
    super::super::studio_section(ui, "game-sound", SOUND_FOLD, mode, |ui| {
        difficulty_row(ui, editor);
        sfx_volume(ui, editor);
    });
    // A camera that steers is not to be hidden behind a closed fold.
    let open = mode.is_studio() || editor.game.camera_plays;
    egui::CollapsingHeader::new(
        RichText::new(CAMERA_FOLD)
            .size(11.0)
            .color(crate::theme::MUTED),
    )
    .id_salt(("lumap-game-camera", open))
    .default_open(open)
    .show(ui, |ui| camera_and_room(ui, editor));
}

/// The buttons of the game that plays, and its score.
fn running(ui: &mut egui::Ui, editor: &mut Editor, hud: &ArcadeHud) {
    let title = hud.game.title();
    ui.horizontal_wrapped(|ui| {
        if hud.waiting_launch {
            let (label, hover) = if hud.joining.is_some() {
                let hover = "Starts with those who are in, without waiting for the others";
                (START_NOW, hover.to_string())
            } else {
                let label = hud.game.launch_label();
                (label, format!("{label} (Space or Enter)"))
            };
            if crate::theme::primary_button(ui, label)
                .on_hover_text(hover)
                .clicked()
            {
                editor.launch_builtin_game();
                editor.game.release_focus = true;
            }
        } else if editor.waiting_for_players().is_none() && !hud.game_over {
            let paused = editor.builtin_game_paused();
            let (label, hover) = if paused {
                (GO_ON, "Plays on from where it was paused")
            } else {
                (HOLD, "Holds everything still until you press Go on")
            };
            if ui.button(label).on_hover_text(hover).clicked() {
                editor.pause_builtin_game(!paused);
            }
        }
        next_game(ui, editor, hud.score > 0 && !hud.game_over);
        if crate::theme::danger_button(ui, "Stop game")
            .on_hover_text(format!("Stop {title} (or press Esc)"))
            .clicked()
        {
            editor.stop_builtin_game();
            return;
        }
        if super::arcade_banner::restart(ui, "Restart game", hud.score > 0) {
            editor.restart_builtin_game();
        }
    });
    ui.add_space(4.0);
    egui::Frame::new()
        .fill(crate::theme::RAISED)
        .corner_radius(egui::CornerRadius::same(6))
        .inner_margin(egui::Margin::same(8))
        .show(ui, |ui| {
            score_card(ui, hud);
            if let Some(notice) = editor.builtin_game_notice() {
                ui.label(RichText::new(format!("{title}: {notice}")).weak().small());
            }
        });
}

/// Goes on to the next game with everybody who is in this one. With a score on the wall it
/// asks first.
fn next_game(ui: &mut egui::Ui, editor: &mut Editor, scored: bool) {
    let next = editor.next_room_game().title();
    let hover = format!("{next} comes next, with everybody who plays now");
    let mut go = false;
    if scored {
        ui.menu_button(NEXT_GAME, |ui| {
            ui.label(format!(
                "{next} comes next. This round ends without a winner."
            ));
            if ui.button(NEXT_NOW).clicked() {
                go = true;
                ui.close();
            }
            if ui.button("Keep playing").clicked() {
                ui.close();
            }
        })
        .response
        .on_hover_text(hover);
    } else {
        go = ui.button(NEXT_GAME).on_hover_text(hover).clicked();
    }
    if go {
        editor.open_next_room_game();
    }
}

/// Playing with a hand or a light, and what the room scan adds.
fn camera_and_room(ui: &mut egui::Ui, editor: &mut Editor) {
    ui.checkbox(&mut editor.game.camera_plays, CAMERA_PLAYS)
        .on_hover_text(
            "The camera opens while a built-in game runs, and a hand or a small bright light it \
             sees moves your cursor when nothing else has for four seconds",
        );
    if editor.game.camera_plays {
        if let Some(why) = super::room::hands_missing() {
            ui.label(
                RichText::new(format!(
                    "A light can play, a hand cannot: hands cannot be followed here. {why}"
                ))
                .small(),
            );
        }
        if let Some(late) = editor.camera_play_warning() {
            ui.label(RichText::new(late).small());
        }
    }
    ui.checkbox(&mut editor.game.only_surfaces, ONLY_SURFACES)
        .on_hover_text(
            "Leaves out what the room scan found: the real ledges a ball lands on and the \
             clutter that stays dark. From the next game you start",
        );
}

/// The fold with how hard the games are and how they sound.
pub const SOUND_FOLD: &str = "Difficulty and sound";
/// The fold with playing through the camera and what the room scan adds.
pub const CAMERA_FOLD: &str = "Camera and room";
/// Holds the running game still.
pub const HOLD: &str = "Pause";
/// Lets it go on.
pub const GO_ON: &str = "Go on";
/// Ends the running game and opens the next with the same people.
pub const NEXT_GAME: &str = "Next game";
/// Does so although this one has a score.
pub const NEXT_NOW: &str = "End this round and go on";

/// Leaves the room scan's ledges and clutter out of the built-in games.
pub const ONLY_SURFACES: &str = "Use only my surfaces";
/// Lets a hand or a light the camera sees play the built-in games. Off until ticked.
pub const CAMERA_PLAYS: &str = "Steer with the camera";

/// Starts the game with those who are in, while the wall asks who plays.
pub const START_NOW: &str = "Start now";

/// The running game's score and what the player is to do next.
fn score_card(ui: &mut egui::Ui, hud: &ArcadeHud) {
    if let Some(join) = hud.joining {
        ui.label(
            RichText::new(join.words())
                .family(crate::theme::strong_family())
                .color(crate::theme::SIGNAL),
        );
        ui.label(RichText::new(hud.prompt()).weak().small());
        return;
    }
    ui.horizontal_wrapped(|ui| {
        ui.label(
            RichText::new(hud.headline())
                .family(crate::theme::strong_family())
                .color(crate::theme::SIGNAL),
        );
        for detail in hud.details() {
            ui.label(RichText::new(detail).small());
        }
        ui.label(
            RichText::new(format!("Best {}", hud.high_score))
                .weak()
                .small(),
        );
    });
    ui.label(RichText::new(hud.prompt()).weak().small());
}

/// How the rounds of the next game count.
pub const ROUNDS: &str = "Rounds";
/// The fold with the best scores of this computer.
pub const BEST_SCORES: &str = "Best scores";
/// Forgets them.
pub const CLEAR_SCORES: &str = "Clear the best scores";

/// One game, best of three, teams or a party of several games.
fn rounds_row(ui: &mut egui::Ui, editor: &mut Editor) {
    let mode = &mut editor.game.night;
    egui::ComboBox::from_label(ROUNDS)
        .selected_text(mode.label())
        .show_ui(ui, |ui| {
            for m in NightMode::ALL {
                ui.selectable_value(mode, m, m.label())
                    .on_hover_text(m.about());
            }
        })
        .response
        .on_hover_text(
            "Points that add up over several rounds, on a table on the wall where the next game \
             is chosen with a controller",
        );
}

/// The best scores of each game at the chosen difficulty, when there are any.
fn best_scores(ui: &mut egui::Ui, editor: &mut Editor) {
    if editor.game.scores.best.is_empty() {
        return;
    }
    let mut clear = false;
    ui.collapsing(BEST_SCORES, |ui| {
        let difficulty = editor.project.game.difficulty;
        for item in library::of(Kind::Game) {
            let Item::Game(kind) = item else {
                continue;
            };
            let scores = editor.game.scores.of(kind, difficulty);
            let scores: Vec<String> = scores.map(|s| s.to_string()).collect();
            if !scores.is_empty() {
                let words = format!("{}: {}", item.name(), scores.join(", "));
                ui.label(RichText::new(words).small());
            }
        }
        let hint = "For every game and every difficulty, on this computer";
        clear = ui.small_button(CLEAR_SCORES).on_hover_text(hint).clicked();
    });
    if clear {
        editor.clear_best_scores();
    }
}

/// How hard the built-in games play.
pub const DIFFICULTY: &str = "Game difficulty";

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
             In the other games: how fast they are, how long you have and how near is near enough.",
        );
    if chosen != current {
        editor.game_settings(|g| g.difficulty = chosen);
    }
}

/// The game sound effects' loudness.
pub const SFX_VOLUME: &str = "Game sound volume";

use crate::editor::panels::steps::game_launcher::CONNECT_OWN_GAME;
/// The narrowest a game's tile is drawn.
const TILE: f32 = 200.0;

/// The Arcade launcher: a tile for each built-in game with its Play button, then one for your
/// own game over Spout, in as many columns as the panel has room for.
fn launcher(ui: &mut egui::Ui, editor: &mut Editor, actions: &mut Actions) {
    let shelf_games: Vec<GameKind> = library::of(Kind::Game)
        .filter_map(|item| match item {
            Item::Game(kind) => Some(kind),
            _ => None,
        })
        .collect();
    let tiles: Vec<Option<GameKind>> = shelf_games
        .iter()
        .copied()
        .map(Some)
        .chain(std::iter::once(None))
        .collect();
    let held = editor.game.pads.pads.iter();
    let held = held.filter(|p| p.role.player().is_some()).count();
    // One button stands out: the first game that everybody with a controller can play.
    let suits = |kind: &GameKind| held <= usize::from(most_players(*kind));
    let first = shelf_games.iter().copied().find(suits);
    if held > 1 {
        let room = editor.room_for_players();
        ui.label(RichText::new(format!("Room for {room} on this wall")).small())
            .on_hover_text(
                "How many can play on your mapped surfaces without standing on each other. \
                 More may join: it is only a little crowded",
            );
    }
    let gap = ui.spacing().item_spacing.x;
    let room = ui.available_width();
    let columns = ((room + gap) / (TILE + gap)).floor().max(1.0);
    let width = (room - gap * (columns - 1.0)) / columns;
    for row in tiles.chunks(columns as usize) {
        ui.horizontal_top(|ui| {
            for game in row {
                match *game {
                    Some(kind) => {
                        let players = Some(for_whom(kind, held));
                        tile(ui, width, players, kind.blurb(), |ui| {
                            play_button(ui, editor, actions, kind, first == Some(kind));
                        });
                    }
                    None => tile(
                        ui,
                        width,
                        None,
                        "Unity or another engine, drawn on your walls over Spout.",
                        |ui| connect_button(ui, editor),
                    ),
                }
            }
        });
    }
}

/// How many can play `kind`, and how many of the `held` controllers that are on that means.
fn for_whom(kind: GameKind, held: usize) -> String {
    let most = usize::from(most_players(kind));
    let players = kind.players();
    match held {
        0 => players.to_string(),
        1 => format!("{players}. Your controller plays"),
        n if n <= most => format!("{players}. All {n} of your controllers play"),
        n => format!("{players}. {most} of your {n} controllers at a time"),
    }
}

/// One game in the launcher, `width` across: the button that names it, who can play it and a
/// line about it.
fn tile(
    ui: &mut egui::Ui,
    width: f32,
    players: Option<String>,
    blurb: &str,
    button: impl FnOnce(&mut egui::Ui),
) {
    const MARGIN: i8 = 8;
    egui::Frame::new()
        .fill(crate::theme::RAISED)
        .stroke(egui::Stroke::new(1.0, crate::theme::LINE))
        .corner_radius(egui::CornerRadius::same(6))
        .inner_margin(egui::Margin::same(MARGIN))
        .show(ui, |ui| {
            // The frame's margins and its line are part of the tile.
            ui.set_width((width - 2.0 * f32::from(MARGIN) - 2.0).max(40.0));
            ui.vertical(|ui| {
                button(ui);
                if let Some(players) = players {
                    ui.label(RichText::new(players).small());
                }
                ui.label(RichText::new(blurb).weak().small());
            });
        });
}

fn play_button(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    actions: &mut Actions,
    kind: GameKind,
    stands_out: bool,
) {
    let button = if stands_out {
        crate::theme::primary_button(ui, kind.play_label())
    } else {
        ui.button(kind.play_label())
    };
    if button.on_hover_text(kind.blurb()).clicked() {
        if editor.show_mode {
            crate::editor::panels::golive::ask_end_show_start_game(ui.ctx(), kind);
        } else {
            // Starting it lets go of the keyboard focus, so Space and the arrows reach the game.
            editor.start_room_game(kind);
            if editor.open_outputs.is_empty() {
                actions.open_placed_outputs = true;
            }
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

/// The step the game sound's volume waits for.
const UNMUTE: (&str, &str, &str) = (
    "Game sound is muted.",
    "Unmute the game sounds",
    "Turns off Mute game sounds, in the bar over the canvas.",
);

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
            .on_disabled_hover_text(
                "Game sound is muted: turn off Mute game sounds in the bar over the canvas",
            )
            .changed()
        {
            editor.set_game_sfx_volume(volume);
        }
    });
    if editor.game.sfx_muted
        && missing::fix_unless(ui, missing::in_show(editor), UNMUTE, "set how loud it is")
    {
        editor.set_game_sfx_muted(false);
    }
    ui.checkbox(&mut editor.game.pulse, PULSE).on_hover_text(
        "A soft beat under Room Breaker, Light Chase, Cool Wall and Paint the Room that quickens \
         towards the end. It stays out while your music plays.",
    );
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

/// Switches the games' own quiet beat.
pub const PULSE: &str = "Pulse under the games";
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
            "Making your own game or picture in Unity, TouchDesigner or another program? It can \
             draw on your walls and hear what the room's camera sees.",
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
                        "Receiving Spout \"{}\" across {surfaces}.",
                        standing.sender,
                        surfaces = lumap_core::words::count(count, "surface")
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
    super::game_dev_ui::check_my_game(ui, editor);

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
    super::smart_home_calls::game_notice(ui, editor);
    super::game_dev_ui::monitor(ui, editor);
}
