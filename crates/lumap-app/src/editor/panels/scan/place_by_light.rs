//! Guided placement of a second camera by projecting Main's blind spots in signal colour
//! (`multicam-place-by-light`).

use super::super::super::camera::CameraHub;
use super::super::super::Editor;
use super::super::PanelState;
use eframe::egui::{self, RichText};
use lumap_core::project::CameraRole;
use lumap_vision::merge::{
    evaluate_second_camera_addition, unreached_signal_pattern, PlacementReport,
};

/// Live wizard state for positioning a newly added secondary camera.
#[derive(Debug, Clone, Default)]
pub struct PlaceByLightState {
    /// Whether the projectors are actively lighting Main's blind spots in signal colour.
    pub active: bool,
    /// Slot id of the camera currently being positioned.
    pub target_slot: Option<String>,
    /// Last coarse evaluation result after clicking `"Done"`.
    pub last_report: Option<PlacementReport>,
    /// Fraction of live preview pixels that currently see signal light (`0..=1`).
    pub lit_confirmation: f32,
}

/// Renders the `"Place by light"` inline assistant in Setup's Camera card when a `SecondView`
/// or `AudienceView` camera is configured.
pub fn row(ui: &mut egui::Ui, editor: &Editor, hub: &mut CameraHub, state: &mut PanelState) {
    let second = editor
        .project
        .camera
        .views
        .iter()
        .find(|s| matches!(s.role, CameraRole::SecondView | CameraRole::AudienceView));
    let Some(slot) = second else {
        return;
    };
    let dev = slot.kind.device_name().to_string();
    let slot_id = slot.id.clone();

    ui.horizontal_wrapped(|ui| {
        if ui
            .toggle_value(&mut state.place_by_light.active, "Place by light")
            .on_hover_text(
                "Light every projector pixel Main cannot see in signal green to aim a second camera.",
            )
            .clicked()
        {
            state.place_by_light.target_slot = Some(slot_id.clone());
        }
        if let Some(report) = &state.place_by_light.last_report {
            ui.label(RichText::new(&report.summary).weak().small());
        }
    });

    if !state.place_by_light.active {
        return;
    }

    ui.group(|ui| {
        ui.strong("Point the new camera at the lit patches");
        let main_scan = editor.scans.ready().into_iter().next();
        if let Some(scan) = &main_scan {
            let pattern = unreached_signal_pattern(&scan.corr);
            let lit_signal = pattern
                .data
                .chunks_exact(4)
                .filter(|px| px[1] > 200)
                .count();
            let total = (pattern.width * pattern.height).max(1) as f32;
            state.place_by_light.lit_confirmation = lit_signal as f32 / total;
            ui.label(
                RichText::new(format!(
                    "Projecting {:.0}% signal light for Main blind spots · preview {} ({} live frames).",
                    state.place_by_light.lit_confirmation * 100.0,
                    slot.name,
                    hub.stream(&dev).map_or(0, |s| s.frames_seen())
                ))
                .weak()
                .small(),
            );
        } else {
            ui.label(
                RichText::new("Scan with the main camera first so lumap knows which areas are dark.")
                    .weak()
                    .small(),
            );
        }

        ui.horizontal(|ui| {
            if ui.button("Done placing").clicked() {
                if let Some(scan) = main_scan {
                    let report = if let Some(aux) = scan.views.get(&slot_id) {
                        evaluate_second_camera_addition(&scan.corr, &aux.corr)
                    } else {
                        evaluate_second_camera_addition(&scan.corr, &scan.corr)
                    };
                    state.place_by_light.last_report = Some(report);
                }
                state.place_by_light.active = false;
            }
            if ui.small_button("Cancel").clicked() {
                state.place_by_light.active = false;
            }
        });
    });
}
