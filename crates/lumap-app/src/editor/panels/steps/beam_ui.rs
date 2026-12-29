//! The *Beam dimming* switch on any scanned camera's card (main, second view, or audience view),
//! and what it does now.

use super::super::super::beams::{CAMERA_LOST, UNPROTECTED};
use super::super::super::Editor;
use super::super::missing::{self, Step};
use super::super::PanelState;
use eframe::egui::{self, RichText};
use lumap_core::project::{CameraKind, CameraRole, CameraSlot, NightVisionMode};
use lumap_session::beam::{BESIDE_PROJECTOR_NOTE, MAIN_CAMERA_HELD_NOTE, MAIN_SLOT_ID};

/// Shown on every beam-dimming camera card and in the first-tick confirmation prompt.
pub const COMFORT_NOTICE: &str = "This is a comfort, not a safety device. Do not look into the lens, and keep small children away from it.";

/// Updates `beam_dimming` on `slot_id`, writing to the synthesized main camera field when
/// `views` has no `Main` slot.
fn set_beam_dimming(editor: &mut Editor, slot_id: &str, on: bool) {
    let sid = slot_id.to_string();
    editor.edit(move |p| {
        if let Some(v) = p.camera.views.iter_mut().find(|v| v.id == sid) {
            v.beam_dimming = on;
        } else if sid == MAIN_SLOT_ID {
            p.camera.beam_dimming = on;
        }
    });
}

/// Renders the beam-dimming switch for the show's main camera when it is chosen via
/// `camera.device` rather than an explicit `Main` slot in `camera.views`.
pub fn main_beam_row(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    hub: &mut lumap_sources::camera_hub::CameraHub,
) {
    let device = editor.project.camera.device.clone();
    if device.is_empty()
        || editor
            .project
            .camera
            .views
            .iter()
            .any(|v| v.role == CameraRole::Main)
    {
        return;
    }
    let slot = CameraSlot {
        id: MAIN_SLOT_ID.into(),
        name: editor.project.camera.main_camera_name(),
        kind: CameraKind::Device { device },
        role: CameraRole::Main,
        view: editor.project.camera.view,
        beam_dimming: editor.project.camera.beam_dimming,
        looks_at: editor.project.camera.looks_at,
        night_vision: NightVisionMode::default(),
    };
    beam_row(ui, editor, state, &slot, hub);
}

/// The switch for `slot` and, while it is on, one line per projector. Supported for any camera
/// role scanned with the projector (`Main`, `SecondView`, `AudienceView`).
pub fn beam_row(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    slot: &CameraSlot,
    hub: &mut lumap_sources::camera_hub::CameraHub,
) {
    if !matches!(
        slot.role,
        CameraRole::Main | CameraRole::SecondView | CameraRole::AudienceView
    ) {
        return;
    }
    let mut on = slot.beam_dimming;
    if ui
        .checkbox(&mut on, format!("Beam dimming with {}", slot.id))
        .on_hover_text(
            "Turns the projector's light off where this camera sees somebody in the beam. It is \
             as late as the camera is; if the camera stops after judging, the picture dims to \
             30 % (dark until its first picture arrives).",
        )
        .changed()
    {
        if on && !state.cameras_ui.beam_dimming_acknowledged {
            state.cameras_ui.beam_dimming_confirm_slot = Some(slot.id.clone());
        } else {
            if state.cameras_ui.beam_dimming_confirm_slot.as_deref() == Some(slot.id.as_str()) {
                state.cameras_ui.beam_dimming_confirm_slot = None;
            }
            set_beam_dimming(editor, &slot.id, on);
        }
    }
    ui.add(egui::Label::new(RichText::new(COMFORT_NOTICE).weak().small()).wrap());
    if slot.role == CameraRole::Main {
        ui.add(egui::Label::new(RichText::new(BESIDE_PROJECTOR_NOTE).weak().small()).wrap());
        ui.add(egui::Label::new(RichText::new(MAIN_CAMERA_HELD_NOTE).weak().small()).wrap());
    }
    if !slot.beam_dimming
        && state.cameras_ui.beam_dimming_confirm_slot.as_deref() == Some(slot.id.as_str())
    {
        ui.horizontal_wrapped(|ui| {
            if ui.button("I understand").clicked() {
                state.cameras_ui.beam_dimming_acknowledged = true;
                state.cameras_ui.beam_dimming_confirm_slot = None;
                set_beam_dimming(editor, &slot.id, true);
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
                set_beam_dimming(editor, &slot.id, false);
            }
        });
    }
    if unprotected {
        // Every projector is scanned, with every camera that looks: this one's too.
        let aim = format!("dim the beam with {}", slot.id);
        missing::row_button(ui, editor, Step::ScanRoom, &aim, Vec::new());
    }
}
