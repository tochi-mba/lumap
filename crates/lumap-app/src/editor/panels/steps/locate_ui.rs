//! One controller-locate row, the same wherever it is shown (the camera card, the scan
//! results, the controller card and the Room Lamp's Light Bridge): where the controller is
//! (located, not located yet, off, locating), what went wrong last time, and one button.
//! With lamps in the room it is about all of them: how many are located, one button that looks
//! for each in turn, and where each stands.

use super::super::super::scan::beacon::{describe_location, describe_place, BeaconView};
use super::super::super::Editor;
use super::super::Actions;
use crate::theme::{PillTone, SIGNAL, WARNING};
use eframe::egui::{self, RichText};

/// The button that finds the controller in the room from its light, on every card.
pub const LOCATE: &str = "Locate controller";

/// The same with one lamp in the room.
pub const LOCATE_LAMP: &str = "Locate the lamp";

/// The same with several lamps in the room.
pub const LOCATE_ALL: &str = "Locate all lamps";

/// The button that stops a locate that is running.
pub const CANCEL: &str = "Cancel locate";

/// Why [`LOCATE`] is greyed out.
pub const CONTROLLER_OFF: &str =
    "Turn the controller on (or plug it in) first: lumap finds it by its light.";

/// Why it is greyed out while a show runs.
pub const SHOW_RUNS: &str = "The show is running: stop it to locate the lamps.";

/// Where the controller stands, as the row's pill says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// A locate is running now.
    Locating,
    /// The room position is known (of every lamp).
    Located,
    /// The controller is on, but its room position is not known (or one lamp's is not).
    NotLocated,
    /// No controller is connected.
    Off,
}

impl Status {
    /// The words on the pill.
    #[must_use]
    pub fn label(self) -> &'static str {
        match self {
            Status::Locating => "Locating",
            Status::Located => "Located",
            Status::NotLocated => "Not located yet",
            Status::Off => "Controller off",
        }
    }
}

/// The controller's locate status in `editor`: with lamps chosen, theirs together.
#[must_use]
pub fn status(editor: &Editor) -> Status {
    if matches!(editor.game.beacon_view, Some(BeaconView::Running(_))) {
        return Status::Locating;
    }
    if editor.project.game.has_lamps() {
        let lamps = editor.room_lamps();
        if lamps.iter().all(|l| l.place.is_some()) {
            Status::Located
        } else if lamps.iter().any(|l| l.here && l.place.is_none()) {
            Status::NotLocated
        } else {
            // Those without a place are away: nothing to look for until one is switched on.
            Status::Off
        }
    } else if editor.project.game.controller_location.is_some() {
        Status::Located
    } else if editor.room_pad().connected {
        Status::NotLocated
    } else {
        Status::Off
    }
}

/// What the pill says: the status, or with several lamps how many of them have a place.
#[must_use]
pub fn pill_words(editor: &Editor) -> String {
    let now = status(editor);
    let lamps = editor.project.game.active_lamps().count();
    if lamps < 2 || now == Status::Locating {
        return now.label().into();
    }
    let placed = editor.project.game.active_lamps();
    let placed = placed.filter(|(_, l)| l.location.is_some()).count();
    if placed == 2 && lamps == 2 {
        "Both lamps located".into()
    } else if placed == lamps {
        format!("All {lamps} lamps located")
    } else {
        format!("{placed} of {lamps} lamps located")
    }
}

/// The button's words for the lamps there are.
#[must_use]
pub fn button_words(editor: &Editor) -> &'static str {
    match editor.project.game.active_lamps().count() {
        0 => LOCATE,
        1 => LOCATE_LAMP,
        _ => LOCATE_ALL,
    }
}

/// True when there is something to say about the controller: it is on, its position is
/// known, or a locate is running or just failed. Cards about the room show the row only then.
#[must_use]
pub fn worth_showing(editor: &Editor) -> bool {
    editor.room_pad().connected
        || editor.project.game.first_place().is_some()
        || editor.game.beacon_view.is_some()
}

/// The row: status pill, then the button, then where it is or why the last locate failed.
/// `why` says what the position is for on this card; it is the button's tooltip.
pub fn row(ui: &mut egui::Ui, editor: &Editor, actions: &mut Actions, why: &str) {
    pill_and_button(ui, editor, actions, why, false);
    failure(ui, editor);
    if editor.game.beacon_view.is_some() {
        return;
    }
    let weak = |ui: &mut egui::Ui, text: String| {
        ui.label(RichText::new(text).weak().small());
    };
    if editor.project.game.has_lamps() {
        for lamp in editor.room_lamps() {
            if let Some(place) = &lamp.place {
                weak(ui, describe_place(&lamp.name, place));
            }
        }
    } else if let Some(place) = &editor.project.game.controller_location {
        weak(ui, describe_location(place));
    }
}

/// The row over the controllers' own cards, which say where each stands: the status and the
/// button, standing out while there is a lamp to look for.
pub(super) fn next_step(ui: &mut egui::Ui, editor: &Editor, actions: &mut Actions) {
    let stands_out = status(editor) == Status::NotLocated;
    let why = "The room effects and the Light Bridge light the wall round each lamp.";
    pill_and_button(ui, editor, actions, why, stands_out);
    failure(ui, editor);
}

fn failure(ui: &mut egui::Ui, editor: &Editor) {
    if let Some(BeaconView::Failed(failed)) = &editor.game.beacon_view {
        ui.label(RichText::new(failed).color(WARNING).small());
    }
}

fn pill_and_button(
    ui: &mut egui::Ui,
    editor: &Editor,
    actions: &mut Actions,
    why: &str,
    stands_out: bool,
) {
    let now = status(editor);
    if now == Status::Locating {
        ui.ctx().request_repaint();
    }
    ui.horizontal_wrapped(|ui| {
        let tone = match now {
            Status::Locating | Status::Located => PillTone::Signal,
            Status::NotLocated | Status::Off => PillTone::Neutral,
        };
        crate::theme::pill_tone(ui, &pill_words(editor), tone);
        if let Some(BeaconView::Running(msg)) = &editor.game.beacon_view {
            ui.label(RichText::new(msg).color(SIGNAL).small());
            if ui
                .small_button(CANCEL)
                .on_hover_text("Stop looking. The lights go back to what they were.")
                .clicked()
            {
                actions.locate_controller = Some(false);
            }
            return;
        }
        let can = editor.lamps_to_look_for() && !editor.show_mode;
        let words = button_words(editor);
        let why_not = if editor.show_mode {
            SHOW_RUNS
        } else {
            CONTROLLER_OFF
        };
        let button = if stands_out {
            crate::theme::primary_button_enabled(ui, can, words, why_not)
        } else {
            ui.add_enabled(can, egui::Button::new(words).small())
                .on_disabled_hover_text(why_not)
        };
        let clicked = button
            .on_hover_text(format!(
                "Every controller's light goes dark, then each one's turns white for about a \
                 second while the camera finds it. {why}"
            ))
            .clicked();
        if clicked {
            actions.locate_controller = Some(true);
        }
    });
}
