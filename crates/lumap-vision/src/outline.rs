//! Outlines of any shape, measured against a photo.
//!
//! Two jobs share one way of looking: walk round an outline and, at each point, look along
//! the outward normal.
//!
//! [`snap_outline`] moves a rough outline onto the object's real edge. It can be told which
//! way the brightness steps there, because the nearest strong edge is often the wrong one: on
//! a test rig a white bowl's outline latched onto the food above its rim and the cloth beside
//! it until only edges that go from bright to dark, leaving the object, were accepted.
//!
//! [`line_offsets`] is the closed loop for curves. The outline is projected as a thin line,
//! photographed, and the photo without the line taken away from it; what is left is the line
//! alone, and where it sits along each normal says how far the projection is from the edge
//! it was meant for, all the way round.

use crate::correspondence::Correspondence;
use crate::features::prepared::{sample, Prepared};
use crate::features::shapes::edge_offset_step;
use crate::image::{Gray, Rgba};
use crate::reading_error;
use lumap_core::geom::Vec2;
use std::collections::HashMap;

pub use crate::features::shapes::Step;

/// Spacing of the points an outline is measured at, in pixels.
pub const SPACING: f64 = 4.0;
/// The furthest an edge is looked for, either way along a normal, in pixels.
pub const FARTHEST: f64 = 12.0;

/// An outline moved onto the edges of a photo.
#[derive(Debug, Clone, PartialEq)]
pub struct Snapped {
    /// The outline, a point every [`SPACING`] pixels, each moved along its normal.
    pub points: Vec<Vec2>,
    /// How many of the points found an edge of their own (the rest follow their neighbours).
    pub found: usize,
    /// The median distance moved by the points that found one.
    pub moved: f64,
}

/// The outline with a point every `spacing` pixels along its sides, corners kept.
pub fn densify(outline: &[Vec2], spacing: f64) -> Vec<Vec2> {
    let n = outline.len();
    let mut out = Vec::new();
    for i in 0..n {
        let (a, b) = (outline[i], outline[(i + 1) % n]);
        let len = a.distance(b);
        if !len.is_finite() {
            continue;
        }
        let parts = (len / spacing.max(0.5)).ceil().max(1.0) as usize;
        for k in 0..parts {
            out.push(a.lerp(b, k as f64 / parts as f64));
        }
    }
    out
}

/// Twice the signed area: its sign says which way round the outline goes.
fn turning(outline: &[Vec2]) -> f64 {
    let n = outline.len();
    (0..n).map(|i| outline[i].cross(outline[(i + 1) % n])).sum()
}

/// The unit normals of a closed outline, pointing out of it. A zero vector where the outline
/// stands still.
pub fn outward_normals(outline: &[Vec2]) -> Vec<Vec2> {
    let n = outline.len();
    let side = if turning(outline) < 0.0 { -1.0 } else { 1.0 };
    (0..n)
        .map(|i| {
            let t = outline[(i + 1) % n] - outline[(i + n - 1) % n];
            let len = t.x.hypot(t.y);
            if len > 1e-9 && len.is_finite() {
                Vec2::new(t.y, -t.x) * (side / len)
            } else {
                Vec2::new(0.0, 0.0)
            }
        })
        .collect()
}

/// Fills the gaps of a ring of offsets from the nearest found neighbours, each way round, and
/// takes the median of every five so one stray reading does not dent the outline. All zero
/// when nothing was found.
fn fill_ring(found: &[Option<f64>]) -> Vec<f64> {
    let n = found.len();
    if n == 0 || found.iter().all(Option::is_none) {
        return vec![0.0; n];
    }
    let filled: Vec<f64> = (0..n)
        .map(|i| {
            if let Some(v) = found[i] {
                return v;
            }
            let near =
                |dir: usize| (1..n).find_map(|k| found[(i + k * dir) % n].map(|v| (k as f64, v)));
            // `n - 1` steps forward is one step back.
            match (near(1), near(n - 1)) {
                (Some((da, a)), Some((db, b))) => (a * db + b * da) / (da + db),
                (Some((_, v)), None) | (None, Some((_, v))) => v,
                (None, None) => 0.0,
            }
        })
        .collect();
    (0..n)
        .map(|i| {
            let mut around = [0.0; 5];
            for (k, v) in around.iter_mut().enumerate() {
                *v = filled[(i + n + k - 2) % n];
            }
            around.sort_by(f64::total_cmp);
            around[2]
        })
        .collect()
}

/// The median of some numbers; zero for none.
fn median(mut values: Vec<f64>) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    values.sort_by(f64::total_cmp);
    values[values.len() / 2]
}

/// Moves a closed `outline` (photo pixels) onto the edge of the object it goes round: at a
/// point every [`SPACING`] pixels, the strongest edge within `reach` pixels along the normal
/// whose brightness steps the way `step` says, going outward. Points with no such edge follow
/// their neighbours.
pub fn snap_outline(photo: &Rgba, outline: &[Vec2], reach: f64, step: Step) -> Snapped {
    let points = densify(outline, SPACING);
    if points.len() < 3 {
        return Snapped {
            points,
            found: 0,
            moved: 0.0,
        };
    }
    let prep = Prepared::grey(photo);
    let normals = outward_normals(&points);
    let reach = reach.clamp(1.0, FARTHEST);
    let offsets: Vec<Option<f64>> = points
        .iter()
        .zip(&normals)
        .map(|(p, n)| edge_offset_step(&prep, *p, *n, reach, step))
        .collect();
    let found = offsets.iter().flatten().count();
    let moved = median(offsets.iter().flatten().map(|o| o.abs()).collect());
    let ring = fill_ring(&offsets);
    let points = points
        .iter()
        .zip(&normals)
        .zip(&ring)
        .map(|((p, n), o)| *p + *n * *o)
        .collect();
    Snapped {
        points,
        found,
        moved,
    }
}

/// The picture of a projected line alone: `lit` (the line on the wall) less `plain` (the same
/// wall without it), never below zero. Empty when the two are not the same size.
pub fn line_alone(lit: &Rgba, plain: &Rgba) -> Gray {
    if lit.width != plain.width || lit.height != plain.height {
        return Gray::default();
    }
    let (a, b) = (Gray::from_rgba(lit), Gray::from_rgba(plain));
    let mut out = Gray::new(lit.width, lit.height);
    for (o, (x, y)) in out.data.iter_mut().zip(a.data.iter().zip(&b.data)) {
        *o = x.saturating_sub(*y);
    }
    out
}

/// How far a projected line is from the outline it was meant for.
#[derive(Debug, Clone, PartialEq)]
pub struct Offsets {
    /// Where the outline was measured: a point every [`SPACING`] pixels.
    pub points: Vec<Vec2>,
    /// At each point, the line's distance along the outward normal (negative: inside the
    /// outline). `None` where the line was not seen.
    pub offsets: Vec<Option<f64>>,
    /// The median distance, without its sign, where the line was seen.
    pub median: f64,
    /// The largest.
    pub worst: f64,
    /// The share of the points that saw the line, 0 to 1.
    pub seen: f64,
}

/// Measures a projected line against the `outline` it should lie on (both in the pixels of
/// `line`, a picture from [`line_alone`]): at each point, the centre of the line's light within
/// `reach` pixels along the normal. The line counts as seen where its light is at least
/// `least` grey levels.
pub fn line_offsets(line: &Gray, outline: &[Vec2], reach: f64, least: f64) -> Offsets {
    let points = densify(outline, SPACING);
    let normals = outward_normals(&points);
    let (w, h) = (line.width as usize, line.height as usize);
    let light: Vec<f32> = line.data.iter().map(|v| f32::from(*v)).collect();
    let reach = reach.clamp(1.0, 2.0 * FARTHEST);
    let steps = (reach * 2.0).round() as i64;
    let offsets: Vec<Option<f64>> = points
        .iter()
        .zip(&normals)
        .map(|(p, n)| {
            if w == 0 || h == 0 || (n.x == 0.0 && n.y == 0.0) {
                return None;
            }
            let (mut sum, mut moment, mut peak) = (0.0, 0.0, 0.0f64);
            for k in -steps..=steps {
                let o = k as f64 * 0.5;
                let v = sample(&light, w, h, *p + *n * o);
                peak = peak.max(v);
                sum += v;
                moment += v * o;
            }
            (peak >= least && sum > 0.0).then(|| moment / sum)
        })
        .collect();
    let sizes: Vec<f64> = offsets.iter().flatten().map(|o| o.abs()).collect();
    let seen = if points.is_empty() {
        0.0
    } else {
        sizes.len() as f64 / points.len() as f64
    };
    let worst = sizes.iter().copied().fold(0.0, f64::max);
    Offsets {
        points,
        median: median(sizes),
        worst,
        seen,
        offsets,
    }
}

/// A camera pixel this bright has no room left to show a line on it.
pub const BLOWN: u8 = 250;

impl Offsets {
    /// The same measurement without the points where the object is over-exposed in `plain`
    /// (the wall without the line): where the camera already reads white just inside the
    /// outline, a line blooms and its reading does not move when the line does, so there is
    /// no number worth giving. Returns it with the share of the outline left out, 0 to 1.
    #[must_use]
    pub fn without_blown(mut self, plain: &Rgba) -> (Self, f64) {
        let grey = Gray::from_rgba(plain);
        let normals = outward_normals(&self.points);
        let mut blown = 0usize;
        for ((p, n), offset) in self.points.iter().zip(&normals).zip(&mut self.offsets) {
            let inside = *p - *n * 3.0;
            let lit = inside.is_finite()
                && inside.x >= 0.0
                && inside.y >= 0.0
                && grey.sample(inside.x, inside.y) >= f64::from(BLOWN);
            if lit {
                *offset = None;
                blown += 1;
            }
        }
        let sizes: Vec<f64> = self.offsets.iter().flatten().map(|o| o.abs()).collect();
        self.seen = sizes.len() as f64 / self.points.len().max(1) as f64;
        self.worst = sizes.iter().copied().fold(0.0, f64::max);
        self.median = median(sizes);
        let share = blown as f64 / self.points.len().max(1) as f64;
        (self, share)
    }
}

/// The share of a projector outline that lies within `near` pixels of the edge of the
/// projector's picture, 0 to 1. That part is the picture's own frame, not the object's edge:
/// the lit area stops there whatever is on the wall, and it snaps like an edge.
pub fn on_frame(outline: &[Vec2], size: (u32, u32), near: f64) -> f64 {
    let points = densify(outline, SPACING);
    if points.is_empty() {
        return 0.0;
    }
    let (w, h) = (f64::from(size.0), f64::from(size.1));
    let at_frame = |p: &&Vec2| p.x <= near || p.y <= near || p.x >= w - near || p.y >= h - near;
    points.iter().filter(at_frame).count() as f64 / points.len() as f64
}

/// The outline moved to where the line should have been: each point back along its normal by
/// what [`line_offsets`] measured there (gaps follow their neighbours). One round of this took
/// a 4 pixel miss to under half a pixel on a test rig.
pub fn nudged(measured: &Offsets) -> Vec<Vec2> {
    let normals = outward_normals(&measured.points);
    let ring = fill_ring(&measured.offsets);
    measured
        .points
        .iter()
        .zip(&normals)
        .zip(&ring)
        .map(|((p, n), o)| *p - *n * *o)
        .collect()
}

/// A projector picture of `size` with the closed `outline` (projector pixels) drawn `width`
/// pixels wide at `line` on a `ground` of plain grey: what the closed loop shows the wall.
/// The grey keeps a phone's exposure where it is when the line goes away.
pub fn draw_line(size: (u32, u32), outline: &[Vec2], width: f64, ground: u8, line: u8) -> Gray {
    draw_lines(size, &[outline], width, ground, line)
}

/// [`draw_line`] for several outlines at once.
pub fn draw_lines(
    size: (u32, u32),
    outlines: &[&[Vec2]],
    width: f64,
    ground: u8,
    line: u8,
) -> Gray {
    let mut out = Gray::from_fn(size.0, size.1, |_, _| ground);
    for outline in outlines {
        draw_one(&mut out, size, outline, width, line);
    }
    out
}

/// How near, in projector pixels, two outlines may come and still be checked together: their
/// lines must not read as one in the camera's picture.
pub const APART: f64 = 16.0;

/// The outlines split into sets whose members come no nearer each other than `near` (projector
/// pixels): outlines that share an edge, or run close beside each other, go in different sets,
/// so each set's lines can be drawn and told apart in one photo. Indices into `outlines`, in
/// order; as few sets as a first-fit finds.
pub fn apart(outlines: &[Vec<Vec2>], near: f64) -> Vec<Vec<usize>> {
    let dense: Vec<Vec<Vec2>> = outlines
        .iter()
        .map(|o| densify(o, (near / 2.0).max(1.0)))
        .collect();
    let close = |a: usize, b: usize| {
        dense[a]
            .iter()
            .any(|p| dense[b].iter().any(|q| p.distance(*q) < near))
    };
    let mut sets: Vec<Vec<usize>> = Vec::new();
    for i in 0..outlines.len() {
        match sets
            .iter_mut()
            .find(|set| set.iter().all(|&j| !close(i, j)))
        {
            Some(set) => set.push(i),
            None => sets.push(vec![i]),
        }
    }
    sets
}

/// Draws one closed outline into `out`.
fn draw_one(out: &mut Gray, size: (u32, u32), outline: &[Vec2], width: f64, line: u8) {
    let half = width.max(1.0) / 2.0;
    let n = outline.len();
    for i in 0..n {
        let (a, b) = (outline[i], outline[(i + 1) % n]);
        if !a.is_finite() || !b.is_finite() {
            continue;
        }
        let clamp = |v: f64, most: u32| v.clamp(0.0, f64::from(most)) as u32;
        let (x0, x1) = (
            clamp(a.x.min(b.x) - half - 1.0, size.0),
            clamp(a.x.max(b.x) + half + 2.0, size.0),
        );
        let (y0, y1) = (
            clamp(a.y.min(b.y) - half - 1.0, size.1),
            clamp(a.y.max(b.y) + half + 2.0, size.1),
        );
        let ab = b - a;
        let len2 = ab.x * ab.x + ab.y * ab.y;
        for y in y0..y1 {
            for x in x0..x1 {
                let p = Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
                let t = if len2 > 0.0 {
                    (((p - a).x * ab.x + (p - a).y * ab.y) / len2).clamp(0.0, 1.0)
                } else {
                    0.0
                };
                if p.distance(a + ab * t) <= half {
                    out.set(x, y, line);
                }
            }
        }
    }
}

/// What the room scan says near camera position `at`: the projector position seen there, and
/// how it changes for a camera pixel across and down (a plane fitted to the readings within
/// `radius` camera pixels). The readings are band centres a few pixels coarse; the fit over a
/// neighbourhood is far finer than any one of them. `None` with too few readings.
pub fn local_map(corr: &Correspondence, at: Vec2, radius: f64) -> Option<(Vec2, [[f64; 2]; 2])> {
    local_map_inner(corr, at, radius, true, None)
}

/// Like [`local_map`], weighing each axis by the reading's own error in `errors`
/// ([`reading_error::trust_at`]). Passing `None` matches [`local_map`] bit-for-bit.
pub fn local_map_with_errors(
    corr: &Correspondence,
    at: Vec2,
    radius: f64,
    errors: Option<&Rgba>,
) -> Option<(Vec2, [[f64; 2]; 2])> {
    local_map_inner(corr, at, radius, true, errors)
}

pub(crate) fn local_map_precleaned_with_errors(
    corr: &Correspondence,
    at: Vec2,
    radius: f64,
    errors: Option<&Rgba>,
) -> Option<(Vec2, [[f64; 2]; 2])> {
    local_map_inner(corr, at, radius, false, errors)
}

fn solve_plane_axis(mut m: [[f64; 3]; 3], mut b: [f64; 3], sum_w: f64) -> Option<[f64; 3]> {
    if sum_w <= 0.0 {
        return None;
    }
    for i in 0..3 {
        for val in &mut m[i] {
            *val /= sum_w;
        }
        b[i] /= sum_w;
    }
    let det3 = |mat: &[[f64; 3]; 3]| {
        mat[0][0] * (mat[1][1] * mat[2][2] - mat[1][2] * mat[2][1])
            - mat[0][1] * (mat[1][0] * mat[2][2] - mat[1][2] * mat[2][0])
            + mat[0][2] * (mat[1][0] * mat[2][1] - mat[1][1] * mat[2][0])
    };
    let det = det3(&m);
    if det.abs() < 1e-6 {
        return None;
    }
    let mut out = [0.0; 3];
    for (k, o) in out.iter_mut().enumerate() {
        let mut mk = m;
        for (i, row) in mk.iter_mut().enumerate() {
            row[k] = b[i];
        }
        *o = det3(&mk) / det;
    }
    Some(out)
}

fn local_map_inner(
    corr: &Correspondence,
    at: Vec2,
    radius: f64,
    clean_local: bool,
    errors: Option<&Rgba>,
) -> Option<(Vec2, [[f64; 2]; 2])> {
    if !at.is_finite() || corr.cam_w == 0 || corr.cam_h == 0 {
        return None;
    }
    let r = radius.max(2.0);
    let (x0, y0) = (
        (at.x - r).floor().clamp(0.0, f64::from(corr.cam_w)) as u32,
        (at.y - r).floor().clamp(0.0, f64::from(corr.cam_h)) as u32,
    );
    let (x1, y1) = (
        ((at.x + r).ceil().clamp(0.0, f64::from(corr.cam_w)) as u32).min(corr.cam_w),
        ((at.y + r).ceil().clamp(0.0, f64::from(corr.cam_h)) as u32).min(corr.cam_h),
    );
    let mut samples = Vec::new();
    for y in y0..y1 {
        for x in x0..x1 {
            let Some(p) = corr.get(x, y) else { continue };
            let (dx, dy) = (f64::from(x) + 0.5 - at.x, f64::from(y) + 0.5 - at.y);
            if dx.hypot(dy) > r {
                continue;
            }
            let idx = y as usize * corr.cam_w as usize + x as usize;
            samples.push((dx, dy, p, corr.band(idx), idx));
        }
    }
    if clean_local && samples.len() > Correspondence::MAX_SHARED {
        let mut counts: HashMap<(i64, i64), usize> = HashMap::new();
        for &(_, _, p, _, _) in &samples {
            let key = (p.x.round() as i64, p.y.round() as i64);
            *counts.entry(key).or_insert(0) += 1;
        }
        samples.retain(|&(_, _, p, _, _)| {
            let key = (p.x.round() as i64, p.y.round() as i64);
            counts.get(&key).copied().unwrap_or(0) <= Correspondence::MAX_SHARED
        });
    }
    if samples.len() < 12 {
        return None;
    }
    // Normal equations of u = a + b dx + c dy and v = a + b dx + c dy, each weighed by its axis.
    let mut m = [[[0.0f64; 3]; 3]; 2];
    let mut rhs = [[0.0f64; 3]; 2];
    let mut sum_w = [0.0f64; 2];
    let errors = errors.filter(|e| (e.width, e.height) == (corr.cam_w, corr.cam_h));
    for &(dx, dy, p, band, idx) in &samples {
        let w = match errors {
            Some(layer) => reading_error::trust_at(Some(layer), corr, idx, 0.0)
                .map_or_else(|| [Correspondence::band_weight(band); 2], |t| t.weight),
            None => [Correspondence::band_weight(band); 2],
        };
        let row = [1.0, dx, dy];
        let dest = [p.x, p.y];
        for axis in 0..2 {
            let wa = w[axis];
            for i in 0..3 {
                for j in 0..3 {
                    m[axis][i][j] += wa * row[i] * row[j];
                }
                rhs[axis][i] += wa * row[i] * dest[axis];
            }
            sum_w[axis] += wa;
        }
    }
    let u = solve_plane_axis(m[0], rhs[0], sum_w[0])?;
    let v = solve_plane_axis(m[1], rhs[1], sum_w[1])?;
    Some((Vec2::new(u[0], v[0]), [[u[1], u[2]], [v[1], v[2]]]))
}

/// The nearest point of a closed outline to `p`.
fn nearest_on(outline: &[Vec2], p: Vec2) -> Vec2 {
    let n = outline.len();
    let mut best = (f64::INFINITY, p);
    for i in 0..n {
        let (a, b) = (outline[i], outline[(i + 1) % n]);
        let ab = b - a;
        let len2 = ab.x * ab.x + ab.y * ab.y;
        let t = if len2 > 0.0 {
            (((p - a).x * ab.x + (p - a).y * ab.y) / len2).clamp(0.0, 1.0)
        } else {
            0.0
        };
        let q = a + ab * t;
        let d = q.distance(p);
        if d < best.0 {
            best = (d, q);
        }
    }
    best.1
}

/// The projector outline put right. `drawn` (projector pixels) was projected as a line, and
/// `measured` says where the line landed against the object's edge in the camera's picture.
/// Each measured point moves the outline by its miss, carried into projector pixels by the
/// room scan's local slope: the scan is used only for a difference over a few pixels, so
/// what it has wrong about where the object is does not come into it. Points the scan cannot
/// carry are left out; empty when it can carry none.
pub fn corrected(drawn: &[Vec2], measured: &Offsets, corr: &Correspondence) -> Vec<Vec2> {
    corrected_with_errors(drawn, measured, corr, None)
}

/// Like [`corrected`], weighing local slope fits by per-reading errors in `errors` (forgetting
/// any reading replaced by `corr.clean()`). Passing `None` matches [`corrected`] bit-for-bit.
pub fn corrected_with_errors(
    drawn: &[Vec2],
    measured: &Offsets,
    corr: &Correspondence,
    errors: Option<&Rgba>,
) -> Vec<Vec2> {
    let clean = corr.clean();
    let clean_err = errors
        .filter(|e| (e.width, e.height) == (corr.cam_w, corr.cam_h))
        .map(|layer| reading_error::forget_moved(layer, &corr.proj, &clean.proj));
    let normals = outward_normals(&measured.points);
    let ring = fill_ring(&measured.offsets);
    measured
        .points
        .iter()
        .zip(&normals)
        .zip(&ring)
        .filter_map(|((edge, n), miss)| {
            let (at, slope) =
                local_map_precleaned_with_errors(&clean, *edge, 14.0, clean_err.as_ref())?;
            let d = *n * *miss;
            let carried = Vec2::new(
                slope[0][0] * d.x + slope[0][1] * d.y,
                slope[1][0] * d.x + slope[1][1] * d.y,
            );
            Some(nearest_on(drawn, at + carried) - carried)
        })
        .collect()
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    /// A photo where `shade(x, y)` gives each pixel's grey level.
    fn photo(w: u32, h: u32, shade: impl Fn(f64, f64) -> f64) -> Rgba {
        let mut p = Rgba::new(w, h);
        for y in 0..h {
            for x in 0..w {
                let v = shade(f64::from(x) + 0.5, f64::from(y) + 0.5).clamp(0.0, 255.0) as u8;
                let i = ((y * w + x) * 4) as usize;
                p.data[i..i + 4].copy_from_slice(&[v, v, v, 255]);
            }
        }
        p
    }

    /// A soft-edged disc: `inside` within `r` of the centre, `outside` beyond, one pixel of
    /// ramp between.
    fn disc(c: Vec2, r: f64, inside: f64, outside: f64) -> impl Fn(f64, f64) -> f64 {
        move |x, y| {
            let d = Vec2::new(x, y).distance(c) - r;
            let t = (d + 0.5).clamp(0.0, 1.0);
            inside + (outside - inside) * t
        }
    }

    fn ring(c: Vec2, r: f64, count: usize) -> Vec<Vec2> {
        (0..count)
            .map(|i| {
                let a = i as f64 / count as f64 * std::f64::consts::TAU;
                c + Vec2::new(a.cos(), a.sin()) * r
            })
            .collect()
    }

    fn worst_radius_error(points: &[Vec2], c: Vec2, r: f64) -> f64 {
        points
            .iter()
            .map(|p| (p.distance(c) - r).abs())
            .fold(0.0, f64::max)
    }

    #[test]
    fn a_rough_outline_lands_on_the_objects_edge() {
        let c = Vec2::new(100.0, 80.0);
        let p = photo(200, 160, disc(c, 40.0, 200.0, 30.0));
        let snapped = snap_outline(&p, &ring(c, 45.0, 24), 9.0, Step::Either);
        assert!(
            snapped.found * 10 >= snapped.points.len() * 9,
            "{snapped:?}"
        );
        assert!((snapped.moved - 5.0).abs() < 1.0, "{}", snapped.moved);
        assert!(worst_radius_error(&snapped.points, c, 40.0) < 0.8);
        // Going the other way round changes nothing.
        let mut back = ring(c, 45.0, 24);
        back.reverse();
        let snapped = snap_outline(&p, &back, 9.0, Step::Either);
        assert!(worst_radius_error(&snapped.points, c, 40.0) < 0.8);
    }

    #[test]
    fn the_step_asked_for_picks_the_objects_edge_over_a_stronger_one_beside_it() {
        // A bright bowl (r 40) on mid grey, and a brighter cloth round it from r 46: the
        // cloth's edge is the stronger and as near to a rough outline at r 43.
        let c = Vec2::new(100.0, 80.0);
        let bowl = disc(c, 40.0, 170.0, 60.0);
        let cloth = disc(c, 46.0, 0.0, 190.0);
        let p = photo(200, 160, |x, y| bowl(x, y) + cloth(x, y));
        let rough = ring(c, 43.0, 24);
        let darker = snap_outline(&p, &rough, 8.0, Step::Darker);
        assert!(
            worst_radius_error(&darker.points, c, 40.0) < 0.8,
            "{darker:?}"
        );
        let brighter = snap_outline(&p, &rough, 8.0, Step::Brighter);
        assert!(worst_radius_error(&brighter.points, c, 46.0) < 0.8);
        let either = snap_outline(&p, &rough, 8.0, Step::Either);
        assert!(
            worst_radius_error(&either.points, c, 46.0) < 0.8,
            "the stronger edge"
        );
    }

    #[test]
    fn a_missed_curve_is_put_right_in_projector_pixels_through_the_scans_slope() {
        // The camera sees projector pixel (100 + 3x, 50 + 3y) at (x, y), as far as the scan
        // can tell, in bands 8 pixels wide.
        let (cw, ch) = (200u32, 160u32);
        let band = |v: f64| ((v / 8.0).floor() * 8.0 + 4.0) as f32;
        let corr = Correspondence {
            cam_w: cw,
            cam_h: ch,
            proj_w: 800,
            proj_h: 600,
            proj: (0..ch)
                .flat_map(|y| (0..cw).map(move |x| (x, y)))
                .map(|(x, y)| {
                    [
                        band(100.0 + 3.0 * (f64::from(x) + 0.5)),
                        band(50.0 + 3.0 * (f64::from(y) + 0.5)),
                    ]
                })
                .collect(),
            confidence: vec![200; (cw * ch) as usize],
            band: Vec::new(),
        };
        let to_projector = |c: Vec2| Vec2::new(100.0 + 3.0 * c.x, 50.0 + 3.0 * c.y);
        let (at, slope) = local_map(&corr, Vec2::new(90.3, 70.7), 14.0).unwrap();
        assert!(
            at.distance(to_projector(Vec2::new(90.3, 70.7))) < 1.0,
            "{at:?}"
        );
        assert!(
            (slope[0][0] - 3.0).abs() < 0.2 && slope[0][1].abs() < 0.2,
            "{slope:?}"
        );
        assert!(
            (slope[1][1] - 3.0).abs() < 0.2 && slope[1][0].abs() < 0.2,
            "{slope:?}"
        );
        assert_eq!(local_map(&corr, Vec2::new(900.0, 900.0), 14.0), None);

        // The object's edge is a circle of r 40 in the camera. The outline was drawn where
        // the scan thought the object was: 9 projector px right and 6 down of where it is.
        let c = Vec2::new(100.0, 80.0);
        let edge = ring(c, 40.0, 64);
        let wrong = Vec2::new(9.0, 6.0);
        let drawn: Vec<Vec2> = edge.iter().map(|e| to_projector(*e) + wrong).collect();
        // So the line lands 3 camera px right and 2 down of the edge.
        let landed = c + Vec2::new(3.0, 2.0);
        let plain = photo(cw, ch, |_, _| 40.0);
        let lit = photo(cw, ch, |x, y| {
            let d = (Vec2::new(x, y).distance(landed) - 40.0).abs();
            40.0 + 150.0 * (1.5 - d).clamp(0.0, 1.0)
        });
        let measured = line_offsets(&line_alone(&lit, &plain), &edge, 10.0, 40.0);
        assert!(measured.worst > 3.0, "{}", measured.worst);
        let right = corrected(&drawn, &measured, &corr);
        assert!(right.len() > 50);
        let centre = to_projector(c);
        let worst = right
            .iter()
            .map(|p| (p.distance(centre) - 120.0).abs())
            .fold(0.0, f64::max);
        assert!(worst < 2.0, "{worst} projector px off the true edge");
    }

    #[test]
    fn an_over_exposed_side_gives_no_number_and_a_side_on_the_frame_is_named() {
        // The object's right half reads white under the plain grey.
        let c = Vec2::new(100.0, 80.0);
        let plain = photo(200, 160, |x, y| {
            let inside = Vec2::new(x, y).distance(c) < 40.0;
            match (inside, x > 100.0) {
                (true, true) => 255.0,
                (true, false) => 120.0,
                _ => 40.0,
            }
        });
        let lit = photo(200, 160, |x, y| {
            let d = (Vec2::new(x, y).distance(c) - 43.0).abs();
            let base = if Vec2::new(x, y).distance(c) < 40.0 {
                if x > 100.0 {
                    255.0
                } else {
                    120.0
                }
            } else {
                40.0
            };
            base + 150.0 * (1.5 - d).clamp(0.0, 1.0)
        });
        let edge = ring(c, 40.0, 64);
        let all = line_offsets(&line_alone(&lit, &plain), &edge, 10.0, 40.0);
        assert!(all.seen > 0.95);
        let (kept, blown) = all.without_blown(&plain);
        assert!((blown - 0.5).abs() < 0.08, "{blown}");
        assert!((kept.seen - 0.5).abs() < 0.08, "{}", kept.seen);
        assert!((kept.median - 3.0).abs() < 1.0, "{}", kept.median);
        for (p, o) in kept.points.iter().zip(&kept.offsets) {
            assert!(p.x < 104.0 || o.is_none(), "{p:?} is on the white half");
        }
        // A quad whose top side is the projector's own top row.
        let quad = [
            Vec2::new(100.0, 0.5),
            Vec2::new(300.0, 0.5),
            Vec2::new(300.0, 200.0),
            Vec2::new(100.0, 200.0),
        ];
        let share = on_frame(&quad, (1920, 1080), 2.0);
        assert!((share - 0.25).abs() < 0.03, "{share}");
        assert_eq!(on_frame(&quad[2..], (1920, 1080), 2.0), 0.0);
        assert_eq!(on_frame(&[], (1920, 1080), 2.0), 0.0);
    }

    #[test]
    fn outlines_that_share_an_edge_are_checked_in_different_sets() {
        let square = |x: f64, y: f64| {
            vec![
                Vec2::new(x, y),
                Vec2::new(x + 100.0, y),
                Vec2::new(x + 100.0, y + 100.0),
                Vec2::new(x, y + 100.0),
            ]
        };
        // Two boxes side by side share an edge; a third far away can go with either.
        let all = [
            square(0.0, 0.0),
            square(100.0, 0.0),
            square(400.0, 0.0),
            square(200.0, 0.0),
        ];
        let sets = apart(&all, APART);
        assert_eq!(sets, [vec![0, 2, 3], vec![1]]);
        assert_eq!(apart(&all[..1], APART), [vec![0]]);
        assert!(apart(&[], APART).is_empty());
        // Both drawn in one picture.
        let both = draw_lines((600, 120), &[&all[0], &all[2]], 3.0, 40, 255);
        assert_eq!(both.get(50, 1), 255);
        assert_eq!(both.get(450, 1), 255);
        assert_eq!(both.get(250, 1), 40);
    }

    #[test]
    fn the_line_is_drawn_on_grey_as_wide_as_asked() {
        let square = [
            Vec2::new(20.0, 20.0),
            Vec2::new(60.0, 20.0),
            Vec2::new(60.0, 50.0),
            Vec2::new(20.0, 50.0),
        ];
        let g = draw_line((80, 64), &square, 3.0, 40, 255);
        assert_eq!(g.get(40, 19), 255);
        assert_eq!(g.get(40, 20), 255);
        assert_eq!(g.get(40, 22), 40, "three pixels wide, no more");
        assert_eq!(g.get(40, 35), 40, "the inside stays grey");
        assert_eq!(g.get(59, 35), 255);
        assert_eq!(g.get(2, 2), 40);
        // An outline that runs off the picture is drawn as far as the picture goes.
        let off = [
            Vec2::new(-30.0, 10.0),
            Vec2::new(200.0, 10.0),
            Vec2::new(40.0, 400.0),
        ];
        assert_eq!(draw_line((80, 64), &off, 3.0, 40, 255).get(0, 10), 255);
    }

    #[test]
    fn points_with_no_edge_follow_their_neighbours_and_nothing_found_moves_nothing() {
        assert_eq!(
            fill_ring(&[Some(2.0), None, None, Some(5.0), None, None]),
            [3.0, 3.0, 4.0, 4.0, 4.0, 3.0]
        );
        assert_eq!(fill_ring(&[None, None]), [0.0, 0.0]);
        // One stray reading among agreeing ones is taken out.
        let stray = [
            Some(1.0),
            Some(1.0),
            Some(9.0),
            Some(1.0),
            Some(1.0),
            Some(1.0),
        ];
        assert_eq!(fill_ring(&stray), [1.0; 6]);
        let flat = photo(64, 64, |_, _| 90.0);
        let square = [
            Vec2::new(16.0, 16.0),
            Vec2::new(48.0, 16.0),
            Vec2::new(48.0, 48.0),
            Vec2::new(16.0, 48.0),
        ];
        let snapped = snap_outline(&flat, &square, 6.0, Step::Either);
        assert_eq!(snapped.found, 0);
        assert_eq!(snapped.points, densify(&square, SPACING));
        assert_eq!(
            snap_outline(&flat, &square[..2], 6.0, Step::Either).found,
            0
        );
    }

    #[test]
    fn a_projected_ring_is_measured_all_the_way_round_and_one_nudge_puts_it_right() {
        // The outline is a circle of r 40. The projection puts things a tenth too far from
        // the centre and 3 px to the right, so the line lands 4 px wide of it on average.
        let c = Vec2::new(100.0, 80.0);
        let throw = |q: Vec2| c + Vec2::new(3.0, 0.0) + (q - c) * 1.1;
        let miss = |q: Vec2| (throw(q).distance(c) - 40.0).abs();
        let wall = |x: f64, y: f64| 40.0 + (x + y) * 0.05;
        let plain = photo(200, 160, wall);
        let lit = photo(200, 160, |x, y| {
            let d = (Vec2::new(x, y).distance(throw(c)) - 44.0).abs();
            wall(x, y) + 150.0 * (1.5 - d).clamp(0.0, 1.0)
        });
        let line = line_alone(&lit, &plain);
        let outline = ring(c, 40.0, 64);
        let measured = line_offsets(&line, &outline, 10.0, 40.0);
        assert!(measured.seen > 0.95, "{}", measured.seen);
        assert!((measured.median - 4.0).abs() < 1.5, "{}", measured.median);
        assert!((measured.worst - 7.0).abs() < 1.0, "{}", measured.worst);
        // Thrown again from where the nudge says, it lands on the outline.
        let before = measured.points.iter().map(|p| miss(*p)).fold(0.0, f64::max);
        let after = nudged(&measured)
            .iter()
            .map(|p| miss(*p))
            .fold(0.0, f64::max);
        assert!(before > 6.5 && after < 1.0, "{before} -> {after}");
        // A wall with no line on it sees nothing, and unlike sizes are refused.
        let none = line_offsets(&line_alone(&plain, &plain), &outline, 10.0, 40.0);
        assert_eq!((none.seen, none.median, none.worst), (0.0, 0.0, 0.0));
        assert_eq!(line_alone(&lit, &photo(8, 8, wall)).width, 0);
    }
}
