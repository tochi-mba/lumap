//! Right-click menus on the canvas: what a right-click on a surface, on one of its handles (a
//! corner, a curve point, a cut-out point), on a pin, or on empty canvas offers. The surface menu
//! is the Layers list's own (`surface_context_menu`) with the quick warp operations above it.
//! Every edit goes through the editor, one undo step each.

use super::canvas::{CanvasState, CanvasView, Tool};
use super::handles::{self, Handle, Mapping, GRAB_RADIUS};
use super::panels::missing::{self, Step, Want};
use super::panels::steps::map_actions::{curve_toggled, surface_context_menu};
use super::panels::steps::map_views::{apply_choice, SeenFrom};
use super::panels::steps::surface_shape::{Fit, FIT_ITEMS, FIT_NEEDS_SCAN};
use super::panels::Actions;
use super::scan::ScanData;
use super::{AlignOp, Editor, Selection};
use eframe::egui::{self, Pos2};
use lumap_core::geom::Vec2;
use lumap_core::project::Surface;
use lumap_core::warp::{Quad, WarpKind};
use std::sync::Arc;

/// What a right-click landed on, kept while its menu is open.
#[derive(Debug, Clone, PartialEq)]
pub enum Target {
    /// A surface (now selected).
    Surface(String),
    /// A handle of the selected surface: a corner or curve point, or a point of its selected
    /// cut-out (`mask`), at `at` (normalised output space).
    Handle {
        /// The surface.
        surface: String,
        /// Which handle.
        handle: Handle,
        /// The selected cut-out, for a cut-out point.
        mask: Option<usize>,
        /// Where the handle is.
        at: Vec2,
    },
    /// A pin of the selected surface.
    Pin {
        /// The surface.
        surface: String,
        /// The pin's name.
        name: String,
    },
    /// Empty canvas at `at` (normalised output space); `None` in the whole-room view, where a
    /// point of the camera picture is no point of one projector.
    Empty {
        /// Where.
        at: Option<Vec2>,
    },
}

/// What the canvas menus remember between frames.
#[derive(Debug, Clone, Default)]
pub struct MenuState {
    /// What the open menu is about.
    pub target: Option<Target>,
    /// The surface "Copy surface" took, for "Paste surface here".
    pub clipboard: Option<Surface>,
    /// "Zoom to this surface" asked for the canvas to zoom onto the selection next frame.
    pub zoom_pending: bool,
    /// What the open stage menu is about.
    pub stage: Option<super::stage::menu::StageTarget>,
}

/// The surface menu's item that zooms the canvas onto the selection.
pub const ZOOM_TO: &str = "Zoom to this surface";
/// The surface menu's item that re-scans the surface's area close up. The inspector's own
/// button says "Look closer", and both can be on screen at once.
pub const LOOK_CLOSER: &str = "Look closer with the camera";
/// The surface menu's item that starts an alignment check of this surface. The inspector's own
/// button says "Check alignment", and both can be on screen at once.
pub const CHECK_ON_WALL: &str = "Check alignment on the wall";
/// The surface menu's item that bends four corners into a curve. The inspector's own button
/// says "Bend it".
pub const BEND: &str = "Bend into a curve";
/// The same item on a curved surface.
pub const FLATTEN: &str = "Back to four corners";
/// The surface menu's item that sets the surface to the content's own shape.
pub const MATCH_ASPECT: &str = "Match source aspect";
/// The surface menu's item that keeps a copy of the surface for pasting.
pub const COPY: &str = "Copy surface";
/// The empty-canvas item that adds a surface around the click.
pub const ADD_HERE: &str = "+ Add surface here";
/// The empty-canvas item that grows a surface from the wall photo at the click.
pub const PICK_HERE: &str = "+ Pick surface here (Magic Wand)";
/// The empty-canvas item that pastes the copied surface around the click.
pub const PASTE_HERE: &str = "Paste surface here";
/// The empty-canvas item that fits the projector picture in the canvas. The toolbar's own
/// button says "Fit view".
pub const FIT: &str = "Fit the view";
/// Why a point cannot snap although there is a scan.
const NO_EDGE_NEAR: &str = "No real corner or edge of the room is near this point.";
/// How far (screen points) "Snap to the room edge" looks for a real corner or edge.
const MENU_SNAP_RADIUS: f32 = 40.0;
/// Half the size of a surface "+ Add surface here" makes, as a share of the picture.
const HALF_NEW: f64 = 0.2;

/// What is under `pos` on the projector canvas: a handle that shows while `active` is chosen, or
/// a pin, of the selected surface first, then the topmost visible surface, then empty canvas.
#[must_use]
pub fn hit(
    editor: &Editor,
    output: &str,
    map: &Mapping,
    pos: Pos2,
    active: Option<Handle>,
) -> Target {
    if let Selection::Surface { id, mask } = &editor.selection {
        let selected = editor
            .project
            .surface(id)
            .filter(|s| s.output == output && s.visible && !s.locked);
        if let Some(s) = selected {
            let mask_ref = mask.and_then(|i| s.masks.get(i));
            let list = handles::shown(&s.warp, mask_ref, active);
            if let Some(h) = handles::pick(map, &list, pos, GRAB_RADIUS) {
                let at = list
                    .iter()
                    .find(|(hh, _)| *hh == h)
                    .map_or_else(|| s.warp.centre(), |(_, p)| *p);
                return Target::Handle {
                    surface: id.clone(),
                    handle: h,
                    mask: *mask,
                    at,
                };
            }
            let pin = s
                .pins
                .iter()
                .find(|p| map.to_screen(s.warp.uv_to_output(p.at)).distance(pos) <= GRAB_RADIUS);
            if let Some(p) = pin {
                return Target::Pin {
                    surface: id.clone(),
                    name: p.name.clone(),
                };
            }
        }
    }
    let p = map.to_norm(pos);
    let top = editor
        .project
        .surfaces_for_output(output)
        .into_iter()
        .rev()
        .find(|s| s.visible && handles::contains(&s.warp, p))
        .map(|s| s.id.clone());
    top.map_or(Target::Empty { at: Some(p) }, Target::Surface)
}

/// Selects what a right-click landed on: a surface that is not selected becomes the selection,
/// one that is already part of a multi-selection becomes its primary and the rest stay.
pub fn take_aim(editor: &mut Editor, state: &mut CanvasState, target: &Target) {
    match target {
        Target::Surface(id) => {
            let primary = matches!(&editor.selection, Selection::Surface { id: s, .. } if s == id);
            if !primary {
                let in_selection = editor.selected_surfaces().contains(id);
                editor.select_surface(id, in_selection);
            }
            state.handles.active = None;
        }
        Target::Handle { handle, .. } => state.handles.active = Some(*handle),
        Target::Pin { .. } | Target::Empty { .. } => {}
    }
}

/// The right-click menus of the projector canvas.
#[allow(clippy::too_many_arguments)]
pub fn projector(
    ui: &egui::Ui,
    editor: &mut Editor,
    state: &mut CanvasState,
    actions: &mut Actions,
    response: &egui::Response,
    map: &Mapping,
    output: &str,
    scan: Option<&Arc<ScanData>>,
) {
    if response.secondary_clicked() {
        let pos = response
            .interact_pointer_pos()
            .or_else(|| ui.input(|i| i.pointer.interact_pos()));
        if let Some(pos) = pos {
            let target = hit(editor, output, map, pos, state.handles.active);
            take_aim(editor, state, &target);
            state.menu.target = Some(target);
        }
    }
    response.context_menu(|ui| {
        let Some(target) = state.menu.target.clone() else {
            ui.close();
            return;
        };
        match target {
            Target::Surface(id) => surface_menu(ui, editor, state, actions, &id),
            Target::Handle {
                surface,
                handle,
                mask,
                at,
            } => {
                let width = map.rect.width();
                handle_menu(ui, editor, &surface, handle, mask, at, scan, width);
            }
            Target::Pin { surface, name } => pin_menu(ui, editor, &surface, &name),
            Target::Empty { at } => empty_menu(ui, editor, state, output, at, scan),
        }
    });
}

/// The right-click menus of the whole-room view: a surface's menu, or the views and snapping.
pub fn room(
    editor: &mut Editor,
    state: &mut CanvasState,
    actions: &mut Actions,
    response: &egui::Response,
    rect: egui::Rect,
    seen_from: &SeenFrom,
) {
    if response.secondary_clicked() {
        if let Some(pos) = response
            .interact_pointer_pos()
            .or_else(|| response.hover_pos())
        {
            let c = Vec2::new(
                f64::from((pos.x - rect.min.x) / rect.width().max(1.0)),
                f64::from((pos.y - rect.min.y) / rect.height().max(1.0)),
            );
            let target = super::room_canvas::surface_at_in_view(editor, seen_from, c)
                .map_or(Target::Empty { at: None }, Target::Surface);
            take_aim(editor, state, &target);
            state.menu.target = Some(target);
        }
    }
    let output = state.output.clone().unwrap_or_default();
    response.context_menu(|ui| match state.menu.target.clone() {
        Some(Target::Surface(id)) => surface_menu(ui, editor, state, actions, &id),
        Some(_) => empty_menu(ui, editor, state, &output, None, None),
        None => ui.close(),
    });
}

/// A surface's menu: the quick warp operations, then the Layers list's menu.
fn surface_menu(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut CanvasState,
    actions: &mut Actions,
    id: &str,
) {
    let Some(s) = editor.project.surface(id).cloned() else {
        ui.label("This surface is gone.");
        return;
    };
    if ui
        .button(ZOOM_TO)
        .on_hover_text("Zoom the projector picture onto the selected surfaces")
        .clicked()
    {
        state.view = CanvasView::Projector;
        state.seen_from = SeenFrom::Projector;
        state.output = Some(s.output.clone());
        state.menu.zoom_pending = true;
        ui.close();
    }
    let curved = matches!(s.warp, WarpKind::Bezier(_));
    let (label, hint) = if curved {
        (FLATTEN, "A plain four-corner surface again")
    } else {
        (BEND, "Bend the surface onto a curved object (Bezier)")
    };
    if ui
        .add_enabled(!s.locked, egui::Button::new(label))
        .on_hover_text(hint)
        .on_disabled_hover_text("Unlock it first (L).")
        .clicked()
    {
        bend(editor, id);
        ui.close();
    }
    if ui
        .add_enabled(!s.locked, egui::Button::new(MATCH_ASPECT))
        .on_hover_text("The largest centred rectangle with the content's own shape")
        .on_disabled_hover_text("Unlock it first (L).")
        .clicked()
    {
        editor.align(id, AlignOp::MatchSourceAspect);
        ui.close();
    }
    if s.locked {
        let wants = vec![
            Want::Bend {
                surface: id.to_string(),
                curved,
            },
            Want::MatchAspect(id.to_string()),
        ];
        let step = Step::Unlock(id.to_string());
        if missing::row(ui, editor, step, "bend it or match its shape", wants) {
            ui.close();
        }
    }
    snap_item(ui, editor, id, &s);
    camera_items(ui, editor, actions, id, &s.output);
    if ui
        .button(COPY)
        .on_hover_text("Keep a copy to paste with a right-click on empty canvas")
        .clicked()
    {
        state.menu.clipboard = Some(s.clone());
        editor.status = format!("Copied {id}: right-click empty canvas to paste it.");
        ui.close();
    }
    ui.separator();
    surface_context_menu(ui, editor, id, s.locked);
}

/// Bends a flat surface into a curve, or makes a curved one flat again, as one undo step.
pub fn bend(editor: &mut Editor, id: &str) {
    let warp = editor.project.surface(id).map(|s| s.warp.clone());
    if let Some(w) = warp.and_then(|w| curve_toggled(&w, 2, 2)) {
        editor.set_warp(id, w);
        editor.commit();
    }
}

/// *Snap to edges*, in the words of the inspector's *Fit to scan* menu.
fn snap_item(ui: &mut egui::Ui, editor: &mut Editor, id: &str, s: &Surface) {
    let Some((_, label, hint)) = FIT_ITEMS.iter().find(|(f, _, _)| *f == Fit::SnapToEdges) else {
        return;
    };
    let why_not = if editor.show_mode {
        Some("Leave show mode to change the surfaces.")
    } else if s.locked {
        Some("Unlock it first (L).")
    } else if matches!(s.warp, WarpKind::Bezier(_)) {
        Some("Only four-corner surfaces snap to edges.")
    } else if editor.scans.get(&s.output).is_none() {
        Some(FIT_NEEDS_SCAN)
    } else {
        None
    };
    let r = missing::waiting(
        ui,
        why_not.is_none(),
        egui::Button::new(*label),
        why_not.unwrap_or_default(),
    )
    .on_hover_text(*hint);
    if r.clicked() {
        if let Err(why) = editor.snap_surface_to_edges(id, None) {
            editor.problem(why);
        }
        ui.close();
    }
}

/// What the camera can do for surface `id` on projector `output`; without a scan, the way to
/// one.
fn camera_items(ui: &mut egui::Ui, editor: &Editor, actions: &mut Actions, id: &str, output: &str) {
    let scanned = editor.scans.get(output).is_some();
    let closer = missing::waiting(
        ui,
        scanned,
        egui::Button::new(LOOK_CLOSER),
        "Scan this projector first: this looks with the camera.",
    )
    .on_hover_text("Re-scan just this surface's area in fine detail");
    if closer.clicked() {
        actions.scan_closer = Some(id.to_string());
        ui.close();
    }
    let check = missing::waiting(
        ui,
        scanned,
        egui::Button::new(CHECK_ON_WALL),
        "Scan this projector first: the check needs the camera.",
    )
    .on_hover_text(
        "Project this surface's outline, photograph it, and measure how far each side is \
         from the real edge",
    );
    if check.clicked() {
        actions.align = Some(super::scan::align::Ask::Start {
            surfaces: vec![id.to_string()],
            auto: false,
        });
        ui.close();
    }
    if !scanned {
        let wants = vec![
            Want::Fit(vec![id.to_string()], Fit::SnapToEdges),
            Want::LookCloser(id.to_string()),
            Want::CheckOnWall(id.to_string()),
        ];
        let step = Step::Scan(output.to_string());
        if missing::row(ui, editor, step, "look closer or check this surface", wants) {
            ui.close();
        }
    }
}

/// Where point `i` of `warp` goes back to: a corner to the picture's corner, a curve point to
/// where it lies on the flat surface its four outer corners make.
#[must_use]
pub fn reset_point(warp: &WarpKind, i: usize) -> Option<Vec2> {
    match warp {
        WarpKind::Quad(_) => Quad::full_frame().corners.get(i).copied(),
        WarpKind::Bezier(b) => {
            let (w, h) = (b.width(), b.height());
            let i = u32::try_from(i).ok()?;
            if w < 2 || h < 2 || i >= w * h {
                return None;
            }
            let (col, row) = (i % w, i / w);
            let uv = Vec2::new(
                f64::from(col) / f64::from(w - 1),
                f64::from(row) / f64::from(h - 1),
            );
            let corner = (col == 0 || col == w - 1) && (row == 0 || row == h - 1);
            if corner {
                return Some(uv);
            }
            b.outer_quad().homography().ok()?.map(uv)
        }
    }
}

/// A real corner or edge of the room the scan found within reach of `p` (normalised), for a
/// canvas `width` points wide.
#[must_use]
pub fn room_edge_near(scan: &ScanData, width: f32, p: Vec2) -> Option<Vec2> {
    let (w, h) = (f64::from(scan.photo.width), f64::from(scan.photo.height));
    if w < 1.0 || h < 1.0 {
        return None;
    }
    let radius = f64::from(MENU_SNAP_RADIUS) * w / f64::from(width.max(1.0));
    scan.snap
        .nearest(Vec2::new(p.x * w, p.y * h), radius)
        .map(|(q, _)| Vec2::new(q.x / w, q.y / h))
}

/// Moves point `i` of `surface`'s warp to `to`, as one undo step.
fn move_point(editor: &mut Editor, surface: &str, i: usize, to: Vec2) {
    let Some(warp) = editor.project.surface(surface).map(|s| s.warp.clone()) else {
        return;
    };
    let from = warp.points().get(i).copied().unwrap_or(to);
    if let (Some(w), _) = handles::moved(&warp, None, Handle::Warp(i), to, to - from) {
        editor.set_warp(surface, w);
        editor.commit();
    }
}

/// Snaps point `i` of `surface` onto the room's nearest edge, on a canvas `width` points wide,
/// or says that there is none near.
pub fn snap_point(editor: &mut Editor, surface: &str, i: usize, width: f32) {
    let to = editor.project.surface(surface).and_then(|s| {
        let at = s.warp.points().get(i).copied()?;
        let scan = editor.scans.get(&s.output)?;
        room_edge_near(&scan, width, at)
    });
    match to {
        Some(to) => move_point(editor, surface, i, to),
        None => editor.problem(NO_EDGE_NEAR),
    }
}

/// A handle's menu: reset, snap or pin a corner; delete a cut-out point or turn the cut-out
/// inside out.
#[allow(clippy::too_many_arguments)]
fn handle_menu(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    surface: &str,
    handle: Handle,
    mask: Option<usize>,
    at: Vec2,
    scan: Option<&Arc<ScanData>>,
    width: f32,
) {
    let Some(s) = editor.project.surface(surface).cloned() else {
        ui.close();
        return;
    };
    match handle {
        Handle::Warp(i) => {
            let word = if matches!(s.warp, WarpKind::Quad(_)) {
                "corner"
            } else {
                "point"
            };
            if ui
                .button(format!("Reset this {word}"))
                .on_hover_text("Put it back where a fresh surface has it")
                .clicked()
            {
                if let Some(to) = reset_point(&s.warp, i) {
                    move_point(editor, surface, i, to);
                }
                ui.close();
            }
            let snapped = scan.and_then(|sc| room_edge_near(sc, width, at));
            if ui
                .add_enabled(
                    snapped.is_some(),
                    egui::Button::new("Snap to the room edge"),
                )
                .on_hover_text("Move it onto the nearest real corner or edge the scan found")
                .on_disabled_hover_text(if scan.is_some() {
                    NO_EDGE_NEAR
                } else {
                    "Scan this projector first: the edges come from the scan."
                })
                .clicked()
            {
                if let Some(to) = snapped {
                    move_point(editor, surface, i, to);
                }
                ui.close();
            }
            if scan.is_none() {
                let want = Want::SnapPoint {
                    surface: surface.to_string(),
                    point: i,
                };
                let step = Step::Scan(s.output.clone());
                if missing::row(ui, editor, step, "snap to the room edge", vec![want]) {
                    ui.close();
                }
            }
            if ui
                .button(format!("Pin this {word}"))
                .on_hover_text("A named spot here that stays with the surface")
                .clicked()
            {
                let name = super::square::pins::next_name(editor, surface);
                editor.status = match super::square::pins::pin(editor, surface, &name, at) {
                    Ok(_) => format!("Pinned {name} on {surface}: rename it in the inspector."),
                    Err(e) => e,
                };
                ui.close();
            }
        }
        Handle::Mask(i) => mask_menu(ui, editor, &s, mask, i),
        Handle::Side(_) | Handle::All => ui.close(),
    }
}

/// A cut-out point's menu.
fn mask_menu(ui: &mut egui::Ui, editor: &mut Editor, s: &Surface, mask: Option<usize>, i: usize) {
    let Some((mi, m)) = mask.and_then(|mi| s.masks.get(mi).map(|m| (mi, m.clone()))) else {
        ui.close();
        return;
    };
    if ui
        .add_enabled(
            m.points.len() > 3,
            egui::Button::new("Delete this cut-out point"),
        )
        .on_disabled_hover_text("A cut-out keeps at least three points.")
        .clicked()
    {
        editor.delete_mask_vertex(&s.id, mi, i);
        ui.close();
    }
    let flip = if m.subtract {
        "Show only inside this cut-out"
    } else {
        "Hide inside this cut-out"
    };
    if ui.button(flip).clicked() {
        let mut masks = s.masks.clone();
        if let Some(mm) = masks.get_mut(mi) {
            mm.subtract = !mm.subtract;
        }
        editor.set_masks(&s.id, masks);
        editor.commit();
        ui.close();
    }
}

/// A pin's menu.
fn pin_menu(ui: &mut egui::Ui, editor: &mut Editor, surface: &str, name: &str) {
    ui.label(
        egui::RichText::new(format!("Pin \"{name}\""))
            .weak()
            .small(),
    );
    if ui.button("Remove this pin").clicked() {
        super::square::pins::unpin(editor, surface, name);
        ui.close();
    }
}

/// A surface around `at` (normalised), as large as `HALF_NEW` allows inside the picture.
#[must_use]
pub fn corners_around(at: Vec2) -> [[f64; 2]; 4] {
    let cx = at.x.clamp(HALF_NEW, 1.0 - HALF_NEW);
    let cy = at.y.clamp(HALF_NEW, 1.0 - HALF_NEW);
    let (l, r, t, b) = (cx - HALF_NEW, cx + HALF_NEW, cy - HALF_NEW, cy + HALF_NEW);
    [[l, t], [r, t], [r, b], [l, b]]
}

/// Pastes `clip` onto `output` with its centre at `at`, selected, as one undo step. Returns the
/// new surface's id.
pub fn paste(editor: &mut Editor, clip: &Surface, output: &str, at: Vec2) -> Option<String> {
    if editor.show_mode || editor.project.output(output).is_none() {
        return None;
    }
    let id = editor.fresh_id(&format!("{}-copy", clip.id));
    let (new_id, out) = (id.clone(), output.to_string());
    let shift = at - clip.warp.centre();
    let mut s = clip.clone();
    s.warp = clip.warp.map_points(|p| p + shift);
    s.locked = false;
    let ok = editor.edit_named(format!("Paste surface {id}"), move |p| {
        if !p.sources.iter().any(|src| src.id == s.source) {
            if let Some(first) = p.sources.first() {
                s.source.clone_from(&first.id);
            }
        }
        s.z = p.next_z_for_output(&out);
        s.id = new_id;
        s.output.clone_from(&out);
        p.surfaces.push(s);
        p.normalize_surface_order(&out);
    });
    if !ok || editor.project.surface(&id).is_none() {
        return None;
    }
    editor.selection = Selection::Surface {
        id: id.clone(),
        mask: None,
    };
    editor.extra_selected.clear();
    Some(id)
}

/// Empty canvas: add, pick or paste a surface at the click, the overlays, the views, and fit.
fn empty_menu(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut CanvasState,
    output: &str,
    at: Option<Vec2>,
    scan: Option<&Arc<ScanData>>,
) {
    if let Some(at) = at {
        here_items(ui, editor, state, output, at, scan);
        ui.separator();
        ui.checkbox(&mut state.show_grid, "Show grid")
            .on_hover_text("Alignment grid on the canvas (G)");
    }
    ui.checkbox(&mut state.handles.snap, "Snap corners")
        .on_hover_text(handles::SNAP_HINT);
    if let (Some(_), Some(scan)) = (at, scan) {
        ui.checkbox(&mut state.show_found, "Show found surfaces")
            .on_hover_text("Flat areas the scan found; click one to use it");
        ui.add_enabled_ui(scan.unreached.mask.width > 0, |ui| {
            ui.checkbox(&mut state.show_unreached, "Show unreached shadows")
                .on_disabled_hover_text("Nothing blocks this projector's light in the scan.");
        });
    }
    ui.separator();
    view_items(ui, editor, state, at.is_none());
    if at.is_some() && ui.button(FIT).on_hover_text("Shortcut: 0 (zero)").clicked() {
        state.reset_view();
        ui.close();
    }
}

/// Grows an outline from the wall photo of `scan` at `at`, as a click with Pick a thing in the
/// photo does.
pub fn pick_here(editor: &mut Editor, state: &mut CanvasState, scan: &ScanData, at: Vec2) {
    let size = (f64::from(scan.photo.width), f64::from(scan.photo.height));
    let px = Vec2::new(at.x * size.0, at.y * size.1);
    state.tool = Tool::Pick;
    state.wand_seed = Some(px);
    state.picked = lumap_vision::wand::pick(&scan.photo, px, state.wand_tolerance)
        .map(|o| lumap_vision::wand::trim_outline(&o, state.wand_trim_px, size.0, size.1));
    if state.picked.is_none() {
        editor.problem("Nothing to pick there: right-click inside an object.");
    }
}

/// Whether any projector of the show has a scan.
fn any_scan(editor: &Editor) -> bool {
    let mut outputs = editor.project.outputs.iter();
    outputs.any(|o| editor.scans.get(&o.id).is_some())
}

/// Add, pick or paste a surface at `at`.
fn here_items(
    ui: &mut egui::Ui,
    editor: &mut Editor,
    state: &mut CanvasState,
    output: &str,
    at: Vec2,
    scan: Option<&Arc<ScanData>>,
) {
    if ui
        .button(ADD_HERE)
        .on_hover_text("A new surface around this spot. Drag its corners onto the object.")
        .clicked()
    {
        if let Err(e) = editor.add_surface_named(output, None, Some(corners_around(at)), false) {
            editor.problem(e);
        }
        ui.close();
    }
    let pick = missing::waiting(
        ui,
        scan.is_some(),
        egui::Button::new(PICK_HERE),
        "Scan this projector first: this works on the wall photo.",
    )
    .on_hover_text("Grow an outline from the wall photo at this spot");
    if pick.clicked() {
        if let Some(scan) = scan {
            pick_here(editor, state, scan, at);
        }
        ui.close();
    }
    if scan.is_none() {
        // One way to a scan is enough for this menu: it brings the room's view too.
        let mut wants = vec![Want::PickHere {
            output: output.to_string(),
            at,
        }];
        if !any_scan(editor) {
            wants.push(Want::SeeRoom);
        }
        let step = Step::Scan(output.to_string());
        if missing::row(ui, editor, step, "pick things or see the room", wants) {
            ui.close();
        }
    }
    if ui
        .add_enabled(
            state.menu.clipboard.is_some(),
            egui::Button::new(PASTE_HERE),
        )
        .on_hover_text("The copied surface, centred on this spot")
        .on_disabled_hover_text("Right-click a surface and choose Copy surface first.")
        .clicked()
    {
        if let Some(clip) = state.menu.clipboard.clone() {
            paste_here(editor, &clip, output, at);
        }
        ui.close();
    }
    // Which surface to copy is known only when one is selected.
    if let (None, Selection::Surface { id, .. }) = (&state.menu.clipboard, &editor.selection) {
        let step = Step::CopySurface(id.clone());
        let wants = vec![Want::Paste {
            output: output.to_string(),
            at,
        }];
        if missing::row(ui, editor, step, "paste it here", wants) {
            ui.close();
        }
    }
}

/// [`paste`], saying so when it could not.
pub fn paste_here(editor: &mut Editor, clip: &Surface, output: &str, at: Vec2) {
    if paste(editor, clip, output, at).is_none() {
        editor.problem("The surface could not be pasted here.");
    }
}

/// Switch between the projector picture, the whole room and the stage. `offer_scan` adds the
/// way to a scan, where the menu has none yet.
fn view_items(ui: &mut egui::Ui, editor: &Editor, state: &mut CanvasState, offer_scan: bool) {
    let any_scan = any_scan(editor);
    if ui
        .add_enabled(
            state.view != CanvasView::Projector,
            egui::Button::new("See the projector picture"),
        )
        .on_disabled_hover_text("This is the view you are in.")
        .clicked()
    {
        apply_choice(state, SeenFrom::Projector);
        ui.close();
    }
    if ui
        .add_enabled(
            any_scan && state.view != CanvasView::WholeRoom,
            egui::Button::new("See the whole room"),
        )
        .on_disabled_hover_text(if any_scan {
            "This is the view you are in."
        } else {
            "Scan a projector first: the room is drawn from a scan."
        })
        .clicked()
    {
        apply_choice(state, SeenFrom::MainCamera);
        ui.close();
    }
    if offer_scan && !any_scan {
        let step = Step::for_scan(editor, None);
        if missing::row(ui, editor, step, "see the room", vec![Want::SeeRoom]) {
            ui.close();
        }
    }
    if ui
        .button("See the stage")
        .on_hover_text("Arrange the projectors across the displays (T)")
        .clicked()
    {
        state.view = CanvasView::Stage;
        ui.close();
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use eframe::egui::Rect;
    use lumap_core::project::demo_project;
    use lumap_core::warp::BezierMesh;

    fn map() -> Mapping {
        Mapping {
            rect: Rect::from_min_size(Pos2::ZERO, egui::vec2(1000.0, 500.0)),
        }
    }

    #[test]
    fn a_right_click_finds_a_handle_then_a_surface_then_empty_canvas() {
        let mut e = Editor::new(demo_project(), None);
        let m = map();
        // Nothing selected: the surface under the pointer, or empty canvas.
        let inside = m.to_screen(Vec2::new(0.5, 0.5));
        assert_eq!(
            hit(&e, "left", &m, inside, None),
            Target::Surface("wall-left".into())
        );
        let outside = m.to_screen(Vec2::new(0.01, 0.5));
        assert!(matches!(
            hit(&e, "left", &m, outside, None),
            Target::Empty { at: Some(_) }
        ));
        // Selected: its corner is a handle.
        e.select_surface("wall-left", false);
        let corner = m.to_screen(Vec2::new(0.96, 0.95));
        assert!(matches!(
            hit(&e, "left", &m, corner, None),
            Target::Handle {
                handle: Handle::Warp(2),
                mask: None,
                ..
            }
        ));
        // Locked: no handles, the surface itself.
        e.set_locked("wall-left", true);
        assert_eq!(
            hit(&e, "left", &m, corner, None),
            Target::Surface("wall-left".into())
        );
        // A curve: a bend handle is there to be found while its point is chosen.
        e.set_locked("wall-left", false);
        e.set_warp(
            "wall-left",
            WarpKind::Bezier(BezierMesh::flat(1, 1).unwrap()),
        );
        let bend = m.to_screen(Vec2::new(1.0 / 3.0, 1.0 / 3.0));
        assert_eq!(
            hit(&e, "left", &m, bend, None),
            Target::Surface("wall-left".into())
        );
        assert!(matches!(
            hit(&e, "left", &m, bend, Some(Handle::Warp(0))),
            Target::Handle {
                handle: Handle::Warp(5),
                ..
            }
        ));
    }

    #[test]
    fn aiming_at_a_surface_keeps_a_multi_selection_it_is_part_of() {
        let mut e = Editor::new(demo_project(), None);
        let mut c = CanvasState::default();
        e.select_surface("wall-right", false);
        e.select_surface("logo", true);
        take_aim(&mut e, &mut c, &Target::Surface("wall-right".into()));
        let mut both = e.selected_surfaces();
        both.sort();
        assert_eq!(both, ["logo", "wall-right"]);
        assert!(matches!(&e.selection, Selection::Surface { id, .. } if id == "wall-right"));
        // One outside the selection replaces it.
        take_aim(&mut e, &mut c, &Target::Surface("wall-left".into()));
        assert_eq!(e.selected_surfaces(), ["wall-left"]);
    }

    #[test]
    fn a_reset_puts_a_corner_on_the_picture_corner_and_flattens_a_curve_point() {
        let mut q = Quad::full_frame();
        q.set_corner(2, Vec2::new(0.7, 0.8));
        let quad = WarpKind::Quad(q);
        assert_eq!(reset_point(&quad, 2), Some(Vec2::new(1.0, 1.0)));
        assert_eq!(reset_point(&quad, 9), None);
        let mut b = BezierMesh::flat(1, 1).unwrap();
        b.set_point(1, 1, Vec2::new(0.9, 0.1));
        let warp = WarpKind::Bezier(b);
        let back = reset_point(&warp, 5).unwrap();
        assert!(
            back.distance(Vec2::new(1.0 / 3.0, 1.0 / 3.0)) < 1e-9,
            "{back:?}"
        );
        assert_eq!(reset_point(&warp, 15), Some(Vec2::new(1.0, 1.0)));
        assert_eq!(reset_point(&warp, 16), None);
    }

    #[test]
    fn a_new_surface_sits_around_the_click_and_inside_the_picture() {
        assert_eq!(
            corners_around(Vec2::new(0.5, 0.5)),
            [[0.3, 0.3], [0.7, 0.3], [0.7, 0.7], [0.3, 0.7]]
        );
        let edge = corners_around(Vec2::new(0.0, 1.0));
        let near =
            |a: [f64; 2], b: [f64; 2]| (a[0] - b[0]).abs() < 1e-9 && (a[1] - b[1]).abs() < 1e-9;
        assert!(near(edge[0], [0.0, 0.6]), "{edge:?}");
        assert!(near(edge[2], [0.4, 1.0]), "{edge:?}");
    }

    #[test]
    fn a_paste_is_one_undo_step_centred_on_the_click() {
        let mut e = Editor::new(demo_project(), None);
        let clip = e.project.surface("logo").unwrap().clone();
        let before = e.history.undo_len();
        let id = paste(&mut e, &clip, "left", Vec2::new(0.25, 0.25)).unwrap();
        assert_eq!(e.history.undo_len(), before + 1);
        let s = e.project.surface(&id).unwrap();
        assert_eq!(s.output, "left");
        assert!(s.warp.centre().distance(Vec2::new(0.25, 0.25)) < 1e-9);
        assert!(matches!(&e.selection, Selection::Surface { id: sel, .. } if *sel == id));
        assert!(paste(&mut e, &clip, "nowhere", Vec2::new(0.5, 0.5)).is_none());
    }
}
