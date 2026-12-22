//! The four sides of a surface as things to take hold of.
//!
//! A side is the line between two corners: side `i` runs from corner `i` to the next one, so 0
//! is the top, 1 the right, 2 the bottom and 3 the left. On a corner pin a moved side takes its
//! two corners along. On a curved surface it takes the whole row of control points along that
//! edge and the row of tangents behind it, as moving each of its anchors by hand would: the
//! edge keeps its curve and the bend beside it keeps its shape.

use super::{snap_to_wall, Handle, Mapping, SnapGuide, SNAP_RADIUS};
use crate::editor::handles_draw::snap_lines;
use eframe::egui::{self, Color32, CursorIcon, Pos2, Rect, Response, Stroke, Vec2 as EVec2};
use lumap_core::geom::Vec2;
use lumap_core::warp::WarpKind;

/// What each side is called.
const NAMES: [&str; 4] = ["Top side", "Right side", "Bottom side", "Left side"];
/// Places along a side that are looked at for its handle.
const STEPS: usize = 64;
/// The least room (screen points) between a side's handle and any corner or control point, so
/// that neither is grabbed for the other.
const ROOM: f32 = 24.0;
/// The least room between the handles of two sides that face each other.
const APART: f32 = 14.0;
/// Half the length of the bar drawn for a side's handle.
const HALF_BAR: f32 = 7.0;
/// How large a handle is to a screen reader, and to who aims for it.
const HIT_SIDE: f32 = 20.0;

/// What a moving side can catch on.
pub struct Catch<'a> {
    /// Grid divisions, 0 for no grid.
    pub grid: u32,
    /// The points of the other surfaces.
    pub others: &'a [Vec2],
    /// The projector's scan, for the real edges it found.
    pub wall: Option<&'a crate::editor::scan::ScanData>,
}

/// What side `i` is called.
pub fn name(i: usize) -> &'static str {
    NAMES[i % 4]
}

/// The point at share `t` (0 to 1) of side `i`, going round the surface.
pub fn along(warp: &WarpKind, i: usize, t: f64) -> Vec2 {
    match warp {
        WarpKind::Quad(q) => q.corners[i % 4].lerp(q.corners[(i + 1) % 4], t),
        WarpKind::Bezier(b) => match i % 4 {
            0 => b.evaluate(t, 0.0),
            1 => b.evaluate(1.0, t),
            2 => b.evaluate(1.0 - t, 1.0),
            _ => b.evaluate(0.0, 1.0 - t),
        },
    }
}

/// Side `i` as a line of points: two for a straight one, enough for the curve otherwise.
pub fn line(warp: &WarpKind, i: usize) -> Vec<Vec2> {
    let pieces = match warp {
        WarpKind::Quad(_) => 1,
        WarpKind::Bezier(b) => 24 * b.cols.max(b.rows).max(1),
    };
    (0..=pieces)
        .map(|k| along(warp, i, f64::from(k) / f64::from(pieces)))
        .collect()
}

/// The surface with side `i` moved by `delta`, and nothing else.
pub fn shifted(warp: &WarpKind, i: usize, delta: Vec2) -> WarpKind {
    let mut out = warp.clone();
    match &mut out {
        WarpKind::Quad(q) => {
            for k in [i % 4, (i + 1) % 4] {
                q.corners[k] = q.corners[k] + delta;
            }
        }
        WarpKind::Bezier(b) => {
            let (w, h) = (b.width(), b.height());
            for row in 0..h {
                for col in 0..w {
                    let on_side = match i % 4 {
                        0 => row <= 1,
                        1 => col + 2 >= w,
                        2 => row + 2 >= h,
                        _ => col <= 1,
                    };
                    if let Some(p) = b.point(col, row).filter(|_| on_side) {
                        b.set_point(col, row, p + delta);
                    }
                }
            }
        }
    }
    out
}

/// The size of the picture on the screen, in points.
fn size(map: &Mapping) -> (f64, f64) {
    (
        f64::from(map.rect.width().max(1.0)),
        f64::from(map.rect.height().max(1.0)),
    )
}

/// The direction straight out of side `i` as it looks on the screen, one point long. `None`
/// when its two ends lie on each other.
pub fn outward(map: &Mapping, warp: &WarpKind, i: usize) -> Option<Vec2> {
    let (w, h) = size(map);
    let run = along(warp, i, 1.0) - along(warp, i, 0.0);
    let run = Vec2::new(run.x * w, run.y * h);
    let len = run.length();
    (len > 1e-6).then(|| Vec2::new(run.y / len, -run.x / len))
}

/// Keeps the catch that is nearest, among those within reach.
fn nearer(best: &mut Option<(f64, SnapGuide)>, by: f64, guide: SnapGuide) {
    let near = by.abs() <= f64::from(SNAP_RADIUS);
    if near && best.is_none_or(|(b, _)| by.abs() < b.abs()) {
        *best = Some((by, guide));
    }
}

/// How far side `i` of `warp` (as it was when the drag began) moves when the pointer has moved
/// by `total`: straight out or in, and onto a line or a real edge near by when there is
/// something to `catch` on. Says what holds it.
pub fn straight(
    map: &Mapping,
    warp: &WarpKind,
    i: usize,
    total: Vec2,
    catch: Option<&Catch<'_>>,
) -> (Vec2, Vec<SnapGuide>) {
    let Some(out) = outward(map, warp, i) else {
        return (total, Vec::new());
    };
    let (w, h) = size(map);
    let far = Vec2::new(total.x * w, total.y * h).dot(out);
    let moved_by = |points: f64| Vec2::new(out.x * points / w, out.y * points / h);
    let Some(catch) = catch else {
        return (moved_by(far), Vec::new());
    };
    let delta = moved_by(far);
    let (start, end) = (along(warp, i, 0.0), along(warp, i, 1.0));
    let mut best: Option<(f64, SnapGuide)> = None;
    if let Some(scan) = catch.wall {
        for p in [start, along(warp, i, 0.5), end] {
            let at = p + delta;
            let Some(edge) = snap_to_wall(map, scan, at) else {
                continue;
            };
            let gap = Vec2::new((edge.x - at.x) * w, (edge.y - at.y) * h);
            let by = gap.dot(out);
            // An edge that runs across the side is no place for the side to stop at.
            if gap.length() < 0.5 || by.abs() >= 0.8 * gap.length() {
                nearer(&mut best, by, SnapGuide::Point(edge));
            }
        }
    }
    if best.is_none() {
        let (xs, ys) = snap_lines(catch.grid, catch.others);
        for p in [start, end] {
            let at = p + delta;
            if out.x.abs() >= 0.5 {
                for x in &xs {
                    nearer(&mut best, (x - at.x) * w / out.x, SnapGuide::Vertical(*x));
                }
            }
            if out.y.abs() >= 0.5 {
                for y in &ys {
                    nearer(&mut best, (y - at.y) * h / out.y, SnapGuide::Horizontal(*y));
                }
            }
        }
    }
    match best {
        Some((by, guide)) => (moved_by(far + by), vec![guide]),
        None => (delta, Vec::new()),
    }
}

/// Where the handle of side `i` goes: the middle of what can be seen of the side in `view`, or
/// the nearest place to it with room on both sides. `None` when there is no room.
fn place(map: &Mapping, warp: &WarpKind, i: usize, view: Rect, points: &[Pos2]) -> Option<Vec2> {
    let at = |k: usize| along(warp, i, k as f64 / STEPS as f64);
    let seen: Vec<usize> = (0..=STEPS)
        .filter(|k| view.contains(map.to_screen(at(*k))))
        .collect();
    let (first, last) = (*seen.first()?, *seen.last()?);
    let middle = usize::midpoint(first, last);
    (0..=(last - first) / 4)
        .flat_map(|d| [middle + d, middle - d])
        .find(|k| {
            let p = map.to_screen(at(*k));
            view.contains(p) && points.iter().all(|c| c.distance(p) >= ROOM)
        })
        .map(at)
}

/// The sides that have room for a handle on the screen, each with its place.
pub fn handles(map: &Mapping, warp: &WarpKind, view: Rect) -> Vec<(Handle, Vec2)> {
    let points: Vec<Pos2> = warp
        .points()
        .into_iter()
        .map(|p| map.to_screen(p))
        .collect();
    // A side on the very edge of the picture still counts as seen.
    let view = view.expand(1.0);
    let mut places: [Option<Vec2>; 4] = std::array::from_fn(|i| place(map, warp, i, view, &points));
    for (one, other) in [(0, 2), (1, 3)] {
        if let (Some(a), Some(b)) = (places[one], places[other]) {
            if map.to_screen(a).distance(map.to_screen(b)) < APART {
                places[one] = None;
                places[other] = None;
            }
        }
    }
    places
        .into_iter()
        .enumerate()
        .filter_map(|(i, p)| p.map(|p| (Handle::Side(i), p)))
        .collect()
}

/// Every side and its middle: where the Tab key goes after the corners, small surfaces too.
pub fn stops(warp: &WarpKind) -> Vec<(Handle, Vec2)> {
    (0..4)
        .map(|i| (Handle::Side(i), along(warp, i, 0.5)))
        .collect()
}

/// The place on side `i` nearest to `pos` on the screen.
pub fn nearest(map: &Mapping, warp: &WarpKind, i: usize, pos: Pos2) -> Vec2 {
    let (w, h) = size(map);
    let on_screen = |p: Vec2| Vec2::new(p.x * w, p.y * h);
    let to = on_screen(map.to_norm(pos));
    line(warp, i)
        .windows(2)
        .map(|piece| {
            let (a, b) = (on_screen(piece[0]), on_screen(piece[1]));
            let run = b - a;
            let len = run.dot(run);
            let t = if len > 0.0 {
                ((to - a).dot(run) / len).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let p = piece[0].lerp(piece[1], t);
            (p, on_screen(p).distance(to))
        })
        .min_by(|a, b| a.1.total_cmp(&b.1))
        .map_or_else(|| along(warp, i, 0.5), |(p, _)| p)
}

/// The pointer over side `i`: arrows the way the side will go.
pub fn cursor(map: &Mapping, warp: &WarpKind, i: usize) -> CursorIcon {
    let Some(out) = outward(map, warp, i) else {
        return CursorIcon::Move;
    };
    if out.x.abs() > 0.92 {
        CursorIcon::ResizeHorizontal
    } else if out.y.abs() > 0.92 {
        CursorIcon::ResizeVertical
    } else if out.x * out.y > 0.0 {
        CursorIcon::ResizeNwSe
    } else {
        CursorIcon::ResizeNeSw
    }
}

/// Draws each side's handle: a short bar that lies along the side.
pub fn draw(
    painter: &egui::Painter,
    map: &Mapping,
    warp: &WarpKind,
    list: &[(Handle, Vec2)],
    active: Option<Handle>,
) {
    for (handle, p) in list {
        let Handle::Side(i) = *handle else {
            continue;
        };
        let out = outward(map, warp, i).unwrap_or(Vec2::new(0.0, -1.0));
        let run = EVec2::new(-out.y as f32, out.x as f32);
        let at = map.to_screen(*p);
        let bar = |more: f32| [at - run * (HALF_BAR + more), at + run * (HALF_BAR + more)];
        let fill = if active == Some(*handle) {
            crate::theme::SIGNAL
        } else {
            Color32::WHITE
        };
        painter.line_segment(bar(1.5), Stroke::new(8.0, Color32::from_black_alpha(180)));
        painter.line_segment(bar(0.0), Stroke::new(5.0, fill));
    }
}

/// Names side `i` of `surface` for a screen reader and says whether the keys move it. It only
/// names the place: the canvas itself takes the clicks and the drags.
pub fn tell(ui: &egui::Ui, canvas: &Response, surface: &str, i: usize, at: Pos2, chosen: bool) {
    let rect = Rect::from_center_size(at, EVec2::splat(HIT_SIDE));
    let place = ui.interact(rect, canvas.id.with(("side", i)), egui::Sense::hover());
    place.widget_info(|| {
        egui::WidgetInfo::selected(
            egui::Role::Button,
            true,
            chosen,
            format!("{} of {surface}", name(i)),
        )
    });
}
