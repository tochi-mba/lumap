//! Under the camera in Setup: turn its picture upright, a quarter at a time or the way the scan
//! says, and flip it. A phone mounted on its side sends the room on its side; once it is set
//! here, everything that looks through the camera sees the room the right way up.

use super::super::super::camera::upright::{self, CameraView};
use super::super::super::camera::CameraHub;
use super::super::super::scan::TURNED;
use super::super::super::Editor;
use eframe::egui::{self, RichText};
use std::time::Instant;

/// The rotate buttons, the flip, and the turn the scans suggest, for `device`.
pub fn row(ui: &mut egui::Ui, editor: &mut Editor, hub: &mut CameraHub, device: &str) {
    let view = editor.project.camera.view;
    let now = Instant::now();
    let mut set = None;
    ui.horizontal_wrapped(|ui| {
        if ui
            .small_button("Rotate left")
            .on_hover_text("Turns the camera's picture a quarter anticlockwise")
            .clicked()
        {
            set = Some(upright::turned(hub, device, now, view, -90));
        }
        if ui
            .small_button("Rotate right")
            .on_hover_text("Turns the camera's picture a quarter clockwise")
            .clicked()
        {
            set = Some(upright::turned(hub, device, now, view, 90));
        }
        let mut mirror = view.mirror;
        if ui
            .checkbox(&mut mirror, "Mirror")
            .on_hover_text("Flips the camera's picture left to right")
            .changed()
        {
            set = Some(CameraView { mirror, ..view });
        }
        // Whole on the next line when this one has no room for it.
        ui.add(egui::Label::new(RichText::new(said(&view)).weak().small()).extend());
    });
    let ready = editor.scans.ready();
    if let Some(next) = upright::suggestion(ready.iter().map(|s| &s.map), view) {
        ui.label(
            RichText::new("The scan says the camera's picture is not upright.")
                .weak()
                .small(),
        );
        if ui
            .button("Rotate to match the projector")
            .on_hover_text("Turns the camera's picture so the projector's top is at the top")
            .clicked()
        {
            set = Some(upright::measured(next, upright::raw_bars(hub, device, now)));
        }
    }
    let turned = editor
        .project
        .outputs
        .iter()
        .any(|o| editor.scans.error(&o.id) == Some(TURNED));
    if turned {
        ui.label(RichText::new(TURNED).color(crate::theme::LIVE).small());
    }
    if let Some(v) = set {
        set_view(editor, hub, device, v, now);
    }
}

/// Sets the camera's picture upright as `next` says, when that changes it. The Rig's camera
/// menu turns and flips it through here too.
pub fn set_view(
    editor: &mut Editor,
    hub: &mut CameraHub,
    device: &str,
    next: CameraView,
    now: Instant,
) {
    if next == editor.project.camera.view {
        return;
    }
    let raw_size = hub
        .ensure(device, now)
        .and_then(|s| s.raw())
        .map(|f| (f.width, f.height));
    editor.set_camera_view(next, raw_size);
}

/// Turns the camera's picture a quarter, anticlockwise for `-90`, clockwise for `90`, as the
/// Rotate buttons do.
pub fn quarter_turn(editor: &mut Editor, hub: &mut CameraHub, device: &str, degrees: i32) {
    let now = Instant::now();
    let next = upright::turned(hub, device, now, editor.project.camera.view, degrees);
    set_view(editor, hub, device, next, now);
}

/// How the picture is set upright, in words.
fn said(view: &CameraView) -> String {
    let mut parts = Vec::new();
    if view.degrees() != 0 {
        parts.push(format!("turned {} degrees", view.degrees()));
    }
    if view.mirror {
        parts.push("mirrored".to_string());
    }
    if view.crop.is_some() {
        parts.push("black bars cut".to_string());
    }
    if parts.is_empty() {
        "as the camera sends it".to_string()
    } else {
        parts.join(", ")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_view_is_said_in_words() {
        assert_eq!(said(&CameraView::default()), "as the camera sends it");
        let v = CameraView {
            turn: 90,
            mirror: true,
            crop: Some([1, 0, 4, 3]),
        };
        assert_eq!(said(&v), "turned 90 degrees, mirrored, black bars cut");
    }
}
