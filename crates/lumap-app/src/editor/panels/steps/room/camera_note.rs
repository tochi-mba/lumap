//! What a room effect made of people's shadows says about its camera: that it watches, or,
//! with none, what to do about it. A phone is a camera too.

use crate::editor::camera::CameraHub;
use crate::editor::panels::shell::Workspace;
use crate::editor::panels::PanelState;
use eframe::egui::{self, RichText};

/// The button to where cameras and phones are set up.
pub const SET_UP: &str = "Set up a camera or phone";

pub(super) fn show(ui: &mut egui::Ui, camera: &mut CameraHub, state: &mut PanelState) {
    let weak = |words: &str| RichText::new(words).weak().small();
    if !camera.devices().is_empty() {
        ui.label(weak("Watches the camera live for people's shadows."));
    } else if camera.looking() {
        crate::editor::panels::steps::camera::looking(ui);
    } else {
        ui.label(weak(
            "No camera found, so it cannot see anybody yet. Plug one in, or use your phone as one.",
        ));
        if ui
            .small_button(SET_UP)
            .on_hover_text("Opens the Camera card in Rig")
            .clicked()
        {
            state.workspace = Workspace::Rig;
        }
    }
}
