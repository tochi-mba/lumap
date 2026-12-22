//! The AI Companion card's list of what the companion remembers. It is for reading only: a name
//! is changed where it was given, on its surface.

use super::super::super::Editor;
use eframe::egui::{self, RichText};
use lumap_core::companion::memory::place_names;

/// The folded list, with how many things are in it beside its name.
pub(super) fn remembers(ui: &mut egui::Ui, editor: &Editor) {
    let lines = place_names(&editor.project);
    egui::CollapsingHeader::new(format!("What it remembers ({})", lines.len()))
        .id_salt("lumap-companion-remembers")
        .default_open(false)
        .show(ui, |ui| {
            if lines.is_empty() {
                ui.label(
                    RichText::new(
                        "Nothing yet. Select a surface in Design and give it a name under Also \
                         called: the companion then knows it by that name.",
                    )
                    .weak()
                    .small(),
                );
                return;
            }
            for line in &lines {
                ui.label(RichText::new(line).small());
            }
            ui.label(
                RichText::new(
                    "Kept with this show. An AI that answers for the companion can read \
                     these too.",
                )
                .weak()
                .small(),
            );
        });
}
