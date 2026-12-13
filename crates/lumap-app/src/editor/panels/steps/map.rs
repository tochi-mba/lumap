//! Design workspace Layers & Surface toolbar: surfaces on the left for the active projector,
//! canvas view & overlay toolbar, surface action bar, and surface inspector.

use super::super::super::canvas::{CanvasState, CanvasView};
use super::super::super::{Editor, Selection};
use super::super::shell::Workspace;
use super::super::{Actions, PanelState};
pub use super::map_actions::action_bar;
pub(super) use super::map_actions::pins_section;
pub use super::map_inspector::surface_panel;
use eframe::egui::{self, RichText};
use lumap_core::project::BlendMode;

/// The projector the canvas shows: the one the selection is on, else the canvas's own choice,
/// else the first.
pub fn current_projector(editor: &Editor, canvas: &CanvasState) -> Option<String> {
    let from_selection = match &editor.selection {
        Selection::Output(id) => Some(id.clone()),
        Selection::Surface { id, .. } => editor.project.surface(id).map(|s| s.output.clone()),
        Selection::None | Selection::Source(_) => None,
    };
    from_selection
        .or_else(|| canvas.output.clone())
        .filter(|o| editor.project.output(o).is_some())
        .or_else(|| editor.project.outputs.first().map(|o| o.id.clone()))
}

/// Plain words for a blend mode.
pub fn blend_label(mode: BlendMode) -> &'static str {
    match mode {
        BlendMode::Normal => "Normal",
        BlendMode::Add => "Brighten (add)",
        BlendMode::Screen => "Light (screen)",
        BlendMode::Multiply => "Darken (multiply)",
    }
}

/// The toolbar above the canvas: projector tabs, mutually exclusive view switcher,
/// Design tools (scoped to Design in Projector view), and the unified Overlays popover.
#[allow(clippy::too_many_lines)]
pub fn toolbar(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    canvas: &mut CanvasState,
    state: &mut PanelState,
    actions: &mut Actions,
    workspace: Workspace,
) {
    ui.horizontal_wrapped(|ui| {
        ui.add_space(8.0);
        let current = current_projector(editor, canvas);
        let ids: Vec<String> = editor
            .project
            .outputs
            .iter()
            .map(|o| o.id.clone())
            .collect();
        let any_scan = editor
            .project
            .outputs
            .iter()
            .any(|o| editor.scans.get(&o.id).is_some());
        // Mutually exclusive 3-way view selector (Output Space, Room Camera Space, Stage Layout).
        if !(workspace == Workspace::Rig && canvas.is_stage()) {
            for id in &ids {
                let active =
                    canvas.view == CanvasView::Projector && current.as_deref() == Some(id.as_str());
                if ui
                    .selectable_label(active, id)
                    .on_hover_text("Show and edit this projector's picture")
                    .clicked()
                {
                    canvas.view = CanvasView::Projector;
                    canvas.seen_from = super::map_views::SeenFrom::Projector;
                    canvas.output = Some(id.clone());
                    editor.selection = Selection::Output(id.clone());
                    editor.extra_selected.clear();
                }
            }
            if !ids.is_empty() {
                ui.separator();
            }
        }
        if ui
            .selectable_label(canvas.view == CanvasView::Projector, "Projector")
            .on_hover_text("Edit the picture exactly as the projector sends it, pixel for pixel")
            .clicked()
        {
            canvas.view = CanvasView::Projector;
            canvas.seen_from = super::map_views::SeenFrom::Projector;
        }
        if any_scan
            && ui
                .selectable_label(canvas.view == CanvasView::WholeRoom, "Whole room")
                .on_hover_text(
                    "See the room through the camera and edit surfaces where they land on the \
                     real wall",
                )
                .clicked()
        {
            canvas.view = CanvasView::WholeRoom;
            if canvas.seen_from == super::map_views::SeenFrom::Projector {
                canvas.seen_from = super::map_views::SeenFrom::MainCamera;
            }
        }
        if ui
            .selectable_label(canvas.view == CanvasView::Stage, "Stage view")
            .on_hover_text("Arrange your projectors across the displays they are plugged into (T)")
            .clicked()
        {
            canvas.view = if canvas.view == CanvasView::Stage {
                CanvasView::Projector
            } else {
                CanvasView::Stage
            };
        }

        let scan = current.as_deref().and_then(|o| editor.scans.get(o));
        if workspace == Workspace::Design && canvas.view != CanvasView::Stage {
            super::map_views::seen_from_combo(ui, editor, canvas, current.as_deref());
        }
        if workspace == Workspace::Design && canvas.view == CanvasView::Projector {
            ui.separator();
            if let Some(out) = current.clone() {
                if ui.button("Add surface").clicked() {
                    editor.add_surface(&out);
                }
            }
            let selected = match &editor.selection {
                Selection::Surface { id, .. } => Some(id.clone()),
                _ => None,
            };
            if ui
                .add_enabled(selected.is_some(), egui::Button::new("Add cut-out"))
                .on_hover_text("A shape that hides (or alone shows) part of the selected surface")
                .on_disabled_hover_text("Select a surface first: a cut-out belongs to one surface.")
                .clicked()
            {
                if let Some(id) = selected {
                    editor.add_mask(&id);
                }
            }
            mappings_toolbar_menu(ui, editor, state, actions);
            if let Some(scan) = &scan {
                ui.separator();
                ui.toggle_value(
                    &mut canvas.show_found,
                    format!("Find surfaces ({})", scan.found.len()),
                )
                .on_hover_text("Surfaces the scan found; click one to use it");
                if ui
                    .button("Balance levels")
                    .on_hover_text(
                        "Bring pale surfaces down so they do not glare beside dark ones, from \
                         how much light each sent back in the scan",
                    )
                    .clicked()
                {
                    if let Err(e) = super::super::super::levels::balance(editor) {
                        editor.status = e;
                    }
                }
                ui.menu_button("Straight screen", |ui| {
                    ui.label(
                        RichText::new("Upright and rectangular from where the camera stood")
                            .small()
                            .weak(),
                    );
                    for (label, clear) in [("Whole picture", false), ("Clear wall only", true)] {
                        if ui.button(label).clicked() {
                            if let Some(o) = current.as_deref() {
                                let add = super::super::super::wall::add_straight_screen;
                                editor.status = match add(editor, o, clear) {
                                    Ok(_) => {
                                        "Added a straight screen. Drag its corners to fine-tune."
                                            .into()
                                    }
                                    Err(e) => e,
                                };
                            }
                            ui.close();
                        }
                    }
                });
                let picking = canvas.tool == super::super::super::canvas::Tool::Pick;
                if ui
                    .selectable_label(picking, "Pick Surface")
                    .on_hover_text(
                        "Click any object in the wall photo to turn it into a surface. Esc \
                         to stop.",
                    )
                    .clicked()
                {
                    canvas.tool = if picking {
                        super::super::super::canvas::Tool::Edit
                    } else {
                        super::super::super::canvas::Tool::Pick
                    };
                    canvas.picked = None;
                }
                let pinning = canvas.tool == super::super::super::canvas::Tool::Pin;
                let has_surface = matches!(editor.selection, Selection::Surface { .. });
                if ui
                    .add_enabled(
                        has_surface || pinning,
                        egui::Button::selectable(pinning, "Pin a point"),
                    )
                    .on_hover_text(
                        "Mark a spot of the real wall (a light switch, a frame corner) on the \
                         selected surface. If the projector moves, lumap uses pins to put the \
                         surface back.",
                    )
                    .on_disabled_hover_text("Select a surface first, then click the wall photo.")
                    .clicked()
                {
                    canvas.tool = if pinning {
                        super::super::super::canvas::Tool::Edit
                    } else {
                        super::super::super::canvas::Tool::Pin
                    };
                }
                if !editor.edit_on_wall {
                    canvas.hands_map = false;
                }
                ui.add_enabled_ui(editor.edit_on_wall, |ui| {
                    ui.toggle_value(&mut canvas.hands_map, "Hands")
                        .on_hover_text("Pinch near a corner on the real wall to grab and move it")
                        .on_disabled_hover_text(
                            "Turn on Edit on the wall first: hands move the handles shown there.",
                        );
                });
            }
        }
        if canvas.view != CanvasView::Stage {
            ui.separator();
            overlays_menu(ui, editor, canvas, scan.as_ref(), current.as_deref());
            ui.toggle_value(&mut canvas.handles.snap, "Snap")
                .on_hover_text("Snap corners to the grid, edges and centre (S)");
            ui.toggle_value(&mut editor.edit_on_wall, "Edit on the wall")
                .on_hover_text("Show the handles on the projectors too, and drag them there");
            if canvas.view == CanvasView::Projector
                && ui
                    .button("Fit view")
                    .on_hover_text("Fit the whole projector picture in the canvas (0)")
                    .clicked()
            {
                canvas.reset_view();
            }
        }
    });
}

fn overlays_menu(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    canvas: &mut CanvasState,
    scan: Option<&std::sync::Arc<crate::editor::scan::ScanData>>,
    current_output: Option<&str>,
) {
    let is_room = canvas.view == CanvasView::WholeRoom;
    let has_scan = scan.is_some();
    let any_scan = editor
        .project
        .outputs
        .iter()
        .any(|o| editor.scans.get(&o.id).is_some());
    let has_focus = scan.is_some_and(|s| s.sharp.width > 0);
    let has_features = scan.is_some_and(|s| !s.features.is_empty());
    let has_unreached = scan.is_some_and(|s| s.unreached.mask.width > 0);
    let comp_on = editor.project.companion.enabled
        && current_output.is_some_and(|o| super::companion_ui::companion_targets_output(editor, o));
    let active_count = if is_room {
        usize::from(any_scan && canvas.focus.preview)
    } else {
        [
            has_scan && canvas.wall_photo,
            has_scan && canvas.focus.preview,
            has_focus && canvas.focus.map,
            has_unreached && canvas.show_unreached,
            has_features && canvas.show_features,
            has_scan && canvas.show_found,
            comp_on && canvas.companion.show_dead_zones,
            canvas.show_grid,
        ]
        .into_iter()
        .filter(|&b| b)
        .count()
    };
    let title = if active_count > 0 {
        format!("Overlays ({active_count})")
    } else {
        "Overlays".to_string()
    };
    let menu_resp = ui.menu_button(title, |ui| {
        if is_room {
            if any_scan {
                ui.checkbox(&mut canvas.focus.preview, "Room preview")
                    .on_hover_text(
                        "Shows how the picture will really look on the wall: soft where the \
                         projector is out of focus, shadowed behind objects, and faded by room \
                         light",
                    );
                ui.separator();
            }
            ui.label(
                RichText::new(
                    "The other overlays (wall photo, focus map, shadows, room features, AI zones, \
                     grid) show in Projector view.",
                )
                .weak()
                .small(),
            );
            if ui.small_button("Switch to Projector view").clicked() {
                canvas.view = CanvasView::Projector;
                canvas.seen_from = super::map_views::SeenFrom::Projector;
                ui.close();
            }
            return;
        }
        if has_scan {
            scan_overlays(ui, canvas, has_focus, has_unreached, has_features);
            ui.separator();
        }
        if comp_on {
            ui.checkbox(&mut canvas.companion.show_dead_zones, "AI dead zones")
                .on_hover_text("Blurry, shadowed, clutter, and manual dead zones avoided by AI");
        }
        ui.checkbox(&mut canvas.show_grid, "Grid")
            .on_hover_text("Alignment grid on the canvas (G)");
    });
    menu_resp
        .response
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, "Overlays"));
}

/// The overlays that come from the current projector's scan.
fn scan_overlays(
    ui: &mut egui::Ui,
    canvas: &mut CanvasState,
    has_focus: bool,
    has_unreached: bool,
    has_features: bool,
) {
    ui.checkbox(&mut canvas.wall_photo, "Wall photo")
        .on_hover_text("What this projector sees, from the camera scan");
    if canvas.wall_photo {
        ui.horizontal(|ui| {
            let lbl = ui.label("Photo opacity");
            ui.add(
                egui::Slider::new(&mut canvas.wall_opacity, 0.1..=1.0)
                    .custom_formatter(|v, _| format!("{:.0}%", v * 100.0)),
            )
            .labelled_by(lbl.id);
        });
    }
    ui.checkbox(&mut canvas.focus.preview, "Room preview")
        .on_hover_text(
            "Shows how the picture will really look on the wall: soft where the projector is \
             out of focus, shadowed behind objects, and faded by room light. The projectors \
             themselves stay sharp",
        );
    ui.add_enabled_ui(has_focus, |ui| {
        ui.checkbox(&mut canvas.focus.map, "Focus map")
            .on_hover_text("How sharp this projector's picture is across the room")
            .on_disabled_hover_text(
                "This scan has no sharpness measurement. Scan this projector again in Rig.",
            );
    });
    ui.add_enabled_ui(has_unreached, |ui| {
        ui.checkbox(&mut canvas.show_unreached, "Unreached shadows")
            .on_hover_text(
                "Parts of the wall the projector cannot light because something is in the way",
            )
            .on_disabled_hover_text("Nothing blocks this projector's light in the scan.");
    });
    ui.add_enabled_ui(has_features, |ui| {
        ui.checkbox(&mut canvas.show_features, "Room features")
            .on_hover_text("Ledges, lips, corners and clutter found in the scan")
            .on_disabled_hover_text("The scan found no ledges, corners or clutter here.");
    });
    ui.checkbox(&mut canvas.show_found, "Found surfaces")
        .on_hover_text("Flat areas the scan found; click one on the canvas to use it");
}

/// Mappings menu inside the Map toolbar: save the current spot, recall one, or export/import.
fn mappings_toolbar_menu(
    ui: &mut egui::Ui,
    editor: &Editor,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    ui.menu_button("Mappings", |ui| {
        super::super::shell::room_spots_menu_items(ui, &editor.project.name, state, actions, true);
    });
}

/// Inner UI for the Design workspace's Surfaces left rail: the current projector's hierarchy
/// (Groups, Surfaces, Masks & Pins) with full-row drag and saved room spots below.
pub fn layers_contents(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    canvas: &CanvasState,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    super::outliner::scene_outliner(ui, editor, canvas, state, 140.0);
    ui.separator();
    room_spots_section(ui, editor, state, actions);
}

fn room_spots_section(
    ui: &mut egui::Ui,
    editor: &Editor,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    egui::CollapsingHeader::new("Saved room spots")
        .default_open(false)
        .show(ui, |ui| {
            egui::ScrollArea::vertical()
                .id_salt("lumap-room-spots-scroll")
                .max_height(180.0)
                .show(ui, |ui| {
                    super::super::shell::room_spots_menu_items(
                        ui,
                        &editor.project.name,
                        state,
                        actions,
                        false,
                    );
                });
        });
}
