//! The *Eye-safe beam dimming* switch on a second-view camera's card, and what it does now.

use super::super::super::beams::UNPROTECTED;
use super::super::super::Editor;
use super::super::missing::{self, Step};
use crate::editor::web_page_ui::refuse_all_but_a_person;
use eframe::egui::{self, RichText};
use lumap_core::project::{CameraRole, CameraSlot};

/// The switch for `slot` and, while it is on, one line per projector. Nothing for a camera of
/// another role: only a second view is scanned with, and dimming needs its scan.
pub fn beam_row(ui: &mut egui::Ui, editor: &mut Editor, slot: &CameraSlot) {
    if slot.role != CameraRole::SecondView {
        return;
    }
    let mut on = slot.beam_dimming;
    if ui
        .checkbox(&mut on, format!("Eye-safe beam dimming with {}", slot.id))
        .on_hover_text(
            "Turns the projector's light off where this camera sees somebody in the beam. It is \
             as late as the camera is, and the projector goes dark when the camera stops.",
        )
        .changed()
        // It keeps light out of people's eyes: only a person here turns it off.
        && (on || !refuse_all_but_a_person(ui.ctx()))
    {
        let sid = slot.id.clone();
        editor.edit(move |p| {
            if let Some(v) = p.camera.views.iter_mut().find(|v| v.id == sid) {
                v.beam_dimming = on;
            }
        });
    }
    if !slot.beam_dimming {
        return;
    }
    let mut unprotected = false;
    for note in editor.beam_notes.get(&slot.id).into_iter().flatten() {
        ui.add(egui::Label::new(RichText::new(note).weak().small()).wrap());
        unprotected |= note.ends_with(UNPROTECTED);
    }
    if unprotected {
        // Every projector is scanned, with every camera that looks: this one's too.
        let aim = format!("protect eyes with {}", slot.id);
        missing::row_button(ui, editor, Step::ScanRoom, &aim, Vec::new());
    }
}
