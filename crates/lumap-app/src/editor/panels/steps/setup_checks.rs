//! Wall checks inside Setup -> Projector inspector: `"Did it move?"`,
//! `"Scan this projector"`, `"Check glare"`, and what the glare check found, in plain words.
//! Test patterns are not here: the one picker for them is in the inspector's Calibration
//! section.

use super::super::super::scan::Kind;
use super::super::{Actions, PanelState};
use eframe::egui::{self, RichText};
use lumap_vision::glare::GlareKind;

/// A brightness the camera measured, `0..=1`, as a whole percentage.
fn percent(level: f32) -> f32 {
    (level * 100.0).round()
}

/// What a glare check that found nothing says: that, and how close it came.
fn glare_clean_words(brightest_patch: f32, stray_fraction: f32) -> String {
    format!(
        "No glare found. The brightest patch reached {:.0}% of full brightness, and {:.1}% of \
         what the camera sees is lit outside your surfaces.",
        percent(brightest_patch),
        stray_fraction * 100.0
    )
}

/// One thing the glare check found, in plain words: what it is, where, and how bright.
fn glare_spot_words(kind: GlareKind, surface: Option<&str>, peak: f32) -> String {
    let bright = percent(peak);
    match (kind, surface) {
        (GlareKind::StrayLight, _) => {
            format!("Light is landing outside your surfaces ({bright:.0}% of full brightness).")
        }
        (GlareKind::GlareHotspot, Some(surface)) => format!(
            "Glare on {surface}: a shiny patch throws the light straight back ({bright:.0}% of \
             full brightness)."
        ),
        (GlareKind::GlareHotspot, None) => format!(
            "Glare outside your surfaces: a shiny patch throws the light straight back \
             ({bright:.0}% of full brightness)."
        ),
        (GlareKind::PaleOverdrive, Some(surface)) => format!(
            "Washed out on {surface}: something pale there is lit too brightly ({bright:.0}% of \
             full brightness)."
        ),
        (GlareKind::PaleOverdrive, None) => format!(
            "Washed out outside your surfaces: something pale is lit too brightly \
             ({bright:.0}% of full brightness)."
        ),
    }
}

/// Renders `"Did it move?"`, `"Scan this projector"`, `"Check glare"`, and anything the
/// glare check found with one-click fixes. `taken` is why no scan may light the wall now.
pub(super) fn section(
    ui: &mut egui::Ui,
    state: &PanelState,
    id: &str,
    scanned: bool,
    taken: Option<&str>,
    actions: &mut Actions,
) {
    crate::theme::section_header(ui, "Wall checks");
    ui.horizontal_wrapped(|ui| {
        if ui
            .add_enabled(scanned, egui::Button::new("Did it move?"))
            .on_hover_text("Project white and black and check this projector against its scan")
            .on_disabled_hover_text("Scan this projector first to check its position")
            .clicked()
        {
            actions.check_placed_one = Some(id.to_string());
        }
        if ui
            .add_enabled(taken.is_none(), egui::Button::new("Scan this projector"))
            .on_hover_text("Run a room scan for this projector only")
            .on_disabled_hover_text(taken.unwrap_or_default())
            .clicked()
        {
            actions.scan = Some((Kind::Full, Some(id.to_string())));
        }
        if ui
            .add_enabled(scanned, egui::Button::new("Check glare"))
            .on_hover_text(
                "Photograph the wall with this projector lit and dark, and point out shiny \
                 patches, pale things that wash out, and light that lands outside your surfaces.",
            )
            .on_disabled_hover_text(
                "Scan this projector first, so a patch in the photo can be traced back to the \
                 picture.",
            )
            .clicked()
        {
            actions.glare_check = Some(id.to_string());
        }
    });
    if let Some(report) = state.glare_reports.get(id) {
        if report.spots.is_empty() {
            ui.label(
                RichText::new(glare_clean_words(
                    report.max_window_luma,
                    report.stray_fraction,
                ))
                .weak()
                .small(),
            );
        }
        for spot in &report.spots {
            ui.horizontal_wrapped(|ui| {
                ui.label(
                    RichText::new(glare_spot_words(
                        spot.kind,
                        spot.surface_id.as_deref(),
                        spot.peak_luma,
                    ))
                    .color(crate::theme::LIVE)
                    .small(),
                );
                if let Some(sid) = &spot.surface_id {
                    if ui
                        .small_button(super::super::scan::studio::dim_words(sid))
                        .on_hover_text(format!("Turn the brightness of {sid} down by a quarter"))
                        .clicked()
                    {
                        actions.glare_dim = Some(sid.clone());
                    }
                }
                if let Some(norm) = spot.projector_norm_rect {
                    let hint = spot.surface_id.as_ref().map_or_else(
                        || "Black out just this patch on every surface of this projector".into(),
                        |sid| format!("Black out just this patch with a mask on {sid}"),
                    );
                    let words = super::super::scan::studio::cut_words(spot.surface_id.as_deref());
                    if ui.small_button(words).on_hover_text(hint).clicked() {
                        actions.glare_mask = Some((id.to_string(), spot.surface_id.clone(), norm));
                    }
                }
            });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_clean_glare_check_says_so_and_how_close_it_came() {
        assert_eq!(
            glare_clean_words(0.184, 0.014),
            "No glare found. The brightest patch reached 18% of full brightness, and 1.4% of \
             what the camera sees is lit outside your surfaces."
        );
    }

    #[test]
    fn glare_findings_read_in_plain_words() {
        assert_eq!(
            glare_spot_words(GlareKind::GlareHotspot, Some("wall-left"), 0.85),
            "Glare on wall-left: a shiny patch throws the light straight back (85% of full \
             brightness)."
        );
        assert_eq!(
            glare_spot_words(GlareKind::PaleOverdrive, Some("door"), 0.31),
            "Washed out on door: something pale there is lit too brightly (31% of full \
             brightness)."
        );
        assert_eq!(
            glare_spot_words(GlareKind::StrayLight, None, 0.2),
            "Light is landing outside your surfaces (20% of full brightness)."
        );
        // No finding leaks the detector's own name for it.
        for kind in [
            GlareKind::StrayLight,
            GlareKind::GlareHotspot,
            GlareKind::PaleOverdrive,
        ] {
            for surface in [None, Some("bowl")] {
                let words = glare_spot_words(kind, surface, 0.5);
                assert!(!words.contains(kind.name()), "{words}");
                assert!(words.contains("50%"), "{words}");
                assert!(words.is_ascii(), "{words}");
            }
        }
    }
}
