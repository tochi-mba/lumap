//! Lab-initiated wall checks inside Setup -> Projector inspector (`"Check its position"`,
//! `"Scan this projector"`, `"Test pattern"` menu).

use super::super::super::scan::Kind;
use super::super::super::Editor;
use super::super::Actions;
use eframe::egui;
use lumap_control::lab::Pattern;

/// Renders `"Check its position"`, `"Scan this projector"`, and `"Test pattern"` menu inside the
/// projector inspector's Wall checks section.
pub(super) fn section(
    ui: &mut egui::Ui,
    editor: &Editor,
    id: &str,
    scanned: bool,
    actions: &mut Actions,
) {
    crate::theme::section_header(ui, "Wall checks");
    ui.horizontal_wrapped(|ui| {
        if ui
            .add_enabled(scanned, egui::Button::new("Check its position"))
            .on_hover_text("Project white and black and check this projector against its scan")
            .on_disabled_hover_text("Scan this projector first to check its position")
            .clicked()
        {
            actions.check_placed_one = Some(id.to_string());
        }
        if ui
            .button("Scan this projector")
            .on_hover_text("Run a room scan for this projector only")
            .clicked()
        {
            actions.scan = Some((Kind::Full, Some(id.to_string())));
        }
        let pattern_menu = ui.menu_button("Test pattern", |ui| {
            let wall_free = editor.wall_can_be_borrowed();
            for (lbl, pat) in [
                (
                    "White",
                    Some(Pattern::Solid {
                        rgb: [255, 255, 255],
                    }),
                ),
                ("Black", Some(Pattern::Solid { rgb: [0, 0, 0] })),
                ("Checker", Some(Pattern::Checker { size: 64 })),
                ("Grid", Some(Pattern::Grid)),
                ("Clear", Some(Pattern::Clear)),
            ] {
                if ui
                    .add_enabled(wall_free, egui::Button::new(lbl))
                    .on_disabled_hover_text(
                        "A live show is running — wait for it to end or leave show mode",
                    )
                    .clicked()
                {
                    actions.test_pattern = Some((id.to_string(), pat));
                    ui.close();
                }
            }
        });
        pattern_menu
            .response
            .on_hover_text("Project a full-screen test pattern on this projector");
    });
}
