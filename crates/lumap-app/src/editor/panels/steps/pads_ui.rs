//! The controller card's list of controllers: what there is now and what to do next in plain
//! words, one card for each controller ([`super::pad_card`]), and one for each the show has a
//! part for that is not here. One controller on its own gets one plain card.

use super::super::super::lamp_marks;
use super::super::super::scan::beacon::BeaconView;
use super::super::super::Editor;
use super::super::Actions;
use super::locate_ui::{self, Status};
use super::pad_card;
use crate::theme::{MUTED, SIGNAL, WARNING};
use eframe::egui::{self, RichText};
use lumap_core::arcade::{most_players, GameKind};
use lumap_core::haptics::ControllerRole;
use lumap_session::state::pads::{listed, PadView};

/// The section's heading.
pub const CONTROLLERS: &str = "Controllers and roles";
/// Shown with no controller in the list.
pub const NO_CONTROLLERS: &str = "No controller connected.";
/// What to do about it.
pub const SWITCH_ONE_ON: &str =
    "Press the PS or Xbox button on one, or plug it in: it shows up here by itself.";
/// The checkbox that lets tilting the controller steer the game.
pub const TILT_STEERS: &str = "Tilt the controller to steer";
/// Over the list while there are several controllers and no lamp.
pub const CAN_BE_LAMPS: &str = "Any of them can stand in the room as a lamp: it glows with the \
     show and lights the wall round it. Press Use as a lamp on its card.";
/// Over the list while every controller is something else than a player.
pub const NOBODY_PLAYS: &str = "No controller is left to play with. The keyboard still plays \
     (arrow keys and Space), or press Play with it on one.";
/// Over the list while a show runs.
pub const SHOW_RUNS: &str = "The show is running: every controller keeps its part until it stops.";
/// Over the list while a lamp has no place yet.
pub const STAND_THEM: &str = "Stand the lamps where the camera sees their lights. lumap then \
     lights one at a time and finds it. Without a camera, press Place the lamps and point each \
     one at its spot.";
/// Over the list while nobody can tell which Xbox controller is which.
pub const WHICH_IS_WHICH: &str = "Windows does not say which Xbox controller is which. Press a \
     button on each: if the wrong card lights up, swap them there.";
/// Stops putting a lamp in its place by hand.
pub const STOP_PLACING: &str = "Stop placing";
/// The controller being placed points at the middle of the picture now.
pub const RECENTRE: &str = "Recentre";
/// Under the placing line while the gyro of the controller was never seen at rest.
pub const STEADY_IT: &str = "If the ring drifts by itself, lay the controller down for two \
     seconds.";
/// Over the cards of the controllers that are not here.
pub const AWAY: &str = "Not here now";

/// How many controllers there are and what they do: "4 controllers: 2 to play with, 2 lamps".
#[must_use]
pub fn summary(pads: &[PadView]) -> String {
    let count = |f: fn(ControllerRole) -> bool| pads.iter().filter(|p| f(p.role)).count();
    let mut parts = Vec::new();
    match count(|r| r.player().is_some()) {
        0 => {}
        n => parts.push(format!("{n} to play with")),
    }
    match count(|r| r == ControllerRole::RoomLamp) {
        0 => {}
        1 => parts.push("1 lamp".into()),
        n => parts.push(format!("{n} lamps")),
    }
    match count(|r| r == ControllerRole::ShowRemote) {
        0 => {}
        1 => parts.push("1 show remote".into()),
        n => parts.push(format!("{n} show remotes")),
    }
    match count(|r| r == ControllerRole::Off) {
        0 => {}
        n => parts.push(format!("{n} not used")),
    }
    let many = if pads.len() == 1 {
        "1 controller".to_string()
    } else {
        format!("{} controllers", pads.len())
    };
    format!("{many}: {}", parts.join(", "))
}

/// Which controllers play when there are more players than the game takes: in the running game,
/// or in any of the built-in ones.
#[must_use]
pub fn who_plays(editor: &Editor) -> Option<String> {
    let roster = &editor.game.pads;
    let there = roster.pads.iter().filter(|p| p.role.player().is_some());
    let there = there.count();
    let running = editor.builtin_game_kind();
    let any = || GameKind::ALL.into_iter().map(most_players).max();
    let most = running.map(most_players).or_else(any).unwrap_or(1);
    let playing = roster.players(most);
    if there <= playing.len() || playing.is_empty() {
        return None;
    }
    let names: Vec<&str> = playing.iter().map(|(_, p)| p.label.as_str()).collect();
    let names = listed(&names);
    let verb = if playing.len() == 1 { "plays" } else { "play" };
    Some(match running {
        Some(kind) => format!(
            "{names} {verb} {}. The others take over when a place is free.",
            kind.title()
        ),
        None => format!(
            "A built-in game takes up to {most}: {names} {verb}, and the others take over when \
             a place is free."
        ),
    })
}

/// Whether the list is for several controllers: more than one here, a lamp chosen, or one the
/// show has a part for that is not here. One controller doing everything needs none of it.
#[must_use]
pub fn several(editor: &Editor) -> bool {
    editor.game.pads.pads.len() > 1
        || editor.project.game.has_lamps()
        || !editor.pads_away().is_empty()
}

/// Draws the controllers' cards and the setup hints.
pub fn section(ui: &mut egui::Ui, editor: &mut Editor, actions: &mut Actions) {
    crate::theme::section_header(ui, CONTROLLERS);
    let mut pads = editor.game.pads.pads.clone();
    // Always in the order of their numbers, so a card stays where it was whatever is switched
    // on, off or given another part.
    pads.sort_by_key(|p| editor.game.pads.book.number(&p.id));
    let several = several(editor);
    if pads.is_empty() && !editor.game.gamepad_state.connected {
        crate::theme::empty_state(ui, NO_CONTROLLERS, SWITCH_ONE_ON);
    }
    if several {
        now_and_next(ui, editor, actions, &pads);
    } else {
        placing_row(ui, editor);
    }
    for pad in &pads {
        pad_card::card(ui, editor, actions, pad, !several);
    }
    let away = editor.pads_away();
    if !away.is_empty() {
        ui.add_space(4.0);
        ui.label(RichText::new(AWAY).small().strong());
        for (id, role) in away {
            pad_card::away(ui, editor, &id, role);
        }
    }
    let mut tilt = editor.project.game.tilt_steer;
    if ui
        .checkbox(&mut tilt, TILT_STEERS)
        .on_hover_text(
            "Tilting a DualSense or DualShock 4 sideways steers the paddle like its left stick \
             (/game/tilt). Shaking the show remote fires the rules' Controller shaken.",
        )
        .changed()
    {
        editor.game_settings(|g| g.tilt_steer = tilt);
    }
    for hint in editor.game.pads.hints.clone() {
        ui.label(RichText::new(hint).weak().small());
    }
}

/// What to do to place the lamp whose turn it is, with Recentre and Stop. `false`, and nothing
/// drawn, while none is being placed.
pub(super) fn placing_row(ui: &mut egui::Ui, editor: &mut Editor) -> bool {
    let Some(hint) = editor.placing_hint() else {
        return false;
    };
    ui.label(RichText::new(hint).color(SIGNAL));
    let points = editor.placing_points();
    let id = lamp_marks::placing(editor);
    let mut pointers = editor.controller_pointers().into_iter();
    if pointers.any(|p| Some(&p.id) == id.as_ref() && !p.calibrated) {
        ui.label(RichText::new(STEADY_IT).small().color(MUTED));
    }
    ui.horizontal_wrapped(|ui| {
        if points
            && ui
                .small_button(RECENTRE)
                .on_hover_text(
                    "Point the controller at the middle of the picture first: the ring goes \
                     there. Pressing one of its sticks in does the same.",
                )
                .clicked()
        {
            editor.recentre_placing();
        }
        if ui
            .small_button(STOP_PLACING)
            .on_hover_text("Lamps that were placed already keep their places")
            .clicked()
        {
            editor.stop_placing();
        }
    });
    true
}

/// What the controllers are doing, then the one thing to do next.
fn now_and_next(ui: &mut egui::Ui, editor: &mut Editor, actions: &mut Actions, pads: &[PadView]) {
    if !pads.is_empty() {
        ui.label(RichText::new(summary(pads)).strong());
    }
    if editor.show_mode {
        ui.label(RichText::new(SHOW_RUNS).small().color(MUTED));
        return;
    }
    if pads.iter().any(|p| editor.pad_in_doubt(&p.id)) {
        ui.label(RichText::new(WHICH_IS_WHICH).small().color(WARNING));
    }
    if placing_row(ui, editor) {
        return;
    }
    let running = matches!(editor.game.beacon_view, Some(BeaconView::Running(_)));
    if editor.project.game.has_lamps() || running {
        if !running && locate_ui::status(editor) == Status::NotLocated {
            ui.label(RichText::new(STAND_THEM).small().color(MUTED));
        }
        locate_ui::next_step(ui, editor, actions);
    } else if pads.len() > 1 {
        ui.label(RichText::new(CAN_BE_LAMPS).small().color(MUTED));
    }
    if !pads.is_empty() && pads.iter().all(|p| p.role.player().is_none()) {
        ui.label(RichText::new(NOBODY_PLAYS).small().color(MUTED));
    }
    if let Some(words) = who_plays(editor) {
        ui.label(RichText::new(words).small().color(MUTED));
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumap_sources::live_input::gamepad::GamepadState;

    fn pad(role: ControllerRole) -> PadView {
        PadView {
            id: "mac:01".into(),
            label: "Pad 1".into(),
            via: "DS4Windows UDP",
            role,
            auto: true,
            state: GamepadState::default(),
            rumble_slot: None,
            light: None,
        }
    }

    #[test]
    fn the_summary_counts_what_the_controllers_do() {
        use ControllerRole::{Off, RoomLamp, ShowRemote};
        assert_eq!(
            summary(&[pad(ControllerRole::Player1)]),
            "1 controller: 1 to play with"
        );
        let mixed = [
            pad(ControllerRole::Player1),
            pad(RoomLamp),
            pad(ControllerRole::Player2),
            pad(RoomLamp),
            pad(ShowRemote),
            pad(Off),
        ];
        assert_eq!(
            summary(&mixed),
            "6 controllers: 2 to play with, 2 lamps, 1 show remote, 1 not used"
        );
        assert_eq!(summary(&[pad(RoomLamp)]), "1 controller: 1 lamp");
    }
}
