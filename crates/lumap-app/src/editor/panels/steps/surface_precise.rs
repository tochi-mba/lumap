//! The surface inspector's Precise section: where each corner of the picture lands, typed in
//! projector pixels, and MIDI learn.

use super::super::super::Editor;
use eframe::egui::{self, RichText};
use lumap_core::midimap::MidiMode;
use lumap_core::params::ParamValue;
use lumap_core::project::Surface;
use lumap_core::warp::{BezierMesh, WarpKind};

/// The four corners of the picture, in the order a surface keeps them.
pub const CORNERS: [&str; 4] = ["Top left", "Top right", "Bottom right", "Bottom left"];

/// What the numbers are, said above the rows.
pub const NOTE: &str = "Where each corner of the picture lands on the projector, in pixels: X \
     from the left edge, Y from the top.";

/// The accessible name of one field: the corner, then its axis ("Top left X").
#[must_use]
pub fn field_name(corner: &str, axis: &str) -> String {
    format!("{corner} {axis}")
}

/// One number of a row: the axis ("X" or "Y") in words, then the field in projector pixels,
/// named for its corner and axis.
fn axis_field(ui: &mut egui::Ui, corner: &str, axis: &str, value: &mut f64) -> egui::Response {
    ui.label(axis);
    let r = ui.add(
        egui::DragValue::new(value)
            .speed(0.5)
            .fixed_decimals(1)
            .suffix(" px"),
    );
    let shown = *value;
    let open = r.enabled();
    let name = field_name(corner, axis);
    r.widget_info(|| {
        let mut info =
            egui::WidgetInfo::labeled(egui::accesskit::Role::SpinButton, open, name.clone());
        info.value = Some(shown);
        info
    });
    r
}

/// True when typing or dragging in either field of a row has ended: the edit is one undo step.
fn settled(x: &egui::Response, y: &egui::Response) -> bool {
    x.drag_stopped() || y.drag_stopped() || x.lost_focus() || y.lost_focus()
}

/// Corner positions in projector pixels, each row named for its corner, and MIDI learn. The
/// corners of a locked surface can be read and not changed.
pub(super) fn precise(ui: &mut egui::Ui, editor: &mut Editor, id: &str, surface: &Surface) {
    let (w, h) = editor
        .project
        .output(&surface.output)
        .map_or((1.0, 1.0), |o| (f64::from(o.width), f64::from(o.height)));
    ui.label(RichText::new(NOTE).weak().small());
    ui.add_enabled_ui(!surface.locked, |ui| match &surface.warp {
        WarpKind::Quad(q) => {
            for ((i, c), corner) in q.corners.iter().enumerate().zip(CORNERS) {
                // Wrapped: in a narrow panel the numbers go under the corner's name.
                ui.horizontal_wrapped(|ui| {
                    ui.label(corner);
                    let (mut x, mut y) = (c.x * w, c.y * h);
                    let rx = axis_field(ui, corner, "X", &mut x);
                    let ry = axis_field(ui, corner, "Y", &mut y);
                    if rx.changed() {
                        editor.set_param(
                            &format!("/surface/{id}/corner/{i}/x"),
                            ParamValue::Number(x / w),
                        );
                    }
                    if ry.changed() {
                        editor.set_param(
                            &format!("/surface/{id}/corner/{i}/y"),
                            ParamValue::Number(y / h),
                        );
                    }
                    if settled(&rx, &ry) {
                        editor.commit();
                    }
                });
            }
        }
        WarpKind::Bezier(b) => bezier_corners(ui, editor, id, b, w, h),
    })
    .response
    .on_disabled_hover_text(super::map_actions::LOCKED);
    let target = format!("/surface/{id}/opacity");
    let waiting = editor
        .midi_learn
        .as_ref()
        .is_some_and(|(a, _)| *a == target);
    let (text, hint) = if waiting {
        (
            "Stop waiting for a control",
            "lumap waits for a fader: move one, or stop",
        )
    } else {
        (
            "MIDI learn opacity",
            "Move a fader to map it to this surface's opacity",
        )
    };
    if ui.button(text).on_hover_text(hint).clicked() {
        if waiting {
            editor.cancel_midi_learn();
        } else {
            editor.arm_midi_learn(&target, MidiMode::Fader);
        }
    }
}

/// The four outer corners of a curved surface: moving one moves the control points with it.
fn bezier_corners(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    id: &str,
    b: &BezierMesh,
    w: f64,
    h: f64,
) {
    let gw = b.width() as usize;
    let gh = b.height() as usize;
    let corner_indices = [0, gw - 1, gw * gh - 1, gw * (gh - 1)];
    for (idx, corner) in corner_indices.into_iter().zip(CORNERS) {
        let Some(p) = b.control_points.get(idx).copied() else {
            continue;
        };
        ui.horizontal_wrapped(|ui| {
            ui.label(corner);
            let (mut x, mut y) = (p.x * w, p.y * h);
            let rx = axis_field(ui, corner, "X", &mut x);
            let ry = axis_field(ui, corner, "Y", &mut y);
            if rx.changed() || ry.changed() {
                let next = lumap_core::geom::Vec2::new(x / w, y / h);
                let (new_warp, _) = crate::editor::handles::moved(
                    &WarpKind::Bezier(b.clone()),
                    None,
                    crate::editor::handles::Handle::Warp(idx),
                    next,
                    next - p,
                );
                if let Some(warp) = new_warp {
                    editor.set_warp(id, warp);
                }
            }
            if settled(&rx, &ry) {
                editor.commit();
            }
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rows_are_named_for_the_corner_and_the_fields_for_the_axis() {
        // The order a quad keeps its corners in: clockwise from the top left.
        assert_eq!(
            CORNERS,
            ["Top left", "Top right", "Bottom right", "Bottom left"]
        );
        assert_eq!(field_name(CORNERS[0], "X"), "Top left X");
        assert_eq!(field_name(CORNERS[2], "Y"), "Bottom right Y");
        // Eight fields, eight different names.
        let mut names: Vec<String> = CORNERS
            .iter()
            .flat_map(|c| ["X", "Y"].map(|a| field_name(c, a)))
            .collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), 8);
        assert!(NOTE.is_ascii() && NOTE.contains("pixels"));
    }
}
