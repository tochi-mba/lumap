//! What *Sing to the door* has besides a look's own controls: the box that lets it hear the
//! room, what the microphone does now, and its big moment.

use super::room::moment;
use crate::editor::Editor;
use eframe::egui::{self, RichText};
use lumap_core::project::SourceKind;
use lumap_session::room_ear::{listens, LISTEN};
use std::time::Duration;

/// What the box promises, always in sight under it.
pub const PROMISE: &str = "The sound stays on this computer. Nothing is kept or sent.";
/// The live console's button that takes the yes back.
pub const STOP: &str = "Stop listening";
/// Said on the status line when the box is ticked.
const TICKED: &str =
    "Sing to the door listens through the microphone while it is on the wall. The sound stays on this computer.";

/// The section in the look's settings. Nothing for any other source.
pub fn section(ui: &mut egui::Ui, editor: &mut Editor, id: &str, kind: &SourceKind) {
    if !listens(kind) {
        return;
    }
    ui.separator();
    let mut on = editor.project.room_ear;
    if ui
        .checkbox(&mut on, LISTEN)
        .on_hover_text(
            "Opens this computer's microphone while a surface shows this look, for this show only. \
             A show somebody sends you never turns it on by itself.",
        )
        .changed()
    {
        editor.tick_room_ear(on);
        if editor.project.room_ear {
            editor.status = TICKED.into();
        }
    }
    hears(ui, editor);
    ui.label(RichText::new(PROMISE).weak().small());
    ui.label(
        RichText::new(
            "Point a controller at it and pull the trigger to pluck a note: higher up is a higher note.",
        )
        .weak()
        .small(),
    );
    moment::button(ui, editor, id);
}

/// What the microphone does now, drawn again as it changes.
fn hears(ui: &mut egui::Ui, editor: &Editor) {
    let hears = editor.room_ear_says();
    let mut text = RichText::new(hears.says).small();
    if hears.trouble {
        text = text.color(crate::theme::WARNING);
    }
    ui.label(text);
    if editor.project.room_ear {
        ui.ctx().request_repaint_after(Duration::from_millis(150));
    }
}

/// The live console's lines: that the microphone is on, what it hears, and the button that
/// stops it. Nothing while no look on the wall listens.
pub fn live(ui: &mut egui::Ui, editor: &mut Editor) {
    if !editor.wants_room_ear() {
        return;
    }
    crate::theme::section_header(ui, "Singing");
    hears(ui, editor);
    if ui
        .button(STOP)
        .on_hover_text(
            "Closes the microphone. Tick the box in the look's settings to listen again.",
        )
        .clicked()
    {
        editor.tick_room_ear(false);
    }
}
