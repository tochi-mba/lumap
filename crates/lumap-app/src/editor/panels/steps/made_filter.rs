//! A made show's own layers and looks (everything whose id starts `show-`) are driven by its
//! cues and are hidden from the lists you work in: Map's layers, Content's media and the
//! command palette. This is the switch that lists them again.

use super::super::super::Editor;
use super::super::PanelState;
use eframe::egui::{self, RichText};

/// The switch's label.
pub const LABEL: &str = "Show made show layers";

/// How many of projector `output`'s surfaces a made show added.
#[must_use]
pub fn made_on(editor: &Editor, output: &str) -> usize {
    editor
        .project
        .surfaces
        .iter()
        .filter(|s| s.output == output && lumap_core::autoshow::is_made(&s.id))
        .count()
}

/// The switch, shown while projector `output` has made layers to hide.
pub fn toggle(ui: &mut egui::Ui, editor: &Editor, state: &mut PanelState, output: &str) {
    let made = made_on(editor, output);
    if made == 0 {
        return;
    }
    ui.horizontal_wrapped(|ui| {
        ui.checkbox(&mut state.show_made, LABEL).on_hover_text(
            "The made show's own layers and looks are driven by its cues, so Map, Content and \
             the command palette leave them out. Tick to list them too.",
        );
        let text = if state.show_made {
            format!("{made} listed")
        } else {
            format!("{made} hidden")
        };
        ui.label(RichText::new(text).weak().small());
    });
}
