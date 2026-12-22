//! The live tools in "For game developers": the Spout senders found on this PC, the frame rate
//! and size the game's picture arrives at, keeping `stage.json` in step with the room, and the
//! OSC monitor.

use super::super::super::Editor;
use super::soundtrack::OUTSIDE_MUSIC;
use crate::editor::web_page_ui::refuse_all_but_a_person;
use eframe::egui::{self, RichText};
use lumap_session::state::game_dev::OscDir;
use std::time::Instant;

/// Picks one of the Spout senders found on this PC.
pub const FOUND_SENDERS: &str = "Found Spout senders";
/// Keeps `stage.json` in the last export folder in step with the room.
pub const AUTO_SYNC: &str = "Auto-sync stage.json";
/// A person's yes to a game getting the beat and loudness of what this computer plays.
pub const HEAR_OTHERS: &str = "Listen to other programs";
/// Takes that yes back.
pub const STOP_HEAR_OTHERS: &str = "Stop sending what other programs play";
/// The list of what works of a game of one's own.
pub const CHECK_MY_GAME: &str = "Check my game";
/// The OSC monitor's fold.
pub const OSC_MONITOR: &str = "OSC monitor";
/// Forgets the monitor's lines.
pub const CLEAR_MONITOR: &str = "Clear OSC monitor";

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

/// Whose music the game gets the beat of: the way to other programs' while nobody has said yes
/// to that, and once somebody has, that it is on, the way to stop it, and why there is no beat
/// when one of them blocks being heard. Only a person's own press here is a yes.
pub fn music_for_games(ui: &mut egui::Ui, editor: &mut Editor) {
    let elsewhere = editor.game_on_another_computer();
    if editor.sends_heard_music() {
        let to = elsewhere.map_or_else(String::new, |place| {
            format!(" It goes to another computer: {place}.")
        });
        ui.label(
            RichText::new(format!(
                "On: a connected game gets the beat and loudness of what this computer plays.{to} \
                 It ends when you open another show."
            ))
            .small(),
        );
        if ui
            .button(STOP_HEAR_OTHERS)
            .on_hover_text(format!(
                "lumap goes on listening for this show's own looks. To stop that too, turn off \
                 '{OUTSIDE_MUSIC}' on the music card in Perform."
            ))
            .clicked()
        {
            editor.stop_sending_heard_music();
        }
        if let Some(notice) = editor.outside_music_notice() {
            ui.label(
                RichText::new(format!("{notice}, so the game gets no beat from it."))
                    .color(crate::theme::WARNING)
                    .small(),
            );
        }
        return;
    }
    let to = elsewhere.map_or_else(String::new, |place| {
        format!(" This game is on another computer, so they go there: {place}.")
    });
    ui.label(
        RichText::new(format!(
            "Games get the beat of lumap's songs only. Press the button for Spotify and others: a \
             connected game then gets the beat and loudness of what this computer plays, never \
             the sound.{to}"
        ))
        .weak()
        .small(),
    );
    if ui
        .add_enabled(!editor.show_mode, egui::Button::new(HEAR_OTHERS))
        .on_hover_text(
            "lumap listens to what this computer plays, and sends its beat and loudness to the \
             game until you stop it here, open another show or close lumap.",
        )
        .on_disabled_hover_text("The show is locked live: unlock it to change this.")
        .clicked()
        && !refuse_all_but_a_person(ui.ctx())
    {
        editor.send_heard_music();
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
