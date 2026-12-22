//! What locks on after the pulse: the found surfaces, or in a room with none its longest edges,
//! and the wall itself. Their brackets, outlines and grids lie exactly on what the scan found.

use super::{Found, View};
use crate::image::Gray;
use lumap_core::geom::{Homography, Vec2};

/// The most things that lock on, over every projector.
pub(super) const MOST: usize = 8;
/// The most edges of a projector's picture that do, where no surface was found.
const EDGES: usize = 6;
/// About how wide a cell of the grid on a face is, in pixels.
const CELL: f64 = 40.0;
/// The arms of a bracket: this share of the outline, and their least and most in pixels.
const ARM_SHARE: f64 = 0.045;
const ARM: (f64, f64) = (7.0, 30.0);
/// How far a bracket at the end of an edge stands off it, in pixels.
const END: f64 = 7.0;
/// The shortest edge worth a lock, as a share of the picture's shorter side.
const EDGE_LEAST: f32 = 0.12;

/// One pixel of a locked face.
#[derive(Debug, Clone, Copy)]
pub(super) struct FacePx {
    /// Which pixel of the picture.
    pub i: u32,
    /// Where on the face, 0 to 255 across and down.
    pub u: u8,
    pub v: u8,
    /// How much of a grid line covers it.
    pub line: u8,
}

/// Something that locks on.
#[derive(Debug, Clone, Default)]
pub(super) struct Lock {
    /// When, in seconds into the reveal.
    pub at: f32,
    /// Its outline, or its edge.
    pub line: Vec<Vec2>,
    /// Whether the outline closes on its first point.
    pub closed: bool,
    /// Its brackets where they come to rest.
    pub brackets: Vec<Vec<Vec2>>,
    /// Its middle.
    pub middle: Vec2,
    /// Its face, for a surface.
    pub face: Vec<FacePx>,
    /// Its name as a picture, and the pixel that picture's top left goes on.
    pub label: Option<(Gray, (i64, i64))>,
}

/// The middle of some points.
fn middle(points: &[Vec2]) -> Vec2 {
    let sum = points.iter().fold(Vec2::ZERO, |a, p| a + *p);
    sum * (1.0 / points.len().max(1) as f64)
}

/// Twice the area inside an outline, made positive.
fn area(points: &[Vec2]) -> f64 {
    let next = points.iter().cycle().skip(1);
    points
        .iter()
        .zip(next)
        .map(|(a, b)| a.x * b.y - b.x * a.y)
        .sum::<f64>()
        .abs()
}

/// How long a line of points is.
pub(super) fn length(line: &[Vec2], closed: bool) -> f64 {
    sides(line, closed).map(|(a, b)| a.distance(b)).sum()
}

fn sides(line: &[Vec2], closed: bool) -> impl Iterator<Item = (Vec2, Vec2)> + '_ {
    let n = line.len();
    let count = if closed { n } else { n.saturating_sub(1) };
    (0..count).map(move |i| (line[i], line[(i + 1) % n]))
}

/// The part of a line from `from` to `to` pixels along it; a closed one goes round.
pub(super) fn part(line: &[Vec2], closed: bool, from: f64, to: f64) -> Vec<Vec2> {
    let total = length(line, closed);
    if total <= 1e-6 || to <= from || !from.is_finite() || !to.is_finite() {
        return Vec::new();
    }
    let (from, to) = if closed {
        let start = from.rem_euclid(total);
        (start, start + (to - from).min(total))
    } else {
        (from.max(0.0), to.min(total))
    };
    let mut out = Vec::new();
    let mut at = 0.0;
    let laps = if closed { 2 } else { 1 };
    for (a, b) in (0..laps).flat_map(|_| sides(line, closed)) {
        let side = a.distance(b);
        let (start, end) = (at, at + side);
        at = end;
        if side <= 1e-9 || end <= from || start >= to {
            continue;
        }
        if out.is_empty() {
            out.push(a.lerp(b, ((from - start) / side).max(0.0)));
        }
        out.push(a.lerp(b, ((to - start) / side).min(1.0)));
    }
    out
}

/// Which corners of an outline get a bracket: all of a few, or four round a rounder thing.
fn corners(n: usize) -> Vec<usize> {
    if n <= 6 {
        (0..n).collect()
    } else {
        (0..4).map(|k| k * n / 4).collect()
    }
}

fn brackets(line: &[Vec2]) -> Vec<Vec<Vec2>> {
    let arm = (length(line, true) * ARM_SHARE).clamp(ARM.0, ARM.1);
    corners(line.len())
        .into_iter()
        .map(|i| {
            let at: f64 = sides(line, true).take(i).map(|(a, b)| a.distance(b)).sum();
            part(line, true, at - arm, at + arm)
        })
        .collect()
}

/// The two brackets that hold an edge by its ends.
fn holders([a, b]: [Vec2; 2]) -> Vec<Vec<Vec2>> {
    let along = (b - a) * (1.0 / a.distance(b).max(1e-6));
    let out = Vec2::new(-along.y, along.x) * END;
    [(a, along), (b, along * -1.0)]
        .into_iter()
        .map(|(p, inward)| {
            let foot = inward * (END * 0.8);
            vec![p + out + foot, p + out, p - out, p - out + foot]
        })
        .collect()
}

/// Whether `p` is inside an outline.
fn holds(outline: &[Vec2], p: Vec2) -> bool {
    sides(outline, true).fold(false, |inside, (a, b)| {
        let crosses =
            (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x;
        inside != crosses
    })
}

/// The four points a face's grid hangs between: its own corners, or the box round a face of
/// another shape.
fn frame_of(outline: &[Vec2]) -> [Vec2; 4] {
    if let [a, b, c, d] = *outline {
        return [a, b, c, d];
    }
    let (mut lo, mut hi) = (Vec2::new(f64::MAX, f64::MAX), Vec2::new(f64::MIN, f64::MIN));
    for p in outline {
        lo = Vec2::new(lo.x.min(p.x), lo.y.min(p.y));
        hi = Vec2::new(hi.x.max(p.x), hi.y.max(p.y));
    }
    [lo, Vec2::new(hi.x, lo.y), hi, Vec2::new(lo.x, hi.y)]
}

/// How much of a grid line covers a place whose grid coordinate is `g` and grows by `step` a
/// pixel.
fn on_line(g: f64, step: f64) -> f64 {
    let off = (g - g.round()).abs() / step.max(1e-9);
    (1.15 - off).clamp(0.0, 1.0)
}

/// The pixels of the face inside `outline` that nothing smaller has taken; takes them.
fn face(outline: &[Vec2], size: (u32, u32), taken: &mut [bool]) -> Vec<FacePx> {
    let hang = frame_of(outline);
    let Ok(plane) = Homography::unit_square_to(hang) else {
        return Vec::new();
    };
    let side = |a: usize, b: usize| hang[a].distance(hang[b]);
    let cells = |px: f64| (px / CELL).round().clamp(2.0, 24.0);
    let across = cells(f64::midpoint(side(0, 1), side(3, 2)));
    let down = cells(f64::midpoint(side(0, 3), side(1, 2)));
    let (mut lo, mut hi) = (hang[0], hang[0]);
    for p in outline.iter().chain(&hang) {
        lo = Vec2::new(lo.x.min(p.x), lo.y.min(p.y));
        hi = Vec2::new(hi.x.max(p.x), hi.y.max(p.y));
    }
    let span = |a: f64, b: f64, n: u32| {
        let from = a.floor().clamp(0.0, f64::from(n)) as u32;
        from..b.ceil().clamp(0.0, f64::from(n)) as u32
    };
    let mut out = Vec::new();
    for y in span(lo.y, hi.y, size.1) {
        for x in span(lo.x, hi.x, size.0) {
            let i = (y * size.0 + x) as usize;
            let p = Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
            if taken[i] || !holds(outline, p) {
                continue;
            }
            let at = |dx: f64, dy: f64| plane.unmap(p + Vec2::new(dx, dy));
            let (Some(q), Some(r), Some(d)) = (at(0.0, 0.0), at(1.0, 0.0), at(0.0, 1.0)) else {
                continue;
            };
            let grid = |k: f64, get: fn(Vec2) -> f64| {
                let step = (get(r) - get(q)).hypot(get(d) - get(q));
                on_line(get(q) * k, step * k)
            };
            let line = grid(across, |p| p.x).max(grid(down, |p| p.y));
            taken[i] = true;
            let byte = |v: f64| (v.clamp(0.0, 1.0) * 255.0) as u8;
            out.push(FacePx {
                i: i as u32,
                u: byte(q.x),
                v: byte(q.y),
                line: byte(line),
            });
        }
    }
    out
}

/// Where a name goes: over the top left of its surface, or just inside when there is no room.
fn label_at(outline: &[Vec2], label: &Gray, (w, h): (u32, u32)) -> (i64, i64) {
    let [lo, _, hi, _] = {
        let mut points = outline.to_vec();
        // Five points and more: always the box.
        points.extend_from_slice(outline);
        frame_of(&points)
    };
    let (lw, lh) = (f64::from(label.width), f64::from(label.height));
    let margin = f64::from(h) * 0.05;
    let over = lo.y - lh - 5.0;
    let y = if over > margin { over } else { lo.y + 7.0 };
    let most = (f64::from(w) - margin - lw).max(margin);
    let x = (lo.x + if over > margin { 0.0 } else { 7.0 }).clamp(margin, most);
    (x.round() as i64, y.min(hi.y.max(margin)).round() as i64)
}

/// The surfaces of `view` that can lock on, smaller ones taking their pixels first.
pub(super) fn surfaces(view: &View) -> Vec<Lock> {
    let fields = &view.fields;
    let size = (fields.width, fields.height);
    let lit = |f: &&Found| {
        let m = middle(&f.outline);
        f.outline.len() >= 3
            && f.outline.iter().all(|p| p.is_finite())
            && fields.light_allowed([m.x as f32, m.y as f32], true) > 0.5
            && fields.reach.fade.sample(m.x as f32, m.y as f32) > 0.5
    };
    view.found
        .iter()
        .filter(lit)
        .take(MOST)
        .map(|f| Lock {
            line: f.outline.clone(),
            closed: true,
            brackets: brackets(&f.outline),
            middle: middle(&f.outline),
            label: f
                .label
                .clone()
                .filter(|l| l.width > 0 && l.is_consistent())
                .map(|l| {
                    let at = label_at(&f.outline, &l, size);
                    (l, at)
                }),
            ..Lock::default()
        })
        .collect()
}

/// Gives the chosen locks of a picture of `size` their faces: a smaller thing on a bigger one
/// keeps its own.
pub(super) fn give_faces(locks: &mut [Lock], size: (u32, u32)) {
    let mut taken = vec![false; size.0 as usize * size.1 as usize];
    let mut order: Vec<usize> = (0..locks.len()).filter(|i| locks[*i].closed).collect();
    order.sort_by(|a, b| area(&locks[*a].line).total_cmp(&area(&locks[*b].line)));
    for i in order {
        locks[i].face = face(&locks[i].line, size, &mut taken);
    }
}

/// The longest edges of a room with nothing found in it.
pub(super) fn edges(view: &View) -> Vec<Lock> {
    let fields = &view.fields;
    let anchors = &fields.anchors;
    let least = EDGE_LEAST * fields.width.min(fields.height) as f32;
    let mut rails: Vec<_> = anchors
        .rails()
        .filter(|r| r.length() >= least && fields.light_allowed(r.at(0.5), true) > 0.5)
        .collect();
    rails.sort_by(|a, b| b.length().total_cmp(&a.length()));
    rails
        .into_iter()
        .take(EDGES)
        .map(|r| {
            let ends = [r.a, r.b].map(|p| Vec2::new(f64::from(p[0]), f64::from(p[1])));
            Lock {
                line: ends.to_vec(),
                brackets: holders(ends),
                middle: ends[0].lerp(ends[1], 0.5),
                ..Lock::default()
            }
        })
        .collect()
}

/// The whole wall as one face, for a room where no surface was found: a grid over everything
/// the light reaches, with no outline and no brackets, as the scan found none.
pub(super) fn wall(view: &View) -> Lock {
    let (w, h) = (view.fields.width, view.fields.height);
    let (fw, fh) = (f64::from(w), f64::from(h));
    let outline = [(0.0, 0.0), (fw, 0.0), (fw, fh), (0.0, fh)].map(|(x, y)| Vec2::new(x, y));
    let mut taken = vec![false; w as usize * h as usize];
    Lock {
        middle: Vec2::new(fw / 2.0, fh / 2.0),
        face: face(&outline, (w, h), &mut taken),
        ..Lock::default()
    }
}
