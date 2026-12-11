//! Lab-initiated wall checks inside Setup -> Projector inspector (`"Check its position"`,
//! `"Scan this projector"`, `"Test pattern"` menu).

use super::super::super::scan::Kind;
use super::super::super::Editor;
use super::super::{Actions, PanelState};
use eframe::egui::{self, RichText};
use lumap_control::lab::Pattern;

/// Renders `"Check its position"`, `"Scan this projector"`, `"Check glare"`, `"Test pattern"`,
/// and any detected glare/stray-light spots with one-click `"Dim"` / `"Mask"` fixes.
pub(super) fn section(
    ui: &mut egui::Ui,
    editor: &Editor,
    state: &PanelState,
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
        if ui
            .add_enabled(scanned, egui::Button::new("Check glare"))
            .on_hover_text("Photograph white/dark frames to flag 80x80 glare spots and stray light")
            .on_disabled_hover_text("Scan this projector first to map glare back to pixels")
            .clicked()
        {
            actions.glare_check = Some(id.to_string());
        }
    });
    if let Some(report) = state.glare_reports.get(id) {
        if report.spots.is_empty() {
            ui.label(
                RichText::new(format!(
                    "Glare check clean (peak {:.0}% window, {:.1}% stray)",
                    report.max_window_luma * 100.0,
                    report.stray_fraction * 100.0
                ))
                .weak()
                .small(),
            );
        } else {
            for spot in &report.spots {
                ui.horizontal_wrapped(|ui| {
                    let target_lbl = spot.surface_id.as_deref().unwrap_or("outside surfaces");
                    ui.label(
                        RichText::new(format!(
                            "{} on {} (peak {:.0}%)",
                            spot.kind.name(),
                            target_lbl,
                            spot.peak_luma * 100.0
                        ))
                        .color(crate::theme::LIVE)
                        .small(),
                    );
                    if let Some(sid) = &spot.surface_id {
                        if ui.small_button("Dim").clicked() {
                            actions.glare_dim = Some(sid.clone());
                        }
                    }
                    if let Some(norm) = spot.projector_norm_rect {
                        if ui.small_button("Mask").clicked() {
                            actions.glare_mask =
                                Some((id.to_string(), spot.surface_id.clone(), norm));
                        }
                    }
                });
            }
        }
    }
}
