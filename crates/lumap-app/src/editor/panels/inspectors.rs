//! The right-hand workspace rail & object inspector: projectors, surfaces, sources, and
//! non-hijacking decks for Ambient, Interactive, and Perform workspaces.

use super::super::{camera::CameraHub, Editor, MonitorInfo, Selection};
use super::shell::Workspace;
use super::{describe, rename_box, Actions, DesignTab, PanelState};
use crate::editor::scan::align::sheet as align_sheet;
use eframe::egui::{self, Color32, RichText};
use lumap_core::words::count;

/// Right-hand panel for the active workspace or selected object.
///
/// In `Ambient`, `Interactive`, and `Perform`, canvas selections never hijack this panel - a
/// compact 1-line selection chip with `Edit in Design` appears above the workspace deck instead.
pub fn inspector(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    monitors: &[MonitorInfo],
    camera: &mut CameraHub,
    state: &mut PanelState,
    comp_ui: &mut crate::editor::canvas::CompanionUiState,
    (current_output, preferred_design_width): (Option<&str>, f32),
    actions: &mut Actions,
) -> egui::Rect {
    let vp_w = ui.ctx().content_rect().width();
    let max = (vp_w * 0.31).max(170.0);
    let default_width = (vp_w * 0.23).clamp(155.0, 300.0);
    let width = if state.workspace == Workspace::Design
        && preferred_design_width.is_finite()
        && preferred_design_width > 0.0
    {
        preferred_design_width
    } else {
        default_width
    };
    egui::Panel::right((
        "lumap-right",
        state.workspace.number(),
        if state.workspace == Workspace::Design {
            state.layout_revision
        } else {
            0
        },
    ))
    .default_size(width.clamp(150.0, max))
    .size_range(150.0..=max)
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
                        workspace_inspector(ui, editor, state, comp_ui, current_output, actions);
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
    })
    .response
    .rect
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

/// Why the Projectors rail's "Suggest blends" is greyed out with fewer than two projectors
/// placed on displays.
const BLENDS_NEED_TWO: &str = "Blends need two projectors that overlap. Add the second one, then \
     choose the display of each here in Rig.";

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
        // Blends come from where placed projectors meet: with fewer than two on a display
        // there is nothing to blend, so the button waits and says why.
        let can_blend = editor.project.placed_rects().len() >= 2;
        if ui
            .add_enabled(can_blend, egui::Button::new("Suggest blends"))
            .on_hover_text("Set blend widths from where placed projectors overlap")
            .on_disabled_hover_text(BLENDS_NEED_TWO)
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
            ui.heading("Automations & Room Lamp");
            ui.add_space(4.0);
            let (rules_pill, rules_on) = super::steps::rules_ui::pill(editor);
            super::steps::controllers::card(ui, "Automations", &rules_pill, rules_on, |ui| {
                super::steps::rules_ui::card(ui, editor, state, actions);
            });
            let (lamp_pill, lamp_on) = super::steps::lamp_ui::pill(editor);
            super::steps::controllers::card(ui, "Room Lamp", &lamp_pill, lamp_on, |ui| {
                super::steps::lamp_ui::card(ui, editor, actions);
            });
        }
        Workspace::Interactive => {
            ui.heading(super::steps::residents::HEADING);
            ui.add_space(4.0);
            let (pets_pill, pets_on) = super::steps::residents::pill(editor);
            super::steps::controllers::card(
                ui,
                super::steps::residents::CREATURES,
                &pets_pill,
                pets_on,
                |ui| super::steps::residents::card(ui, editor),
            );
            let (comp_pill, comp_on) = super::steps::companion_ui::pill(editor);
            super::steps::controllers::card(ui, "AI Companion", &comp_pill, comp_on, |ui| {
                super::steps::companion_ui::card(ui, editor, state, comp_ui, actions);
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
    // The picture arrives from the content thread some frames later. Its scope is always here
    // and counts as one widget however much is in it: egui numbers widgets by their place, so
    // otherwise a picture that arrives gives every slider below it a new id, and a drag that
    // is under way stops without a word.
    ui.scope(|ui| source_picture(ui, editor, state, id));
    super::source_settings::source_settings(ui, editor, id, camera, state, actions, &source.kind);
    if lumap_session::room::whole::is_hidden_strip_source(&editor.project, id) {
        ui.add_space(6.0);
        super::steps::roomview::hidden_strip_controls(ui, editor);
    }
    if lumap_core::snow_dome::is_snow_dome_source(&editor.project, id) {
        ui.add_space(6.0);
        super::steps::snow_dome_ui::snow_dome_controls(ui, editor);
    }
    ui.separator();
    let used_surfaces = editor
        .project
        .surfaces
        .iter()
        .filter(|s| s.source == *id)
        .count();
    let in_use = editor.project.source_in_use(id);
    let usage = if used_surfaces > 0 {
        format!(
            "used by {surfaces}",
            surfaces = count(used_surfaces, "surface")
        )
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
        .inner
        .on_disabled_hover_text("In use by a surface, ambient piece, or room view");
    if remove_resp.clicked() {
        editor.selection = Selection::Source(id.to_string());
        editor.delete_selection();
    }
}

/// The content's picture and its size, or why there is none; nothing before the first arrives.
fn source_picture(ui: &mut egui::Ui, editor: &Editor, state: &mut PanelState, id: &str) {
    let trouble = editor.trouble_with(id);
    if let Some(frame) = crate::editor::trouble_marks::preview(editor, id) {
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
        if trouble.is_none() {
            ui.label(
                RichText::new(format!("{} × {} px", frame.width, frame.height))
                    .weak()
                    .small(),
            );
        }
    }
    if let Some(trouble) = &trouble {
        ui.label(RichText::new(trouble.said()).color(crate::theme::WARNING));
    }
}

/// The button under the crop preview that goes back to the whole picture.
pub const CROP_RESET: &str = "Reset crop";

/// How dark the part of the preview that the crop leaves out is drawn (black, of 255).
const CROP_DIM: u8 = 150;

/// True when the crop uses the whole picture: there is nothing to reset.
#[must_use]
pub fn crop_is_whole(c: lumap_core::project::Crop) -> bool {
    const NEAR: f64 = 1e-6;
    c.x.abs() < NEAR && c.y.abs() < NEAR && (c.w - 1.0).abs() < NEAR && (c.h - 1.0).abs() < NEAR
}

/// The crop in words, as percentages of the content's width and height: where the box starts
/// and how much it takes.
#[must_use]
pub fn crop_readout(c: lumap_core::project::Crop) -> String {
    use super::steps::surface_values::percent_text;
    if crop_is_whole(c) {
        return "The whole picture is used (100%).".into();
    }
    format!(
        "Left {}, top {}, width {}, height {}",
        percent_text(c.x),
        percent_text(c.y),
        percent_text(c.w),
        percent_text(c.h)
    )
}

/// The four bands of `outer` that `inner` leaves out: above it, below it, left of it and right
/// of it. A band has no area where `inner` reaches that side of `outer`.
#[must_use]
pub fn crop_outside(outer: egui::Rect, inner: egui::Rect) -> [egui::Rect; 4] {
    let inner = inner.intersect(outer);
    [
        egui::Rect::from_min_max(
            outer.left_top(),
            egui::Pos2::new(outer.right(), inner.top()),
        ),
        egui::Rect::from_min_max(
            egui::Pos2::new(outer.left(), inner.bottom()),
            outer.right_bottom(),
        ),
        egui::Rect::from_min_max(
            egui::Pos2::new(outer.left(), inner.top()),
            egui::Pos2::new(inner.left(), inner.bottom()),
        ),
        egui::Rect::from_min_max(
            egui::Pos2::new(inner.right(), inner.top()),
            egui::Pos2::new(outer.right(), inner.bottom()),
        ),
    ]
}

/// Dims what of the preview `outer` lies outside `inner`.
pub(in crate::editor::panels) fn paint_left_out(
    ui: &egui::Ui,
    outer: egui::Rect,
    inner: egui::Rect,
) {
    for band in crop_outside(outer, inner) {
        if band.is_positive() {
            ui.painter()
                .rect_filled(band, 0.0, Color32::from_black_alpha(CROP_DIM));
        }
    }
}

/// Draws the crop over the preview `rect`: what it leaves out dimmed, the box and its corner
/// handles in signal. Returns the box on screen.
fn paint_crop_box(ui: &egui::Ui, rect: egui::Rect, c: lumap_core::project::Crop) -> egui::Rect {
    let to_screen = |x: f64, y: f64| {
        egui::Pos2::new(
            rect.min.x + x as f32 * rect.width(),
            rect.min.y + y as f32 * rect.height(),
        )
    };
    let box_rect = egui::Rect::from_min_max(to_screen(c.x, c.y), to_screen(c.x + c.w, c.y + c.h));
    paint_left_out(ui, rect, box_rect);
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
    box_rect
}

/// Under the preview: the crop in percentages, and the button back to the whole picture.
fn crop_footer(ui: &mut egui::Ui, editor: &mut Editor, id: &str, c: lumap_core::project::Crop) {
    ui.label(RichText::new(crop_readout(c)).weak().small());
    if ui
        .add_enabled(!crop_is_whole(c), egui::Button::new(CROP_RESET))
        .on_hover_text("Use the whole picture again. Double-clicking the preview does the same.")
        .on_disabled_hover_text("Nothing to reset: the whole picture is already used.")
        .clicked()
    {
        editor.set_crop(id, lumap_core::project::Crop::default());
        editor.commit();
    }
}

/// Source preview with a draggable crop box: what the crop leaves out is dimmed, and under it
/// are the crop in percentages and a Reset button.
pub(in crate::editor::panels) fn crop_preview(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut PanelState,
    id: &str,
    surface: &lumap_core::project::Surface,
) {
    let c = surface.crop;
    let Some(frame) = editor.sources.frame(&surface.source).cloned() else {
        let why = editor.trouble_with(&surface.source).map(|t| t.said());
        ui.label(RichText::new(why.unwrap_or_else(|| "(no frame yet)".into())).weak());
        crop_footer(ui, editor, id, c);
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
    let box_rect = paint_crop_box(ui, rect, c);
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
    crop_footer(ui, editor, id, c);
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

#[cfg(test)]
mod tests {
    use super::*;
    use lumap_core::project::Crop;

    #[test]
    fn the_crop_reads_in_percentages_and_says_when_it_is_the_whole_picture() {
        assert!(crop_is_whole(Crop::default()));
        assert_eq!(
            crop_readout(Crop::default()),
            "The whole picture is used (100%)."
        );
        let part = Crop {
            x: 0.1,
            y: 0.2,
            w: 0.5,
            h: 0.4,
        };
        assert!(!crop_is_whole(part));
        assert_eq!(
            crop_readout(part),
            "Left 10%, top 20%, width 50%, height 40%"
        );
        // A crop a hair off the whole picture is still a crop: Reset has something to do.
        let nearly = Crop {
            w: 0.99,
            ..Crop::default()
        };
        assert!(!crop_is_whole(nearly));
        assert_eq!(
            crop_readout(nearly),
            "Left 0%, top 0%, width 99%, height 100%"
        );
        assert_eq!(CROP_RESET, "Reset crop");
    }

    #[test]
    fn what_the_crop_leaves_out_is_four_bands_around_the_box() {
        let outer = egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(100.0, 50.0));
        let inner = egui::Rect::from_min_max(egui::pos2(10.0, 10.0), egui::pos2(60.0, 30.0));
        let bands = crop_outside(outer, inner);
        assert_eq!(
            bands[0],
            egui::Rect::from_min_max(egui::pos2(0.0, 0.0), egui::pos2(100.0, 10.0)),
            "above"
        );
        assert_eq!(
            bands[1],
            egui::Rect::from_min_max(egui::pos2(0.0, 30.0), egui::pos2(100.0, 50.0)),
            "below"
        );
        assert_eq!(
            bands[2],
            egui::Rect::from_min_max(egui::pos2(0.0, 10.0), egui::pos2(10.0, 30.0)),
            "left"
        );
        assert_eq!(
            bands[3],
            egui::Rect::from_min_max(egui::pos2(60.0, 10.0), egui::pos2(100.0, 30.0)),
            "right"
        );
        // Together with the box they cover the preview exactly: nothing is dimmed twice.
        let dimmed: f32 = bands.iter().map(egui::Rect::area).sum();
        assert!((dimmed + inner.area() - outer.area()).abs() < 1e-3);
        // The whole picture leaves nothing out.
        assert!(crop_outside(outer, outer).iter().all(|b| !b.is_positive()));
    }
}
