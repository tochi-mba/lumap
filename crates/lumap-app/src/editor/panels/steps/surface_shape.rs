//! The surface inspector's Shape section: four corners or a curve (with the size of the
//! curve's grid right beside the button that makes it), the Fit to scan menu, and one picture
//! laid across several surfaces.

use super::super::super::Editor;
use super::super::missing::{self, waiting, Step, Want};
use super::super::PanelState;
use super::map_actions::LOCKED;
use eframe::egui::{self, RichText};
use lumap_core::project::Surface;
use lumap_core::warp::{BezierMesh, WarpKind};
pub use lumap_session::fit_surfaces::Fit;

/// The menu that fits a four-corner surface to what the scan saw.
pub const FIT_MENU: &str = "Fit to scan";

/// Why Fit to scan is greyed out.
pub const FIT_NEEDS_SCAN: &str =
    "Scan this projector first: these fit the surface to what the scan saw of the wall.";

/// The same menu for every chosen surface, on the card of the chosen surfaces.
pub const FIT_ALL_MENU: &str = "Fit all to scan";

/// Why the menus are greyed out during a live show.
const FIT_NOT_LIVE: &str = "Leave show mode to change the surfaces.";

/// The Fit to scan menu, in order: what each button does, its label and what it says on
/// hover.
pub const FIT_ITEMS: [(Fit, &str, &str); 4] = [
    (
        Fit::SnapToEdges,
        "Snap to edges",
        "Move each side to its edge in the scan's photo. A side stays where the photo does not tell",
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
        WarpKind::Bezier(b) => curved(ui, editor, state, id, b, surface.locked),
    }
    let fill = egui::Button::new("Fill the whole picture");
    if waiting(ui, !surface.locked, fill, LOCKED)
        .on_hover_text("Its corners go to the corners of the projector. Undo puts them back")
        .clicked()
    {
        editor.set_warp(id, WarpKind::default());
        editor.commit();
    }
    one_picture(ui, editor, id, surface, has_scan);
}

/// A room view draws through the scan: its corners do nothing until it stops following it.
fn room_view_note(ui: &mut egui::Ui, editor: &mut Editor, id: &str, surface: &Surface) {
    let is_room_view = editor
        .project
        .source(&surface.source)
        .is_some_and(|s| matches!(s.kind, lumap_core::project::SourceKind::RoomView { .. }));
    if !is_room_view {
        return;
    }
    egui::Frame::group(ui.style()).show(ui, |ui| {
        ui.label("This surface follows the room scan, so its corners cannot be dragged.");
        let own = egui::Button::new("Let me move it myself");
        if waiting(ui, !surface.locked, own, LOCKED)
            .on_hover_text("Give this surface four corners of its own to drag")
            .clicked()
        {
            editor.convert_room_view_surface_to_quad(id);
        }
        ui.label(
            RichText::new("It will stop following the scan. Ctrl+Z brings that back.")
                .weak()
                .small(),
        );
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

/// The curve whose size the steppers were last given: its surface, patches across and down.
type SizeShown = (String, u32, u32);

fn size_shown() -> egui::Id {
    egui::Id::unique("lumap-curve-size-shown")
}

/// Gives the steppers the size of the curve on `id` when another curve is chosen or its size has
/// changed, so they hold what a person set until then.
fn load_curve_size(ui: &egui::Ui, state: &mut PanelState, id: &str, b: &BezierMesh) {
    let size: SizeShown = (id.to_string(), b.cols, b.rows);
    if ui.data(|d| d.get_temp::<SizeShown>(size_shown())).as_ref() != Some(&size) {
        (state.mesh_cols, state.mesh_rows) = (b.cols, b.rows);
        ui.data_mut(|d| d.insert_temp(size_shown(), size));
    }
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
    if ui
        .data_mut(|d| d.remove_temp::<SizeShown>(size_shown()))
        .is_some()
    {
        // The size of the curve that was chosen before is not this surface's.
        (state.mesh_cols, state.mesh_rows) = (2, 2);
    }
    ui.label(
        RichText::new("Four corners: drag them onto the object. Shift-drag moves it all.")
            .weak()
            .small(),
    );
    if let Some(guess) = surface.shape_guess() {
        ui.label(RichText::new(guess.words()).small());
    }
    ui.horizontal_wrapped(|ui| {
        let bend = egui::Button::new("Bend it");
        let make = waiting(ui, !surface.locked, bend, LOCKED)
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

/// Fit to scan: the ways a four-corner surface follows what the scan saw, in one menu. With
/// several surfaces chosen it says how many and fits them all.
fn fit_to_scan(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    id: &str,
    has_scan: bool,
) {
    let chosen = editor.selected_surfaces();
    if chosen.len() > 1 {
        let label = format!("{FIT_MENU} ({})", chosen.len());
        if let Some(fit) = fit_menu(ui, editor, &label, any_scanned(editor, &chosen), false) {
            fit_all(ui, editor, &chosen, fit);
        }
        return;
    }
    let fit = fit_menu(ui, editor, FIT_MENU, has_scan, editor.is_locked(id));
    if !has_scan {
        fit_needs_scan(ui, editor, &[id.to_string()], "fit this surface to it");
    }
    let Some(fit) = fit else {
        return;
    };
    match fit {
        Fit::SnapToEdges => {
            if let Err(why) = editor.snap_surface_to_edges(id, None) {
                editor.problem(why);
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
            let mode = crate::editor::square::SquareMode::AsSeen;
            if let Err(why) =
                crate::editor::square::square_surface_with_mode(editor, id, false, mode)
            {
                editor.problem(why);
            }
        }
    }
}

/// The menu under `label`, greyed out with the reason while it can do nothing. Gives back what
/// was picked.
fn fit_menu(
    ui: &mut egui::Ui,
    editor: &Editor,
    label: &str,
    has_scan: bool,
    locked: bool,
) -> Option<Fit> {
    let why = if editor.show_mode {
        FIT_NOT_LIVE
    } else if locked {
        LOCKED
    } else {
        FIT_NEEDS_SCAN
    };
    let mut picked = None;
    ui.add_enabled_ui(has_scan && !editor.show_mode && !locked, |ui| {
        ui.menu_button(label, |ui| {
            for (fit, label, hint) in FIT_ITEMS {
                if ui.button(label).on_hover_text(hint).clicked() {
                    picked = Some(fit);
                    ui.close();
                }
            }
        })
        .response
        .on_hover_text("Line up what is chosen with what the scan saw of the wall")
        .on_disabled_hover_text(why);
    });
    picked
}

/// Under the menu, while no projector of the surfaces `ids` has a scan: the way to one, with
/// the menu's own choices after it.
fn fit_needs_scan(ui: &mut egui::Ui, editor: &Editor, ids: &[String], aim: &str) {
    let first = ids.iter().find_map(|id| editor.project.surface(id));
    if let Some(surface) = first {
        let wants = FIT_ITEMS.map(|(fit, _, _)| Want::Fit(ids.to_vec(), fit));
        let step = Step::Scan(surface.output.clone());
        missing::row(ui, editor, step, aim, wants.into());
    }
}

/// Whether one of the surfaces `ids` at least is on a projector with a scan.
fn any_scanned(editor: &Editor, ids: &[String]) -> bool {
    ids.iter()
        .filter_map(|id| editor.project.surface(id))
        .any(|s| editor.scans.get(&s.output).is_some())
}

/// What the last fit of several surfaces did, for the card of those surfaces.
#[derive(Clone)]
struct LastFit {
    chosen: Vec<String>,
    /// How many undo steps there were after it: once that changes the words are old.
    steps: usize,
    words: String,
}

fn last_fit() -> egui::Id {
    egui::Id::unique("lumap-last-fit")
}

fn fit_all(ui: &egui::Ui, editor: &mut Editor, chosen: &[String], fit: Fit) {
    match editor.fit_surfaces(chosen, fit) {
        Ok(done) => {
            let last = LastFit {
                chosen: chosen.to_vec(),
                steps: editor.history.undo_len(),
                words: done.words(),
            };
            ui.data_mut(|d| d.insert_temp(last_fit(), last));
        }
        Err(why) => editor.problem(why),
    }
}

/// On the card of the `chosen` surfaces: the menu that fits all of them.
pub(super) fn fit_all_menu(ui: &mut egui::Ui, editor: &mut Editor, chosen: &[String]) {
    let scanned = any_scanned(editor, chosen);
    if let Some(fit) = fit_menu(ui, editor, FIT_ALL_MENU, scanned, false) {
        fit_all(ui, editor, chosen, fit);
    }
    if !scanned {
        fit_needs_scan(ui, editor, chosen, "fit all of these to it");
    }
}

/// Under that menu: how many surfaces the last fit moved, and which it could not fit and why,
/// until something else is chosen or done.
pub(super) fn fit_report(ui: &mut egui::Ui, editor: &Editor, chosen: &[String]) {
    let last: Option<LastFit> = ui.data(|d| d.get_temp(last_fit()));
    let last = last.filter(|l| l.chosen == chosen && l.steps == editor.history.undo_len());
    if let Some(last) = last {
        ui.add(egui::Label::new(RichText::new(last.words).small()).wrap());
    }
}

/// A curved surface: change the grid, flatten it, or go back to four corners.
fn curved(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    id: &str,
    b: &BezierMesh,
    locked: bool,
) {
    ui.label(
        RichText::new(format!(
            "Curved: {}×{} patches. Drag the points onto the curve; click one for its bend handles.",
            b.cols, b.rows
        ))
        .weak()
        .small(),
    );
    ui.horizontal_wrapped(|ui| {
        ui.label("Curve grid");
        load_curve_size(ui, state, id, b);
        mesh_stepper(ui, state);
        let differs = (state.mesh_cols, state.mesh_rows) != (b.cols, b.rows);
        if ui
            .add_enabled(
                differs && !locked,
                egui::Button::new("Apply patches").small(),
            )
            .on_hover_text(
                "More or fewer points. The shape stays; fewer points follow it less closely.",
            )
            .on_disabled_hover_text(if locked { LOCKED } else { "Already this size" })
            .clicked()
        {
            match b.resampled(state.mesh_cols, state.mesh_rows) {
                Ok(same) => {
                    editor.set_warp(id, WarpKind::Bezier(same));
                    editor.commit();
                }
                Err(e) => state.error = Some(e.to_string()),
            }
        }
    });
    ui.horizontal_wrapped(|ui| {
        if waiting(ui, !locked, egui::Button::new("Flatten the curve"), LOCKED).clicked() {
            if let Ok(flat) = WarpKind::Quad(b.outer_quad()).to_bezier(b.cols, b.rows) {
                editor.set_warp(id, WarpKind::Bezier(flat));
                editor.commit();
            }
        }
        if waiting(
            ui,
            !locked,
            egui::Button::new("Back to four corners"),
            LOCKED,
        )
        .clicked()
        {
            editor.set_warp(id, WarpKind::Quad(b.outer_quad()));
            editor.commit();
        }
    });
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
