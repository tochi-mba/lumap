//! The switch for hands on the bar of a live show. It says in words how it stands, and it is on
//! this computer's screen only, never on a projector.

use crate::editor::Editor;
use crate::theme::PillTone;
use eframe::egui;

/// What the switch says while hands are followed.
pub const ON: &str = "Hands on";
/// What it says while they are not.
pub const OFF: &str = "Hands off";

/// The switch, in a live show only: while a show is made, *Try your hands* has it.
pub fn hands_pill(ui: &mut egui::Ui, editor: &mut Editor) {
    if !editor.show_mode {
        return;
    }
    let (text, tone, hover) = if editor.hands_on() {
        (
            ON,
            PillTone::Signal,
            "A hand in front of the camera can draw and make signs. Click to stop that: the \
             camera, a film and the keys go on as they are",
        )
    } else {
        (
            OFF,
            PillTone::Neutral,
            "No hand draws or makes a sign, in the next live show neither. Click to follow hands \
             again",
        )
    };
    let pill = crate::theme::interactive_pill(ui, text, tone).on_hover_text(hover);
    if pill.clicked() {
        let clock = editor.sources.time();
        editor.toggle_hands(clock);
    }
}
