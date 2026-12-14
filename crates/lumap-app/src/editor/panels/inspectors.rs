//! The right-hand workspace rail & object inspector: projectors, surfaces, sources, and
//! non-hijacking decks for Ambient, Interactive, and Perform workspaces.

use super::super::{camera::CameraHub, Editor, MonitorInfo, Selection};
use super::shell::Workspace;
use super::{describe, rename_box, Actions, DesignTab, PanelState};
use crate::editor::scan::align::sheet as align_sheet;
use eframe::egui::{self, Color32, RichText};

/// Right-hand panel for the active workspace or selected object.
///
/// In `Ambient`, `Interactive`, and `Perform`, canvas selections never hijack this panel — a
/// compact 1-line selection chip with `Edit in Design` appears above the workspace deck instead.
pub fn inspector(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    monitors: &[MonitorInfo],
    camera: &mut CameraHub,
    state: &mut PanelState,
    comp_ui: &mut crate::editor::canvas::CompanionUiState,
    current_output: Option<&str>,
    actions: &mut Actions,
) {
    let vp_w = ui.ctx().content_rect().width();
    egui::Panel::right("lumap-right")
        .default_size((vp_w * 0.23).clamp(155.0, 300.0))
        .size_range(150.0..=(vp_w * 0.31).max(170.0))
        .show(ui, |ui| {
            ui.spacing_mut().slider_width = (ui.available_width() * 0.36).clamp(64.0, 125.0);
            // Keep horizontal containment inside the right rail so an indivisible wide token
            // cannot expand Panel::right past its max_size and overlap CentralPanel.
            egui::ScrollArea::both()
                .auto_shrink([false, false])
                .show(ui, |ui| {
                    ui.set_max_width(ui.available_width());
                    ui.style_mut().wrap_mode = Some(egui::TextWrapMode::Wrap);
                    let lock_right_rail = matches!(
                        state.workspace,
                        Workspace::Ambient | Workspace::Interactive | Workspace::Perform
                    );
                    if lock_right_rail {
                        // An ambient piece's Settings button selects its source: show those
                        // settings here, so the button never looks like it did nothing.
                        if let (Workspace::Ambient, Selection::Source(id)) =
                            (state.workspace, editor.selection.clone())
                        {
                            if editor.project.sources.iter().any(|s| s.id == id) {
                                piece_settings_header(ui, editor, &id);
                                source_inspector(ui, editor, &id, camera, state, actions);
                                return;
                            }
                        }
                        selection_chip(ui, editor, state);
                        workspace_inspector(ui, editor, state, comp_ui, current_output, actions);
                        return;
                    }
                    match editor.selection.clone() {
                        Selection::None => {
                            workspace_inspector(
                                ui,
                                editor,
                                state,
                                comp_ui,
                                current_output,
                                actions,
                            );
                        }
                        Selection::Output(id) => {
                            super::steps::setup::projector_inspector(
                                ui, editor, &id, monitors, state, actions,
                            );
                        }
                        Selection::Surface { id, mask } => {
                            super::steps::map::surface_panel(
                                ui, editor, &id, mask, camera, state, actions,
                            );
                        }
                        Selection::Source(id) => {
                            source_inspector(ui, editor, &id, camera, state, actions);
                        }
                    }
                });
        });
}

/// Title row above an ambient piece's settings, with the way back to the room lamp.
fn piece_settings_header(ui: &mut egui::Ui, editor: &mut Editor, id: &str) {
    ui.horizontal_wrapped(|ui| {
        if crate::theme::primary_button(ui, "Back to Ambient")
            .on_hover_text("Close these settings and go back to the room lamp and schedule.")
            .clicked()
        {
            editor.selection = Selection::None;
            editor.extra_selected.clear();
        }
        ui.label(
            RichText::new(format!("Settings: {id}"))
                .family(crate::theme::strong_family())
                .color(crate::theme::TEXT),
        );
    });
    ui.add_space(6.0);
}

fn selection_chip(ui: &mut egui::Ui, editor: &mut Editor, state: &mut PanelState) {
    let label = match &editor.selection {
        Selection::None => return,
        Selection::Output(id) => format!("Projector {id}"),
        Selection::Surface { id, .. } => format!("Surface {id}"),
        Selection::Source(id) => format!("Source {id}"),
    };
    crate::theme::card_frame().show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.label(
                RichText::new(format!("Selected: {label}"))
                    .small()
                    .color(crate::theme::TEXT),
            );
            if ui
                .small_button("Edit in Design")
                .on_hover_text("Switch to Design workspace to inspect and edit this selection")
                .clicked()
            {
                state.workspace = Workspace::Design;
            }
            if ui
                .small_button("Clear")
                .on_hover_text("Clear canvas selection")
                .clicked()
            {
                editor.selection = Selection::None;
                editor.extra_selected.clear();
            }
        });
    });
    ui.add_space(6.0);
}

/// Workspace-level right rail when no selection takes over in Rig/Design, or always in
fn rig_inspector(ui: &mut egui::Ui, editor: &mut Editor, actions: &mut Actions) {
    ui.heading("Projectors");
    crate::theme::empty_state(
        ui,
        "Select a projector",
        "Its picture, edge blending and calibration appear here.",
    );
    ui.horizontal_wrapped(|ui| {
        if ui.button("Add projector").clicked() {
            editor.add_output();
        }
        if ui
            .button("Suggest blends")
            .on_hover_text("Set blend widths from where placed projectors overlap")
            .clicked()
        {
            editor.suggest_blends();
        }
        if editor.scans.ready().len() >= 2
            && ui
                .button("Use measured blends")
                .on_hover_text("Set blend widths from where scanned projectors actually overlap")
                .clicked()
        {
            actions.measured_blends = true;
        }
    });
    if !editor.project.outputs.is_empty() {
        ui.add_space(6.0);
        ui.label(
            RichText::new(
                "Tip: Click Scan the room on the left to map your wall automatically, \
                 then switch to Design -> Library to try Snow that settles or a Look.",
            )
            .weak()
            .small(),
        );
    }
    if !editor.project.surfaces.is_empty() {
        align_sheet::start_button(ui, actions, None);
    }
}

/// Ambient / Interactive / Perform.
fn workspace_inspector(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    comp_ui: &mut crate::editor::canvas::CompanionUiState,
    current_output: Option<&str>,
    actions: &mut Actions,
) {
    let active_output = || {
        current_output
            .filter(|o| editor.project.output(o).is_some())
            .map(str::to_string)
            .or_else(|| editor.project.outputs.first().map(|o| o.id.clone()))
    };
    match state.workspace {
        Workspace::Rig => rig_inspector(ui, editor, actions),
        Workspace::Design if state.design_tab == DesignTab::Library => {
            ui.heading("Content");
            crate::theme::empty_state(
                ui,
                "Click any tile to apply",
                "Room effects like Snow that settles cover the whole wall automatically; other \
                 tiles fill the selected surface (or create one if empty).",
            );
            if let Some(out) = active_output() {
                if !editor.open_outputs.iter().any(|o| o == &out)
                    && ui.button(format!("Open {out} window")).clicked()
                {
                    actions.open_output = Some(out);
                }
            }
        }
        Workspace::Design => {
            ui.heading("Surface inspector");
            crate::theme::empty_state(
                ui,
                "Select a surface",
                "Click one on the canvas or in the list, then drag its corners onto the wall.",
            );
            if let Some(out) = active_output() {
                if ui.button("Add surface").clicked() {
                    editor.add_surface(&out);
                }
            }
            if !editor.project.surfaces.is_empty() {
                align_sheet::start_button(ui, actions, None);
            }
        }
        Workspace::Ambient => {
            ui.heading("Room Lamp & Schedule");
            ui.add_space(4.0);
            let (lamp_pill, lamp_on) = super::steps::lamp_ui::pill(editor);
            super::steps::controllers::card(ui, "Room Lamp", &lamp_pill, lamp_on, |ui| {
                super::steps::lamp_ui::card(ui, editor, actions);
            });
        }
        Workspace::Interactive => {
            ui.heading("Companion & Rules");
            ui.add_space(4.0);
            let (comp_pill, comp_on) = super::steps::companion_ui::pill(editor);
            super::steps::controllers::card(ui, "AI Companion", &comp_pill, comp_on, |ui| {
                super::steps::companion_ui::card(ui, editor, state, comp_ui, actions);
            });
            let (rules_pill, rules_on) = super::steps::rules_ui::pill(editor);
            super::steps::controllers::card(ui, "Automations", &rules_pill, rules_on, |ui| {
                super::steps::rules_ui::card(ui, editor, state, actions);
            });
        }
        Workspace::Perform => {
            super::steps::ambient::perform_room(ui, editor, actions);
            super::steps::controllers::panel(ui, editor, state, comp_ui, actions);
        }
    }
}

/// Inspector for a source: preview, transport, generator and file settings.
fn source_inspector(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    id: &str,
    camera: &mut CameraHub,
    state: &mut PanelState,
    actions: &mut Actions,
) {
    ui.heading(format!("Content {id}"));
    if rename_box(ui, editor, state, id) {
        return;
    }
    let Some(source) = editor.project.source(id).cloned() else {
        return;
    };
    ui.label(RichText::new(describe(&source.kind)).weak());
    if let Some(frame) = editor.sources.frame(id).cloned() {
        let (tex, size) = state.thumbs.get(ui.ctx(), id, &frame);
        let max_w = ui.available_width().min(280.0);
        let aspect = size.1 as f32 / size.0.max(1) as f32;
        let max_h = 220.0;
        let (w, h) = if max_w * aspect > max_h {
            ((max_h / aspect.max(0.01)).min(max_w), max_h)
        } else {
            (max_w, max_w * aspect)
        };
        ui.add(egui::Image::new((tex, egui::Vec2::new(w, h))));
        ui.label(
            RichText::new(format!("{} × {} px", frame.width, frame.height))
                .weak()
                .small(),
        );
    }
    super::source_settings::source_transport(ui, editor, id, &source.kind);
    super::source_settings::source_settings(ui, editor, id, camera, state, actions, &source.kind);
    ui.separator();
    let used_surfaces = editor
        .project
        .surfaces
        .iter()
        .filter(|s| s.source == *id)
        .count();
    let in_use = editor.project.source_in_use(id);
    let usage = if used_surfaces > 0 {
        format!("used by {used_surfaces} surface(s)")
    } else if in_use {
        "used by an active scene".to_string()
    } else {
        "unused".to_string()
    };
    ui.label(RichText::new(usage).weak());
    let remove_resp = ui
        .add_enabled_ui(!in_use, |ui| {
            crate::theme::danger_button(ui, "Remove from the show")
        })
        .inner;
    if remove_resp
        .on_disabled_hover_text("In use by a surface, ambient piece, or room view")
        .clicked()
    {
        editor.selection = Selection::Source(id.to_string());
        editor.delete_selection();
    }
}

/// Source preview with a draggable crop box.
pub(in crate::editor::panels) fn crop_preview(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    id: &str,
    surface: &lumap_core::project::Surface,
) {
    let Some(frame) = editor.sources.frame(&surface.source).cloned() else {
        ui.label(RichText::new("(no frame yet)").weak());
        return;
    };
    let (tex, size) = state.thumbs.get(ui.ctx(), &surface.source, &frame);
    // A margin on the right keeps the corner handles clear of the panel's scrollbar.
    let w = (ui.available_width() - 16.0).clamp(80.0, 280.0);
    let h = (w * size.1 as f32 / size.0.max(1) as f32).max(40.0);
    let (rect, response) =
        ui.allocate_exact_size(egui::Vec2::new(w, h), egui::Sense::click_and_drag());
    response.widget_info(|| egui::WidgetInfo::labeled(egui::Role::Image, true, "Crop preview"));
    ui.painter().image(
        tex,
        rect,
        egui::Rect::from_min_max(egui::Pos2::ZERO, egui::Pos2::new(1.0, 1.0)),
        Color32::WHITE,
    );
    let c = surface.crop;
    let to_screen = |x: f64, y: f64| {
        egui::Pos2::new(
            rect.min.x + x as f32 * rect.width(),
            rect.min.y + y as f32 * rect.height(),
        )
    };
    let box_rect = egui::Rect::from_min_max(to_screen(c.x, c.y), to_screen(c.x + c.w, c.y + c.h));
    ui.painter().rect_stroke(
        box_rect,
        0.0,
        egui::Stroke::new(1.5, crate::theme::SIGNAL),
        egui::StrokeKind::Outside,
    );
    for p in [
        box_rect.left_top(),
        box_rect.right_top(),
        box_rect.right_bottom(),
        box_rect.left_bottom(),
    ] {
        ui.painter().circle_filled(p, 5.0, crate::theme::SIGNAL);
    }
    let drag_key = response.id.with("crop-drag-handle");
    if response.drag_started() {
        let origin = ui
            .input(|i| i.pointer.press_origin())
            .or_else(|| response.interact_pointer_pos());
        if let Some(o) = origin {
            let h = pick_crop_handle(o, box_rect);
            ui.data_mut(|d| d.insert_temp(drag_key, h));
        }
    }
    if response.dragged() {
        if let Some(pos) = response.interact_pointer_pos() {
            let origin = ui.input(|i| i.pointer.press_origin()).unwrap_or(pos);
            let handle = ui
                .data(|d| d.get_temp::<CropDragHandle>(drag_key))
                .unwrap_or_else(|| {
                    let h = pick_crop_handle(origin, box_rect);
                    ui.data_mut(|d| d.insert_temp(drag_key, h));
                    h
                });
            let nx = f64::from(((pos.x - rect.min.x) / rect.width()).clamp(0.0, 1.0));
            let ny = f64::from(((pos.y - rect.min.y) / rect.height()).clamp(0.0, 1.0));
            let crop = apply_crop_handle(c, handle, nx, ny, response.drag_delta(), rect);
            editor.set_crop(id, crop);
        }
    }
    if response.drag_stopped() {
        ui.data_mut(|d| d.remove::<CropDragHandle>(drag_key));
        editor.commit();
    }
    if response.double_clicked() {
        editor.set_crop(id, lumap_core::project::Crop::default());
        editor.commit();
    }
    ui.label(
        RichText::new(format!(
            "x {:.3}  y {:.3}  w {:.3}  h {:.3}  (double-click to reset)",
            c.x, c.y, c.w, c.h
        ))
        .weak()
        .small(),
    );
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum CropDragHandle {
    TopLeft,
    TopRight,
    BottomRight,
    BottomLeft,
    Top,
    Right,
    Bottom,
    Left,
    Move,
}

fn pick_crop_handle(origin: egui::Pos2, box_rect: egui::Rect) -> CropDragHandle {
    for (p, h) in [
        (box_rect.left_top(), CropDragHandle::TopLeft),
        (box_rect.right_top(), CropDragHandle::TopRight),
        (box_rect.right_bottom(), CropDragHandle::BottomRight),
        (box_rect.left_bottom(), CropDragHandle::BottomLeft),
    ] {
        if origin.distance(p) <= 12.0 {
            return h;
        }
    }
    let edge = 8.0;
    if (origin.y - box_rect.top()).abs() <= edge
        && origin.x >= box_rect.left() - edge
        && origin.x <= box_rect.right() + edge
    {
        return CropDragHandle::Top;
    }
    if (origin.x - box_rect.right()).abs() <= edge
        && origin.y >= box_rect.top() - edge
        && origin.y <= box_rect.bottom() + edge
    {
        return CropDragHandle::Right;
    }
    if (origin.y - box_rect.bottom()).abs() <= edge
        && origin.x >= box_rect.left() - edge
        && origin.x <= box_rect.right() + edge
    {
        return CropDragHandle::Bottom;
    }
    if (origin.x - box_rect.left()).abs() <= edge
        && origin.y >= box_rect.top() - edge
        && origin.y <= box_rect.bottom() + edge
    {
        return CropDragHandle::Left;
    }
    CropDragHandle::Move
}

fn apply_crop_handle(
    c: lumap_core::project::Crop,
    handle: CropDragHandle,
    nx: f64,
    ny: f64,
    delta: egui::Vec2,
    rect: egui::Rect,
) -> lumap_core::project::Crop {
    let (x0, y0, x1, y1) = (c.x, c.y, c.x + c.w, c.y + c.h);
    let mut crop = c;
    match handle {
        CropDragHandle::TopLeft => {
            crop.x = nx.min(x1 - 0.01);
            crop.y = ny.min(y1 - 0.01);
            crop.w = x1 - crop.x;
            crop.h = y1 - crop.y;
        }
        CropDragHandle::TopRight => {
            crop.y = ny.min(y1 - 0.01);
            crop.w = (nx - x0).max(0.01);
            crop.h = y1 - crop.y;
        }
        CropDragHandle::BottomRight => {
            crop.w = (nx - x0).max(0.01);
            crop.h = (ny - y0).max(0.01);
        }
        CropDragHandle::BottomLeft => {
            crop.x = nx.min(x1 - 0.01);
            crop.w = x1 - crop.x;
            crop.h = (ny - y0).max(0.01);
        }
        CropDragHandle::Top => {
            crop.y = ny.min(y1 - 0.01);
            crop.h = y1 - crop.y;
        }
        CropDragHandle::Right => {
            crop.w = (nx - x0).max(0.01);
        }
        CropDragHandle::Bottom => {
            crop.h = (ny - y0).max(0.01);
        }
        CropDragHandle::Left => {
            crop.x = nx.min(x1 - 0.01);
            crop.w = x1 - crop.x;
        }
        CropDragHandle::Move => {
            crop.x = (c.x + f64::from(delta.x / rect.width())).clamp(0.0, 1.0 - c.w);
            crop.y = (c.y + f64::from(delta.y / rect.height())).clamp(0.0, 1.0 - c.h);
        }
    }
    crop
}
