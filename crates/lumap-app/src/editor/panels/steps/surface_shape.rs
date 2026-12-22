//! The surface inspector's Shape section: four corners or a curve (with the size of the
//! curve's grid right beside the button that makes it), the Fit to scan menu, and one picture
//! laid across several surfaces.

use super::super::super::Editor;
use super::super::PanelState;
use eframe::egui::{self, RichText};
use lumap_core::project::Surface;
use lumap_core::warp::{BezierMesh, WarpKind};

/// The menu that fits a four-corner surface to what the scan saw.
pub const FIT_MENU: &str = "Fit to scan";

/// Why Fit to scan is greyed out.
pub const FIT_NEEDS_SCAN: &str =
    "Scan this projector in Rig first: these fit the surface to what the scan saw of the wall.";

/// One way a four-corner surface follows what the scan saw.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Fit {
    /// Each side onto the strongest edge near it.
    SnapToEdges,
    /// True horizontal and vertical on the wall.
    MakeLevel,
    /// A rectangle on the wall itself, from the room's own straight edges.
    Square,
    /// A rectangle in the camera's view ("square as I see it").
    SquareAsSeen,
}

/// The Fit to scan menu, in order: what each button does, its label and what it says on
/// hover.
pub const FIT_ITEMS: [(Fit, &str, &str); 4] = [
    (
        Fit::SnapToEdges,
        "Snap to edges",
        "Pull each side of this surface onto the strongest edge near it in the scan",
    ),
    (
        Fit::MakeLevel,
        "Make level",
        "Square this surface to true horizontal and vertical on the scanned wall",
    ),
    (
        Fit::Square,
        "Square to the object",
        "Move the corners so the picture is a rectangle on the wall itself from its edges",
    ),
    (
        Fit::SquareAsSeen,
        "Square as I see it",
        "Move the corners so the picture is a rectangle in the camera's view, which can look right from the sofa",
    ),
];

/// The Shape section of the surface inspector.
pub(super) fn shape_section(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    id: &str,
    surface: &Surface,
) {
    crate::theme::section_header(ui, "Shape");
    room_view_note(ui, editor, id, surface);
    let has_scan = editor.scans.get(&surface.output).is_some();
    match &surface.warp {
        WarpKind::Quad(_) => four_corners(ui, editor, state, id, surface, has_scan),
        WarpKind::Bezier(b) => curved(ui, editor, state, id, b),
    }
    if ui
        .button("Fill the whole picture")
        .on_hover_text("Its corners go to the corners of the projector. Undo puts them back")
        .clicked()
    {
        editor.set_warp(id, WarpKind::default());
        editor.commit();
    }
    one_picture(ui, editor, id, surface, has_scan);
}

/// A room view draws through the scan's mesh: its corners do nothing until it is converted.
fn room_view_note(ui: &mut egui::Ui, editor: &mut Editor, id: &str, surface: &Surface) {
    let is_room_view = editor
        .project
        .source(&surface.source)
        .is_some_and(|s| matches!(s.kind, lumap_core::project::SourceKind::RoomView { .. }));
    if !is_room_view {
        return;
    }
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.colored_label(crate::theme::LIVE, "Corners locked by Room View");
        ui.label(
            RichText::new(
                "This surface draws through the whole-room scan mesh rather than corner pins.",
            )
            .weak()
            .small(),
        );
        if ui.small_button("Convert to Quad").clicked() {
            editor.convert_room_view_surface_to_quad(id);
        }
    });
    ui.add_space(4.0);
}

/// The curve's grid, "across x down": how many patches a curve has each way. Two steppers,
/// kept short so they sit beside the button that uses them.
fn mesh_stepper(ui: &mut egui::Ui, state: &mut PanelState) {
    if state.mesh_cols == 0 {
        state.mesh_cols = 2;
        state.mesh_rows = 2;
    }
    grid_field(
        ui,
        &mut state.mesh_cols,
        "Curve patches across",
        "The curve's grid: how many patches across. More follow a tighter bend.",
    );
    ui.label("x");
    grid_field(
        ui,
        &mut state.mesh_rows,
        "Curve patches down",
        "The curve's grid: how many patches down. More follow a tighter bend.",
    );
}

/// One number of the curve's grid, named for screen readers and tests by `name`.
fn grid_field(ui: &mut egui::Ui, value: &mut u32, name: &str, hint: &str) {
    let r = ui
        .add(egui::DragValue::new(value).range(1..=BezierMesh::MAX_PATCHES))
        .on_hover_text(hint);
    let shown = f64::from(*value);
    r.widget_info(|| {
        let mut info = egui::WidgetInfo::labeled(egui::accesskit::Role::SpinButton, true, name);
        info.value = Some(shown);
        info
    });
}

/// A four-corner surface: make it curved (the grid's size is set beside the button), or fit
/// it to the scan.
fn four_corners(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    id: &str,
    surface: &Surface,
    has_scan: bool,
) {
    ui.label(
        RichText::new("Four corners: drag them onto the object. Shift-drag moves it all.")
            .weak()
            .small(),
    );
    if let Some(guess) = surface.shape_guess() {
        ui.label(RichText::new(guess.words()).small());
    }
    ui.horizontal_wrapped(|ui| {
        let make = ui
            .button("Bend it")
            .on_hover_text(
                "Bend the surface onto a curved object. The two numbers beside this button \
                 are the curve's grid: patches across and patches down.",
            )
            .clicked();
        mesh_stepper(ui, state);
        if make {
            let (cols, rows) = (state.mesh_cols.max(1), state.mesh_rows.max(1));
            match surface.warp.to_bezier(cols, rows) {
                Ok(b) => {
                    editor.set_warp(id, WarpKind::Bezier(b));
                    editor.commit();
                }
                Err(e) => state.error = Some(e.to_string()),
            }
        }
    });
    fit_to_scan(ui, editor, state, id, has_scan);
}

/// Fit to scan: the three ways a four-corner surface follows what the scan saw, in one menu.
fn fit_to_scan(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    id: &str,
    has_scan: bool,
) {
    ui.add_enabled_ui(has_scan, |ui| {
        ui.menu_button(FIT_MENU, |ui| {
            for (fit, label, hint) in FIT_ITEMS {
                if !ui.button(label).on_hover_text(hint).clicked() {
                    continue;
                }
                match fit {
                    Fit::SnapToEdges => {
                        if let Err(why) = editor.snap_surface_to_edges(id, 10.0) {
                            state.error = Some(why);
                        }
                    }
                    Fit::MakeLevel => {
                        if let Err(why) = editor.make_surface_level(id) {
                            state.error = Some(why);
                        }
                    }
                    Fit::Square => {
                        if let Err(why) = crate::editor::square::square_surface(editor, id, false) {
                            editor.problem(why);
                        }
                    }
                    Fit::SquareAsSeen => {
                        if let Err(why) = crate::editor::square::square_surface_with_mode(
                            editor,
                            id,
                            false,
                            crate::editor::square::SquareMode::AsSeen,
                        ) {
                            editor.problem(why);
                        }
                    }
                }
                ui.close();
            }
        })
        .response
        .on_hover_text("Line this surface up with what the scan saw of the wall")
        .on_disabled_hover_text(FIT_NEEDS_SCAN);
    });
}

/// A curved surface: change the grid, flatten it, or go back to four corners.
fn curved(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    id: &str,
    b: &BezierMesh,
) {
    ui.label(
        RichText::new(format!(
            "Curved: {}×{} patches. Drag the control points onto the curve.",
            b.cols, b.rows
        ))
        .weak()
        .small(),
    );
    ui.horizontal_wrapped(|ui| {
        ui.label("Curve grid");
        mesh_stepper(ui, state);
        let differs = (state.mesh_cols, state.mesh_rows) != (b.cols, b.rows);
        if ui
            .add_enabled(differs, egui::Button::new("Apply patches").small())
            .on_hover_text("Redraw the curve with this many patches, keeping its shape")
            .on_disabled_hover_text("The curve already has this many patches.")
            .clicked()
        {
            apply_patches(editor, id, b, state.mesh_cols, state.mesh_rows);
        }
    });
    ui.horizontal_wrapped(|ui| {
        if ui.button("Flatten the curve").clicked() {
            if let Ok(flat) = WarpKind::Quad(b.outer_quad()).to_bezier(b.cols, b.rows) {
                editor.set_warp(id, WarpKind::Bezier(flat));
                editor.commit();
            }
        }
        if ui.button("Back to four corners").clicked() {
            editor.set_warp(id, WarpKind::Quad(b.outer_quad()));
            editor.commit();
        }
    });
}

/// Gives a curve `cols` by `rows` patches, keeping the shape it has.
fn apply_patches(editor: &mut Editor, id: &str, b: &BezierMesh, cols: u32, rows: u32) {
    let Ok(mut resampled) = BezierMesh::flat(cols, rows) else {
        return;
    };
    let gw = resampled.width();
    let gh = resampled.height();
    for j in 0..gh {
        let v = f64::from(j) / f64::from(gh - 1);
        for i in 0..gw {
            let u = f64::from(i) / f64::from(gw - 1);
            resampled.set_point(i, j, b.evaluate(u, v));
        }
    }
    editor.set_warp(id, WarpKind::Bezier(resampled));
    editor.commit();
}

/// One picture across surfaces: the selected ones, or every scanned surface in the room.
fn one_picture(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    id: &str,
    surface: &Surface,
    has_scan: bool,
) {
    use crate::editor::square::picture::{lay, own, Frame};
    let shared = surface.source_quad.is_some();
    if !(has_scan || shared) {
        return;
    }
    ui.horizontal_wrapped(|ui| {
        if has_scan {
            let mut group = editor.selected_surfaces();
            if !group.iter().any(|s| s == id) {
                group.push(id.to_string());
            }
            if group.len() > 1
                && ui
                    .button(format!("Share one picture ({})", group.len()))
                    .on_hover_text(
                        "Lay this surface's content across all selected surfaces as one picture",
                    )
                    .clicked()
            {
                let src = surface.source.clone();
                if let Err(e) = lay(editor, &group, Frame::Together, Some(&src)) {
                    editor.problem(e);
                }
            }
            if ui
                .button("Across the room")
                .on_hover_text(
                    "Lay this surface's content across every scanned surface in the room",
                )
                .clicked()
            {
                let src = surface.source.clone();
                if let Err(e) = lay(editor, &[], Frame::Room, Some(&src)) {
                    editor.problem(e);
                }
            }
        }
        if shared && ui.button("A picture of its own").clicked() {
            own(editor, &[id.to_string()]);
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fit_to_scan_holds_the_ways_to_follow_the_scan() {
        let labels: Vec<&str> = FIT_ITEMS.iter().map(|(_, label, _)| *label).collect();
        assert_eq!(
            labels,
            [
                "Snap to edges",
                "Make level",
                "Square to the object",
                "Square as I see it",
            ]
        );
        let does: Vec<Fit> = FIT_ITEMS.iter().map(|(fit, _, _)| *fit).collect();
        assert_eq!(
            does,
            [
                Fit::SnapToEdges,
                Fit::MakeLevel,
                Fit::Square,
                Fit::SquareAsSeen,
            ]
        );
        assert_eq!(FIT_MENU, "Fit to scan");
        assert!(FIT_NEEDS_SCAN.contains("Rig"), "the scan is made in Rig");
        assert!(FIT_NEEDS_SCAN.is_ascii());
        assert!(FIT_ITEMS.iter().all(|(_, _, hint)| hint.is_ascii()));
    }
}
