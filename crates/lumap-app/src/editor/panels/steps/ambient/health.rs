//! *Room health* in the Ambient card: one quiet line while all is well, and otherwise what the
//! room cannot do now, each with what to do about it.

use crate::editor::Editor;
use eframe::egui::{self, RichText};

/// The line under the room's switch.
pub(super) fn line(ui: &mut egui::Ui, editor: &Editor) {
    show(ui, &editor.room_health());
}

fn show(ui: &mut egui::Ui, lines: &[String]) {
    if lines.is_empty() {
        ui.label(
            RichText::new("Room health: all well")
                .small()
                .color(crate::theme::MUTED),
        )
        .on_hover_text(
            "lumap watches what the room lives on: this computer's notifications, music and \
             Wi-Fi, the weather, the saved scene, and that the projector stays on. When one of \
             them stops, lumap starts it again; if it stays away, it is said here and never on \
             the wall.",
        );
    } else {
        trouble(ui, lines);
    }
}

/// What is wrong, or nothing at all: for where there is no room to say that all is well.
pub(super) fn trouble(ui: &mut egui::Ui, lines: &[String]) {
    let what = match lines.len() {
        0 => return,
        1 => "Room health: 1 thing needs a look".to_string(),
        n => format!("Room health: {n} things need a look"),
    };
    ui.label(RichText::new(what).strong().color(crate::theme::WARNING));
    for line in lines {
        ui.add(egui::Label::new(RichText::new(line).small()).wrap());
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use egui_kittest::kittest::Queryable;
    use egui_kittest::Harness;
    use lumap_core::project::demo_project;

    #[test]
    fn a_well_room_says_so_quietly_and_trouble_says_what_to_do() {
        let harness = Harness::new_ui(|ui| show(ui, &[]));
        assert!(harness
            .query_by_label_contains("Room health: all well")
            .is_some());
        let harness = Harness::new_ui(|ui| trouble(ui, &[]));
        assert!(harness.query_by_label_contains("Room health").is_none());
        let two = ["First.".to_string(), "Second.".to_string()];
        let harness = Harness::new_ui(|ui| show(ui, &two));
        assert!(harness
            .query_by_label_contains("Room health: 2 things need a look")
            .is_some());
        assert!(harness.query_by_label_contains("Second.").is_some());
    }

    #[test]
    fn a_damaged_room_file_is_said_in_the_ambient_card() {
        let dir = tempfile::tempdir().unwrap();
        let file = dir.path().join("ambient-room.toml");
        std::fs::write(&file, "ambient = [").unwrap();
        let mut editor = Editor::new(demo_project(), None);
        editor.use_room_file(file);
        let mut actions = crate::editor::panels::Actions::default();
        // The card's headings are set in the theme's own fonts.
        let mut themed = false;
        let harness = Harness::new_ui(|ui| {
            if !std::mem::replace(&mut themed, true) {
                crate::theme::apply(ui.ctx());
            }
            super::super::card(ui, &mut editor, &mut actions);
        });
        assert!(harness
            .query_by_label_contains("The damaged file is kept as")
            .is_some());
    }
}
