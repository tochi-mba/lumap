//! Dragging a point, a side or a whole surface, and the selection box on empty canvas.
//!
//! A drag remembers how everything was when it began, and every frame moves the whole distance
//! the pointer has gone since then. So what is held follows the hand however slowly it goes, it
//! never jumps to the pointer when it is grabbed a little beside its middle, and it leaves a
//! line it was caught on after the same small distance as it caught on it.

use super::{
    contains, handles, lens, moved, pick, put, sides, snap_with_guides, surface_intersects_rect,
    ActiveSurface, Handle, HandleState, Mapping, SnapGuide, VisibleSurface, GRAB_RADIUS,
    SNAP_RADIUS,
};
use crate::editor::Editor;
use eframe::egui::{self, Pos2, Rect, Response};
use lumap_core::geom::Vec2;
use lumap_core::mask::Mask;
use lumap_core::warp::WarpKind;

/// What a drag holds, and how that was when the drag began.
#[derive(Debug, Clone)]
pub struct Drag {
    surface: String,
    warp: WarpKind,
    /// The chosen cut-out and its place in the surface's list.
    mask: Option<(usize, Mask)>,
    handle: Handle,
    /// Where the pointer was pressed.
    from: Vec2,
    /// Where the held point was.
    at: Vec2,
    /// How far several surfaces have been moved together so far.
    together: Vec2,
    /// Nothing moves until the pointer has.
    moved: bool,
    /// Snap lines this surface was already resting on when the drag started, ignored until the
    /// surface moves past [`SNAP_RADIUS`] away from them once so small moves work without Alt.
    ignore_guides: Vec<SnapGuide>,
}

impl Drag {
    fn new(
        surface: &str,
        warp: &WarpKind,
        mask: Option<(usize, Mask)>,
        handle: Handle,
        from: Vec2,
    ) -> Self {
        let at = handles(warp, mask.as_ref().map(|(_, m)| m))
            .into_iter()
            .find(|(h, _)| *h == handle)
            .map_or(from, |(_, p)| p);
        Self {
            surface: surface.to_string(),
            warp: warp.clone(),
            mask,
            handle,
            from,
            at,
            together: Vec2::ZERO,
            moved: false,
            ignore_guides: Vec::new(),
        }
    }

    fn mask(&self) -> Option<&Mask> {
        self.mask.as_ref().map(|(_, m)| m)
    }

    /// What is held, for the pointer's looks.
    pub fn handle(&self) -> Handle {
        self.handle
    }
}

/// Starts, follows and ends a drag on the canvas or on a projector's window.
#[allow(clippy::too_many_arguments)]
pub(super) fn handle_drag(
    ui: &egui::Ui,
    editor: &mut Editor,
    state: &mut HandleState,
    response: &Response,
    map: &Mapping,
    surfaces: &[VisibleSurface],
    active: Option<&ActiveSurface>,
    grips: &[(Handle, Vec2)],
    mods: (bool, bool, bool),
) {
    let (shift, alt, ctrl) = mods;
    let pointer = response.interact_pointer_pos();
    if state.dragging && !response.dragged() && !response.drag_stopped() {
        // The release was not seen here, as when the picture was being moved just then.
        let_go(editor, state);
    }
    if response.drag_started() {
        state.snap_guides.clear();
        if state.last_nudge.take().is_some() {
            editor.commit();
        }
        let origin = ui.input(|i| i.pointer.press_origin()).or(pointer);
        let locked = active.is_some_and(|s| s.3);
        if let Some(origin) = origin {
            let held = (!locked)
                .then(|| {
                    active.and_then(|s| grabbed(editor, map, surfaces, s, grips, origin, shift))
                })
                .flatten();
            if let Some(drag) = held {
                begin(state, drag);
            } else {
                start_unselected_or_marquee(editor, state, map, surfaces, origin, ctrl);
            }
        }
    }
    // The last move often comes with the release, so that frame counts as well.
    if (response.dragged() || response.drag_stopped()) && state.dragging {
        if let Some(pos) = pointer {
            if let Some(mut drag) = state.drag.take() {
                follow(editor, state, &mut drag, map, surfaces, pos, alt);
                state.drag = Some(drag);
            }
        }
    }
    if response.drag_stopped() {
        finish(ui, editor, state, map, surfaces, pointer, shift);
    }
}

fn begin(state: &mut HandleState, drag: Drag) {
    state.active = Some(drag.handle);
    state.dragging = true;
    state.drag = Some(drag);
}

/// What a press at `origin` takes hold of on the chosen surface: a point, a side, or all of it.
fn grabbed(
    editor: &Editor,
    map: &Mapping,
    surfaces: &[VisibleSurface],
    active: &ActiveSurface,
    grips: &[(Handle, Vec2)],
    origin: Pos2,
    shift: bool,
) -> Option<Drag> {
    let (id, warp, masks, _, mask_index) = active;
    let from = map.to_norm(origin);
    let handle = pick(map, grips, origin, GRAB_RADIUS).or_else(|| {
        let chosen = editor.selected_surfaces();
        let on_it = shift
            || surfaces
                .iter()
                .any(|(s, w, ..)| (s == id || chosen.contains(s)) && contains(w, from));
        on_it.then_some(Handle::All)
    })?;
    let mask = mask_index.and_then(|i| masks.get(i).map(|m| (i, m.clone())));
    Some(Drag::new(id, warp, mask, handle, from))
}

/// Moves what is held to where the pointer has gone since the drag began.
fn follow(
    editor: &mut Editor,
    state: &mut HandleState,
    drag: &mut Drag,
    map: &Mapping,
    surfaces: &[VisibleSurface],
    pos: Pos2,
    alt: bool,
) {
    let refused = surfaces
        .iter()
        .find(|(s, ..)| *s == drag.surface)
        .is_none_or(|s| s.3);
    if refused {
        return;
    }
    state.held = Some(lens::Held {
        surface: drag.surface.clone(),
        mask: drag.mask.as_ref().map(|(i, _)| *i),
        handle: drag.handle,
        pointer: pos,
    });
    let total = map.to_norm(pos) - drag.from;
    if !drag.moved && total == Vec2::ZERO {
        return;
    }
    let was_moved = drag.moved;
    drag.moved = true;
    state.last_nudge = None;
    let snap = state.snap && !alt;
    let chosen = editor.selected_surfaces();
    let others: Vec<Vec2> = surfaces
        .iter()
        .filter(|(s, ..)| snap && !chosen.contains(s))
        .flat_map(|(_, w, ..)| w.points())
        .collect();
    let wall = state.wall.clone();
    let (next, guides) = match drag.handle {
        Handle::All => {
            let (delta, guides) = if snap {
                let points: Vec<Vec2> = handles(&drag.warp, drag.mask())
                    .into_iter()
                    .map(|(_, p)| p)
                    .collect();
                if !was_moved {
                    drag.ignore_guides = guides_at_rest(map, &points, state.grid, &others);
                }
                drag.ignore_guides
                    .retain(|g| !left_guide(map, &points, total, *g));
                snap_body_ignoring(
                    map,
                    &points,
                    total,
                    state.grid,
                    &others,
                    &drag.ignore_guides,
                )
            } else {
                (total, Vec::new())
            };
            if chosen.len() > 1 && drag.mask.is_none() {
                translate_with_cutouts(editor, &chosen, delta - drag.together);
                drag.together = delta;
                state.snap_guides = guides;
                return;
            }
            let next = moved(&drag.warp, drag.mask(), Handle::All, Vec2::ZERO, delta);
            (next, guides)
        }
        Handle::Side(i) => {
            let catch = sides::Catch {
                grid: state.grid,
                others: &others,
                wall: wall.as_deref(),
            };
            let (delta, guides) = if alt {
                (total, Vec::new())
            } else {
                sides::straight(map, &drag.warp, i, total, snap.then_some(&catch))
            };
            let next = moved(&drag.warp, None, drag.handle, Vec2::ZERO, delta);
            (next, guides)
        }
        Handle::Warp(_) | Handle::Mask(_) => {
            let to = drag.at + total;
            let (to, guides) = if snap {
                snap_with_guides(map, to, state.grid, SNAP_RADIUS, &others, wall.as_deref())
            } else {
                (to, Vec::new())
            };
            let next = moved(&drag.warp, drag.mask(), drag.handle, to, to - drag.at);
            (next, guides)
        }
    };
    state.snap_guides = guides;
    put_with_cutouts(
        editor,
        &drag.surface,
        drag.mask.as_ref().map(|(i, _)| *i),
        next,
    );
}

fn translate_with_cutouts(editor: &mut Editor, chosen: &[String], delta: Vec2) {
    let before: Vec<(String, Vec<Vec2>)> = chosen
        .iter()
        .filter_map(|sid| {
            let s = editor.project.surface(sid)?;
            if s.locked {
                return None;
            }
            let old = lumap_session::scan::map_room::cutouts::visible_outline(s)?;
            Some((sid.clone(), old))
        })
        .collect();
    editor.translate_selected_surfaces(delta);
    for (sid, old) in before {
        lumap_session::scan::map_room::cutouts::sync_parent_cutouts(
            &mut editor.project,
            &sid,
            &old,
        );
    }
}

fn put_with_cutouts(
    editor: &mut Editor,
    surface: &str,
    mask_index: Option<usize>,
    next: (Option<WarpKind>, Option<Mask>),
) {
    let old_outline = mask_index
        .is_none()
        .then(|| {
            editor
                .project
                .surface(surface)
                .and_then(lumap_session::scan::map_room::cutouts::visible_outline)
        })
        .flatten();
    put(editor, surface, mask_index, next);
    if let Some(old) = old_outline {
        lumap_session::scan::map_room::cutouts::sync_parent_cutouts(
            &mut editor.project,
            surface,
            &old,
        );
    }
}

/// Whether two axis-aligned snap guides represent the same line on screen (within 0.5 px).
fn same_guide(map: &Mapping, a: SnapGuide, b: SnapGuide) -> bool {
    let w = f64::from(map.rect.width().max(1.0));
    let h = f64::from(map.rect.height().max(1.0));
    match (a, b) {
        (SnapGuide::Vertical(ax), SnapGuide::Vertical(bx)) => (ax - bx).abs() * w < 0.5,
        (SnapGuide::Horizontal(ay), SnapGuide::Horizontal(by)) => (ay - by).abs() * h < 0.5,
        _ => false,
    }
}

/// Whether `guide` already touches one of `points` at rest (within 0.5 px on screen).
fn rests_on(map: &Mapping, points: &[Vec2], guide: SnapGuide) -> bool {
    let w = f64::from(map.rect.width().max(1.0));
    let h = f64::from(map.rect.height().max(1.0));
    points.iter().any(|p| match guide {
        SnapGuide::Vertical(x) => (x - p.x).abs() * w < 0.5,
        SnapGuide::Horizontal(y) => (y - p.y).abs() * h < 0.5,
        SnapGuide::Point(_) => false,
    })
}

/// Whether every point shifted by `delta` has moved past [`SNAP_RADIUS`] from `guide`.
fn left_guide(map: &Mapping, points: &[Vec2], delta: Vec2, guide: SnapGuide) -> bool {
    let w = f64::from(map.rect.width().max(1.0));
    let h = f64::from(map.rect.height().max(1.0));
    let radius = f64::from(SNAP_RADIUS);
    points.iter().all(|p| match guide {
        SnapGuide::Vertical(x) => ((p.x + delta.x) - x).abs() * w > radius,
        SnapGuide::Horizontal(y) => ((p.y + delta.y) - y).abs() * h > radius,
        SnapGuide::Point(_) => true,
    })
}

/// Snap lines that `points` are already resting on when the drag begins.
fn guides_at_rest(map: &Mapping, points: &[Vec2], grid: u32, others: &[Vec2]) -> Vec<SnapGuide> {
    let mut rest = Vec::new();
    for p in points {
        let (_, guides) = snap_with_guides(map, *p, grid, SNAP_RADIUS, others, None);
        for guide in guides {
            if rests_on(map, std::slice::from_ref(p), guide)
                && !rest.iter().any(|&g| same_guide(map, g, guide))
            {
                rest.push(guide);
            }
        }
    }
    rest
}

/// The whole way `delta`, pulled to the line nearest to any of `points` across and down, with
/// the lines that hold it.
#[cfg(test)]
pub(super) fn snap_body(
    map: &Mapping,
    points: &[Vec2],
    delta: Vec2,
    grid: u32,
    others: &[Vec2],
) -> (Vec2, Vec<SnapGuide>) {
    snap_body_ignoring(map, points, delta, grid, others, &[])
}

/// Pulls `delta` to the line nearest to any of `points`, skipping any guide in `ignore`.
fn snap_body_ignoring(
    map: &Mapping,
    points: &[Vec2],
    delta: Vec2,
    grid: u32,
    others: &[Vec2],
    ignore: &[SnapGuide],
) -> (Vec2, Vec<SnapGuide>) {
    let mut best: [Option<(f64, SnapGuide)>; 2] = [None, None];
    for p in points {
        let at = *p + delta;
        let (_, guides) = snap_with_guides(map, at, grid, SNAP_RADIUS, others, None);
        for guide in guides {
            if ignore.iter().any(|&ig| same_guide(map, guide, ig)) {
                continue;
            }
            let (axis, by) = match guide {
                SnapGuide::Vertical(x) => (0, x - at.x),
                SnapGuide::Horizontal(y) => (1, y - at.y),
                SnapGuide::Point(_) => continue,
            };
            if best[axis].is_none_or(|(b, _)| by.abs() < b.abs()) {
                best[axis] = Some((by, guide));
            }
        }
    }
    let by = |axis: usize| best[axis].map_or(0.0, |(v, _)| v);
    (
        Vec2::new(delta.x + by(0), delta.y + by(1)),
        best.iter().flatten().map(|(_, g)| *g).collect(),
    )
}

/// Ends a drag of something: one undo step for all of it.
fn let_go(editor: &mut Editor, state: &mut HandleState) {
    state.dragging = false;
    state.drag = None;
    state.held = None;
    state.snap_guides.clear();
    state.last_nudge = None;
    editor.commit();
}

fn finish(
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
        let_go(editor, state);
    }
}

/// A press on a surface that is not chosen chooses it and moves it; one on empty canvas starts
/// the selection box.
fn start_unselected_or_marquee(
    editor: &mut Editor,
    state: &mut HandleState,
    map: &Mapping,
    surfaces: &[VisibleSurface],
    origin: Pos2,
    ctrl: bool,
) {
    let from = map.to_norm(origin);
    if !ctrl {
        let hit = surfaces
            .iter()
            .rev()
            .find(|(_, w, _, locked)| !locked && contains(w, from));
        if let Some((id, warp, _, _)) = hit {
            editor.select_surface(id, false);
            begin(state, Drag::new(id, warp, None, Handle::All, from));
            return;
        }
    }
    state.marquee_start = Some(origin);
    state.dragging = false;
}
