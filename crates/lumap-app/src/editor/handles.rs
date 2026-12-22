//! Geometry handles: drawing and dragging corners, control points, masks, marquee, and snapping.
//!
//! The canvas and the output windows share this code, so calibrating on the wall behaves
//! exactly like calibrating in the editor. Pure painting and snapping live in `handles_draw`;
//! `drag` moves what is held, `sides` is the four sides of a surface, and `lens` the magnifier.

mod drag;
pub mod lens;
pub mod sides;

use super::handles_draw::{
    draw_grid, draw_handles, draw_marquee, draw_snap_guides, paint_surface_wireframes,
};
use super::{Editor, Selection};
use eframe::egui::{self, Pos2, Rect, Response};
use lumap_core::geom::Vec2;
use lumap_core::mask::Mask;
use lumap_core::warp::WarpKind;

#[cfg(test)]
pub(crate) use super::handles_draw::snap;
pub use super::handles_draw::{draw_identify, output_color, snap_with_guides, SnapGuide};

/// Pixel radius within which a handle grabs the pointer.
pub const GRAB_RADIUS: f32 = 10.0;
/// Pixel distance within which snapping engages.
pub const SNAP_RADIUS: f32 = 8.0;
/// Window within which consecutive arrow-key nudges on the same handle coalesce into one undo step.
pub const NUDGE_COALESCE_WINDOW: std::time::Duration = std::time::Duration::from_millis(600);

/// What the Snap switches say when pointed at, the same wherever one stands.
pub const SNAP_HINT: &str = "Corners, sides and whole surfaces catch on the edges and the centre \
     of the picture, the grid, each other and the edges a scan found (S). Hold Alt while you \
     drag to move freely.";

/// Which handle is being dragged or nudged.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Handle {
    /// Quad corner `n` or Bezier control point `n` (row-major).
    Warp(usize),
    /// Point `n` of the selected mask.
    Mask(usize),
    /// A side of the surface: 0 top, 1 right, 2 bottom, 3 left (see [`sides`]).
    Side(usize),
    /// Everything at once (body drag / Shift-drag / multi-select nudge).
    All,
}

/// Interaction state of one view (the canvas or an output window).
#[derive(Debug, Clone, Default)]
pub struct HandleState {
    /// Handle under drag or last clicked/dragged (persists after drag for arrow-key nudging).
    pub active: Option<Handle>,
    /// True only while pointer drag is actively modifying geometry.
    pub dragging: bool,
    /// Snap to edges, centre, grid, and sibling surfaces.
    pub snap: bool,
    /// Grid divisions per axis used for snapping and drawing (`0` disables the grid).
    pub grid: u32,
    /// The projector's scan: corners snap to the real corners and edges it found.
    pub wall: Option<std::sync::Arc<super::scan::ScanData>>,
    /// Last arrow-key nudge handle & timestamp for coalescing rapid nudges.
    pub last_nudge: Option<(Handle, std::time::Instant)>,
    /// Active snap guide lines rendered while dragging.
    pub snap_guides: Vec<SnapGuide>,
    /// Start corner in screen coords when a marquee box drag is active on empty canvas.
    pub marquee_start: Option<Pos2>,
    /// What the drag under way holds, and how that was when it began.
    pub(super) drag: Option<drag::Drag>,
    /// What was dragged this frame, for the magnifier to take.
    pub held: Option<lens::Held>,
    /// Who had the keyboard when this view was last drawn.
    pub(super) keyboard: Keyboard,
    /// The surface and cut-out `active` belongs to: another one chosen lets go of it.
    pub(super) of: Option<(String, Option<usize>)>,
}

/// Who has the keyboard, for the Tab key.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub(super) enum Keyboard {
    /// A button or a field beside this view.
    #[default]
    Elsewhere,
    /// Nothing.
    Free,
    /// This view itself: the canvas, reached with Tab. An output window never says so.
    Here,
}

/// Maps normalised output space onto a screen rectangle.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Mapping {
    /// Where `(0,0)..(1,1)` lands on screen.
    pub rect: Rect,
}

impl Mapping {
    /// Normalised → screen.
    pub fn to_screen(self, p: Vec2) -> Pos2 {
        Pos2::new(
            self.rect.min.x + p.x as f32 * self.rect.width(),
            self.rect.min.y + p.y as f32 * self.rect.height(),
        )
    }

    /// Screen → normalised.
    pub fn to_norm(self, p: Pos2) -> Vec2 {
        Vec2::new(
            f64::from((p.x - self.rect.min.x) / self.rect.width().max(1.0)),
            f64::from((p.y - self.rect.min.y) / self.rect.height().max(1.0)),
        )
    }
}

/// Handle positions (normalised output space) for the selected geometry.
///
/// [`Mask::points`] are stored in surface-local UV space `[0, 1]^2`, so mask handles are
/// projected through `warp.uv_to_output(...)`.
pub fn handles(warp: &WarpKind, mask: Option<&Mask>) -> Vec<(Handle, Vec2)> {
    if let Some(m) = mask {
        return m
            .points
            .iter()
            .enumerate()
            .map(|(i, p)| (Handle::Mask(i), warp.uv_to_output(*p)))
            .collect();
    }
    warp.points()
        .into_iter()
        .enumerate()
        .map(|(i, p)| (Handle::Warp(i), p))
        .collect()
}

/// The [`handles`] that show and can be grabbed: for a curve, its points and the bend handles of
/// the one that is chosen (`active`), so a fine net can be read.
pub fn shown(warp: &WarpKind, mask: Option<&Mask>, active: Option<Handle>) -> Vec<(Handle, Vec2)> {
    let mut list = handles(warp, mask);
    if let (WarpKind::Bezier(b), None) = (warp, mask) {
        let width = b.width() as usize;
        let chosen = match active {
            Some(Handle::Warp(i)) => Some(bends(i, width)),
            _ => None,
        };
        list.retain(|(h, _)| match *h {
            Handle::Warp(i) => is_bend(i, width).is_none_or(|point| chosen == Some(point)),
            _ => true,
        });
    }
    list
}

/// The column and row of the point on the curve that control point `i`, of a net `width` points
/// across, belongs to: itself, or the one it is a bend handle of.
pub(super) fn bends(i: usize, width: usize) -> (usize, usize) {
    ((i % width + 1) / 3 * 3, (i / width + 1) / 3 * 3)
}

/// The point control point `i` is a bend handle of, or `None` when it is on the curve itself.
pub(super) fn is_bend(i: usize, width: usize) -> Option<(usize, usize)> {
    let point = bends(i, width);
    (point != (i % width, i / width)).then_some(point)
}

/// Nearest handle to `pos` within `radius` screen pixels.
pub fn pick(map: &Mapping, list: &[(Handle, Vec2)], pos: Pos2, radius: f32) -> Option<Handle> {
    list.iter()
        .map(|(h, p)| (*h, map.to_screen(*p).distance(pos)))
        .filter(|(_, d)| *d <= radius)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(h, _)| h)
}

/// Snaps `p` (normalised) to a real corner or edge the scan found nearby, within the snap radius
/// on screen.
pub fn snap_to_wall(map: &Mapping, scan: &super::scan::ScanData, p: Vec2) -> Option<Vec2> {
    let (w, h) = (f64::from(scan.photo.width), f64::from(scan.photo.height));
    let px_per_point = w / f64::from(map.rect.width().max(1.0));
    let radius = f64::from(SNAP_RADIUS) * px_per_point;
    scan.snap
        .nearest(Vec2::new(p.x * w, p.y * h), radius)
        .map(|(q, _)| Vec2::new(q.x / w, q.y / h))
}

/// Returns the geometry with `handle` moved to `p` (a side, or everything, shifted by `delta`).
///
/// When moving a Bezier anchor (`col % 3 == 0 && row % 3 == 0`), adjacent tangent handles move
/// by the same delta to preserve curve shape cleanly.
pub fn moved(
    warp: &WarpKind,
    mask: Option<&Mask>,
    handle: Handle,
    p: Vec2,
    delta: Vec2,
) -> (Option<WarpKind>, Option<Mask>) {
    match (handle, mask) {
        (Handle::Mask(i), Some(m)) => {
            let mut m = m.clone();
            if let (Some(pt), Some(uv)) = (m.points.get_mut(i), warp.output_to_uv(p)) {
                *pt = Vec2::new(uv.x.clamp(0.0, 1.0), uv.y.clamp(0.0, 1.0));
            }
            (None, Some(m))
        }
        (Handle::All, Some(m)) => {
            let mut m = m.clone();
            for pt in &mut m.points {
                let shifted = warp.uv_to_output(*pt) + delta;
                if let Some(uv) = warp.output_to_uv(shifted) {
                    *pt = Vec2::new(uv.x.clamp(0.0, 1.0), uv.y.clamp(0.0, 1.0));
                }
            }
            (None, Some(m))
        }
        (Handle::Warp(i), _) => {
            let mut w = warp.clone();
            match &mut w {
                WarpKind::Quad(q) => q.set_corner(i, p),
                WarpKind::Bezier(b) => move_bezier_point(b, i, p),
            }
            (Some(w), None)
        }
        (Handle::Side(i), _) => (Some(sides::shifted(warp, i, delta)), None),
        (Handle::All, None) => (Some(warp.map_points(|c| c + delta)), None),
        (Handle::Mask(_), None) => (None, None),
    }
}

fn move_bezier_point(b: &mut lumap_core::warp::BezierMesh, i: usize, p: Vec2) {
    let Some(&old_p) = b.control_points.get(i) else {
        return;
    };
    let w = b.width();
    let h = b.height();
    let col = i as u32 % w;
    let row = i as u32 / w;
    b.set_point(col, row, p);
    if col.is_multiple_of(3) && row.is_multiple_of(3) {
        let d = p - old_p;
        for dj in -1i32..=1 {
            for di in -1i32..=1 {
                if di == 0 && dj == 0 {
                    continue;
                }
                let nc = col as i32 + di;
                let nr = row as i32 + dj;
                if nc >= 0 && nr >= 0 && (nc as u32) < w && (nr as u32) < h {
                    if let Some(cur) = b.point(nc as u32, nr as u32) {
                        b.set_point(nc as u32, nr as u32, cur + d);
                    }
                }
            }
        }
    }
}

/// True when `p` is inside the quadrilateral/outline of a warp (used for click-to-select).
pub fn contains(warp: &WarpKind, p: Vec2) -> bool {
    let outline: Vec<Vec2> = match warp {
        WarpKind::Quad(q) => q.corners.to_vec(),
        WarpKind::Bezier(b) => {
            let n = 8;
            let mut pts = Vec::new();
            pts.extend((0..n).map(|k| b.evaluate(f64::from(k) / f64::from(n), 0.0)));
            pts.extend((0..n).map(|k| b.evaluate(1.0, f64::from(k) / f64::from(n))));
            pts.extend((0..n).map(|k| b.evaluate(1.0 - f64::from(k) / f64::from(n), 1.0)));
            pts.extend((0..n).map(|k| b.evaluate(0.0, 1.0 - f64::from(k) / f64::from(n))));
            pts
        }
    };
    Mask::hole(outline).contains(p)
}

fn surface_intersects_rect(map: &Mapping, warp: &WarpKind, marquee: Rect) -> bool {
    let screen_pts: Vec<Pos2> = warp
        .points()
        .into_iter()
        .map(|p| map.to_screen(p))
        .collect();
    if screen_pts.iter().any(|pt| marquee.contains(*pt)) {
        return true;
    }
    let bbox = Rect::from_points(&screen_pts);
    bbox.intersects(marquee)
}

fn dist_to_segment(p: Pos2, a: Pos2, b: Pos2) -> f32 {
    let ab = b - a;
    let len2 = ab.length_sq();
    if len2 < 1e-6 {
        return p.distance(a);
    }
    let t = ((p - a).dot(ab) / len2).clamp(0.0, 1.0);
    p.distance(a + ab * t)
}

fn pick_mask_edge(
    map: &Mapping,
    warp: &WarpKind,
    mask: &Mask,
    pos: Pos2,
    radius: f32,
) -> Option<usize> {
    let n = mask.points.len();
    if n < 2 {
        return None;
    }
    (0..n)
        .map(|k| {
            let a = map.to_screen(warp.uv_to_output(mask.points[k]));
            let b = map.to_screen(warp.uv_to_output(mask.points[(k + 1) % n]));
            (k, dist_to_segment(pos, a, b))
        })
        .filter(|(_, d)| *d <= radius)
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map(|(k, _)| k)
}

type VisibleSurface = (String, WarpKind, Vec<Mask>, bool);
/// The chosen surface: the same, and the chosen cut-out.
type ActiveSurface = (String, WarpKind, Vec<Mask>, bool, Option<usize>);

fn visible_surfaces(editor: &Editor, output_id: &str) -> Vec<VisibleSurface> {
    editor
        .project
        .surfaces_for_output(output_id)
        .into_iter()
        .filter(|s| s.visible)
        .map(|s| (s.id.clone(), s.warp.clone(), s.masks.clone(), s.locked))
        .collect()
}

/// Draws the lines that hold what is dragged, and the selection box.
fn draw_drag(
    ui: &egui::Ui,
    painter: &egui::Painter,
    state: &HandleState,
    response: &Response,
    map: &Mapping,
) {
    if state.dragging {
        draw_snap_guides(painter, map, &state.snap_guides);
    }
    if let Some(start) = state.marquee_start {
        if let Some(cur) = ui
            .input(|i| i.pointer.latest_pos())
            .or(response.interact_pointer_pos())
        {
            draw_marquee(painter, start, cur);
        }
    }
}

/// Draws the handles of the chosen surface and returns the ones that can be grabbed: its points
/// (of a curve's bend handles only those of the chosen point) and, while no cut-out is edited, the
/// middles of the sides that have room for one.
fn show_handles(
    ui: &egui::Ui,
    painter: &egui::Painter,
    state: &HandleState,
    response: &Response,
    map: &Mapping,
    active: &ActiveSurface,
) -> Vec<(Handle, Vec2)> {
    let (id, warp, masks, locked, mask_index) = active;
    if *locked {
        return Vec::new();
    }
    let mask = mask_index.and_then(|i| masks.get(i));
    let mut grips = shown(warp, mask, state.active);
    draw_handles(painter, map, warp, &grips, state.active);
    if mask.is_some() {
        return grips;
    }
    if let WarpKind::Bezier(b) = warp {
        for (handle, p) in &grips {
            if let Handle::Warp(i) = *handle {
                if is_bend(i, b.width() as usize).is_some() {
                    let words = format!("Bend handle, point {} of {id}", i + 1);
                    let chosen = state.active == Some(*handle);
                    sides::tell(ui, response, *handle, &words, map.to_screen(*p), chosen);
                }
            }
        }
    }
    let shown = sides::handles(map, warp, response.rect.intersect(ui.clip_rect()));
    let mut drawn = shown.clone();
    if let Some(Handle::Side(i)) = state.active {
        // One chosen with the Tab key shows even where there is no room for the others.
        if !shown.iter().any(|(h, _)| *h == Handle::Side(i)) {
            drawn.push((Handle::Side(i), sides::along(warp, i, 0.5)));
        }
    }
    sides::draw(painter, map, warp, &drawn, state.active);
    for (handle, p) in &drawn {
        if let Handle::Side(i) = handle {
            let chosen = state.active == Some(*handle);
            let words = format!("{} of {id}", sides::name(*i));
            sides::tell(ui, response, *handle, &words, map.to_screen(*p), chosen);
        }
    }
    grips.extend(shown);
    grips
}

/// Makes the pointer say what it holds, or would take hold of.
fn show_cursor(
    ui: &egui::Ui,
    state: &HandleState,
    response: &Response,
    map: &Mapping,
    active: Option<&ActiveSurface>,
    grips: &[(Handle, Vec2)],
    alt: bool,
) {
    let dragged = state.drag.as_ref().map(drag::Drag::handle);
    let over = || {
        let pos = ui.input(|i| i.pointer.hover_pos())?;
        pick(map, grips, pos, GRAB_RADIUS).filter(|_| response.hovered())
    };
    let icon = match (dragged.or_else(over), active) {
        (Some(Handle::Side(i)), Some((_, warp, ..))) if !alt => sides::cursor(map, warp, i),
        (Some(Handle::Warp(_) | Handle::Mask(_)), _) => egui::CursorIcon::Crosshair,
        (Some(_), _) => egui::CursorIcon::Move,
        (None, _) => return,
    };
    ui.ctx().set_cursor_icon(icon);
}

/// Draws the grid, visible surface outlines, active handles, guides, and marquee; runs pointer
/// drags, clicks, Tab cycling, and arrow-key nudging. Returns active handle & pixel readout.
pub fn interact(
    ui: &egui::Ui,
    editor: &mut Editor,
    state: &mut HandleState,
    response: &Response,
    map: &Mapping,
    output_id: &str,
) -> Option<(Handle, Vec2)> {
    let painter = ui.painter_at(
        response
            .interact_rect
            .union(map.rect)
            .intersect(ui.clip_rect()),
    );
    if state.grid > 0 {
        draw_grid(&painter, map, state.grid);
    }
    let surfaces = visible_surfaces(editor, output_id);
    let selected = match &editor.selection {
        Selection::Surface { id, mask } => Some((id.clone(), *mask)),
        _ => None,
    };
    if state.of != selected {
        // A drag chooses what it takes hold of, and holds it already.
        if !state.dragging {
            state.active = None;
        }
        state.of.clone_from(&selected);
    }
    let extra = editor.extra_selected.clone();
    paint_surface_wireframes(&painter, map, &surfaces, selected.as_ref(), &extra);

    let active_surf = selected.and_then(|(id, mask_index)| {
        surfaces
            .iter()
            .find(|(s, ..)| *s == id)
            .map(|(_, w, m, l)| (id, w.clone(), m.clone(), *l, mask_index))
    });
    let list = active_surf.as_ref().map_or_else(Vec::new, |active| {
        show_handles(ui, &painter, state, response, map, active)
    });

    draw_drag(ui, &painter, state, response, map);

    let (shift, alt, ctrl) = ui.input(|i| {
        (
            i.modifiers.shift,
            i.modifiers.alt,
            i.modifiers.ctrl || i.modifiers.command,
        )
    });
    drag::handle_drag(
        ui,
        editor,
        state,
        response,
        map,
        &surfaces,
        active_surf.as_ref(),
        &list,
        (shift, alt, ctrl),
    );
    handle_click(
        editor,
        state,
        response,
        map,
        &surfaces,
        active_surf.as_ref(),
        &list,
        (shift, alt, ctrl),
    );

    if let Some((id, _, _, true, _)) = &active_surf {
        if !editor.show_mode && arrows(ui, 1.0) != (0.0, 0.0) {
            editor.refuse_locked(id);
        }
    }
    if !editor.show_mode {
        show_cursor(ui, state, response, map, active_surf.as_ref(), &list, alt);
    }

    let readout = if let Some((id, warp, masks, false, mask_index)) = active_surf {
        let mask_ref = mask_index.and_then(|i| masks.get(i));
        let mut stops = handles(&warp, mask_ref);
        if mask_ref.is_none() {
            stops.extend(sides::stops(&warp));
        }
        tab_to_next(ui, editor, state, response, &stops, shift);
        nudge(
            ui,
            editor,
            state,
            &id,
            &warp,
            mask_ref,
            &stops,
            output_id,
            (shift, alt),
        )
    } else {
        flush_expired_nudge(editor, state, std::time::Instant::now());
        None
    };
    state.keyboard = if ui.ctx().egui_wants_keyboard_input() {
        Keyboard::Elsewhere
    } else {
        Keyboard::Free
    };
    readout
}

#[allow(clippy::too_many_arguments)]
fn handle_click(
    editor: &mut Editor,
    state: &mut HandleState,
    response: &Response,
    map: &Mapping,
    surfaces: &[VisibleSurface],
    active_surf: Option<&ActiveSurface>,
    list: &[(Handle, Vec2)],
    mods: (bool, bool, bool),
) {
    let (shift, alt, ctrl) = mods;
    let Some(pos) = response.interact_pointer_pos() else {
        return;
    };
    let double_clicked = response.double_clicked();
    if !response.clicked() && !double_clicked {
        return;
    }
    if let Some((id, warp, masks, false, mask_index)) = active_surf {
        if let Some(h) = pick(map, list, pos, GRAB_RADIUS) {
            if state.active != Some(h) {
                flush_expired_nudge(editor, state, std::time::Instant::now());
                state.last_nudge = None;
            }
            state.active = Some(h);
            return;
        }
        if let Some(mi) = mask_index {
            if (double_clicked || shift) && masks.get(*mi).is_some() {
                if let Some(seg) = pick_mask_edge(map, warp, &masks[*mi], pos, GRAB_RADIUS) {
                    if let Some(uv) = warp.output_to_uv(map.to_norm(pos)) {
                        if let Some(new_idx) = editor.insert_mask_vertex(id, *mi, seg, uv) {
                            state.active = Some(Handle::Mask(new_idx));
                            return;
                        }
                    }
                }
            }
        } else {
            for (mi, m) in masks.iter().enumerate() {
                if pick_mask_edge(map, warp, m, pos, GRAB_RADIUS).is_some() {
                    editor.selection = Selection::Surface {
                        id: id.clone(),
                        mask: Some(mi),
                    };
                    state.active = None;
                    return;
                }
            }
        }
    }
    if !response.clicked() {
        return;
    }
    flush_expired_nudge(editor, state, std::time::Instant::now());
    state.active = None;
    state.last_nudge = None;
    handle_select_click(editor, pos, map, surfaces, (shift, alt, ctrl));
}

/// The Tab key goes round `stops`, the corners and then the sides, and Shift goes back. The key
/// is this view's while it has the keyboard itself, or while a handle is chosen or the pointer is
/// over it and nothing else has the keyboard. Escape lets go of the surface, and the key goes back
/// to the window's buttons.
fn tab_to_next(
    ui: &egui::Ui,
    editor: &Editor,
    state: &mut HandleState,
    response: &Response,
    stops: &[(Handle, Vec2)],
    shift: bool,
) {
    let busy = ui.ctx().egui_wants_keyboard_input() && state.keyboard == Keyboard::Elsewhere;
    if busy || editor.show_mode || state.dragging || stops.is_empty() {
        return;
    }
    let focused = state.keyboard == Keyboard::Here;
    let here = focused || state.active.is_some() || response.contains_pointer();
    if !here {
        return;
    }
    if focused {
        // The next Tab chooses a handle, instead of going on to the next button.
        let ours = egui::EventFilter {
            tab: true,
            ..Default::default()
        };
        ui.memory_mut(|m| m.set_focus_lock_filter(response.id, ours));
    }
    let pressed = ui.input_mut(|i| {
        i.consume_key(egui::Modifiers::NONE, egui::Key::Tab)
            || i.consume_key(egui::Modifiers::SHIFT, egui::Key::Tab)
    });
    if !pressed {
        return;
    }
    // With nothing focused, egui has just given the keyboard to the first button of the window
    // for this same press: the arrow keys would go there.
    if let Some(id) = ui.memory(egui::Memory::focused) {
        ui.memory_mut(|m| m.surrender_focus(id));
    }
    let chosen = state
        .active
        .and_then(|a| stops.iter().position(|(h, _)| *h == a));
    let next = match chosen {
        Some(at) if shift => (at + stops.len() - 1) % stops.len(),
        Some(at) => (at + 1) % stops.len(),
        None if shift => stops.len() - 1,
        None => 0,
    };
    state.active = Some(stops[next].0);
}

/// How far the arrow keys pressed in this frame go, `step` for each; nowhere while something
/// else has the keyboard, or a menu or a dialog is open over the picture.
fn arrows(ui: &egui::Ui, step: f32) -> (f32, f32) {
    let covered =
        egui::Popup::is_any_open(ui.ctx()) || ui.memory(|m| m.top_modal_layer().is_some());
    if covered || ui.ctx().egui_wants_keyboard_input() {
        return (0.0, 0.0);
    }
    ui.input(|i| {
        let mut d = (0.0f32, 0.0f32);
        if i.key_pressed(egui::Key::ArrowLeft) {
            d.0 -= step;
        }
        if i.key_pressed(egui::Key::ArrowRight) {
            d.0 += step;
        }
        if i.key_pressed(egui::Key::ArrowUp) {
            d.1 -= step;
        }
        if i.key_pressed(egui::Key::ArrowDown) {
            d.1 += step;
        }
        d
    })
}

/// The arrow keys move what is chosen, a pixel of the projector at a time: the corner or side
/// that was clicked, else all of the surface (or of its cut-out). Nothing moves in a live show.
#[allow(clippy::too_many_arguments)]
fn nudge(
    ui: &egui::Ui,
    editor: &mut Editor,
    state: &mut HandleState,
    id: &str,
    warp: &WarpKind,
    mask_ref: Option<&Mask>,
    list: &[(Handle, Vec2)],
    output_id: &str,
    mods: (bool, bool),
) -> Option<(Handle, Vec2)> {
    let (shift, alt) = mods;
    let now = std::time::Instant::now();
    let step = if shift {
        10.0
    } else if alt {
        0.1
    } else {
        1.0
    };
    let (dx, dy) = if editor.show_mode {
        (0.0, 0.0)
    } else {
        arrows(ui, step)
    };
    let output_px = editor
        .project
        .output(output_id)
        .map_or((1920.0, 1080.0), |o| {
            (f64::from(o.width), f64::from(o.height))
        });

    let multi = editor.selected_surfaces().len() > 1 && mask_ref.is_none();
    if multi && matches!(state.active, None | Some(Handle::All)) {
        if dx != 0.0 || dy != 0.0 {
            let delta = Vec2::new(f64::from(dx) / output_px.0, f64::from(dy) / output_px.1);
            if let Some((prev_h, prev_at)) = state.last_nudge {
                if prev_h != Handle::All
                    || now.saturating_duration_since(prev_at) > NUDGE_COALESCE_WINDOW
                {
                    editor.commit();
                }
            }
            editor.translate_selected_surfaces(delta);
            state.active = Some(Handle::All);
            state.last_nudge = Some((Handle::All, now));
        } else {
            flush_expired_nudge(editor, state, now);
        }
        let c = warp.centre();
        return Some((Handle::All, Vec2::new(c.x * output_px.0, c.y * output_px.1)));
    }

    if state.active.is_none() && (dx != 0.0 || dy != 0.0) {
        state.active = Some(Handle::All);
    }
    let Some(h) = state.active else {
        flush_expired_nudge(editor, state, now);
        return None;
    };
    let current = list
        .iter()
        .find(|(hh, _)| *hh == h)
        .map_or_else(|| warp.centre(), |(_, p)| *p);
    if dx != 0.0 || dy != 0.0 {
        let delta = Vec2::new(f64::from(dx) / output_px.0, f64::from(dy) / output_px.1);
        nudge_handle(editor, state, id, warp, mask_ref, h, current, delta, now);
    } else {
        flush_expired_nudge(editor, state, now);
    }
    Some((
        h,
        Vec2::new(current.x * output_px.0, current.y * output_px.1),
    ))
}

/// Applies one arrow-key nudge and coalesces rapid consecutive presses on the same handle within
/// [`NUDGE_COALESCE_WINDOW`].
#[allow(clippy::too_many_arguments)]
pub fn nudge_handle(
    editor: &mut Editor,
    state: &mut HandleState,
    surface: &str,
    warp: &WarpKind,
    mask: Option<&Mask>,
    h: Handle,
    current: Vec2,
    delta: Vec2,
    now: std::time::Instant,
) {
    if let Some((prev_h, prev_at)) = state.last_nudge {
        if prev_h != h || now.saturating_duration_since(prev_at) > NUDGE_COALESCE_WINDOW {
            editor.commit();
        }
    }
    apply_move(editor, surface, warp, mask, h, current + delta, delta);
    state.last_nudge = Some((h, now));
}

/// Commits any pending nudge step once [`NUDGE_COALESCE_WINDOW`] has elapsed or the handle changed.
pub fn flush_expired_nudge(editor: &mut Editor, state: &mut HandleState, now: std::time::Instant) {
    if let Some((prev_h, prev_at)) = state.last_nudge {
        if state.active != Some(prev_h)
            || now.saturating_duration_since(prev_at) > NUDGE_COALESCE_WINDOW
        {
            editor.commit();
            state.last_nudge = None;
        }
    }
}

/// What a click that found only a locked surface says.
pub(super) fn locked_click_words(id: &str) -> String {
    format!("{id} is locked, so clicks go through it. Right-click it to unlock it.")
}

/// Selects at `pos` among visible surfaces: Ctrl/Cmd toggles, Alt cycles occluded layers, Shift
/// extends, plain click selects topmost or clears selection on empty canvas. Every click goes
/// through locked surfaces to what is under them.
fn handle_select_click(
    editor: &mut Editor,
    pos: Pos2,
    map: &Mapping,
    surfaces: &[VisibleSurface],
    mods: (bool, bool, bool),
) {
    let (shift, alt, ctrl) = mods;
    let p = map.to_norm(pos);
    let (locked, free): (Vec<&VisibleSurface>, Vec<&VisibleSurface>) = surfaces
        .iter()
        .rev()
        .filter(|(_, w, ..)| contains(w, p))
        .partition(|s| s.3);
    let hits: Vec<&str> = free.iter().map(|s| s.0.as_str()).collect();
    let Some(&top) = hits.first() else {
        if let Some((id, ..)) = locked.first() {
            editor.status = locked_click_words(id);
        }
        if !shift && !ctrl {
            editor.selection = Selection::None;
            editor.extra_selected.clear();
        }
        return;
    };
    if ctrl {
        editor.toggle_surface_selection(top);
    } else if alt && hits.len() > 1 {
        let cur = match &editor.selection {
            Selection::Surface { id, .. } => hits.iter().position(|&h| h == id),
            _ => None,
        };
        let next = cur.map_or(1, |i| (i + 1) % hits.len());
        editor.select_surface(hits[next], false);
    } else {
        editor.select_surface(top, shift);
    }
}

fn apply_move(
    editor: &mut Editor,
    surface: &str,
    warp: &WarpKind,
    mask: Option<&Mask>,
    h: Handle,
    p: Vec2,
    delta: Vec2,
) {
    let mask_index = match &editor.selection {
        Selection::Surface { mask, .. } => *mask,
        _ => None,
    };
    put(editor, surface, mask_index, moved(warp, mask, h, p, delta));
}

/// Gives `surface` what [`moved`] made: its new shape, or its new cut-out `mask_index`.
fn put(
    editor: &mut Editor,
    surface: &str,
    mask_index: Option<usize>,
    (new_warp, new_mask): (Option<WarpKind>, Option<Mask>),
) {
    if let Some(w) = new_warp {
        editor.set_warp(surface, w);
    }
    if let (Some(m), Some(i)) = (new_mask, mask_index) {
        if let Some(mut masks) = editor.project.surface(surface).map(|s| s.masks.clone()) {
            if i < masks.len() {
                masks[i] = m;
                editor.set_masks(surface, masks);
            }
        }
    }
}

#[cfg(test)]
#[path = "handles_tests.rs"]
mod tests;
