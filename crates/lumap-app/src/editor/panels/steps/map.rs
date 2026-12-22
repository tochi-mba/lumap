//! Design workspace Layers & Surface toolbar: surfaces on the left for the active projector,
//! canvas view & overlay toolbar, surface action bar, and surface inspector.

use super::super::super::canvas::{CanvasState, CanvasView, Tool};
use super::super::super::focus_view::{SIMULATE, SIMULATE_HINT};
use super::super::super::scan::ScanData;
use super::super::super::{Editor, Selection};
use super::super::missing::{self, Step, Want};
use super::super::shell::Workspace;
use super::super::{Actions, PanelState};
pub use super::map_actions::action_bar;
pub(super) use super::map_actions::pins_section;
pub use super::map_inspector::surface_panel;
use eframe::egui::{self, RichText};
use lumap_core::project::BlendMode;
use lumap_session::hand_sight::HandSight;
use std::sync::Arc;

/// The accessible name of the toolbar's "+ Add" menu. The Library has a "+ Add" of its own
/// (for media) on the same screen, so the two need different names for a screen reader, the
/// lab and the tests.
pub const ADD_MENU: &str = "Add to canvas";

/// The accessible name of the toolbar's "Tools" menu, whatever tool its title shows as active.
pub const TOOLS_MENU: &str = "Tools";

/// Why a tool that works on the wall photo is greyed out.
pub const NEEDS_SCAN: &str =
    "Scan this projector first: this works on the wall photo from the scan.";

/// Why "Add cut-out" is greyed out.
pub const CUT_OUT_NEEDS_SURFACE: &str = "Select a surface first: a cut-out belongs to one surface.";

/// The Fit view button's tooltip. The key is spelled out: a bare "(0)" read as a count.
pub const FIT_VIEW_HINT: &str =
    "Fit the whole projector picture in the canvas. Shortcut: the 0 (zero) key.";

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

/// What the Tools menu's button says: the active canvas tool, so it shows without opening
/// the menu.
#[must_use]
pub fn tools_title(tool: Tool) -> &'static str {
    match tool {
        Tool::Edit => "Tools",
        Tool::Pick => "Tools: Pick",
        Tool::Pin => "Tools: Pin",
    }
}

/// The toolbar above the canvas, in groups: the projector tabs and the one view switcher;
/// on Design, in the projector's own view, "+ Add" and "Tools"; then Overlays, Snap,
/// Magnifier, Edit on the wall (with Hands under it) and Fit view.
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
        view_group(ui, editor, canvas, workspace, current.as_deref());
        let scan = current.as_deref().and_then(|o| editor.scans.get(o));
        let designing = workspace == Workspace::Design && canvas.view == CanvasView::Projector;
        if designing {
            ui.separator();
            add_menu(ui, editor, current.as_deref(), scan.is_some());
            tools_menu(ui, editor, canvas, state, actions, scan.as_ref());
        }
        if canvas.view != CanvasView::Stage {
            ui.separator();
            overlays_menu(ui, editor, canvas, scan.as_ref(), current.as_deref());
            crate::theme::toggle(ui, &mut canvas.handles.snap, "Snap")
                .on_hover_text(crate::editor::handles::SNAP_HINT);
            crate::theme::toggle(ui, &mut canvas.magnifier, "Magnifier").on_hover_text(
                "While you drag a corner or a side on the canvas, a round glass beside the \
                 pointer shows the place about 6 times larger.",
            );
            edit_on_wall_group(ui, editor, canvas, state, designing && scan.is_some());
            if canvas.view == CanvasView::Projector
                && ui
                    .button("Show all of it")
                    .on_hover_text(FIT_VIEW_HINT)
                    .clicked()
            {
                canvas.reset_view();
            }
        }
        if workspace == Workspace::Design {
            design_layout(ui, state);
        }
        let sim = ui
            .add(egui::Button::selectable(
                state.wall_sim_open,
                "Practice wall",
            ))
            .on_hover_text("Open Practice wall without a physical projector (Ctrl+Shift+M)");
        crate::theme::says_on(&sim, state.wall_sim_open);
        if sim.clicked() {
            actions.toggle_wall_sim = true;
        }
    });
}

/// Keep the exit reachable even if both rails are hidden.
fn design_layout(ui: &mut egui::Ui, state: &mut PanelState) {
    let focused = state.hide_library_rail && state.hide_inspector;
    if focused {
        if crate::theme::primary_button(ui, "Show panels").clicked() {
            state.hide_library_rail = false;
            state.hide_inspector = false;
        }
        return;
    }
    ui.menu_button("Layout", |ui| {
        if ui.ctx().content_rect().width() < 960.0 {
            if ui.button("Show browser").clicked() {
                state.hide_library_rail = false;
                state.compact_inspector = false;
                ui.close();
            }
            if ui.button("Show inspector").clicked() {
                state.hide_inspector = false;
                state.compact_inspector = true;
                ui.close();
            }
        }
        for (name, hidden) in [
            ("Surfaces and library", &mut state.hide_library_rail),
            ("Inspector", &mut state.hide_inspector),
        ] {
            let mut visible = !*hidden;
            if ui.checkbox(&mut visible, name).changed() {
                *hidden = !visible;
                ui.close();
            }
        }
        if ui.button("Reset layout").clicked() {
            state.layout_revision = state.layout_revision.wrapping_add(1);
            state.compact_inspector = false;
            state.hide_library_rail = false;
            state.hide_inspector = false;
            ui.close();
        }
        if ui.button("Focus canvas").clicked() {
            state.hide_library_rail = true;
            state.hide_inspector = true;
            ui.close();
        }
    });
}

/// The projector tabs, the one view switcher, and the stage view's own button.
fn view_group(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    canvas: &mut CanvasState,
    workspace: Workspace,
    current: Option<&str>,
) {
    let ids: Vec<String> = editor
        .project
        .outputs
        .iter()
        .map(|o| o.id.clone())
        .collect();
    if !(workspace == Workspace::Rig && canvas.is_stage()) {
        for id in &ids {
            let active = canvas.view == CanvasView::Projector && current == Some(id.as_str());
            if crate::theme::choice(ui, active, id)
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
    super::map_views::view_switcher(ui, editor, canvas, current);
    if ui
        .add(crate::theme::Switch::toggle(
            canvas.view == CanvasView::Stage,
            "Stage view",
        ))
        .on_hover_text("Arrange your projectors across the displays they are plugged into (T)")
        .clicked()
    {
        canvas.view = if canvas.view == CanvasView::Stage {
            CanvasView::Projector
        } else {
            CanvasView::Stage
        };
    }
}

/// "+ Add": a surface, a cut-out on the selected surface, or a straight screen from the scan.
fn add_menu(ui: &mut egui::Ui, editor: &mut Editor, current: Option<&str>, has_scan: bool) {
    let menu = ui.menu_button("+ Add", |ui| {
        let add = missing::waiting(
            ui,
            current.is_some(),
            egui::Button::new("Add surface"),
            "Add a projector first: a surface belongs to one.",
        )
        .on_hover_text(
            "A new surface on this projector. Drag its corners onto what you want to light.",
        );
        if add.clicked() {
            if let Some(out) = current {
                editor.add_surface(out);
            }
        }
        if current.is_none() {
            let wants = vec![Want::AddSurface];
            if missing::row(ui, editor, Step::AddProjector, "add a surface to it", wants) {
                ui.close();
            }
        }
        let selected = match &editor.selection {
            Selection::Surface { id, .. } => Some(id.clone()),
            _ => None,
        };
        if ui
            .add_enabled(selected.is_some(), egui::Button::new("Add cut-out"))
            .on_hover_text("A shape that hides (or alone shows) part of the selected surface")
            .on_disabled_hover_text(CUT_OUT_NEEDS_SURFACE)
            .clicked()
        {
            if let Some(id) = selected {
                editor.add_mask(&id);
            }
        }
        if let Some(id) = only_surface(editor, current) {
            let wants = vec![Want::CutOut(id.clone())];
            let step = Step::SelectSurface(id);
            if missing::row(ui, editor, step, "cut a shape out of it", wants) {
                ui.close();
            }
        }
        ui.add_enabled_ui(has_scan, |ui| {
            ui.menu_button("Straight screen", |ui| {
                straight_screen_items(ui, editor, current);
            })
            .response
            .on_disabled_hover_text(
                "Scan this projector first: a straight screen is squared up from the scan.",
            );
        });
        if let Some(out) = current.filter(|_| !has_scan) {
            let wants = [false, true].map(|clear| Want::StraightScreen {
                output: out.to_string(),
                clear,
            });
            let step = Step::Scan(out.to_string());
            if missing::row(ui, editor, step, "add a straight screen", wants.into()) {
                ui.close();
            }
        }
    });
    crate::editor::ghost_overlay::Destination::New.point(&menu.response);
    menu.response
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, ADD_MENU));
}

/// With no surface selected, the one on projector `output` when there is only one: with more,
/// which one is meant is the person's to say.
fn only_surface(editor: &Editor, output: Option<&str>) -> Option<String> {
    if matches!(editor.selection, Selection::Surface { .. }) {
        return None;
    }
    let all = editor.project.surfaces.iter();
    let mut here = all.filter(|s| Some(s.output.as_str()) == output);
    let only = here.next()?;
    here.next().is_none().then(|| only.id.clone())
}

/// The two straight screens the scan can square up.
fn straight_screen_items(ui: &mut egui::Ui, editor: &mut Editor, current: Option<&str>) {
    ui.label(
        RichText::new("Upright and rectangular from where the camera stood")
            .small()
            .weak(),
    );
    for (label, clear) in [("Whole picture", false), ("Clear wall only", true)] {
        if ui.button(label).clicked() {
            if let Some(o) = current {
                straight_screen(editor, o, clear);
            }
            ui.close();
        }
    }
}

/// Adds a straight screen on `output`, only on `clear` wall if asked, and says how it went.
pub fn straight_screen(editor: &mut Editor, output: &str, clear: bool) {
    let add = super::super::super::wall::add_straight_screen;
    editor.status = match add(editor, output, clear) {
        Ok(_) => "Added a straight screen. Drag its corners to fine-tune.".into(),
        Err(e) => e,
    };
}

/// Under the Tools that work on the wall photo of projector `output`, while it has none: the
/// way to a scan.
fn tools_need_scan(ui: &mut egui::Ui, editor: &Editor, output: Option<&str>) {
    let mut wants = vec![Want::FindSurfaces, Want::PickTool];
    if matches!(editor.selection, Selection::Surface { .. }) {
        wants.push(Want::PinPoint);
    }
    if !editor.project.surfaces.is_empty() {
        wants.push(Want::EvenOut);
    }
    let step = output.map_or(Step::AddProjector, |o| Step::Scan(o.to_string()));
    if missing::row(ui, editor, step, "use these tools", wants) {
        ui.close();
    }
}

/// "Tools": what works on the scan's wall photo (find surfaces, pick an object, pin a point,
/// balance levels), then the saved mappings. The button names the active tool.
fn tools_menu(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    canvas: &mut CanvasState,
    state: &mut PanelState,
    actions: &mut Actions,
    scan: Option<&Arc<ScanData>>,
) {
    let menu = ui.menu_button(tools_title(canvas.tool), |ui| {
        // Each tool says why it waits; the group says it too, between them.
        ui.add_enabled_ui(scan.is_some(), |ui| {
            scan_tools(ui, editor, canvas, scan.map(|s| s.found.len()));
        })
        .response
        .on_disabled_hover_text(NEEDS_SCAN);
        if scan.is_none() {
            let current = current_projector(editor, canvas);
            tools_need_scan(ui, editor, current.as_deref());
        }
        ui.separator();
        ui.menu_button("Mappings", |ui| {
            super::super::shell::room_spots_menu_items(
                ui,
                &editor.project.name,
                state,
                actions,
                true,
            );
        })
        .response
        .on_hover_text(
            "Save where the projector sits and every surface's shape, or bring one back",
        );
        ui.separator();
        super::super::unused_scans::menu_item(ui, actions);
    });
    menu.response
        .widget_info(|| egui::WidgetInfo::labeled(egui::Role::Button, true, TOOLS_MENU));
}

/// The tools that work on the scan's wall photo. `found` is how many surfaces the scan found,
/// `None` without a scan (the caller greys the whole group out then).
fn scan_tools(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    canvas: &mut CanvasState,
    found: Option<usize>,
) {
    let find = found.map_or_else(
        || "Find surfaces".to_string(),
        |n| format!("Find surfaces ({n})"),
    );
    crate::theme::toggle(ui, &mut canvas.show_found, find)
        .on_hover_text("Surfaces the scan found; click one to use it")
        .on_disabled_hover_text(NEEDS_SCAN);
    let picking = canvas.tool == Tool::Pick;
    if ui
        .add(crate::theme::Switch::toggle(
            picking,
            "Pick a thing in the photo",
        ))
        .on_hover_text("Click any object in the wall photo to turn it into a surface. Esc to stop.")
        .on_disabled_hover_text(NEEDS_SCAN)
        .clicked()
    {
        canvas.tool = if picking { Tool::Edit } else { Tool::Pick };
        canvas.picked = None;
    }
    let pinning = canvas.tool == Tool::Pin;
    let has_surface = matches!(editor.selection, Selection::Surface { .. });
    if ui
        .add_enabled(
            has_surface || pinning,
            crate::theme::Switch::toggle(pinning, "Pin a point"),
        )
        .on_hover_text(super::map_actions::PIN_HINT)
        .on_disabled_hover_text(if found.is_some() {
            "Select a surface first, then click the wall photo."
        } else {
            NEEDS_SCAN
        })
        .clicked()
    {
        canvas.tool = if pinning { Tool::Edit } else { Tool::Pin };
    }
    if ui
        .button("Even out bright and pale")
        .on_hover_text(
            "Bring pale surfaces down so they do not glare beside dark ones, from how much \
             light each sent back in the scan",
        )
        .on_disabled_hover_text(NEEDS_SCAN)
        .clicked()
    {
        if let Err(e) = super::super::super::levels::balance(editor) {
            editor.problem(e);
        }
    }
}

/// "Edit on the wall" and, under it, "Hands": pinching at the real wall moves the handles
/// shown there, so Hands is only offered while they are, and goes off with them.
fn edit_on_wall_group(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    canvas: &mut CanvasState,
    state: &mut PanelState,
    hands_offered: bool,
) {
    crate::theme::toggle(ui, &mut editor.edit_on_wall, "Edit on the wall")
        .on_hover_text("Show the handles on the projectors too, and drag them there");
    if !editor.edit_on_wall {
        canvas.hands_map = false;
    } else if hands_offered {
        let hands = crate::theme::toggle(ui, &mut canvas.hands_map, "Hands").on_hover_text(
            "With Edit on the wall on: pinch near a corner on the real wall to grab and \
                 move it",
        );
        if canvas.hands_map {
            super::try_hand::door(ui, state);
            let why = state.try_hand.missing(std::time::Instant::now());
            if let Some(why) = why.filter(|_| hands.changed()) {
                editor.problem(HandSight::Missing(why).words());
            }
        }
    }
}

fn overlays_menu(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    canvas: &mut CanvasState,
    scan: Option<&Arc<ScanData>>,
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
                ui.checkbox(&mut canvas.focus.preview, SIMULATE)
                    .on_hover_text(SIMULATE_HINT);
                ui.separator();
            }
            ui.label(
                RichText::new(
                    "The other overlays (wall photo, focus map, shadows, room edges, AI zones, \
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
            if let Some(out) = current_output.filter(|_| !has_focus) {
                let step = Step::ScanAgain(out.to_string());
                if missing::row(ui, editor, step, "see the focus map", vec![Want::FocusMap]) {
                    ui.close();
                }
            }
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
    ui.checkbox(&mut canvas.focus.preview, SIMULATE)
        .on_hover_text(SIMULATE_HINT);
    ui.add_enabled_ui(has_focus, |ui| {
        ui.checkbox(&mut canvas.focus.map, "Focus map")
            .on_hover_text("How sharp this projector's picture is across the room")
            .on_disabled_hover_text(
                "This scan has no sharpness measurement. Scan this projector again.",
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
        ui.checkbox(&mut canvas.show_features, "Room edges")
            .on_hover_text("Edges the scan found that look good lit, and clutter to leave dark")
            .on_disabled_hover_text("The scan found no edges or clutter here.");
    });
    ui.checkbox(&mut canvas.show_found, "Found surfaces")
        .on_hover_text("Flat areas the scan found; click one on the canvas to use it");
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
