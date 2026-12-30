//! The surface inspector's Shape section: four corners or a curve (with the size of the
//! curve's grid right beside the button that makes it), the Fit to scan menu, and one picture
//! laid across several surfaces.

use super::super::super::Editor;
use super::super::missing::{self, Step, Want};
use super::super::PanelState;
use eframe::egui::{self, RichText};
use lumap_core::lock_guard::LOCKED_HOVER_HINT;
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
    if ui
        .add_enabled(!surface.locked, egui::Button::new("Fill the whole picture"))
        .on_hover_text("Its corners go to the corners of the projector. Undo puts them back")
        .on_disabled_hover_text(LOCKED_HOVER_HINT)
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
        ui.colored_label(
            crate::theme::LIVE,
            "This surface follows the room scan, so its corners cannot be dragged.",
        );
        if ui
            .small_button("Let me move it myself")
            .on_hover_text(
                "Turn this into a normal four-corner surface so you can drag its corners.",
            )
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

fn mesh_stepper_key() -> egui::Id {
    egui::Id::unique("lumap-mesh-stepper-for")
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
    // Forget any previously synced curve so returning to it reloads its own patch counts.
    ui.data_mut(|d| d.remove_temp::<(String, u32, u32)>(mesh_stepper_key()));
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
            .add_enabled(!surface.locked, egui::Button::new("Bend it"))
            .on_hover_text(
                "Bend the surface onto a curved object. The two numbers beside this button \
                 are the curve's grid: patches across and patches down.",
            )
            .on_disabled_hover_text(LOCKED_HOVER_HINT)
            .clicked();
        ui.add_enabled_ui(!surface.locked, |ui| mesh_stepper(ui, state))
            .response
            .on_disabled_hover_text(LOCKED_HOVER_HINT);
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
    fit_to_scan(ui, editor, state, id, has_scan, surface.locked);
    if has_scan && surface.guessed.is_none() && surface.masks.is_empty() {
        ui.add_space(2.0);
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new("This surface was made before lumap learned true shapes.")
                    .weak()
                    .small(),
            );
            let (enabled, disabled_why) = if editor.show_mode {
                (false, "Stop the show first")
            } else if surface.locked {
                (false, LOCKED_HOVER_HINT)
            } else {
                (true, "")
            };
            if ui
                .add_enabled(enabled, egui::Button::new("Remake it true"))
                .on_hover_text(
                    "Straighten this surface onto its wall plane from the scan. Undo puts it back.",
                )
                .on_disabled_hover_text(disabled_why)
                .clicked()
            {
                if let Err(why) = lumap_session::outline_surface::remake_surface_true(editor, id) {
                    state.error = Some(why);
                }
            }
        });
    }
}

/// Fit to scan: the ways a four-corner surface follows what the scan saw, in one menu. With
/// several surfaces chosen it says how many and fits them all.
fn fit_to_scan(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    id: &str,
    has_scan: bool,
    locked: bool,
) {
    let chosen = editor.selected_surfaces();
    if chosen.len() > 1 {
        let label = format!("{FIT_MENU} ({})", chosen.len());
        let all_locked = chosen.iter().all(|sid| editor.is_locked(sid));
        if let Some(fit) = fit_menu(ui, editor, &label, any_scanned(editor, &chosen), all_locked) {
            fit_all(ui, editor, &chosen, fit);
        }
        return;
    }
    let fit = fit_menu(ui, editor, FIT_MENU, has_scan, locked);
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
        LOCKED_HOVER_HINT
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
    let all_locked = chosen.iter().all(|sid| editor.is_locked(sid));
    if let Some(fit) = fit_menu(ui, editor, FIT_ALL_MENU, scanned, all_locked) {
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
    // Sync the steppers whenever another curve is selected or the curve's own size changes
    // (after Apply patches or Undo), without overwriting edits while the user adjusts them.
    let key = mesh_stepper_key();
    let current = (id.to_string(), b.cols, b.rows);
    let synced: Option<(String, u32, u32)> = ui.data(|d| d.get_temp(key));
    if synced.as_ref() != Some(&current) {
        state.mesh_cols = b.cols;
        state.mesh_rows = b.rows;
        ui.data_mut(|d| d.insert_temp(key, current));
    }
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
        ui.add_enabled_ui(!locked, |ui| mesh_stepper(ui, state))
            .response
            .on_disabled_hover_text(LOCKED_HOVER_HINT);
        let differs = (state.mesh_cols, state.mesh_rows) != (b.cols, b.rows);
        if ui
            .add_enabled(
                differs && !locked,
                egui::Button::new("Apply patches").small(),
            )
            .on_hover_text("More or fewer points. The shape stays.")
            .on_disabled_hover_text(if locked {
                LOCKED_HOVER_HINT
            } else {
                "Already this size"
            })
            .clicked()
        {
            apply_patches(editor, id, b, state.mesh_cols, state.mesh_rows);
        }
    });
    ui.horizontal_wrapped(|ui| {
        if ui
            .add_enabled(!locked, egui::Button::new("Flatten the curve"))
            .on_disabled_hover_text(LOCKED_HOVER_HINT)
            .clicked()
        {
            if let Ok(flat) = WarpKind::Quad(b.outer_quad()).to_bezier(b.cols, b.rows) {
                editor.set_warp(id, WarpKind::Bezier(flat));
                editor.commit();
            }
        }
        if ui
            .add_enabled(!locked, egui::Button::new("Back to four corners"))
            .on_disabled_hover_text(LOCKED_HOVER_HINT)
            .clicked()
        {
            editor.set_warp(id, WarpKind::Quad(b.outer_quad()));
            editor.commit();
        }
    });
}

/// Gives a curve `cols` by `rows` patches, keeping the shape it has via [`BezierMesh::resample`].
fn apply_patches(editor: &mut Editor, id: &str, b: &BezierMesh, cols: u32, rows: u32) {
    match b.resample(cols, rows) {
        Ok(resampled) => {
            editor.set_warp(id, WarpKind::Bezier(resampled));
            editor.commit();
        }
        Err(e) => editor.problem(e.to_string()),
    }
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
                    .add_enabled(
                        !surface.locked,
                        egui::Button::new(format!("Share one picture ({})", group.len())),
                    )
                    .on_hover_text(
                        "Lay this surface's content across all selected surfaces as one picture",
                    )
                    .on_disabled_hover_text(LOCKED_HOVER_HINT)
                    .clicked()
            {
                let src = surface.source.clone();
                if let Err(e) = lay(editor, &group, Frame::Together, Some(&src)) {
                    editor.problem(e);
                }
            }
            if ui
                .add_enabled(!surface.locked, egui::Button::new("Across the room"))
                .on_hover_text(
                    "Lay this surface's content across every scanned surface in the room",
                )
                .on_disabled_hover_text(LOCKED_HOVER_HINT)
                .clicked()
            {
                let src = surface.source.clone();
                if let Err(e) = lay(editor, &[], Frame::Room, Some(&src)) {
                    editor.problem(e);
                }
            }
        }
        if shared
            && ui
                .add_enabled(!surface.locked, egui::Button::new("A picture of its own"))
                .on_disabled_hover_text(LOCKED_HOVER_HINT)
                .clicked()
        {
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
        // The button under the menu makes the scan from here, so the words name no workspace.
        assert!(FIT_NEEDS_SCAN.starts_with(Step::Scan(String::new()).words()));
        assert!(FIT_NEEDS_SCAN.is_ascii());
        assert!(FIT_ITEMS.iter().all(|(_, _, hint)| hint.is_ascii()));
    }
}
