//! The room's edges as clean lines: the outlines and the ledges the scan found, and what is left
//! of its raw edges once the rough parts are straightened or left out. One clean line on the
//! real edge says more than ten broken ones beside it.

use super::View;
use crate::image::{Gray, Rgba};
use crate::paint::light;
use crate::room_fields::{distance, RoomFields};
use lumap_core::geom::Vec2;

/// How wide an edge is drawn, in pixels of a picture 540 high.
const WIDTH: f64 = 1.7;
/// How near another line a line says nothing new, in the same pixels.
const SAME: f64 = 7.0;
/// The shortest line, and the smallest raw edge, worth lighting, in the same pixels.
const SHORTEST: f64 = 34.0;
/// How far a raw edge may stray from a straight line and still be one.
const STRAY: f64 = 3.2;
/// How far under a ledge its shadow falls, as a share of the picture's height.
const SHADOW: f64 = 0.13;
/// How much nearer one side of a real ledge stands than the other.
const STEP: f32 = 0.05;

/// The edges of a picture.
#[derive(Debug, Default)]
pub(super) struct Edges {
    /// How much of every pixel is edge, 0 to 255.
    pub cover: Vec<u8>,
    /// The straight ones that are no part of a found outline, longest first.
    pub lines: Vec<[Vec2; 2]>,
}

/// How far `p` is from the line `a` to `b`.
pub(super) fn off_line(p: Vec2, a: Vec2, b: Vec2) -> f64 {
    p.distance(foot(p, a, b))
}

/// The point of the line `a` to `b` nearest `p`.
pub(super) fn foot(p: Vec2, a: Vec2, b: Vec2) -> Vec2 {
    let along = b - a;
    let long = along.dot(along);
    if long <= 1e-9 {
        return a;
    }
    a.lerp(b, ((p - a).dot(along) / long).clamp(0.0, 1.0))
}

/// Whether most of `line` lies on lines that are already there.
fn known(line: [Vec2; 2], others: &[[Vec2; 2]], near: f64) -> bool {
    let on = (0..=6).filter(|k| {
        let p = line[0].lerp(line[1], f64::from(*k) / 6.0);
        others.iter().any(|o| off_line(p, o[0], o[1]) < near)
    });
    on.count() >= 5
}

/// How differently the two sides of `line` stand off the wall.
fn step_across(fields: &RoomFields, line: [Vec2; 2], reach: f64) -> f32 {
    let along = line[1] - line[0];
    let side = Vec2::new(-along.y, along.x) * (reach / along.length().max(1e-6));
    let mut most: Vec<f32> = (1..8)
        .map(|k| {
            let p = line[0].lerp(line[1], f64::from(k) / 8.0);
            let at = |p: Vec2| fields.relief.sample(p.x as f32, p.y as f32);
            (at(p + side) - at(p - side)).abs()
        })
        .collect();
    most.sort_by(f32::total_cmp);
    most[most.len() / 2]
}

/// The straight edges the scan names, longest first, without those that only repeat another
/// and without what looks like the shadow under a ledge.
fn rails(fields: &RoomFields, outlines: &[[Vec2; 2]], scale: f64) -> Vec<[Vec2; 2]> {
    let point = |p: [f32; 2]| Vec2::new(f64::from(p[0]), f64::from(p[1]));
    let mut all: Vec<([Vec2; 2], bool)> = fields
        .anchors
        .rails()
        .filter(|r| fields.light_allowed(r.at(0.5), true) > 0.5)
        .map(|r| [point(r.a), point(r.b)])
        .filter(|[a, b]| a.distance(*b) >= SHORTEST * scale)
        .map(|line| (line, step_across(fields, line, 9.0 * scale) > STEP))
        .collect();
    // What stands off the wall first: a line of paint or shadow gives way to it.
    all.sort_by(|(a, real_a), (b, real_b)| {
        let long = b[0].distance(b[1]).total_cmp(&a[0].distance(a[1]));
        real_b.cmp(real_a).then(long)
    });
    let mut out: Vec<[Vec2; 2]> = Vec::new();
    let mut ledges: Vec<[Vec2; 2]> = Vec::new();
    for (line, real) in all {
        let shadow = !real && known(line, &ledges, SHADOW * f64::from(fields.height));
        if shadow || known(line, outlines, SAME * scale) || known(line, &out, SAME * scale) {
            continue;
        }
        if real {
            ledges.push(line);
        }
        out.push(line);
    }
    out
}

/// One piece of raw edge: its pixels, all touching.
struct Piece {
    pixels: Vec<usize>,
}

impl Piece {
    fn at(i: usize, w: usize) -> Vec2 {
        Vec2::new((i % w) as f64 + 0.5, (i / w) as f64 + 0.5)
    }

    /// The straight line through it, and how far its pixels stray from it on average.
    fn line(&self, w: usize) -> ([Vec2; 2], f64) {
        let n = self.pixels.len().max(1) as f64;
        let points = || self.pixels.iter().map(|i| Self::at(*i, w));
        let middle = points().fold(Vec2::ZERO, |a, p| a + p) * (1.0 / n);
        let (mut xx, mut xy, mut yy) = (0.0, 0.0, 0.0);
        for p in points() {
            let d = p - middle;
            xx += d.x * d.x;
            xy += d.x * d.y;
            yy += d.y * d.y;
        }
        let turn = 0.5 * (2.0 * xy).atan2(xx - yy);
        let along = Vec2::new(turn.cos(), turn.sin());
        let (mut from, mut to, mut stray) = (0.0f64, 0.0f64, 0.0);
        for p in points() {
            let d = p - middle;
            let k = d.dot(along);
            from = from.min(k);
            to = to.max(k);
            stray += (d - along * k).length().powi(2);
        }
        let ends = [middle + along * from, middle + along * to];
        (ends, (stray / n).sqrt())
    }
}

/// The pieces of `mask`, each at least `least` pixels.
fn pieces(mask: &mut [bool], (w, h): (usize, usize), least: usize) -> Vec<Piece> {
    let mut out = Vec::new();
    let mut open = Vec::new();
    for first in 0..mask.len() {
        if !std::mem::take(&mut mask[first]) {
            continue;
        }
        let mut pixels = vec![first];
        open.push(first);
        while let Some(i) = open.pop() {
            let (x, y) = (i % w, i / w);
            for ny in y.saturating_sub(1)..=(y + 1).min(h - 1) {
                for nx in x.saturating_sub(1)..=(x + 1).min(w - 1) {
                    let n = ny * w + nx;
                    if std::mem::take(&mut mask[n]) {
                        pixels.push(n);
                        open.push(n);
                    }
                }
            }
        }
        if pixels.len() >= least {
            out.push(Piece { pixels });
        }
    }
    out
}

fn draw(onto: &mut Rgba, line: [Vec2; 2], width: f64) {
    light::segment(onto, line[0], line[1], width + 1.0, true, |d, _| {
        light::tint([1.0; 3], light::disc(d, width / 2.0), 1.0)
    });
}

/// The edges of `view`.
pub(super) fn edges(view: &View) -> Edges {
    let fields = &view.fields;
    let (w, h) = (fields.width as usize, fields.height as usize);
    if w < 8 || h < 8 || fields.edge_dt.data.len() != w * h {
        return Edges {
            cover: vec![0; w * h],
            lines: Vec::new(),
        };
    }
    let scale = f64::from(fields.height) / 540.0;
    let width = (WIDTH * scale).max(1.2);
    let outlines: Vec<[Vec2; 2]> = view
        .found
        .iter()
        .filter(|f| f.outline.len() >= 3 && f.outline.iter().all(|p| p.is_finite()))
        .flat_map(|f| {
            let n = f.outline.len();
            (0..n).map(move |i| [f.outline[i], f.outline[(i + 1) % n]])
        })
        .collect();
    let mut lines = rails(fields, &outlines, scale);
    let mut sheet = Rgba::new(fields.width, fields.height);
    for line in outlines.iter().chain(&lines) {
        draw(&mut sheet, *line, width);
    }
    // What is left of the raw edges away from those lines.
    let drawn = Gray::from_fn(fields.width, fields.height, |x, y| sheet.get(x, y)[3]);
    let near = distance(&drawn);
    let mut mask: Vec<bool> = (0..w * h)
        .map(|i| {
            let clear = near
                .dt
                .data
                .get(i)
                .is_none_or(|d| *d > (SAME * scale) as f32);
            let clean = fields.clutter_keep.data.get(i).is_none_or(|k| *k > 0.98);
            fields.edge_dt.data[i] < 0.75 && clear && clean
        })
        .collect();
    for piece in pieces(&mut mask, (w, h), (SHORTEST * scale) as usize) {
        let (line, stray) = piece.line(w);
        let long = line[0].distance(line[1]);
        if long < SHORTEST * scale {
            continue;
        }
        if stray < STRAY * scale {
            draw(&mut sheet, line, width);
            lines.push(line);
        } else if (piece.pixels.len() as f64) < 4.2 * long {
            // A round or cornered thing with a clean rim keeps its own shape.
            for i in piece.pixels {
                sheet.data[i * 4 + 3] = 235;
            }
        }
    }
    lines.sort_by(|a, b| b[0].distance(b[1]).total_cmp(&a[0].distance(a[1])));
    Edges {
        cover: sheet.data.chunks_exact(4).map(|p| p[3]).collect(),
        lines,
    }
}
