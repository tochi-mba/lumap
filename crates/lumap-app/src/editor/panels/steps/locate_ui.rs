//! One controller-locate row, the same wherever it is shown (the camera card, the scan
//! results, the controller card and the Room Lamp's Light Bridge): where the controller is
//! (located, not located yet, off, locating), what went wrong last time, and one button.
//! With several controllers it is about the room pad (the room lamp pad, else Player 1).

use super::super::super::scan::beacon::{describe_location, BeaconView};
use super::super::super::Editor;
use super::super::Actions;
use crate::theme::{PillTone, LIVE, SIGNAL};
use eframe::egui::{self, RichText};

/// The button that finds the controller in the room from its light, on every card.
pub const LOCATE: &str = "Locate controller";

/// The button that stops a locate that is running.
pub const CANCEL: &str = "Cancel locate";

/// Why [`LOCATE`] is greyed out.
pub const CONTROLLER_OFF: &str =
    "Turn the controller on (or plug it in) first: lumap finds it by its light.";

/// Where the controller stands, as the row's pill says it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Status {
    /// A locate is running now.
    Locating,
    /// The room position is known.
    Located,
    /// The controller is on, but its room position is not known.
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

/// The controller's locate status in `editor`.
#[must_use]
pub fn status(editor: &Editor) -> Status {
    if matches!(editor.game.beacon_view, Some(BeaconView::Running(_))) {
        Status::Locating
    } else if editor.project.game.controller_location.is_some() {
        Status::Located
    } else if editor.room_pad().connected {
        Status::NotLocated
    } else {
        Status::Off
    }
}

/// The room lamp pad's card when it is another pad than Player 1.
fn room_pad_view(editor: &Editor) -> Option<&lumap_session::state::pads::PadView> {
    let pads = &editor.game.pads;
    if !pads.room_is_separate() {
        return None;
    }
    pads.lookup.room.and_then(|i| pads.pads.get(i))
}

/// True when there is something to say about the controller: it is on, its position is
/// known, or a locate is running or just failed. Cards about the room show the row only then.
#[must_use]
pub fn worth_showing(editor: &Editor) -> bool {
    editor.room_pad().connected
        || editor.project.game.controller_location.is_some()
        || editor.game.beacon_view.is_some()
}

/// The row: status pill, then the button, then where it is or why the last locate failed.
/// `why` says what the position is for on this card; it is the button's tooltip.
pub fn row(ui: &mut egui::Ui, editor: &Editor, actions: &mut Actions, why: &str) {
    let now = status(editor);
    if now == Status::Locating {
        ui.ctx().request_repaint();
    }
    ui.horizontal_wrapped(|ui| {
        let tone = match now {
            Status::Locating | Status::Located => PillTone::Signal,
            Status::NotLocated | Status::Off => PillTone::Neutral,
        };
        crate::theme::pill_tone(ui, now.label(), tone);
        // With a separate room lamp pad, that is the controller located (see `state::pads`).
        if let Some(pad) = room_pad_view(editor) {
            ui.label(
                RichText::new(format!("Locates {}", pad.label))
                    .weak()
                    .small(),
            );
        }
        if let Some(BeaconView::Running(msg)) = &editor.game.beacon_view {
            ui.label(RichText::new(*msg).color(SIGNAL).small());
            if ui
                .small_button(CANCEL)
                .on_hover_text("Stop looking for the controller")
                .clicked()
            {
                actions.locate_controller = Some(false);
            }
        } else if ui
            .add_enabled(
                editor.room_pad().connected,
                egui::Button::new(LOCATE).small(),
            )
            .on_hover_text(format!(
                "The controller's light goes dark, then white, for about a second while the \
                 camera finds it. {why}"
            ))
            .on_disabled_hover_text(CONTROLLER_OFF)
            .clicked()
        {
            actions.locate_controller = Some(true);
        }
    });
    match (
        &editor.game.beacon_view,
        &editor.project.game.controller_location,
    ) {
        (Some(BeaconView::Failed(failed)), _) => {
            ui.label(RichText::new(failed).color(LIVE).small());
        }
        (None, Some(loc)) => {
            ui.label(RichText::new(describe_location(loc)).weak().small());
        }
        _ => {}
    }
}
