//! What locks on behind the pulse: the found surfaces, or in a room with none its longest edges.
//! Their brackets, outlines and depths lie exactly on what the scan found, and light runs from
//! one to the next.

use super::space::{DEEP, STEPS};
use super::trace::{foot, off_line};
use super::{Found, Part, View, Words};
use crate::image::Gray;
use lumap_core::geom::{Homography, Vec2};

/// The most things that lock on, over every projector.
pub(super) const MOST: usize = 8;
/// The most edges of a projector's picture that do, where no surface was found.
const EDGES: usize = 5;
/// The most names on the wall: the largest surfaces that have one.
const NAMES: usize = 3;
/// How high a name and the count are, as a share of the picture's height.
const NAME: f32 = 0.044;
const COUNT: f32 = 0.052;
/// A face at most this deep, in pixels of a picture 540 high, is a strip: light runs along it.
const STRIP: f64 = 17.0;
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
    /// How deep inside the face it lies (along it, for a strip), in [`DEEP`] steps a pixel.
    pub deep: u16,
}

/// A name or a count as a picture, and the pixel its top left goes on.
pub(super) type Label = (Gray, (i64, i64));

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
    pub label: Option<Label>,
    /// Too narrow to have a depth.
    pub strip: bool,
    /// The deepest place of its face, as [`FacePx::deep`].
    pub deepest: u16,
    /// It stands off the wall, so its depth comes toward you.
    pub raised: bool,
    /// Where the light from the one before arrives, along its line.
    pub entry: f64,
    /// The way that light comes, and when it sets off.
    pub path: Vec<Vec2>,
    pub sets_off: f32,
    /// What the surface is called.
    name: Option<String>,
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

/// The pixels of the face inside `outline` that nothing smaller has taken; takes them.
fn face(outline: &[Vec2], size: (u32, u32), strip: bool, taken: &mut [bool]) -> Vec<FacePx> {
    let hang = frame_of(outline);
    let Ok(plane) = Homography::unit_square_to(hang) else {
        return Vec::new();
    };
    let side = |a: usize, b: usize| hang[a].distance(hang[b]);
    let wide = side(0, 1) >= side(0, 3);
    let most = (STEPS - 1) as f64;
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
            let Some(q) = plane.unmap(p) else {
                continue;
            };
            let deep = if strip {
                (if wide { q.x } else { q.y }) * most
            } else {
                let inset = sides(outline, true).map(|(a, b)| off_line(p, a, b));
                inset.fold(f64::MAX, f64::min) * f64::from(DEEP)
            };
            taken[i] = true;
            let byte = |v: f64| (v.clamp(0.0, 1.0) * 255.0) as u8;
            out.push(FacePx {
                i: i as u32,
                u: byte(q.x),
                v: byte(q.y),
                deep: deep.clamp(0.0, most) as u16,
            });
        }
    }
    out
}

/// The surfaces of `view` that can lock on, smaller ones taking their pixels first.
pub(super) fn surfaces(view: &View) -> Vec<Lock> {
    let fields = &view.fields;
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
            name: f.name.clone().filter(|n| !n.trim().is_empty()),
            ..Lock::default()
        })
        .collect()
}

/// Gives the chosen locks of a picture of `size` their faces: a smaller thing on a bigger one
/// keeps its own. `taken` is told which pixels they have.
pub(super) fn give_faces(locks: &mut [Lock], size: (u32, u32), taken: &mut [bool]) {
    let mut order: Vec<usize> = (0..locks.len()).filter(|i| locks[*i].closed).collect();
    order.sort_by(|a, b| area(&locks[*a].line).total_cmp(&area(&locks[*b].line)));
    let least = 2.0 * STRIP * f64::from(size.1) / 540.0;
    for i in order {
        let lock = &mut locks[i];
        // Twice the area over the way round is about how wide a long thing is.
        lock.strip = area(&lock.line) / length(&lock.line, true).max(1.0) < least;
        lock.face = face(&lock.line, size, lock.strip, taken);
        lock.deepest = lock.face.iter().map(|p| p.deep).max().unwrap_or(0);
    }
}

/// The longest edges of a room with nothing found in it.
pub(super) fn edges(part: &Part, view: &View) -> Vec<Lock> {
    let least = f64::from(EDGE_LEAST) * f64::from(part.size.0.min(part.size.1));
    part.lines
        .iter()
        .filter(|[a, b]| {
            let m = a.lerp(*b, 0.5);
            a.distance(*b) >= least
                && view.fields.light_allowed([m.x as f32, m.y as f32], true) > 0.5
        })
        .take(EDGES)
        .map(|ends| Lock {
            line: ends.to_vec(),
            brackets: holders(*ends),
            middle: ends[0].lerp(ends[1], 0.5),
            ..Lock::default()
        })
        .collect()
}

/// The point of a line nearest `p`, and how far along the line that is.
fn nearest_on(line: &[Vec2], closed: bool, p: Vec2) -> (Vec2, f64) {
    let mut best = (line.first().copied().unwrap_or(p), 0.0);
    let mut far = f64::MAX;
    let mut along = 0.0;
    for (a, b) in sides(line, closed) {
        let q = foot(p, a, b);
        if q.distance(p) < far {
            far = q.distance(p);
            best = (q, along + a.distance(q));
        }
        along += a.distance(b);
    }
    best
}

/// Lays the way the light takes to each lock, in the order they lock: along the edge of the
/// one before and over the wall, level and upright, to the nearest place on the next.
pub(super) fn join(locks: &mut [Lock], start: Option<Vec2>) {
    let mut before: Option<(Vec<Vec2>, bool, f64)> = None;
    for lock in locks {
        let mut path = Vec::new();
        let from = match &before {
            Some((line, closed, entry)) => {
                let (closed, entry) = (*closed, *entry);
                let (leaves, exit) = nearest_on(line, closed, lock.middle);
                let total = length(line, closed);
                let ahead = (exit - entry).rem_euclid(total.max(1e-6));
                path = if !closed {
                    part(line, false, entry.min(exit), entry.max(exit))
                } else if ahead <= total / 2.0 {
                    part(line, true, entry, entry + ahead)
                } else {
                    part(line, true, exit, exit + total - ahead)
                };
                if path.first().is_some_and(|p| p.distance(leaves) < 0.5) {
                    path.reverse();
                }
                Some(leaves)
            }
            None => start,
        };
        if let Some(from) = from {
            let (arrives, entry) = nearest_on(&lock.line, lock.closed, from);
            let turn = Vec2::new(arrives.x, from.y);
            path.push(from);
            if from.distance(turn) > 6.0 && turn.distance(arrives) > 6.0 {
                path.push(turn);
            }
            path.push(arrives);
            lock.entry = entry;
        }
        path.dedup_by(|a, b| a.distance(*b) < 0.5);
        lock.path = path;
        before = Some((lock.line.clone(), lock.closed, lock.entry));
    }
}

/// Whether two boxes (left, top, right, bottom) are within `gap` of each other.
fn meet(a: [i64; 4], b: [i64; 4], gap: i64) -> bool {
    a[0] < b[2] + gap && b[0] < a[2] + gap && a[1] < b[3] + gap && b[1] < a[3] + gap
}

fn box_at(text: &Gray, (x, y): (i64, i64)) -> [i64; 4] {
    [x, y, x + i64::from(text.width), y + i64::from(text.height)]
}

/// Whether every corner and the middle of a box is well inside the light.
fn is_lit(part: &Part, [l, t, r, b]: [i64; 4]) -> bool {
    let (w, h) = (i64::from(part.size.0), i64::from(part.size.1));
    let spots = [
        (l, t),
        (r, t),
        (l, b),
        (r, b),
        (l.midpoint(r), t.midpoint(b)),
    ];
    spots.iter().all(|(x, y)| {
        (0..w).contains(x) && (0..h).contains(y) && part.keep[(y * w + x) as usize] > 200
    })
}

/// Puts names on the largest locks that have one, over their top left where there is room, and
/// never on one another.
pub(super) fn name(part: &mut Part, words: Words, boxes: &mut Vec<[i64; 4]>) {
    let mut order: Vec<usize> = (0..part.locks.len()).collect();
    order.sort_by(|a, b| area(&part.locks[*b].line).total_cmp(&area(&part.locks[*a].line)));
    let mut named = 0;
    for i in order {
        let Some(text) = part.locks[i].name.clone().filter(|_| named < NAMES) else {
            continue;
        };
        let text = words(&text, part.size.1 as f32 * NAME);
        if text.width == 0 || !text.is_consistent() {
            continue;
        }
        let points = &part.locks[i].line;
        let least = |get: fn(&Vec2) -> f64| points.iter().map(get).fold(f64::MAX, f64::min);
        let most = |get: fn(&Vec2) -> f64| points.iter().map(get).fold(f64::MIN, f64::max);
        let (left, top, bottom) = (least(|p| p.x), least(|p| p.y), most(|p| p.y));
        let high = i64::from(text.height);
        let x = left.round() as i64;
        let spots = [
            (x, top.round() as i64 - high - 6),
            (x, bottom.round() as i64 + 6),
            (x + 9, top.round() as i64 + 8),
        ];
        let free = spots.into_iter().find(|at| {
            let own = box_at(&text, *at);
            is_lit(part, own) && !boxes.iter().any(|b| meet(own, *b, 6))
        });
        if let Some(at) = free {
            boxes.push(box_at(&text, at));
            part.locks[i].label = Some((text, at));
            named += 1;
        }
    }
}

/// The count that goes up as things lock on, one picture for each step, on the emptiest place
/// along the bottom or the top of the light.
pub(super) fn count(
    part: &Part,
    words: Words,
    found: bool,
    total: usize,
    boxes: &[[i64; 4]],
) -> Vec<Label> {
    let locks = part.locks.len();
    if locks == 0 {
        return Vec::new();
    }
    let what = |n: usize| match (found, n) {
        (true, 1) => "1 surface found".to_string(),
        (true, n) => format!("{n} surfaces found"),
        (false, 1) => "1 edge found".to_string(),
        (false, n) => format!("{n} edges found"),
    };
    let size = part.size.1 as f32 * COUNT;
    let texts: Vec<Gray> = (1..=locks)
        .map(|k| words(&what((k * total.max(locks)).div_ceil(locks)), size))
        .collect();
    let Some(last) = texts.last().filter(|t| t.width > 0) else {
        return Vec::new();
    };
    let (w, h) = (i64::from(part.size.0), i64::from(part.size.1));
    let (tw, th) = (i64::from(last.width) + 8, i64::from(last.height));
    let margin = h / 14;
    let rows = [h - margin - th, margin, h - 2 * margin - th, 2 * margin];
    let columns = [margin, (w - tw) / 2, w - margin - tw];
    let spots = rows.iter().flat_map(|y| columns.map(|x| (x, *y)));
    let busy = |at: (i64, i64)| -> usize {
        let [l, t, r, b] = box_at(last, at);
        let pixels = (t - 5..b + 5).flat_map(|y| (l - 5..r + 5).map(move |x| (x, y)));
        pixels
            .filter(|(x, y)| (0..w).contains(x) && (0..h).contains(y))
            .filter(|(x, y)| part.busy[(y * w + x) as usize])
            .count()
    };
    let best = spots
        .filter(|at| {
            let own = box_at(last, *at);
            is_lit(part, own) && !boxes.iter().any(|b| meet(own, *b, 8))
        })
        .min_by_key(|at| busy(*at));
    best.map_or_else(Vec::new, |at| texts.into_iter().map(|t| (t, at)).collect())
}
