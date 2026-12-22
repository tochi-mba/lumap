//! The live tools in "For game developers": the Spout senders found on this PC, the frame rate
//! and size the game's picture arrives at, keeping `stage.json` in step with the room, and the
//! OSC monitor.

use super::super::super::Editor;
use super::super::camera_pill::TURN_ON;
use super::super::shell::Workspace;
use super::super::{Actions, PanelState};
use super::try_hand::{small_door, FOLLOW};
use eframe::egui::{self, RichText};
use lumap_session::hand_sight::HandSight;
use lumap_session::state::game_dev::OscDir;
use std::time::Instant;

/// Picks one of the Spout senders found on this PC.
pub const FOUND_SENDERS: &str = "Found Spout senders";
/// Keeps `stage.json` in the last export folder in step with the room.
pub const AUTO_SYNC: &str = "Auto-sync stage.json";
/// The list of what works of a game of one's own.
pub const CHECK_MY_GAME: &str = "Check my game";
/// The OSC monitor's fold.
pub const OSC_MONITOR: &str = "OSC monitor";
/// Forgets the monitor's lines.
pub const CLEAR_MONITOR: &str = "Clear OSC monitor";

/// Opens Rig, where a camera is chosen.
pub const CHOOSE_CAMERA: &str = "Choose a camera in Rig";

/// Under the box that sends the game what the camera sees: whether hands are followed for it,
/// or why not, with the button that mends it. Nothing shows while none are to be sent.
pub fn hands_state(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    if !editor.game_hears_hands() {
        return;
    }
    let Some(sight) = state.try_hand.news.as_ref().map(|n| n.sight.clone()) else {
        return;
    };
    let say = |ui: &mut egui::Ui, words: String| {
        ui.label(RichText::new(words).weak().small());
    };
    if state.camera_busy {
        say(ui, "The camera is off, so no hand is sent.".into());
        actions.camera_busy_toggle |= ui.button(TURN_ON).clicked();
    } else if editor.hands.off {
        say(ui, "Following hands is switched off.".into());
        if ui.button(FOLLOW).clicked() {
            editor.hands.off = false;
        }
    } else if sight.good() > 0 || sight == HandSight::NoHand {
        say(ui, format!("Following hands. {}", sight.words()));
    } else {
        say(ui, sight.words());
        match sight {
            HandSight::NoCamera => {
                if ui.button(CHOOSE_CAMERA).clicked() {
                    state.workspace = Workspace::Rig;
                }
            }
            // The window says what is missing and where to get it.
            HandSight::Missing(_) => small_door(ui),
            _ => {}
        }
    }
}

/// A menu of the Spout senders a running receiver has seen; picking one makes it the sender.
/// Nothing shows when none were seen (no receiver open, or not on Windows).
pub fn sender_picker(ui: &mut egui::Ui, editor: &mut Editor) {
    let found = lumap_sources::live_input::spout_senders();
    if found.is_empty() {
        return;
    }
    let current = editor.project.game.spout_sender.clone();
    let mut pick = None;
    egui::ComboBox::from_label(FOUND_SENDERS)
        .selected_text(if found.contains(&current) {
            current.clone()
        } else {
            format!("{} found", found.len())
        })
        .width(140.0)
        .show_ui(ui, |ui| {
            for name in &found {
                if ui.selectable_label(*name == current, name).clicked() {
                    pick = Some(name.clone());
                }
            }
        })
        .response
        .on_hover_text("Senders Spout sees on this PC while Game Mode is on");
    if let Some(name) = pick {
        editor.game_settings(|g| g.spout_sender = name);
    }
}

/// The size and frame rate the game's picture arrives at.
pub fn feed_readout(ui: &mut egui::Ui, editor: &Editor) {
    if !editor.project.game.enabled || editor.builtin_game_active() {
        return;
    }
    let text = match editor.game_feed(Instant::now()) {
        Some(r) if r.fps > 0.0 => format!("Feed {}x{} at {:.0} fps", r.width, r.height, r.fps),
        Some(r) => format!("Feed {}x{}, no new frames", r.width, r.height),
        None => "No frames from the game yet".to_string(),
    };
    ui.label(RichText::new(text).small());
}

/// What of a game in an engine works, and for what does not, what to do.
pub fn check_my_game(ui: &mut egui::Ui, editor: &Editor) {
    egui::CollapsingHeader::new(CHECK_MY_GAME)
        .id_salt("lumap-check-my-game")
        .show(ui, |ui| {
            if !editor.project.game.enabled {
                ui.label(
                    RichText::new(format!("First switch on: {}", super::game::SPOUT_TOGGLE))
                        .small(),
                );
                return;
            }
            let senders = lumap_sources::live_input::spout_senders();
            for check in editor.check_my_game(&senders, Instant::now()) {
                let state = if check.ok { "works" } else { "not yet" };
                ui.label(RichText::new(format!("{}: {state}", check.label)).small());
                if !check.ok {
                    ui.label(RichText::new(check.hint).weak().small());
                }
            }
        });
}

/// The auto-sync toggle: on, `stage.json` in the last export folder follows the room.
pub fn auto_sync(ui: &mut egui::Ui, editor: &mut Editor) {
    let can = editor.game.last_export.is_some();
    let mut on = editor.game.dev.auto_sync;
    if ui
        .add_enabled(can, egui::Checkbox::new(&mut on, AUTO_SYNC))
        .on_hover_text(
            "Rewrites stage.json in the kit's folder whenever surfaces, masks or roles change; \
             the starter scripts reload it",
        )
        .on_disabled_hover_text("Export the kit once first: it writes into that folder")
        .changed()
    {
        editor.set_stage_auto_sync(on);
    }
}

/// The OSC monitor: what came in on lumap's OSC port and what went to the game, newest last,
/// and why the game's OSC may not arrive.
pub fn monitor(ui: &mut egui::Ui, editor: &mut Editor) {
    if let Some(clash) = editor.game_osc_clash() {
        ui.colored_label(crate::theme::SIGNAL, clash);
    }
    egui::CollapsingHeader::new(OSC_MONITOR)
        .id_salt("lumap-game-osc-monitor")
        .show(ui, |ui| {
            let m = &editor.game.dev.monitor;
            ui.horizontal(|ui| {
                ui.label(
                    RichText::new(format!(
                        "In {}  Out {} (sent to the game: {})",
                        m.received, m.sent, editor.game.osc_sent
                    ))
                    .small(),
                );
            });
            egui::ScrollArea::vertical()
                .max_height(140.0)
                .stick_to_bottom(true)
                .show(ui, |ui| {
                    if m.lines().next().is_none() {
                        ui.label(RichText::new("Nothing yet").weak().small());
                    }
                    for line in m.lines() {
                        let way = match line.dir {
                            OscDir::In => "in ",
                            OscDir::Out => "out",
                        };
                        ui.label(
                            RichText::new(format!("{way} {} {}", line.address, line.args))
                                .monospace()
                                .small(),
                        );
                    }
                });
            if ui.button(CLEAR_MONITOR).clicked() {
                editor.game.dev.monitor.clear();
            }
        });
}
