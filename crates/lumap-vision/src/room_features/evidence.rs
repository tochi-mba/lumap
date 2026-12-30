//! What a scan knows about one straight edge of its photo: whether the room steps or folds
//! there, whether the room's own light shows it too, how much of the projector's light lands on
//! it and how sharp, and where it lies in the projector's picture.
//!
//! A single reading of the map is the middle of a stripe and says little. The readings of a
//! whole strip beside the edge, fitted as one smooth face, say to a pixel or so where the
//! projector's picture meets the edge on that side. Two faces that meet agree on that; where
//! one stands in front of the other they disagree by the parallax, and paint or a shadow on
//! one wall shows no disagreement at all. That is what tells a shelf from a painted line.

use super::segments::Segment;
use super::Scanned;
use crate::lens::LensDistortion;
use crate::metric_depth::{
    MetricDepthAnalysis, CONTINUOUS_DEPTH_MM, FLAT_ANGLE_DEG, FLAT_DEPTH_MM, STEP_THRESHOLD_MM,
};
use lumap_core::geom::Vec2;

/// The readings of a side are taken from this far from the edge, camera pixels: closer ones
/// see both sides at once.
const FROM: f64 = 1.6;
/// And up to here, unless another edge is nearer.
pub(super) const REACH: f64 = 9.0;
/// The faces of two sides that disagree by this many projector pixels are a step in depth.
const STEP: f64 = 3.2;
/// Two faces whose picture stretches this much differently across the edge meet at a fold.
const FOLD: f64 = 0.22;
/// The least white-over-black, grey levels, that is light from the projector.
const LEAST_LIFT: f64 = 8.0;

/// One side of an edge.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Side {
    /// How much lighter the projector makes it, grey levels.
    pub lift: f64,
    /// How light it is without the projector.
    pub dark: f64,
    /// The face its readings lie on, when there are enough.
    pub face: Option<Face>,
    /// How far that face stands off the wall at the edge, projector pixels.
    pub off_wall: Option<f64>,
}

/// A smooth map from places along and across an edge to projector pixels: in `t` (-1 to 1
/// along it) and `s` (camera pixels into this side, over [`REACH`]).
#[derive(Debug, Clone, Copy)]
pub(super) struct Face {
    x: [f64; 5],
    y: [f64; 5],
}

impl Face {
    fn terms(t: f64, s: f64) -> [f64; 5] {
        [1.0, t, t * t, s, s * t]
    }

    /// The projector pixel at `t` along the edge itself.
    pub fn at(&self, t: f64) -> Vec2 {
        let k = Self::terms(t, 0.0);
        let sum = |c: &[f64; 5]| c.iter().zip(&k).map(|(a, b)| a * b).sum();
        Vec2::new(sum(&self.x), sum(&self.y))
    }

    /// How the projector's picture moves from the edge into this side.
    fn inward(&self) -> Vec2 {
        Vec2::new(self.x[3], self.y[3])
    }

    /// The face through `readings` (`t`, `s`, projector pixel), leaving out the ones far from
    /// it. `None` when they are few or bunched at one end.
    fn fit(readings: &[(f64, f64, Vec2)]) -> Option<Self> {
        let mut kept: Vec<(f64, f64, Vec2)> = readings.to_vec();
        let mut face = None;
        for _ in 0..4 {
            let mut bins = [false; 10];
            for (t, _, _) in &kept {
                bins[(((t + 1.0) * 5.0) as usize).min(9)] = true;
            }
            if kept.len() < 40 || bins.iter().filter(|b| **b).count() < 6 {
                return None;
            }
            let f = Self::solve(&kept)?;
            let off = |(t, s, p): &(f64, f64, Vec2)| {
                let k = Self::terms(*t, *s);
                let sum = |c: &[f64; 5]| -> f64 { c.iter().zip(&k).map(|(a, b)| a * b).sum() };
                Vec2::new(sum(&f.x), sum(&f.y)).distance(*p)
            };
            let mut away: Vec<f64> = kept.iter().map(off).collect();
            away.sort_by(f64::total_cmp);
            let limit = (2.5 * away[away.len() / 2]).max(7.0);
            let before = kept.len();
            face = Some(f);
            kept.retain(|r| off(r) <= limit);
            if kept.len() == before {
                break;
            }
        }
        face
    }

    /// Least squares, with a light pull of the bend and the twist to none: on a narrow face
    /// the stripes' steps would set them otherwise.
    fn solve(readings: &[(f64, f64, Vec2)]) -> Option<Self> {
        let mut m = [[0.0f64; 5]; 5];
        let (mut bx, mut by) = ([0.0f64; 5], [0.0f64; 5]);
        for (t, s, p) in readings {
            let k = Self::terms(*t, *s);
            for i in 0..5 {
                for j in 0..5 {
                    m[i][j] += k[i] * k[j];
                }
                bx[i] += k[i] * p.x;
                by[i] += k[i] * p.y;
            }
        }
        let pull = readings.len() as f64 * 0.004;
        m[2][2] += pull;
        m[4][4] += pull;
        Some(Self {
            x: solve5(m, bx)?,
            y: solve5(m, by)?,
        })
    }
}

/// Solves five equations by elimination.
fn solve5(mut m: [[f64; 5]; 5], mut b: [f64; 5]) -> Option<[f64; 5]> {
    for col in 0..5 {
        let pivot = (col..5).max_by(|i, j| m[*i][col].abs().total_cmp(&m[*j][col].abs()))?;
        if m[pivot][col].abs() < 1e-9 {
            return None;
        }
        m.swap(col, pivot);
        b.swap(col, pivot);
        for row in col + 1..5 {
            let f = m[row][col] / m[col][col];
            let top = m[col];
            for (v, u) in m[row].iter_mut().zip(top).skip(col) {
                *v -= f * u;
            }
            b[row] -= f * b[col];
        }
    }
    let mut out = [0.0; 5];
    for row in (0..5).rev() {
        let rest: f64 = (row + 1..5).map(|k| m[row][k] * out[k]).sum();
        out[row] = (b[row] - rest) / m[row][row];
    }
    Some(out)
}

/// What kind of edge the scan takes it for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Reads {
    /// One side stands in front of the other.
    Step,
    /// Two faces meet.
    Fold,
    /// No depth, and the room's own light shows it: paint, a pattern, or a thing too thin.
    Flat,
    /// No depth, and only the projector's light shows it: a shadow.
    Shadow,
}

/// An edge with what the scan knows about it.
#[derive(Debug, Clone, Copy)]
pub(super) struct Edge {
    /// Where it is in the camera's picture.
    pub segment: Segment,
    /// What it is taken for.
    pub reads: Reads,
    /// Towards the side to light, across the edge in the camera's picture.
    pub near: Vec2,
    /// Its two ends in projector pixels.
    pub ends: [Vec2; 2],
    /// The side to light in projector pixels, across the edge at unit length.
    pub into: Vec2,
    /// How much light the projector adds there, grey levels.
    pub lift: f64,
    /// The finest stripes that read there, projector pixels; `None` when it was not measured.
    pub focus: Option<u32>,
    /// How much of its length the light reaches.
    pub reached: f64,
}

/// Looks at `segment`, with how far its nearest neighbour is on its lighter and darker side.
/// `None` when the projector does not light it, or it is the border of the projector's picture.
pub(super) fn look(scan: &Scanned<'_>, segment: &Segment, room: [f64; 2]) -> Option<Edge> {
    let half = segment.length() / 2.0;
    let sides = [
        side(scan, segment, segment.light, room[0]),
        side(scan, segment, segment.light.scale(-1.0), room[1]),
    ];
    let tolerance = f64::from(scan.corr.proj_w.max(scan.corr.proj_h)) * 0.004;
    let metric = metric_evidence(scan, segment, room);
    let (near, reads) = classify_sides(&sides, tolerance, metric)?;
    let chosen = &sides[near];
    let face = chosen.face?;
    let across = if near == 0 {
        segment.light
    } else {
        segment.light.scale(-1.0)
    };
    let (from, to, reached) = reach(scan, segment, across, chosen.lift)?;
    let at = |d: f64| face.at((d - half) / half);
    let (a, b) = (at(from), at(to));
    let size = (f64::from(scan.corr.proj_w), f64::from(scan.corr.proj_h));
    // The border of the picture, or of the part of it the camera read: where the light ends.
    if on_border(a, b, size) || scan.reach.is_some_and(|r| r.hugs_border(a, b)) {
        return None;
    }
    let [a, b] = super::clip(a, b, size)?;
    let d = b - a;
    let l = d.length();
    if l < 8.0 {
        return None;
    }
    let side_px = Vec2::new(-d.y / l, d.x / l);
    let into = if side_px.dot(face.inward()) >= 0.0 {
        side_px
    } else {
        side_px.scale(-1.0)
    };
    let along = segment.along();
    Some(Edge {
        segment: Segment {
            a: segment.a + along.scale(from),
            b: segment.a + along.scale(to),
            ..*segment
        },
        reads,
        near: across,
        ends: [a, b],
        into,
        lift: chosen.lift,
        focus: focus(scan, segment, across),
        reached,
    })
}

#[derive(Debug, Clone, Copy)]
struct MetricEvidence {
    diff_mm: f32,
    nearer_side: usize,
    has_crease: bool,
    flat_angle: bool,
}

fn metric_side_stats(
    md: &MetricDepthAnalysis,
    cam_size: (u32, u32),
    segment: &Segment,
    across: Vec2,
    room: f64,
    lens: Option<&LensDistortion>,
) -> Option<(f32, Option<f32>)> {
    let wide = (room - FROM).clamp(FROM + 1.2, REACH);
    let mut vals = Vec::new();
    let mut near_vals = Vec::new();
    let mut far_vals = Vec::new();
    let mid_s = 0.5 * (FROM + wide);
    let (cw, ch) = (f64::from(cam_size.0.max(1)), f64::from(cam_size.1.max(1)));
    let (mw, mh) = (md.width as usize, md.height as usize);
    strip(
        segment,
        across,
        (FROM, wide),
        cam_size,
        lens,
        |_, s, (x, y)| {
            let mx = (((f64::from(x) + 0.5) * f64::from(md.width)) / cw) as usize;
            let my = (((f64::from(y) + 0.5) * f64::from(md.height)) / ch) as usize;
            if mx >= mw || my >= mh {
                return;
            }
            if let Some(off) = md.off_wall_mm.get(my * mw + mx).copied().flatten() {
                vals.push(off);
                if s <= mid_s {
                    near_vals.push(off);
                } else {
                    far_vals.push(off);
                }
            }
        },
    );
    let med = median_f32(&mut vals)?;
    let slope = match (median_f32(&mut near_vals), median_f32(&mut far_vals)) {
        (Some(n), Some(f)) => {
            let ds = ((wide - FROM) * 0.5).max(1.0) as f32;
            let fx = 585.0_f32 * (md.width as f32 / 640.0).max(1e-3);
            let mm_per_px = (md.wall_distance_m * 1000.0 / fx).max(0.5);
            let scale = (md.width as f32 / cam_size.0.max(1) as f32).max(0.1);
            Some(((f - n) / (ds * scale * mm_per_px)).atan().to_degrees())
        }
        _ => None,
    };
    Some((med, slope))
}

fn median_f32(vals: &mut [f32]) -> Option<f32> {
    if vals.len() < 4 {
        return None;
    }
    let mid = vals.len() / 2;
    Some(*vals.select_nth_unstable_by(mid, f32::total_cmp).1)
}

fn metric_evidence(
    scan: &Scanned<'_>,
    segment: &Segment,
    room: [f64; 2],
) -> Option<MetricEvidence> {
    let md = scan.metric_depth?;
    if md.width == 0 || md.height == 0 {
        return None;
    }
    let cam_size = (scan.white.width, scan.white.height);
    let (m0, s0) = metric_side_stats(md, cam_size, segment, segment.light, room[0], scan.lens)?;
    let (m1, s1) = metric_side_stats(
        md,
        cam_size,
        segment,
        segment.light.scale(-1.0),
        room[1],
        scan.lens,
    )?;
    let diff_mm = (m0 - m1).abs();
    // Positive off_wall_mm stands proud of the wall (closer to camera = smaller Z).
    let nearer_side = usize::from(m1 > m0);
    let along = segment.along();
    let len = segment.length();
    let steps = (len / 2.0).ceil().max(1.0) as usize;
    let (cw, ch) = (f64::from(cam_size.0.max(1)), f64::from(cam_size.1.max(1)));
    let (mut samples, mut crease_hits) = (0usize, 0usize);
    for k in 0..steps {
        let p = segment.a + along.scale((k as f64 / steps as f64) * len);
        let raw = scan.lens.map_or(p, |l| l.distort(p));
        let mx = ((raw.x * f64::from(md.width)) / cw).round() as i64;
        let my = ((raw.y * f64::from(md.height)) / ch).round() as i64;
        if mx < 0 || my < 0 || mx >= i64::from(md.width) || my >= i64::from(md.height) {
            continue;
        }
        samples += 1;
        let mut hit = false;
        for dy in -2i64..=2 {
            for dx in -2i64..=2 {
                let (cx, cy) = (mx + dx, my + dy);
                if cx >= 0
                    && cy >= 0
                    && cx < i64::from(md.width)
                    && cy < i64::from(md.height)
                    && md.crease_mask.get(cx as u32, cy as u32) > 0
                {
                    hit = true;
                }
            }
        }
        if hit {
            crease_hits += 1;
        }
    }
    let has_crease = samples >= 3 && crease_hits * 100 >= samples * 35;
    let flat_angle = match (s0, s1) {
        (Some(a), Some(b)) => !has_crease && (a + b).abs() < FLAT_ANGLE_DEG,
        _ => !has_crease,
    };
    Some(MetricEvidence {
        diff_mm,
        nearer_side,
        has_crease,
        flat_angle,
    })
}

/// Decides which side of a segment is nearer and how the edge reads in light, depth, and dark.
fn classify_sides(
    sides: &[Side; 2],
    tolerance: f64,
    metric: Option<MetricEvidence>,
) -> Option<(usize, Reads)> {
    let lit = |s: &Side| s.face.is_some() && s.lift >= LEAST_LIFT;
    if let Some(m) = metric {
        if m.diff_mm >= STEP_THRESHOLD_MM && lit(&sides[m.nearer_side]) {
            return Some((m.nearer_side, Reads::Step));
        }
        if m.diff_mm < CONTINUOUS_DEPTH_MM && m.has_crease && lit(&sides[m.nearer_side]) {
            return Some((m.nearer_side, Reads::Fold));
        }
        if m.diff_mm < FLAT_DEPTH_MM && m.flat_angle {
            let near = if lit(&sides[m.nearer_side]) {
                m.nearer_side
            } else if lit(&sides[1 - m.nearer_side]) {
                1 - m.nearer_side
            } else {
                return None;
            };
            return Some((near, Reads::Flat));
        }
    }
    let stands_off = |s: &Side| s.off_wall.is_some_and(|o| o > tolerance);
    // The room's own light shows it as well: a step in the black photo, against its noise.
    let (a, b) = (sides[0].dark, sides[1].dark);
    let in_black = (a - b).abs() >= (0.07 * a.max(b)).max(1.5);
    match (lit(&sides[0]), lit(&sides[1])) {
        (true, true) => {
            let (Some(f), Some(g)) = (sides[0].face, sides[1].face) else {
                return None;
            };
            let gap = (-4..=4)
                .map(|k| {
                    let t = f64::from(k) / 5.0;
                    f.at(t).distance(g.at(t))
                })
                .sum::<f64>()
                / 9.0;
            // Into the two sides the picture runs opposite ways: what is left of their sum is
            // how differently it stretches.
            let (u, v) = (f.inward(), g.inward());
            let fold = (u + v).length() / (0.5 * (u.length() + v.length())).max(1e-6);
            let off = |s: &Side| s.off_wall.unwrap_or(0.0);
            let near = if (off(&sides[0]) - off(&sides[1])).abs() > 1.0 {
                usize::from(off(&sides[1]) > off(&sides[0]))
            } else {
                usize::from(sides[1].lift > sides[0].lift)
            };
            // A small one may be the stripes' own width on an edge that runs along them, so it
            // takes a side that stands off the wall as well.
            let steps = gap >= 1.5 * STEP || (gap >= STEP && sides.iter().any(stands_off));
            let reads = if steps {
                Reads::Step
            } else if fold >= FOLD && sides.iter().any(stands_off) {
                Reads::Fold
            } else if in_black {
                Reads::Flat
            } else {
                Reads::Shadow
            };
            Some((near, reads))
        }
        (true, false) | (false, true) => {
            let near = usize::from(lit(&sides[1]));
            let reads = if stands_off(&sides[near]) {
                // The light stops where the thing does.
                Reads::Step
            } else if in_black {
                Reads::Flat
            } else {
                Reads::Shadow
            };
            Some((near, reads))
        }
        (false, false) => None,
    }
}

/// Walks the strip beside `segment` (in undistorted coordinates when `lens` is present) on the
/// side `across` points to, out to `wide` pixels: calls `each` with how far along (pixels), how
/// far in, and the raw camera pixel.
fn strip(
    segment: &Segment,
    across: Vec2,
    (from, wide): (f64, f64),
    size: (u32, u32),
    lens: Option<&LensDistortion>,
    mut each: impl FnMut(f64, f64, (u32, u32)),
) {
    let (along, length) = (segment.along(), segment.length());
    let rows = ((wide - from).max(0.0) as u32 + 1).max(2);
    for k in 0..=length as u32 {
        for r in 0..rows {
            let (d, s) = (
                f64::from(k),
                from + f64::from(r) * (wide - from) / f64::from(rows - 1),
            );
            let p = segment.a + along.scale(d) + across.scale(s);
            let raw = lens.map_or(p, |l| l.distort(p));
            if raw.x >= 0.0 && raw.y >= 0.0 {
                let (x, y) = (raw.x as u32, raw.y as u32);
                if x < size.0 && y < size.1 {
                    each(d, s, (x, y));
                }
            }
        }
    }
}

/// One side of `segment`: its light and the face its readings lie on.
fn side(scan: &Scanned<'_>, segment: &Segment, across: Vec2, room: f64) -> Side {
    let size = (scan.white.width, scan.white.height);
    let half = (segment.length() / 2.0).max(1.0);
    let along = segment.along();
    let wide = (room - FROM).clamp(FROM + 1.2, REACH);
    let (mut light, mut dark, mut n) = (0.0, 0.0, 0.0f64);
    let mut readings = Vec::new();
    strip(
        segment,
        across,
        (FROM, wide),
        size,
        scan.lens,
        |_, _, (x, y)| {
            light += f64::from(scan.white.get(x, y));
            dark += f64::from(scan.black.get(x, y));
            n += 1.0;
            if let Some(p) = scan.corr.get(x, y) {
                // Where the pixel's middle is, not where the walk was: a few pixels across, the
                // difference is as large as a stripe.
                let raw_c = Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
                let c = scan.lens.map_or(raw_c, |l| l.undistort(raw_c)) - segment.a;
                let (d, s) = (c.dot(along), c.dot(across));
                readings.push(((d - half) / half, s / REACH, p));
            }
        },
    );
    let n = n.max(1.0);
    let face = Face::fit(&readings);
    let off_wall = face.and_then(|f| {
        let wall = scan.wall?;
        let mut sum = 0.0;
        for k in -4..=4 {
            let t = f64::from(k) / 5.0;
            let c = segment.a + along.scale(half + t * half);
            let c_raw = scan.lens.map_or(c, |l| l.distort(c));
            sum += wall.to_projector(c_raw)?.distance(f.at(t));
        }
        Some(sum / 9.0)
    });
    Side {
        lift: ((light - dark) / n).max(0.0),
        dark: dark / n,
        face,
        off_wall,
    }
}

/// The longest stretch of the edge the projector lights on the side `across` points to: from
/// and to, pixels along it, and the share of it that is lit.
fn reach(
    scan: &Scanned<'_>,
    segment: &Segment,
    across: Vec2,
    lift: f64,
) -> Option<(f64, f64, f64)> {
    let size = (scan.white.width, scan.white.height);
    let length = segment.length();
    let cells = (length / 2.0).ceil().max(1.0) as usize;
    let mut lit = vec![(0u32, 0u32); cells];
    let least = (0.3 * lift).max(LEAST_LIFT * 0.75);
    strip(
        segment,
        across,
        (FROM, FROM + 3.0),
        size,
        scan.lens,
        |d, _, (x, y)| {
            let cell = &mut lit[((d / 2.0) as usize).min(cells - 1)];
            let up = f64::from(scan.white.get(x, y)) - f64::from(scan.black.get(x, y));
            cell.0 += 1;
            cell.1 += u32::from(up >= least && scan.corr.get(x, y).is_some());
        },
    );
    let good: Vec<bool> = lit.iter().map(|(n, k)| *n > 0 && k * 2 >= *n).collect();
    // Something in front of it for a short way does not end it.
    let bridge = (cells / 12).max(3);
    let (mut best, mut start, mut last): ((usize, usize), Option<usize>, usize) = ((0, 0), None, 0);
    for (i, ok) in good.iter().enumerate() {
        if !ok {
            continue;
        }
        if start.is_none() || i - last > bridge {
            start = Some(i);
        }
        last = i;
        let s = start.unwrap_or(i);
        if i + 1 - s > best.1 - best.0 {
            best = (s, i + 1);
        }
    }
    let (from, to) = best;
    if to <= from {
        return None;
    }
    let share = good[from..to].iter().filter(|g| **g).count() as f64 / (to - from) as f64;
    Some((from as f64 * 2.0, (to as f64 * 2.0).min(length), share))
}

/// Whether the line runs along the border of the projector's picture.
fn on_border(a: Vec2, b: Vec2, (w, h): (f64, f64)) -> bool {
    let by = 0.012 * w.max(h);
    let near = |p: f64, q: f64, far: f64| (p < by && q < by) || (p > far - by && q > far - by);
    near(a.x, b.x, w) || near(a.y, b.y, h)
}

/// The finest stripes read beside the edge, when the scan kept how sharp it is.
fn focus(scan: &Scanned<'_>, segment: &Segment, across: Vec2) -> Option<u32> {
    let sharp = scan.sharp?;
    let mut at = Vec::new();
    strip(
        segment,
        across,
        (FROM, REACH * 0.7),
        (sharp.width, sharp.height),
        scan.lens,
        |_, _, p| at.push(p),
    );
    crate::focus::of(sharp, at).sharpest_px
}
