//! An experiment, not the finder: four-cornered shapes from the crossings of the straight edges
//! that `room_features::segments` already finds. It is here so that what such a finder would
//! give is measured on the same scans and drawn rooms, and nothing in the app uses it.

use super::shape::{inside, share};
use lumap_core::geom::{Homography, Vec2};
use lumap_vision::correspondence::Correspondence;
use lumap_vision::features::{order_quad, polygon_area};
use lumap_vision::find::{Suggestion, SuggestionKind};
use lumap_vision::homography::{self, RansacSettings};
use lumap_vision::room_features::segments::{self, Segment};
use lumap_vision::Gray;

/// The most lines crossed with each other, the longest.
const LINES: usize = 90;
/// The least part of a side that must show an edge, and of all four together.
const SIDE: f64 = 0.35;
const ALL: f64 = 0.6;

/// A shape in the camera's picture and how much of its sides show.
pub struct Shape {
    pub corners: [Vec2; 4],
    pub shown: f64,
    pub area: f64,
}

/// One straight line, and the parts of it that show, measured along it from `at`.
struct Line {
    at: Vec2,
    along: Vec2,
    parts: Vec<(f64, f64)>,
}

impl Line {
    fn cross(&self, o: &Self) -> Option<Vec2> {
        let den = self.along.cross(o.along);
        (den.abs() > 0.3).then(|| self.at + self.along * ((o.at - self.at).cross(o.along) / den))
    }

    /// The share of the line between two of its points that shows an edge.
    fn shown(&self, p: Vec2, q: Vec2) -> f64 {
        let (s, t) = ((p - self.at).dot(self.along), (q - self.at).dot(self.along));
        let (lo, hi) = (s.min(t), s.max(t));
        let mut end = lo;
        let mut sum = 0.0;
        for &(a, b) in &self.parts {
            let (a, b) = (a.max(end), b.min(hi));
            if b > a {
                sum += b - a;
                end = b;
            }
        }
        sum / (hi - lo).max(1e-9)
    }
}

/// The longest different lines of the photos, each with every piece that lies on it.
fn lines(photos: &[&Gray], across: f64) -> Vec<Line> {
    let mut pieces: Vec<Segment> = photos
        .iter()
        .flat_map(|g| segments::merge(segments::find(g, 0.02 * across).0, 0.045 * across))
        .collect();
    pieces.sort_by(|a, b| b.length().total_cmp(&a.length()));
    let mut out: Vec<Line> = Vec::new();
    for s in pieces.iter().filter(|s| s.length() > 0.03 * across) {
        let known = out.iter().any(|l| {
            l.along.cross(s.a - l.at).abs() < 1.5 && l.along.cross(s.b - l.at).abs() < 1.5
        });
        if known {
            continue;
        }
        let (at, along) = (s.a, s.along());
        let mut parts: Vec<(f64, f64)> = pieces
            .iter()
            .filter(|p| along.cross(p.a - at).abs() < 2.0 && along.cross(p.b - at).abs() < 2.0)
            .map(|p| {
                let (s, t) = ((p.a - at).dot(along), (p.b - at).dot(along));
                (s.min(t), s.max(t))
            })
            .collect();
        parts.sort_by(|a, b| a.0.total_cmp(&b.0));
        out.push(Line { at, along, parts });
        if out.len() == LINES {
            break;
        }
    }
    out
}

/// Every pair of lines that run roughly the same way.
fn alike(lines: &[Line]) -> Vec<(usize, usize)> {
    let mut out = Vec::new();
    for i in 0..lines.len() {
        for j in i + 1..lines.len() {
            if lines[i].along.cross(lines[j].along).abs() < 0.35 {
                out.push((i, j));
            }
        }
    }
    out
}

fn shapes(photos: &[&Gray], across: f64, least: f64) -> Vec<Shape> {
    let lines = lines(photos, across);
    let pairs = alike(&lines);
    let mut out = Vec::new();
    for (k, &(a, b)) in pairs.iter().enumerate() {
        for &(c, d) in &pairs[k + 1..] {
            if lines[a].along.cross(lines[c].along).abs() < 0.5 {
                continue;
            }
            let [la, lb, lc, ld] = [&lines[a], &lines[b], &lines[c], &lines[d]];
            let (Some(p), Some(q), Some(r), Some(s)) =
                (la.cross(lc), lc.cross(lb), lb.cross(ld), ld.cross(la))
            else {
                continue;
            };
            let sides = [
                la.shown(s, p),
                lc.shown(p, q),
                lb.shown(q, r),
                ld.shown(r, s),
            ];
            let least_shown = sides.iter().copied().fold(1.0, f64::min);
            let long = [s.distance(p), p.distance(q), q.distance(r), r.distance(s)];
            let shown = sides.iter().zip(&long).map(|(a, b)| a * b).sum::<f64>()
                / long.iter().sum::<f64>().max(1e-9);
            let area = polygon_area(&[p, q, r, s]);
            let narrow = area / long.iter().copied().fold(1.0, f64::max);
            if least_shown >= SIDE && shown >= ALL && area >= least && narrow >= 5.0 {
                out.push(Shape {
                    corners: order_quad([p, q, r, s]),
                    shown,
                    area,
                });
            }
        }
    }
    out
}

/// The plane of the readings inside `shape`, or where it has too few, of those around it: a door
/// too dark to read still lies in the plane of its frame.
fn plane(corr: &Correspondence, shape: &[Vec2; 4]) -> Option<Homography> {
    let centre = shape.iter().fold(Vec2::ZERO, |a, &c| a + c) * 0.25;
    [1.0, 1.3, 1.7]
        .iter()
        .find_map(|grow| plane_in(corr, &shape.map(|c| centre + (c - centre) * *grow)))
}

/// The plane of the readings inside `shape`, each trusted by how finely it was read.
fn plane_in(corr: &Correspondence, shape: &[Vec2; 4]) -> Option<Homography> {
    let (mut points, mut weights, mut limits) = (Vec::new(), Vec::new(), Vec::new());
    let xs = shape.iter().map(|p| p.x);
    let ys = shape.iter().map(|p| p.y);
    let (x0, x1) = (xs.clone().fold(f64::MAX, f64::min), xs.fold(0.0, f64::max));
    let (y0, y1) = (ys.clone().fold(f64::MAX, f64::min), ys.fold(0.0, f64::max));
    let step = (((x1 - x0) * (y1 - y0) / 2500.0).sqrt() as usize).max(1);
    for y in (y0.max(0.0) as u32..(y1 as u32 + 1).min(corr.cam_h)).step_by(step) {
        for x in (x0.max(0.0) as u32..(x1 as u32 + 1).min(corr.cam_w)).step_by(step) {
            let c = Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
            let Some(p) = corr.get(x, y).filter(|_| inside(c, shape)) else {
                continue;
            };
            let band = corr.band((y * corr.cam_w + x) as usize);
            points.push((c, p));
            weights.push(Correspondence::band_weight(band));
            limits.push(4.0f64.max(Correspondence::band_width(band) * 0.75));
        }
    }
    if points.len() < 60 {
        return None;
    }
    let settings = RansacSettings {
        threshold: 4.0,
        iterations: 300,
        seed: 7,
    };
    homography::ransac_weighted(&points, &weights, &limits, &settings).map(|(h, _)| h)
}

/// How wide the part of the camera's picture with readings is, and the least shape worth having:
/// a share of that part and not of the whole picture, of which it may be a corner.
pub fn lit(corr: &Correspondence) -> Option<(f64, f64)> {
    let columns = || {
        (0..corr.proj.len())
            .filter(|&i| corr.proj[i][0].is_finite())
            .map(|i| i % corr.cam_w as usize)
    };
    let across = (columns().max()? - columns().min()?) as f64;
    let picture = f64::from(corr.cam_w) * f64::from(corr.cam_h);
    Some((across, (0.002 * picture).min(0.004 * across * across)))
}

/// The shapes worth offering, the best first, in projector pixels: `most` of them. `bridged`
/// carries a corner where neither the shape nor what is around it was read.
pub fn offered(
    photos: &[&Gray],
    corr: &Correspondence,
    most: usize,
    bridged: &dyn Fn(Vec2) -> Option<Vec2>,
) -> Vec<Suggestion> {
    let Some((across, least)) = lit(corr) else {
        return Vec::new();
    };
    carry(shapes(photos, across, least), corr, most, bridged)
}

/// Ranks shapes of the camera's picture and carries them to the projector.
pub fn carry(
    mut found: Vec<Shape>,
    corr: &Correspondence,
    most: usize,
    bridged: &dyn Fn(Vec2) -> Option<Vec2>,
) -> Vec<Suggestion> {
    let size = Vec2::new(f64::from(corr.proj_w), f64::from(corr.proj_h));
    let whole = size.x * size.y;
    let worth = |s: &Shape| s.area.sqrt() * s.shown.powi(3);
    found.sort_by(|a, b| worth(b).total_cmp(&worth(a)));
    let mut kept: Vec<Shape> = Vec::new();
    let mut out = Vec::new();
    for s in found {
        if kept.iter().any(|k| share(&k.corners, &s.corners) > 0.75) {
            continue;
        }
        let map = plane(corr, &s.corners);
        let carried: Vec<Vec2> = s
            .corners
            .iter()
            .filter_map(|&c| map.as_ref().map_or_else(|| bridged(c), |m| m.map(c)))
            .map(|p| Vec2::new(p.x.clamp(0.0, size.x), p.y.clamp(0.0, size.y)))
            .collect();
        let area = polygon_area(&carried);
        if carried.len() < 4 || area < 0.004 * whole || area > 0.85 * whole {
            continue;
        }
        out.push(Suggestion {
            kind: SuggestionKind::Quad,
            points: carried,
            score: s.shown,
            label: "Four lines".into(),
        });
        kept.push(s);
        if out.len() == most {
            break;
        }
    }
    out
}
