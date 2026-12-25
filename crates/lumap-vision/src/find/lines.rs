//! Four-sided shapes from the crossings of straight edges.
//!
//! A real wall is grained, shaded and compressed, so its patches of one colour fray and its
//! edges join into one net. Its straight edges survive that: `room_features::segments` finds
//! them finer than a pixel. Here every two lines that run alike are joined by the lines that
//! cross both, and what shows an edge along all four sides is a shape.

use super::outline::{bounds, is_convex, middle, share};
use crate::features::polygon_area;
use crate::room_features::segments::{self, Segment};
use crate::Gray;
use lumap_core::geom::Vec2;

/// The most lines crossed with each other, the longest.
const LINES: usize = 140;
/// The most pieces of a photo's edges put together into lines, the longest.
const PIECES: usize = 2000;
/// The most shapes weighed. Lines are tried longest first, so what is left out is small.
const SHAPES: usize = 40_000;
/// Two lines whose directions' cross product is under this run alike.
const ALIKE: f64 = 0.35;
/// Two that cross make a corner when it is over this.
const ACROSS: f64 = 0.5;
/// The least part of a side that must show an edge, and of all four together.
const SIDE: f64 = 0.35;
const ALL: f64 = 0.6;
/// A shape thinner than this, in pixels of the photo, is a double edge.
const THIN: f64 = 5.0;
/// Two shapes that share more than this are one.
const ONE: f64 = 0.75;

/// A four-sided shape in the photo and what its sides show.
#[derive(Debug, Clone)]
pub(super) struct Shape {
    pub corners: [Vec2; 4],
    /// The share of its whole outline that shows an edge.
    pub shown: f64,
    /// The share its weakest side shows.
    pub least: f64,
    /// The share of its corners that both sides run right up to.
    pub closed: f64,
    pub area: f64,
}

impl Shape {
    /// A first order, before anything else is known: whose sides show from end to end.
    fn first(&self) -> f64 {
        self.shown.powi(12) * self.area.sqrt().sqrt().sqrt() * (0.4 + 0.6 * self.closed)
    }
}

/// One straight line, and the parts of it that show an edge, as places along it from `at`.
#[derive(Debug, Clone)]
pub(super) struct Line {
    at: Vec2,
    along: Vec2,
    /// In order, none touching the next.
    parts: Vec<(f64, f64)>,
}

impl Line {
    fn new(line: &Segment, pieces: &[Segment]) -> Self {
        let (at, along) = (line.a, line.along());
        let mut found: Vec<(f64, f64)> = pieces
            .iter()
            .filter(|p| along.cross(p.a - at).abs() < 2.0 && along.cross(p.b - at).abs() < 2.0)
            .map(|p| {
                let (s, t) = ((p.a - at).dot(along), (p.b - at).dot(along));
                (s.min(t), s.max(t))
            })
            .collect();
        found.sort_by(|a, b| a.0.total_cmp(&b.0));
        let mut parts: Vec<(f64, f64)> = Vec::new();
        for (from, to) in found {
            match parts.last_mut() {
                Some(last) if from <= last.1 => last.1 = last.1.max(to),
                _ => parts.push((from, to)),
            }
        }
        Self { at, along, parts }
    }

    fn cross(&self, o: &Self) -> Option<Vec2> {
        let den = self.along.cross(o.along);
        (den.abs() > 0.3).then(|| self.at + self.along * ((o.at - self.at).cross(o.along) / den))
    }

    fn place(&self, p: Vec2) -> f64 {
        (p - self.at).dot(self.along)
    }

    /// The share of the line between two places that shows an edge.
    fn shown(&self, s: f64, t: f64) -> f64 {
        let (lo, hi) = (s.min(t), s.max(t));
        let sum: f64 = self
            .parts
            .iter()
            .map(|&(a, b)| (b.min(hi) - a.max(lo)).max(0.0))
            .sum();
        sum / (hi - lo).max(1e-9)
    }

    /// Whether the edge runs right up to the corner at `corner` on a side that ends at `other`.
    fn reaches(&self, corner: f64, other: f64) -> bool {
        let piece = (0.08 * (other - corner).abs()).clamp(2.0, 12.0);
        self.shown(corner, corner + piece * (other - corner).signum()) >= 0.5
    }

    /// The most of a way right across `outline` that this line shows, 0 when it only cuts a
    /// corner off: a line across a shape says it is two things.
    pub(super) fn across(&self, outline: &[Vec2]) -> f64 {
        let n = outline.len();
        let (mut lo, mut hi) = (f64::MAX, f64::MIN);
        for i in 0..n {
            let (a, b) = (outline[i], outline[(i + 1) % n]);
            let (s, t) = (self.along.cross(a - self.at), self.along.cross(b - self.at));
            if (s >= 0.0) != (t >= 0.0) {
                let at = self.place(a.lerp(b, s / (s - t)));
                lo = lo.min(at);
                hi = hi.max(at);
            }
        }
        let size = polygon_area(outline).sqrt();
        if hi - lo < 0.5 * size {
            0.0
        } else {
            self.shown(lo, hi)
        }
    }
}

/// The longest different lines of the photos, each with every piece of edge that lies on it.
/// `across` is how wide the part of the photo with readings is.
pub(super) fn find(photos: &[&Gray], across: f64) -> Vec<Line> {
    let mut pieces: Vec<Segment> = Vec::new();
    for photo in photos {
        let mut found = segments::find(photo, 0.02 * across).0;
        found.truncate(PIECES);
        pieces.extend(segments::merge(found, 0.045 * across));
    }
    pieces.sort_by(|a, b| b.length().total_cmp(&a.length()));
    let mut out: Vec<Line> = Vec::new();
    for s in pieces.iter().filter(|s| s.length() > 0.03 * across) {
        let known = out.iter().any(|l| {
            l.along.cross(s.a - l.at).abs() < 1.5 && l.along.cross(s.b - l.at).abs() < 1.5
        });
        if !known {
            out.push(Line::new(s, &pieces));
        }
        if out.len() == LINES {
            break;
        }
    }
    out
}

/// A line that crosses two others: where, and what it shows between them.
struct Rung {
    line: usize,
    /// On the first of the two and on the second.
    ends: [Vec2; 2],
    shown: f64,
    reaches: [bool; 2],
}

/// The lines after `first` that join lines `first` and `second` by an edge.
fn rungs(lines: &[Line], first: usize, second: usize, out: &mut Vec<Rung>) {
    out.clear();
    let (a, b) = (&lines[first], &lines[second]);
    for (line, c) in lines.iter().enumerate().skip(first + 1) {
        if line == second || a.along.cross(c.along).abs() < ACROSS {
            continue;
        }
        let (Some(p), Some(q)) = (a.cross(c), b.cross(c)) else {
            continue;
        };
        if p.distance(q) < THIN {
            continue;
        }
        let (s, t) = (c.place(p), c.place(q));
        let shown = c.shown(s, t);
        if shown >= SIDE {
            out.push(Rung {
                line,
                ends: [p, q],
                shown,
                reaches: [c.reaches(s, t), c.reaches(t, s)],
            });
        }
    }
}

/// The shape between lines `a` and `b` and the rungs `r` and `u`, if its sides show.
fn between(a: &Line, b: &Line, r: &Rung, u: &Rung, least_area: f64) -> Option<Shape> {
    let corners = [r.ends[0], r.ends[1], u.ends[1], u.ends[0]];
    let (a0, a1) = (a.place(r.ends[0]), a.place(u.ends[0]));
    let (b0, b1) = (b.place(r.ends[1]), b.place(u.ends[1]));
    let sides = [r.shown, b.shown(b0, b1), u.shown, a.shown(a0, a1)];
    let least = sides.iter().copied().fold(1.0, f64::min);
    if least < SIDE {
        return None;
    }
    let long: [f64; 4] = std::array::from_fn(|i| corners[i].distance(corners[(i + 1) % 4]));
    let round: f64 = long.iter().sum();
    let shown = sides.iter().zip(&long).map(|(s, l)| s * l).sum::<f64>() / round.max(1e-9);
    if shown < ALL || !is_convex(&corners) {
        return None;
    }
    let area = polygon_area(&corners);
    if area < least_area || area < THIN * long.iter().copied().fold(1.0, f64::max) {
        return None;
    }
    let closed = [
        r.reaches[0] && a.reaches(a0, a1),
        r.reaches[1] && b.reaches(b0, b1),
        u.reaches[1] && b.reaches(b1, b0),
        u.reaches[0] && a.reaches(a1, a0),
    ];
    Some(Shape {
        corners,
        shown: shown.min(1.0),
        least,
        closed: closed.iter().filter(|c| **c).count() as f64 / 4.0,
        area,
    })
}

/// Every four-sided shape of at least `least_area` whose sides show in the lines.
fn all(lines: &[Line], least_area: f64) -> Vec<Shape> {
    let mut out = Vec::new();
    let mut rung: Vec<Rung> = Vec::new();
    for i in 0..lines.len() {
        for j in i + 1..lines.len() {
            if lines[i].along.cross(lines[j].along).abs() >= ALIKE {
                continue;
            }
            rungs(lines, i, j, &mut rung);
            for (k, r) in rung.iter().enumerate() {
                for u in &rung[k + 1..] {
                    if lines[r.line].along.cross(lines[u.line].along).abs() < ALIKE {
                        out.extend(between(&lines[i], &lines[j], r, u, least_area));
                    }
                }
            }
            if out.len() >= SHAPES {
                return out;
            }
        }
    }
    out
}

/// The best `most` shapes of the lines, each place once.
pub(super) fn shapes(lines: &[Line], least_area: f64, most: usize) -> Vec<Shape> {
    let mut found: Vec<(f64, Shape)> = all(lines, least_area)
        .into_iter()
        .map(|s| (s.first(), s))
        .collect();
    found.sort_by(|a, b| b.0.total_cmp(&a.0));
    let mut kept: Vec<(Vec2, f64, Shape)> = Vec::new();
    for (_, s) in found {
        if kept.len() == most {
            break;
        }
        let at = middle(&s.corners);
        // Sizes or middles this far apart cannot share enough, and that is quick to see.
        let one = kept.iter().any(|(centre, wide, k)| {
            k.area.min(s.area) > ONE * k.area.max(s.area)
                && centre.distance(at) < 0.4 * wide
                && share(&k.corners, &s.corners) > ONE
        });
        if !one {
            let (lo, hi) = bounds(&s.corners);
            kept.push((at, lo.distance(hi), s));
        }
    }
    kept.into_iter().map(|(_, _, s)| s).collect()
}
