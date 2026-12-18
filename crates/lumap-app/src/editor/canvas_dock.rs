//! The strips docked in the top-left corner of the Map canvas: the pill that says the room
//! simulation is drawing, the strip of the active tool (Pick, Pin), and the areas the scan
//! found. They stack in one column under the canvas header, so none covers another, none
//! moves when the picture is panned or zoomed, and no overlay can hide which tool is active.

use super::canvas::{CanvasState, PressPreview, Tool};
use super::scan::ScanData;
use super::{Editor, Selection};
use eframe::egui::{self, Rect, RichText};
use lumap_core::geom::Vec2;
use lumap_session::outline_surface::{add_all_as_one, add_suggestion, Guard, GUARD};
use std::sync::Arc;

/// One strip of the dock.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Strip {
    /// "Simulate room optics: on".
    Simulation,
    /// The Pick tool: its two sliders and the way out.
    Pick,
    /// The Pin tool: what a click does and the way out.
    Pin,
    /// The areas the scan found and what to make of them.
    Found,
}

/// The strips to stack this frame, top first: the simulation pill, then the active tool, then
/// the found areas. All three can show at once, which is why they share one column.
#[must_use]
pub fn strips(simulating: bool, tool: Tool, found: bool) -> Vec<Strip> {
    let mut stack = Vec::new();
    if simulating {
        stack.push(Strip::Simulation);
    }
    match tool {
        Tool::Edit => {}
        Tool::Pick => stack.push(Strip::Pick),
        Tool::Pin => stack.push(Strip::Pin),
    }
    if found {
        stack.push(Strip::Found);
    }
    stack
}

/// The narrowest the dock is useful at.
const MIN_WIDTH: f32 = 160.0;

/// Where the dock goes in the canvas viewport `avail` and how wide it may grow before its
/// strips wrap: the top-left corner under the header, as wide as the canvas. While the Focus
/// map draws its key in the top-right corner (`focus_key`) the dock stops short of it, and on
/// a canvas too narrow for both side by side it goes under the key and the overlay tags.
#[must_use]
pub fn place(avail: Rect, focus_key: bool) -> (egui::Pos2, f32) {
    let corner = avail.left_top() + egui::vec2(8.0, 24.0);
    let full = (avail.width() - 16.0).max(MIN_WIDTH);
    if !focus_key {
        return (corner, full);
    }
    let key = super::focus_view::legend_rect(avail);
    let beside = key.left() - 8.0 - corner.x;
    if beside >= MIN_WIDTH {
        (corner, beside)
    } else {
        (egui::pos2(corner.x, key.bottom() + 28.0), full)
    }
}

/// Draws the dock in the top-left corner of the canvas viewport `avail`, under the header.
/// Nothing without a scan: every strip is about one.
pub fn show(
    ui: &egui::Ui,
    editor: &mut Editor,
    state: &mut CanvasState,
    avail: Rect,
    output: &str,
    scan: Option<&Arc<ScanData>>,
) {
    let Some(scan) = scan else {
        return;
    };
    let simulating = state.focus.preview && !state.focus.pause_simulation;
    // A wall game owns the canvas's clicks: the tools are not running then.
    let tools = !editor.builtin_game_active();
    let stack = strips(
        simulating,
        if tools { state.tool } else { Tool::Edit },
        tools && state.show_found && !scan.found.is_empty(),
    );
    if stack.is_empty() {
        return;
    }
    let size = (f64::from(scan.photo.width), f64::from(scan.photo.height));
    let (corner, width) = place(avail, state.focus.map);
    egui::Area::new(egui::Id::unique("lumap-canvas-dock"))
        .fixed_pos(corner)
        .order(egui::Order::Foreground)
        .show(ui.ctx(), |ui| {
            ui.set_max_width(width);
            for strip in stack {
                match strip {
                    Strip::Simulation => {
                        crate::theme::pill_tone(
                            ui,
                            super::focus_view::SIMULATE_PILL,
                            crate::theme::PillTone::Signal,
                        )
                        .on_hover_text(super::focus_view::SIMULATE_HINT);
                    }
                    Strip::Pick => pick_strip(ui, state, scan, size),
                    Strip::Pin => pin_strip(ui, editor, state),
                    Strip::Found => found_strip(ui, editor, state, output, scan, size),
                }
            }
        });
}

/// The Pick tool's strip: how alike the wall must look to join the outline, how far the
/// outline is trimmed, and the way out.
fn pick_strip(ui: &mut egui::Ui, state: &mut CanvasState, scan: &ScanData, size: (f64, f64)) {
    let mut changed = false;
    let mut done = false;
    crate::theme::toast_frame(false).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.strong("Pick tool");
            changed |= ui
                .add(egui::Slider::new(&mut state.wand_tolerance, 4.0..=80.0).text("Tolerance"))
                .changed();
            changed |= ui
                .add(
                    egui::Slider::new(&mut state.wand_trim_px, -10.0..=10.0)
                        .suffix(" px")
                        .text("Edge trim"),
                )
                .changed();
            if ui
                .small_button("Done")
                .on_hover_text("Leave the Pick tool (Esc)")
                .clicked()
            {
                done = true;
            }
        });
        ui.label(
            RichText::new("Click an object in the wall photo to outline it. Esc exits.")
                .small()
                .weak(),
        );
    });
    if done {
        state.tool = Tool::Edit;
        state.picked = None;
        state.wand_seed = None;
    } else if changed {
        if let Some(seed) = state.wand_seed {
            state.picked = lumap_vision::wand::pick(&scan.photo, seed, state.wand_tolerance)
                .map(|o| lumap_vision::wand::trim_outline(&o, state.wand_trim_px, size.0, size.1));
        }
    }
}

/// What the Pin tool's strip says a click will do: pin the selected surface, or that one has
/// to be selected first.
#[must_use]
pub fn pin_hint(selection: &Selection) -> String {
    match selection {
        Selection::Surface { id, .. } => {
            format!("Click a spot on the wall photo to pin it on {id}.")
        }
        _ => "Select a surface, then click a spot on the wall photo to pin it.".into(),
    }
}

/// The Pin tool's strip: what a click does, and the way out.
fn pin_strip(ui: &mut egui::Ui, editor: &Editor, state: &mut CanvasState) {
    crate::theme::toast_frame(false).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.strong("Pin tool");
            ui.label(pin_hint(&editor.selection));
            if ui
                .small_button("Done")
                .on_hover_text("Leave the Pin tool (Esc)")
                .clicked()
            {
                state.tool = Tool::Edit;
            }
        });
    });
}

/// The found areas' strip's first line: how many areas the scan found.
#[must_use]
pub fn found_title(found: usize) -> String {
    if found == 1 {
        "1 area found".into()
    } else {
        format!("{found} areas found")
    }
}

/// The found areas' strip: how many the scan found and what to make of them.
fn found_strip(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut CanvasState,
    output: &str,
    scan: &ScanData,
    size: (f64, f64),
) {
    let on = state.guard_edges;
    crate::theme::toast_frame(false).show(ui, |ui| {
        ui.label(found_title(scan.found.len()));
        ui.checkbox(&mut state.guard_edges, "Keep light off depth edges")
            .on_hover_text(format!(
                "Pull in by {GUARD:.0} px the sides that run along a step back in the room, so \
                 light meant for an object does not spill past its front edge onto what is behind"
            ));
        ui.horizontal_wrapped(|ui| {
            let valid_bounds = found_bounds(scan);
            ui.menu_button("More", |ui| {
                let combine_r = ui.button("Combine into one surface");
                if let Some(quad) = valid_bounds {
                    PressPreview {
                        output: output.to_string(),
                        outline: quad.to_vec(),
                        words: "1 combined surface".into(),
                    }
                    .point(&combine_r);
                }
                if combine_r.clicked() {
                    add_all_as_one(editor, output, &scan.found, size);
                    state.show_found = false;
                    state.found_pick = None;
                    ui.close();
                }
            });
            let add_sep = crate::theme::primary_button(ui, "Add as separate surfaces");
            if let Some(quad) = first_valid_found(scan) {
                PressPreview {
                    output: output.to_string(),
                    outline: quad,
                    words: found_title(scan.found.len()),
                }
                .point(&add_sep);
            }
            if add_sep.clicked() {
                let mut added = 0usize;
                let mut skipped = 0usize;
                for (i, suggestion) in scan.found.iter().enumerate() {
                    let shallow = scan
                        .stretch
                        .get(i)
                        .copied()
                        .flatten()
                        .is_some_and(|v| v > lumap_vision::square::SHALLOW);
                    if shallow {
                        skipped += 1;
                        continue;
                    }
                    add_suggestion(editor, output, suggestion, Guard { scan, on });
                    added += 1;
                }
                if skipped > 0 {
                    editor.status =
                        format!("Added {added}, skipped {skipped} too shallow to map cleanly.");
                }
                state.show_found = false;
                state.found_pick = None;
            }
            if ui
                .button("Hide this bar")
                .on_hover_text(
                    "The surfaces the scan found stay found: turn on Found surfaces in Overlays \
                     or Find surfaces in Tools above the canvas to show them again.",
                )
                .clicked()
            {
                state.show_found = false;
                state.found_pick = None;
            }
        });
        ui.label(
            RichText::new("Click empty space any time to deselect objects.")
                .small()
                .weak(),
        );
    });
}

fn first_valid_found(scan: &ScanData) -> Option<Vec<Vec2>> {
    let w = f64::from(scan.photo.width.max(1));
    let h = f64::from(scan.photo.height.max(1));
    for (i, suggestion) in scan.found.iter().enumerate() {
        let shallow = scan
            .stretch
            .get(i)
            .copied()
            .flatten()
            .is_some_and(|v| v > lumap_vision::square::SHALLOW);
        if !shallow && suggestion.points.len() >= 3 {
            return Some(
                suggestion
                    .points
                    .iter()
                    .map(|p| Vec2::new(p.x / w, p.y / h))
                    .collect(),
            );
        }
    }
    None
}

fn found_bounds(scan: &ScanData) -> Option<[Vec2; 4]> {
    let w = f64::from(scan.photo.width.max(1));
    let h = f64::from(scan.photo.height.max(1));
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (1.0_f64, 1.0_f64, 0.0_f64, 0.0_f64);
    let mut any = false;
    for s in &scan.found {
        for p in &s.points {
            min_x = min_x.min(p.x / w);
            min_y = min_y.min(p.y / h);
            max_x = max_x.max(p.x / w);
            max_y = max_y.max(p.y / h);
            any = true;
        }
    }
    any.then(|| {
        [
            Vec2::new(min_x, min_y),
            Vec2::new(max_x, min_y),
            Vec2::new(max_x, max_y),
            Vec2::new(min_x, max_y),
        ]
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_strips_stack_in_one_order_and_all_fit_at_once() {
        assert!(strips(false, Tool::Edit, false).is_empty());
        assert_eq!(strips(true, Tool::Edit, false), vec![Strip::Simulation]);
        assert_eq!(strips(false, Tool::Pin, false), vec![Strip::Pin]);
        // The three that used to be drawn over each other.
        assert_eq!(
            strips(true, Tool::Pick, true),
            vec![Strip::Simulation, Strip::Pick, Strip::Found]
        );
        assert_eq!(
            strips(false, Tool::Pin, true),
            vec![Strip::Pin, Strip::Found]
        );
    }

    #[test]
    fn the_dock_keeps_clear_of_the_focus_key() {
        let wide = Rect::from_min_size(egui::pos2(300.0, 60.0), egui::vec2(800.0, 600.0));
        let (corner, width) = place(wide, false);
        assert_eq!(corner, egui::pos2(308.0, 84.0));
        assert!((width - 784.0).abs() < 0.01, "{width}");
        // With the Focus key in the top-right corner the dock stays where it is and ends
        // before the key begins.
        let key = super::super::focus_view::legend_rect(wide);
        let (beside, width) = place(wide, true);
        assert_eq!(beside, corner);
        assert!(beside.x + width <= key.left(), "{width} {key:?}");
        assert!(width >= MIN_WIDTH);
        // Too narrow for both side by side: the dock goes under the key.
        let narrow = Rect::from_min_size(egui::pos2(300.0, 60.0), egui::vec2(320.0, 600.0));
        let key = super::super::focus_view::legend_rect(narrow);
        let (under, width) = place(narrow, true);
        assert!(under.y > key.bottom(), "{under:?} {key:?}");
        assert!((width - 304.0).abs() < 0.01, "{width}");
    }

    #[test]
    fn the_pin_strip_names_the_surface_a_click_will_pin() {
        let on = Selection::Surface {
            id: "wall-left".into(),
            mask: None,
        };
        assert_eq!(
            pin_hint(&on),
            "Click a spot on the wall photo to pin it on wall-left."
        );
        assert!(pin_hint(&Selection::None).starts_with("Select a surface"));
        assert!(pin_hint(&Selection::Output("left".into())).starts_with("Select a surface"));
        assert_eq!(found_title(1), "1 area found");
        assert_eq!(found_title(3), "3 areas found");
    }
}
