//! Geometry handles: drawing and dragging corners, control points, masks, marquee, and snapping.
//!
//! The canvas and the output windows share this code, so calibrating on the wall behaves
//! exactly like calibrating in the editor. Pure painting and snapping live in `handles_draw`.

use super::handles_draw::{
    draw_grid, draw_handles, draw_marquee, draw_snap_guides, paint_surface_wireframes,
};
use super::{Editor, Selection};
use eframe::egui::{self, Pos2, Rect, Response, Vec2 as EVec2};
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

/// Which handle is being dragged or nudged.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Handle {
    /// Quad corner `n` or Bezier control point `n` (row-major).
    Warp(usize),
    /// Point `n` of the selected mask.
    Mask(usize),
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

    /// A screen delta as a normalised delta.
    pub fn delta(&self, d: EVec2) -> Vec2 {
        Vec2::new(
            f64::from(d.x / self.rect.width().max(1.0)),
            f64::from(d.y / self.rect.height().max(1.0)),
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

/// Returns the geometry with `handle` moved to `p` (or everything shifted by `delta`).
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
    let surfaces: Vec<VisibleSurface> = editor
        .project
        .surfaces_for_output(output_id)
        .into_iter()
        .filter(|s| s.visible)
        .map(|s| (s.id.clone(), s.warp.clone(), s.masks.clone(), s.locked))
        .collect();
    let selected = match &editor.selection {
        Selection::Surface { id, mask } => Some((id.clone(), *mask)),
        _ => None,
    };
    let extra = editor.extra_selected.clone();
    paint_surface_wireframes(&painter, map, &surfaces, selected.as_ref(), &extra);

    let active_surf = selected.and_then(|(id, mask_index)| {
        surfaces
            .iter()
            .find(|(s, ..)| *s == id)
            .map(|(_, w, m, l)| (id, w.clone(), m.clone(), *l, mask_index))
    });
    let list = if let Some((_, ref warp, ref masks, locked, mask_index)) = active_surf {
        if locked {
            Vec::new()
        } else {
            let mask_ref = mask_index.and_then(|i| masks.get(i));
            let hs = handles(warp, mask_ref);
            draw_handles(&painter, map, warp, &hs, state.active);
            hs
        }
    } else {
        Vec::new()
    };

    if state.dragging {
        draw_snap_guides(&painter, map, &state.snap_guides);
    }
    if let Some(start) = state.marquee_start {
        if let Some(cur) = ui
            .input(|i| i.pointer.latest_pos())
            .or(response.interact_pointer_pos())
        {
            draw_marquee(&painter, start, cur);
        }
    }

    let (shift, alt, ctrl) = ui.input(|i| {
        (
            i.modifiers.shift,
            i.modifiers.alt,
            i.modifiers.ctrl || i.modifiers.command,
        )
    });
    handle_drag(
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

    if let Some((id, warp, masks, false, mask_index)) = active_surf {
        let mask_ref = mask_index.and_then(|i| masks.get(i));
        handle_tab_and_nudge(
            ui,
            editor,
            state,
            &id,
            &warp,
            mask_ref,
            &list,
            output_id,
            (shift, alt),
        )
    } else {
        flush_expired_nudge(editor, state, std::time::Instant::now());
        None
    }
}

#[allow(clippy::too_many_arguments)]
fn handle_drag(
    ui: &egui::Ui,
    editor: &mut Editor,
    state: &mut HandleState,
    response: &Response,
    map: &Mapping,
    surfaces: &[VisibleSurface],
    active_surf: Option<&(String, WarpKind, Vec<Mask>, bool, Option<usize>)>,
    list: &[(Handle, Vec2)],
    mods: (bool, bool, bool),
) {
    let (shift, alt, ctrl) = mods;
    let pointer = response.interact_pointer_pos();
    if response.drag_started() {
        let origin = ui.input(|i| i.pointer.press_origin()).or(pointer);
        state.snap_guides.clear();
        let locked = active_surf.is_some_and(|s| s.3);
        if let (Some((id, ..)), Some(orig), false) = (active_surf, origin, locked) {
            if let Some(h) = pick(map, list, orig, GRAB_RADIUS) {
                state.active = Some(h);
                state.dragging = true;
            } else {
                let p = map.to_norm(orig);
                let in_selected = shift
                    || editor.selected_surfaces().iter().any(|sid| {
                        surfaces
                            .iter()
                            .find(|(s, ..)| s == sid)
                            .is_some_and(|(_, w, ..)| contains(w, p))
                    })
                    || surfaces
                        .iter()
                        .find(|(s, ..)| s == id)
                        .is_some_and(|(_, w, ..)| contains(w, p));
                if in_selected {
                    state.active = Some(Handle::All);
                    state.dragging = true;
                } else {
                    start_unselected_or_marquee(editor, state, map, surfaces, orig, ctrl);
                }
            }
        } else if let Some(orig) = origin {
            if !locked {
                start_unselected_or_marquee(editor, state, map, surfaces, orig, ctrl);
            }
        }
    }
    if response.dragged() && state.dragging {
        if let (Some((id, warp, masks, false, mask_index)), Some(h), Some(pos)) =
            (active_surf, state.active, pointer)
        {
            state.last_nudge = None;
            let mask_ref = mask_index.and_then(|i| masks.get(i));
            let sel_ids = editor.selected_surfaces();
            let other_pts: Vec<Vec2> = surfaces
                .iter()
                .filter(|(s, ..)| !sel_ids.contains(s))
                .flat_map(|(_, w, ..)| w.points())
                .collect();
            let raw_delta = map.delta(response.drag_delta());
            let mut p = map.to_norm(pos);
            let mut delta = raw_delta;
            if state.snap && !alt {
                if h == Handle::All {
                    let (snapped_delta, guides) =
                        snap_body_delta(map, warp, raw_delta, state.grid, &other_pts);
                    delta = snapped_delta;
                    state.snap_guides = guides;
                } else {
                    let (sp, guides) = snap_with_guides(
                        map,
                        p,
                        state.grid,
                        SNAP_RADIUS,
                        &other_pts,
                        state.wall.as_deref(),
                    );
                    p = sp;
                    state.snap_guides = guides;
                }
            } else {
                state.snap_guides.clear();
            }
            if h == Handle::All && sel_ids.len() > 1 && mask_ref.is_none() {
                editor.translate_selected_surfaces(delta);
            } else {
                apply_move(editor, id, warp, mask_ref, h, p, delta);
            }
        }
    }
    if response.drag_stopped() {
        finish_drag(ui, editor, state, map, surfaces, pointer, shift);
    }
}

fn finish_drag(
    ui: &egui::Ui,
    editor: &mut Editor,
    state: &mut HandleState,
    map: &Mapping,
    surfaces: &[VisibleSurface],
    pointer: Option<Pos2>,
    shift: bool,
) {
    if let Some(start) = state.marquee_start.take() {
        let end = pointer
            .or_else(|| ui.input(|i| i.pointer.latest_pos()))
            .unwrap_or(start);
        let marquee = Rect::from_two_pos(start, end);
        if marquee.width() > 3.0 || marquee.height() > 3.0 {
            let hits: Vec<String> = surfaces
                .iter()
                .rev()
                .filter(|(_, w, ..)| surface_intersects_rect(map, w, marquee))
                .map(|(s, ..)| s.clone())
                .collect();
            editor.set_selected_surfaces(hits, shift);
        }
    } else if state.dragging {
        state.dragging = false;
        state.snap_guides.clear();
        state.last_nudge = None;
        editor.commit();
    }
}

fn start_unselected_or_marquee(
    editor: &mut Editor,
    state: &mut HandleState,
    map: &Mapping,
    surfaces: &[VisibleSurface],
    orig: Pos2,
    ctrl: bool,
) {
    let p = map.to_norm(orig);
    if !ctrl {
        if let Some((hit_id, _, _, locked)) =
            surfaces.iter().rev().find(|(_, w, ..)| contains(w, p))
        {
            if !locked {
                editor.select_surface(hit_id, false);
                state.active = Some(Handle::All);
                state.dragging = true;
                return;
            }
        }
    }
    state.marquee_start = Some(orig);
    state.dragging = false;
}

fn snap_body_delta(
    map: &Mapping,
    warp: &WarpKind,
    delta: Vec2,
    grid: u32,
    other_pts: &[Vec2],
) -> (Vec2, Vec<SnapGuide>) {
    let mut best_dx = delta.x;
    let mut best_dy = delta.y;
    let mut snapped_x = false;
    let mut snapped_y = false;
    let mut guides = Vec::new();
    for pt in warp.points() {
        let moved_pt = pt + delta;
        let (sp, pt_guides) = snap_with_guides(map, moved_pt, grid, SNAP_RADIUS, other_pts, None);
        if (sp.x - moved_pt.x).abs() > 1e-9 && !snapped_x {
            best_dx = delta.x + (sp.x - moved_pt.x);
            snapped_x = true;
            guides.extend(
                pt_guides
                    .iter()
                    .filter(|g| matches!(g, SnapGuide::Vertical(_)))
                    .copied(),
            );
        }
        if (sp.y - moved_pt.y).abs() > 1e-9 && !snapped_y {
            best_dy = delta.y + (sp.y - moved_pt.y);
            snapped_y = true;
            guides.extend(
                pt_guides
                    .iter()
                    .filter(|g| matches!(g, SnapGuide::Horizontal(_)))
                    .copied(),
            );
        }
    }
    (Vec2::new(best_dx, best_dy), guides)
}

#[allow(clippy::too_many_arguments)]
fn handle_click(
    editor: &mut Editor,
    state: &mut HandleState,
    response: &Response,
    map: &Mapping,
    surfaces: &[VisibleSurface],
    active_surf: Option<&(String, WarpKind, Vec<Mask>, bool, Option<usize>)>,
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

#[allow(clippy::too_many_arguments)]
fn handle_tab_and_nudge(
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
    if !ui.ctx().egui_wants_keyboard_input()
        && !list.is_empty()
        && ui.input_mut(|i| {
            i.consume_key(egui::Modifiers::NONE, egui::Key::Tab)
                || i.consume_key(egui::Modifiers::SHIFT, egui::Key::Tab)
        })
    {
        let next = match state
            .active
            .and_then(|a| list.iter().position(|(h, _)| *h == a))
        {
            Some(idx) if shift => (idx + list.len() - 1) % list.len(),
            Some(idx) => (idx + 1) % list.len(),
            None if shift => list.len() - 1,
            None => 0,
        };
        state.active = Some(list[next].0);
        state.last_nudge = None;
    }

    let step = if shift {
        10.0
    } else if alt {
        0.1
    } else {
        1.0
    };
    let (dx, dy) = if ui.ctx().egui_wants_keyboard_input() {
        (0.0, 0.0)
    } else {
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
            state.last_nudge = Some((Handle::All, now));
        } else {
            flush_expired_nudge(editor, state, now);
        }
        let c = warp.centre();
        return Some((Handle::All, Vec2::new(c.x * output_px.0, c.y * output_px.1)));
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

/// Selects at `pos` among visible surfaces: Ctrl/Cmd toggles, Alt cycles occluded layers, Shift
/// extends, plain click selects topmost or clears selection on empty canvas.
fn handle_select_click(
    editor: &mut Editor,
    pos: Pos2,
    map: &Mapping,
    surfaces: &[VisibleSurface],
    mods: (bool, bool, bool),
) {
    let (shift, alt, ctrl) = mods;
    let p = map.to_norm(pos);
    let hits: Vec<&str> = surfaces
        .iter()
        .rev()
        .filter(|(_, w, ..)| contains(w, p))
        .map(|(id, ..)| id.as_str())
        .collect();
    let Some(&top) = hits.first() else {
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
    let (new_warp, new_mask) = moved(warp, mask, h, p, delta);
    if let Some(w) = new_warp {
        editor.set_warp(surface, w);
    }
    if let (Some(m), Selection::Surface { mask: Some(i), .. }) =
        (new_mask, editor.selection.clone())
    {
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
