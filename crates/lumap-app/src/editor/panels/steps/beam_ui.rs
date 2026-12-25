//! The *Beam dimming* switch on a second-view camera's card, and what it does now.

use super::super::super::beams::{CAMERA_LOST, UNPROTECTED};
use super::super::super::Editor;
use super::super::missing::{self, Step};
use super::super::PanelState;
use eframe::egui::{self, RichText};
use lumap_core::project::{CameraRole, CameraSlot};

/// Shown on every second-view camera card and in the first-tick confirmation prompt.
pub const COMFORT_NOTICE: &str = "This is a comfort, not a safety device. Do not look into the lens, and keep small children away from it.";

/// The switch for `slot` and, while it is on, one line per projector. Nothing for a camera of
/// another role: only a second view is scanned with, and dimming needs its scan.
pub fn beam_row(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    slot: &CameraSlot,
    hub: &mut lumap_sources::camera_hub::CameraHub,
) {
    if slot.role != CameraRole::SecondView {
        return;
    }
    let mut on = slot.beam_dimming;
    if ui
        .checkbox(&mut on, format!("Beam dimming with {}", slot.id))
        .on_hover_text(
            "Turns the projector's light off where this camera sees somebody in the beam. It is \
             as late as the camera is, and the projector goes dark when the camera stops.",
        )
        .changed()
    {
        if on && !state.cameras_ui.beam_dimming_acknowledged {
            state.cameras_ui.beam_dimming_confirm_slot = Some(slot.id.clone());
        } else {
            if state.cameras_ui.beam_dimming_confirm_slot.as_deref() == Some(slot.id.as_str()) {
                state.cameras_ui.beam_dimming_confirm_slot = None;
            }
            let sid = slot.id.clone();
            editor.edit(move |p| {
                if let Some(v) = p.camera.views.iter_mut().find(|v| v.id == sid) {
                    v.beam_dimming = on;
                }
            });
        }
    }
    ui.add(egui::Label::new(RichText::new(COMFORT_NOTICE).weak().small()).wrap());
    if !slot.beam_dimming
        && state.cameras_ui.beam_dimming_confirm_slot.as_deref() == Some(slot.id.as_str())
    {
        ui.horizontal_wrapped(|ui| {
            if ui.button("I understand").clicked() {
                state.cameras_ui.beam_dimming_acknowledged = true;
                state.cameras_ui.beam_dimming_confirm_slot = None;
                let sid = slot.id.clone();
                editor.edit(move |p| {
                    if let Some(v) = p.camera.views.iter_mut().find(|v| v.id == sid) {
                        v.beam_dimming = true;
                    }
                });
            }
            if ui.button("Cancel").clicked() {
                state.cameras_ui.beam_dimming_confirm_slot = None;
            }
        });
    }
    if !slot.beam_dimming {
        return;
    }
    let mut unprotected = false;
    let mut camera_lost = false;
    for note in editor.beam_notes.get(&slot.id).into_iter().flatten() {
        ui.add(egui::Label::new(RichText::new(note).weak().small()).wrap());
        unprotected |= note.ends_with(UNPROTECTED);
        camera_lost |= note.ends_with(CAMERA_LOST);
    }
    if camera_lost {
        ui.horizontal_wrapped(|ui| {
            let retry = crate::theme::named(
                ui.button("Retry camera"),
                &format!("Retry camera {}", slot.id),
            );
            if retry.clicked() {
                super::camera_light::again(hub, &slot.hub_key());
            }
            let off = crate::theme::named(
                ui.button("Turn dimming off"),
                &format!("Turn dimming off for {}", slot.id),
            );
            if off.clicked() {
                let sid = slot.id.clone();
                editor.edit(move |p| {
                    if let Some(v) = p.camera.views.iter_mut().find(|v| v.id == sid) {
                        v.beam_dimming = false;
                    }
                });
            }
        });
    }
    if unprotected {
        // Every projector is scanned, with every camera that looks: this one's too.
        let aim = format!("dim the beam with {}", slot.id);
        missing::row_button(ui, editor, Step::ScanRoom, &aim, Vec::new());
    }
}
