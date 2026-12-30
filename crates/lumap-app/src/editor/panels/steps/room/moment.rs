//! *Big moment now*: the button that makes a room effect or a look do the thing that makes people look
//! up, in the effect's own controls and in the console of a live show. What it does, and when
//! it may not, is [`crate::editor::state::big_moment`]'s; an effect with no such moment has no
//! button.

use crate::editor::panels::midi_learn_button;
use crate::editor::state::big_moment::{address, Moment};
use crate::editor::Editor;
use eframe::egui::{self, RichText};
use lumap_core::midimap::MidiMode;
use std::time::{Duration, Instant};

/// The button in the controls of a room effect or a look.
pub const NOW: &str = "Big moment now";
/// The live console's button for every effect on the wall.
pub const EVERY: &str = "All of them at once";
/// What stands under a button while the wall does it.
const HAPPENING: &str = "Happening now.";
/// Why a button is grey while the wall does it.
const WAITS: &str = "It is happening now. Press again when it is over.";

/// Why `moment` cannot be asked for now.
fn why_not(moment: &Moment) -> Option<&'static str> {
    moment.cannot.or(moment.busy.then_some(WAITS))
}

/// Draws again soon while something happens, so that the button comes back by itself.
fn watch(ui: &egui::Ui, busy: bool) {
    if busy {
        ui.ctx().request_repaint_after(Duration::from_millis(100));
    }
}

/// The button of source `id`, with what will happen on the wall. Nothing for an effect or a look
/// that has no big moment.
pub(in crate::editor::panels) fn button(ui: &mut egui::Ui, editor: &mut Editor, id: &str) {
    let now = Instant::now();
    let Some(moment) = editor.moment(id, now) else {
        return;
    };
    watch(ui, moment.busy);
    let why = why_not(&moment);
    let to = address(id);
    ui.horizontal(|ui| {
        let pressed =
            crate::theme::primary_button_enabled(ui, why.is_none(), NOW, why.unwrap_or_default())
                .on_hover_text(format!(
                    "E asks everything on the wall that has one. From other apps: {to}"
                ))
                .clicked();
        if pressed {
            editor.press_moment(Some(id), now);
        }
        midi_learn_button(ui, editor, &to, MidiMode::Button);
    });
    let under = match moment.cannot {
        Some(why) => why,
        None if moment.busy => HAPPENING,
        None => moment.says,
    };
    ui.label(RichText::new(under).weak().small());
}

/// The live console's section: a button for each room effect on the wall that has a big moment.
/// Nothing while none has.
pub fn live(ui: &mut egui::Ui, editor: &mut Editor) {
    let now = Instant::now();
    let moments = editor.moments_on_the_wall(now);
    if moments.is_empty() {
        return;
    }
    watch(ui, moments.iter().any(|m| m.busy));
    crate::theme::section_header(ui, "Big moments");
    for moment in &moments {
        let r = ui
            .add_enabled(!moment.busy, egui::Button::new(moment.name.as_str()))
            .on_hover_text(moment.says)
            .on_disabled_hover_text(WAITS);
        let name = format!("Big moment of {}", moment.name);
        let ready = !moment.busy;
        r.widget_info(move || {
            egui::WidgetInfo::labeled(egui::accesskit::Role::Button, ready, &name)
        });
        if r.clicked() {
            editor.press_moment(Some(&moment.id), now);
        }
        if moment.busy {
            ui.label(RichText::new(HAPPENING).weak().small());
        }
    }
    if moments.len() > 1 {
        let ready = moments.iter().any(|m| !m.busy);
        if ui
            .add_enabled(ready, egui::Button::new(EVERY))
            .on_hover_text("The E key does this too.")
            .on_disabled_hover_text(WAITS)
            .clicked()
        {
            editor.press_moment(None, now);
        }
    }
}
