//! Dragging a point, a side or a whole surface, and the selection box on empty canvas.
//!
//! A drag remembers how everything was when it began, and every frame moves the whole distance
//! the pointer has gone since then. So what is held follows the hand however slowly it goes, it
//! never jumps to the pointer when it is grabbed a little beside its middle, and it leaves a
//! line it was caught on after the same small distance as it caught on it. A line a whole surface
//! already lay on does not hold it: it can be moved a little off it, and catches there again only
//! once it has been away.

use super::{
    contains, handles, lens, moved, pick, put, sides, snap_with_guides, surface_intersects_rect,
    ActiveSurface, Handle, HandleState, Mapping, SnapGuide, VisibleSurface, GRAB_RADIUS,
    SNAP_RADIUS,
};
use crate::editor::handles_draw::snap_lines;
use crate::editor::{Editor, Selection};
use eframe::egui::{self, Pos2, Rect, Response};
use lumap_core::geom::Vec2;
use lumap_core::mask::Mask;
use lumap_core::warp::WarpKind;

/// How near a line (screen points) a surface is when it lies on it: closer than the eye can tell.
const LIES_ON: f64 = 0.5;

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
    /// Across and down: a whole surface has been clear of the lines it lay on (see [`snap_body`]).
    left: [bool; 2],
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
            left: [false; 2],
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
        // A locked surface has nothing to hold: the press is for what lies under it.
        let active = active.filter(|s| !s.3);
        if let Some(origin) = origin {
            let held = active.and_then(|s| grabbed(editor, map, surfaces, s, grips, origin, shift));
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
            || surfaces.iter().any(|(s, w, _, locked)| {
                !locked && (s == id || chosen.contains(s)) && contains(w, from)
            });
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
                snap_body(map, &points, total, state.grid, &others, &mut drag.left)
            } else {
                (total, Vec::new())
            };
            if chosen.len() > 1 && drag.mask.is_none() {
                editor.translate_selected_surfaces(delta - drag.together);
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
    let mask_index = drag.mask.as_ref().map(|(i, _)| *i);
    put(editor, &drag.surface, mask_index, next);
}

/// The whole way `delta`, pulled to the line nearest to any of `points` (as they were when the
/// drag began) across and down, with the lines that hold it. The lines they lay on then do not
/// pull until `left` says that they have been clear of them, which this keeps up to date.
pub(super) fn snap_body(
    map: &Mapping,
    points: &[Vec2],
    delta: Vec2,
    grid: u32,
    others: &[Vec2],
    left: &mut [bool; 2],
) -> (Vec2, Vec<SnapGuide>) {
    let (w, h) = sides::size(map);
    let (mut xs, mut ys) = snap_lines(grid, others);
    let across: Vec<f64> = points.iter().map(|p| p.x * w).collect();
    let down: Vec<f64> = points.iter().map(|p| p.y * h).collect();
    let_lines_go(&mut xs, &across, delta.x * w, w, &mut left[0]);
    let_lines_go(&mut ys, &down, delta.y * h, h, &mut left[1]);
    let mut best: [Option<(f64, SnapGuide)>; 2] = [None, None];
    for p in points {
        let at = *p + delta;
        for x in &xs {
            sides::nearer(&mut best[0], (x - at.x) * w, SnapGuide::Vertical(*x));
        }
        for y in &ys {
            sides::nearer(&mut best[1], (y - at.y) * h, SnapGuide::Horizontal(*y));
        }
    }
    let by = |axis: usize| best[axis].map_or(0.0, |(v, _)| v);
    (
        Vec2::new(delta.x + by(0) / w, delta.y + by(1) / h),
        best.iter().flatten().map(|(_, g)| *g).collect(),
    )
}

/// Takes the lines a surface lay on out of `lines` until no point of it is in reach of them any
/// more, which sets `left` for the rest of the drag. `was` is where its points were and `by` how
/// far they have gone, in screen points along the one axis, on which the picture is `size` long.
fn let_lines_go(lines: &mut Vec<f64>, was: &[f64], by: f64, size: f64, left: &mut bool) {
    if *left {
        return;
    }
    let near = |line: f64, gone: f64, reach: f64| {
        was.iter().any(|p| (line * size - p - gone).abs() <= reach)
    };
    let lay_on = |line: f64| near(line, 0.0, LIES_ON);
    *left = !lines
        .iter()
        .any(|l| lay_on(*l) && near(*l, by, f64::from(SNAP_RADIUS)));
    if !*left {
        lines.retain(|l| !lay_on(*l));
    }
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
                .filter(|(_, w, _, locked)| !locked && surface_intersects_rect(map, w, marquee))
                .map(|(s, ..)| s.clone())
                .collect();
            editor.set_selected_surfaces(hits, shift);
        }
    } else if state.dragging {
        let_go(editor, state);
    }
}

/// A press on a surface that is not chosen chooses it and moves it; one on empty canvas starts
/// the selection box. It goes through a locked surface to what is under it. With nothing there,
/// a chosen locked surface stays chosen and says that it is locked.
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
        let mut under = surfaces.iter().rev();
        if let Some((id, warp, ..)) = under.find(|(_, w, _, locked)| !locked && contains(w, from)) {
            editor.select_surface(id, false);
            begin(state, Drag::new(id, warp, None, Handle::All, from));
            return;
        }
        if let Selection::Surface { id, .. } = editor.selection.clone() {
            let on_it = |(s, w, ..): &VisibleSurface| *s == id && contains(w, from);
            if surfaces.iter().any(on_it) && editor.refuse_locked(&id) {
                return;
            }
        }
    }
    state.marquee_start = Some(origin);
    state.dragging = false;
}
