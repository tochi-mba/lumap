//! Zones: the part of its surface an ambient piece keeps to.
//!
//! A room mapped as one surface (the whole wall) still wants a clock here, a status line there
//! and a slow look behind both. A [`Zone`] is a rectangle in the surface's own unit square; the
//! piece is drawn through the surface's warp restricted to it, so it sits on the wall exactly
//! where that part of the surface is. [`place`] and [`lay_out`] find room for zones that never
//! overlap, near where each is wanted and where the projector is sharp.

use crate::geom::Vec2;
use crate::mask::Mask;
use crate::warp::{BezierMesh, Quad, WarpKind};
use serde::{Deserialize, Serialize};

/// A rectangle in a surface's own unit square: left, top, width and height, 0 to 1.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct Zone {
    /// Left edge.
    pub x: f64,
    /// Top edge.
    pub y: f64,
    /// Width.
    pub w: f64,
    /// Height.
    pub h: f64,
}

impl Zone {
    /// The smallest side a zone may have: smaller cannot be read from across a room.
    pub const MIN: f64 = 0.04;

    /// A zone inside the unit square, at least [`Self::MIN`] each way. Numbers that are not
    /// finite give the whole surface.
    #[must_use]
    pub fn new(x: f64, y: f64, w: f64, h: f64) -> Self {
        if ![x, y, w, h].iter().all(|v| v.is_finite()) {
            return Self {
                x: 0.0,
                y: 0.0,
                w: 1.0,
                h: 1.0,
            };
        }
        let w = w.clamp(Self::MIN, 1.0);
        let h = h.clamp(Self::MIN, 1.0);
        Self {
            x: x.clamp(0.0, 1.0 - w),
            y: y.clamp(0.0, 1.0 - h),
            w,
            h,
        }
    }

    /// The zone of this size whose middle is as near `centre` as the surface allows.
    #[must_use]
    pub fn centred(centre: Vec2, w: f64, h: f64) -> Self {
        Self::new(centre.x - w / 2.0, centre.y - h / 2.0, w, h)
    }

    /// Its right edge.
    #[must_use]
    pub fn right(self) -> f64 {
        self.x + self.w
    }

    /// Its bottom edge.
    #[must_use]
    pub fn bottom(self) -> f64 {
        self.y + self.h
    }

    /// Its middle, in the surface's unit square.
    #[must_use]
    pub fn centre(self) -> Vec2 {
        Vec2::new(self.x + self.w / 2.0, self.y + self.h / 2.0)
    }

    /// A point of the zone's own unit square, in the surface's.
    #[must_use]
    pub fn at(self, uv: Vec2) -> Vec2 {
        Vec2::new(self.x + self.w * uv.x, self.y + self.h * uv.y)
    }

    /// A point of the surface's unit square, in the zone's own (outside 0 to 1 when the point
    /// is outside the zone).
    #[must_use]
    pub fn local(self, uv: Vec2) -> Vec2 {
        Vec2::new(
            (uv.x - self.x) / self.w.max(1e-9),
            (uv.y - self.y) / self.h.max(1e-9),
        )
    }

    /// Whether a point of the surface is inside it.
    #[must_use]
    pub fn contains(self, uv: Vec2) -> bool {
        uv.x >= self.x && uv.x <= self.right() && uv.y >= self.y && uv.y <= self.bottom()
    }

    /// Whether two zones come nearer than `gap` to each other.
    #[must_use]
    pub fn overlaps(self, other: Self, gap: f64) -> bool {
        self.x < other.right() + gap
            && other.x < self.right() + gap
            && self.y < other.bottom() + gap
            && other.y < self.bottom() + gap
    }

    /// The warp of this part of a surface. On a corner-pin surface it is exact (a part of a
    /// perspective picture is a perspective picture); on a mesh it goes through the mesh's
    /// surface at every third of each patch, exact while the zone stays inside one patch.
    #[must_use]
    pub fn warp(self, host: &WarpKind) -> WarpKind {
        match host {
            WarpKind::Quad(_) => {
                let corner = |u: f64, v: f64| host.uv_to_output(self.at(Vec2::new(u, v)));
                WarpKind::Quad(Quad {
                    corners: [
                        corner(0.0, 0.0),
                        corner(1.0, 0.0),
                        corner(1.0, 1.0),
                        corner(0.0, 1.0),
                    ],
                })
            }
            WarpKind::Bezier(b) => {
                let patches =
                    |part: f64, of: u32| ((part * f64::from(of)).ceil() as u32).clamp(1, 4);
                let made = BezierMesh::flat(patches(self.w, b.cols), patches(self.h, b.rows));
                let Some(mut mesh) = made.ok().filter(|_| b.validate().is_ok()) else {
                    return host.clone();
                };
                let (w, h) = (mesh.width() as usize, mesh.height() as usize);
                for p in &mut mesh.control_points {
                    let on = self.at(*p);
                    *p = b.evaluate(on.x, on.y);
                }
                // The points are on the surface; a patch's inner control points are not. Turn
                // each run of four into the cubic that passes through them, across then down.
                let pts = &mut mesh.control_points;
                for j in 0..h {
                    for c in (0..w - 1).step_by(3) {
                        through(pts, [0, 1, 2, 3].map(|k| j * w + c + k));
                    }
                }
                for i in 0..w {
                    for r in (0..h - 1).step_by(3) {
                        through(pts, [0, 1, 2, 3].map(|k| (r + k) * w + i));
                    }
                }
                WarpKind::Bezier(mesh)
            }
        }
    }

    /// A mask of the surface as this zone sees it: the same shape, in the zone's unit square.
    #[must_use]
    pub fn mask(self, of_surface: &Mask) -> Mask {
        Mask {
            points: of_surface.points.iter().map(|p| self.local(*p)).collect(),
            feather: of_surface.feather / f64::midpoint(self.w, self.h).max(1e-9),
            subtract: of_surface.subtract,
        }
    }
}

/// Replaces the two inner points of a run of four (points on a cubic at 0, 1/3, 2/3 and 1) by
/// the control points of that cubic.
fn through(points: &mut [Vec2], at: [usize; 4]) {
    let [q0, q1, q2, q3] = at.map(|i| points[i]);
    points[at[1]] =
        (q0.scale(-5.0) + q1.scale(18.0) + q2.scale(-9.0) + q3.scale(2.0)).scale(1.0 / 6.0);
    points[at[2]] =
        (q0.scale(2.0) + q1.scale(-9.0) + q2.scale(18.0) + q3.scale(-5.0)).scale(1.0 / 6.0);
}

/// Where output point `at` falls on a surface drawn through `warp` (its own 0 to 1), or `None`
/// when the surface is not there.
#[must_use]
pub fn uv_inside(warp: &WarpKind, at: Vec2) -> Option<Vec2> {
    warp.output_to_uv(at).filter(|uv| {
        (0.0..=1.0).contains(&uv.x)
            && (0.0..=1.0).contains(&uv.y)
            // A mesh answers with its nearest point even off it: only a true hit counts.
            && (warp.uv_to_output(*uv) - at).length() < 1e-3
    })
}

/// How sharp a part of a surface outside every measured sharp band counts as.
pub const SOFT: f64 = 0.2;

/// How sharp the projector is across a surface: a small grid over its unit square, 1 where it
/// is crisp and 0 where it is soft. Flat when nothing was measured.
#[derive(Debug, Clone, PartialEq)]
pub struct Sharpness {
    cols: usize,
    rows: usize,
    cells: Vec<f64>,
}

impl Sharpness {
    /// Nothing measured: sharp everywhere.
    #[must_use]
    pub fn flat() -> Self {
        Self {
            cols: 1,
            rows: 1,
            cells: vec![1.0],
        }
    }

    /// A grid of `cols` by `rows` cells, row by row from the top left. A grid whose size does
    /// not fit its cells is flat.
    #[must_use]
    pub fn new(cols: usize, rows: usize, cells: Vec<f64>) -> Self {
        if cols == 0 || rows == 0 || cells.len() != cols * rows {
            return Self::flat();
        }
        let cells = cells
            .into_iter()
            .map(|c| {
                if c.is_finite() {
                    c.clamp(0.0, 1.0)
                } else {
                    0.0
                }
            })
            .collect();
        Self { cols, rows, cells }
    }

    /// How sharp a surface is from the projector's sharp bands: rectangles of the output
    /// (`[x, y, w, h]`, 0 to 1) with how readable each is (0 to 1). Each cell of an 8 by 8 grid
    /// over the surface takes the best band its middle falls in, and [`SOFT`] where it falls in
    /// none. No bands at all means nothing was measured: flat.
    #[must_use]
    pub fn from_bands(surface: &WarpKind, bands: &[([f64; 4], f64)]) -> Self {
        const N: usize = 8;
        if bands.is_empty() {
            return Self::flat();
        }
        let mut cells = Vec::with_capacity(N * N);
        for j in 0..N {
            for i in 0..N {
                let uv = Vec2::new((i as f64 + 0.5) / N as f64, (j as f64 + 0.5) / N as f64);
                let p = surface.uv_to_output(uv);
                let best = bands
                    .iter()
                    .filter(|([x, y, w, h], _)| {
                        p.x >= *x && p.x <= x + w && p.y >= *y && p.y <= y + h
                    })
                    .map(|(_, score)| *score)
                    .fold(SOFT, f64::max);
                cells.push(best);
            }
        }
        Self::new(N, N, cells)
    }

    /// How sharp one point of the surface is.
    #[must_use]
    pub fn at(&self, uv: Vec2) -> f64 {
        let cell = |t: f64, n: usize| ((t.clamp(0.0, 1.0) * n as f64) as usize).min(n - 1);
        self.cells[cell(uv.y, self.rows) * self.cols + cell(uv.x, self.cols)]
    }

    /// How sharp a zone is on the whole: the mean over a 4 by 4 grid of points inside it.
    #[must_use]
    pub fn over(&self, zone: Zone) -> f64 {
        let mut sum = 0.0;
        for j in 0..4 {
            for i in 0..4 {
                let uv = Vec2::new((f64::from(i) + 0.5) / 4.0, (f64::from(j) + 0.5) / 4.0);
                sum += self.at(zone.at(uv));
            }
        }
        sum / 16.0
    }

    /// True when any grid cell overlapped by `zone` is blocked (`<= 0.05`).
    #[must_use]
    pub fn has_blocked(&self, zone: Zone) -> bool {
        let x0 = ((zone.x.clamp(0.0, 1.0) * self.cols as f64) as usize).min(self.cols - 1);
        let x1 = ((zone.right().clamp(0.0, 1.0) * self.cols as f64).ceil() as usize)
            .saturating_sub(1)
            .clamp(x0, self.cols - 1);
        let y0 = ((zone.y.clamp(0.0, 1.0) * self.rows as f64) as usize).min(self.rows - 1);
        let y1 = ((zone.bottom().clamp(0.0, 1.0) * self.rows as f64).ceil() as usize)
            .saturating_sub(1)
            .clamp(y0, self.rows - 1);
        for y in y0..=y1 {
            for x in x0..=x1 {
                if self.cells[y * self.cols + x] <= 0.05 {
                    return true;
                }
            }
        }
        false
    }
}

/// A place asked for on a surface: its size in the surface's unit square and where its middle
/// would like to be.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Want {
    /// Width.
    pub w: f64,
    /// Height.
    pub h: f64,
    /// Where its middle is wanted.
    pub anchor: Vec2,
}

impl Want {
    /// A place `height` of the surface tall for a picture `aspect` times as wide as tall, on
    /// a surface that is `surface_aspect` times as wide as tall on the wall. A picture too wide
    /// for the surface is made smaller, keeping its shape.
    #[must_use]
    pub fn sized(height: f64, aspect: f64, surface_aspect: f64, anchor: Vec2) -> Self {
        let ok = |v: f64, or: f64| if v.is_finite() && v > 0.0 { v } else { or };
        let h = ok(height, 0.25).min(ROOM);
        let w = h * ok(aspect, 1.0) / ok(surface_aspect, 1.0);
        let fit = (ROOM / w).min(1.0);
        Self {
            w: w * fit,
            h: h * fit,
            anchor,
        }
    }
}

/// The clear space kept between two zones, and between a zone and the surface's edge.
pub const GAP: f64 = 0.03;
/// The most of a surface one zone may take each way.
const ROOM: f64 = 1.0 - 2.0 * GAP;
/// How many places are tried each way.
const STEPS: u32 = 24;
/// The sizes tried, largest first: a zone that does not fit is made smaller before it is
/// given up.
const SHRINK: [f64; 5] = [1.0, 0.85, 0.7, 0.55, 0.4];
/// What a wholly soft place costs, in the same unit as the distance from the anchor.
const SOFT_COST: f64 = 1.8;
/// Strong penalty for any candidate zone overlapping a blocked (`<= 0.05`) obstacle cell.
const BLOCKED_COST: f64 = 100.0;

/// Finds room for one zone: clear of every zone in `taken` by [`GAP`], inside the surface, as
/// near its anchor and as sharp as can be had. `None` when the surface is full.
#[must_use]
pub fn place(want: Want, taken: &[Zone], sharp: &Sharpness) -> Option<Zone> {
    for scale in SHRINK {
        let w = (want.w * scale).clamp(Zone::MIN, ROOM);
        let h = (want.h * scale).clamp(Zone::MIN, ROOM);
        let slide = |size: f64, k: u32| GAP + (ROOM - size) * f64::from(k) / f64::from(STEPS);
        let wanted = Zone::new(
            (want.anchor.x - w / 2.0).clamp(GAP, 1.0 - GAP - w),
            (want.anchor.y - h / 2.0).clamp(GAP, 1.0 - GAP - h),
            w,
            h,
        );
        let grid = (0..=STEPS)
            .flat_map(|j| (0..=STEPS).map(move |i| (i, j)))
            .map(|(i, j)| Zone::new(slide(w, i), slide(h, j), w, h));
        let mut best: Option<(f64, Zone)> = None;
        for zone in std::iter::once(wanted).chain(grid) {
            if taken.iter().any(|t| zone.overlaps(*t, GAP)) {
                continue;
            }
            let away = (zone.centre() - want.anchor).length();
            let blocked = if sharp.has_blocked(zone) {
                BLOCKED_COST
            } else {
                0.0
            };
            let cost = away + SOFT_COST * (1.0 - sharp.over(zone)) + blocked;
            if best.is_none_or(|(least, _)| cost < least) {
                best = Some((cost, zone));
            }
        }
        if let Some((_, zone)) = best {
            return Some(zone);
        }
    }
    None
}

/// Finds room for several zones, in the order given, each clear of `taken` and of the ones
/// before it. One that cannot be fitted is `None`; the rest are still placed.
#[must_use]
pub fn lay_out(wants: &[Want], taken: &[Zone], sharp: &Sharpness) -> Vec<Option<Zone>> {
    let mut taken = taken.to_vec();
    wants
        .iter()
        .map(|want| {
            let zone = place(*want, &taken, sharp);
            taken.extend(zone);
            zone
        })
        .collect()
}

#[cfg(test)]
#[allow(clippy::float_cmp, clippy::unwrap_used)]
mod tests {
    use super::*;

    fn near(a: Vec2, b: Vec2) -> bool {
        (a - b).length() < 1e-9
    }

    #[test]
    fn a_zone_stays_inside_its_surface_and_knows_its_points() {
        let z = Zone::new(0.9, -0.2, 0.5, 0.01);
        assert_eq!((z.x, z.y, z.w, z.h), (0.5, 0.0, 0.5, Zone::MIN));
        assert_eq!(
            Zone::new(f64::NAN, 0.0, 0.5, 0.5),
            Zone::new(0.0, 0.0, 1.0, 1.0)
        );
        let z = Zone::new(0.2, 0.4, 0.4, 0.2);
        assert!((z.right() - 0.6).abs() < 1e-12 && (z.bottom() - 0.6).abs() < 1e-12);
        assert!(near(z.centre(), Vec2::new(0.4, 0.5)));
        assert!(near(z.at(Vec2::new(0.5, 0.5)), z.centre()));
        assert!(near(z.local(z.centre()), Vec2::new(0.5, 0.5)));
        assert!(z.contains(Vec2::new(0.3, 0.5)) && !z.contains(Vec2::new(0.7, 0.5)));
        assert!(!z.contains(Vec2::new(0.3, 0.7)) && !z.contains(Vec2::new(0.1, 0.5)));
        assert!(!z.contains(Vec2::new(0.3, 0.3)));
        let c = Zone::centred(Vec2::new(0.5, 0.5), 0.2, 0.2);
        assert!(near(c.centre(), Vec2::new(0.5, 0.5)));
        // Touching counts as overlapping once a gap is asked for.
        let beside = Zone::new(0.61, 0.4, 0.2, 0.2);
        assert!(!z.overlaps(beside, 0.0));
        assert!(z.overlaps(beside, 0.03));
        assert!(z.overlaps(Zone::new(0.3, 0.45, 0.1, 0.1), 0.0));
        assert!(!z.overlaps(Zone::new(0.2, 0.7, 0.4, 0.2), 0.03));
    }

    #[test]
    fn a_zone_of_a_corner_pin_surface_is_that_part_of_its_perspective() {
        let host = WarpKind::Quad(Quad {
            corners: [
                Vec2::new(0.1, 0.1),
                Vec2::new(0.9, 0.2),
                Vec2::new(0.8, 0.9),
                Vec2::new(0.2, 0.7),
            ],
        });
        let z = Zone::new(0.25, 0.5, 0.5, 0.25);
        let warp = z.warp(&host);
        assert!(matches!(warp, WarpKind::Quad(_)));
        for uv in [
            Vec2::new(0.0, 0.0),
            Vec2::new(1.0, 1.0),
            Vec2::new(0.5, 0.5),
            Vec2::new(0.2, 0.9),
        ] {
            assert!(
                (warp.uv_to_output(uv) - host.uv_to_output(z.at(uv))).length() < 1e-9,
                "{uv:?}"
            );
        }
    }

    #[test]
    fn a_zone_of_a_mesh_follows_the_mesh() {
        // One bent patch: the zone's own patch is exactly that part of it.
        let mut bent = BezierMesh::flat(1, 1).unwrap();
        bent.set_point(1, 1, Vec2::new(0.4, 0.2));
        bent.set_point(2, 2, Vec2::new(0.7, 0.8));
        let host = WarpKind::Bezier(bent.clone());
        let z = Zone::new(0.2, 0.3, 0.5, 0.4);
        let WarpKind::Bezier(part) = z.warp(&host) else {
            panic!("a mesh stays a mesh");
        };
        assert_eq!((part.cols, part.rows), (1, 1));
        for (u, v) in [(0.0, 0.0), (1.0, 0.0), (0.5, 0.5), (0.25, 0.8), (1.0, 1.0)] {
            let on = z.at(Vec2::new(u, v));
            assert!(
                (part.evaluate(u, v) - bent.evaluate(on.x, on.y)).length() < 1e-9,
                "{u} {v}"
            );
        }
        // Across several patches it takes a patch for each, and still meets the mesh at the
        // corners and where its own patches join.
        let mut wide = BezierMesh::flat(3, 2).unwrap();
        wide.set_point(4, 3, Vec2::new(0.45, 0.6));
        let whole = Zone::new(0.0, 0.0, 1.0, 1.0);
        let WarpKind::Bezier(all) = whole.warp(&WarpKind::Bezier(wide.clone())) else {
            panic!("a mesh stays a mesh");
        };
        assert_eq!((all.cols, all.rows), (3, 2));
        for (u, v) in [(0.0, 0.0), (1.0, 1.0), (1.0 / 3.0, 0.5), (0.5, 0.25)] {
            assert!(
                (all.evaluate(u, v) - wide.evaluate(u, v)).length() < 1e-9,
                "{u} {v}"
            );
        }
        // A mesh too broken to size falls back to the surface's own warp.
        let broken = WarpKind::Bezier(BezierMesh {
            cols: 0,
            rows: 0,
            control_points: Vec::new(),
        });
        assert_eq!(z.warp(&broken), broken);
    }

    #[test]
    fn a_surfaces_mask_is_seen_from_inside_the_zone() {
        let z = Zone::new(0.5, 0.0, 0.5, 0.5);
        let m = Mask {
            points: vec![
                Vec2::new(0.5, 0.0),
                Vec2::new(1.0, 0.0),
                Vec2::new(0.75, 0.5),
            ],
            feather: 0.05,
            subtract: false,
        };
        let seen = z.mask(&m);
        assert!(near(seen.points[0], Vec2::new(0.0, 0.0)));
        assert!(near(seen.points[1], Vec2::new(1.0, 0.0)));
        assert!(near(seen.points[2], Vec2::new(0.5, 1.0)));
        assert!((seen.feather - 0.1).abs() < 1e-12);
        assert!(!seen.subtract);
    }

    #[test]
    fn sharpness_is_read_by_cell_and_over_a_zone() {
        assert_eq!(Sharpness::new(2, 2, vec![1.0]), Sharpness::flat());
        assert_eq!(Sharpness::new(0, 1, Vec::new()), Sharpness::flat());
        assert_eq!(Sharpness::flat().at(Vec2::new(0.3, 0.9)), 1.0);
        // Left half soft, right half crisp; a wild number counts as soft.
        let s = Sharpness::new(2, 1, vec![f64::NAN, 2.0]);
        assert_eq!(s.at(Vec2::new(0.2, 0.5)), 0.0);
        assert_eq!(s.at(Vec2::new(1.0, 0.5)), 1.0);
        assert_eq!(s.over(Zone::new(0.5, 0.0, 0.5, 1.0)), 1.0);
        assert_eq!(s.over(Zone::new(0.0, 0.0, 1.0, 1.0)), 0.5);
    }

    #[test]
    fn a_want_keeps_its_shape_and_fits_the_surface() {
        let anchor = Vec2::new(0.5, 0.5);
        // A square picture on a surface twice as wide as tall takes half as much width.
        let w = Want::sized(0.4, 1.0, 2.0, anchor);
        assert!((w.w - 0.2).abs() < 1e-12 && (w.h - 0.4).abs() < 1e-12);
        // Too wide: smaller, the same shape.
        let w = Want::sized(0.5, 4.0, 1.0, anchor);
        assert!((w.w - ROOM).abs() < 1e-12);
        assert!((w.w / w.h - 4.0).abs() < 1e-9);
        // Numbers that mean nothing fall back to a quarter-high square.
        let w = Want::sized(f64::NAN, -1.0, 0.0, anchor);
        assert!((w.w - 0.25).abs() < 1e-12 && (w.h - 0.25).abs() < 1e-12);
    }

    #[test]
    fn a_free_anchor_is_taken_exactly_and_a_taken_one_is_avoided() {
        let flat = Sharpness::flat();
        let want = Want {
            w: 0.3,
            h: 0.2,
            anchor: Vec2::new(0.5, 0.5),
        };
        let first = place(want, &[], &flat).unwrap();
        assert!(near(first.centre(), want.anchor));
        let second = place(want, &[first], &flat).unwrap();
        assert!(!second.overlaps(first, GAP));
        assert_eq!(
            (second.w, second.h),
            (0.3, 0.2),
            "there was room at full size"
        );
        // An anchor in a corner is pulled inside the edge.
        let corner = place(
            Want {
                anchor: Vec2::new(0.0, 0.0),
                ..want
            },
            &[],
            &flat,
        )
        .unwrap();
        assert!((corner.x - GAP).abs() < 1e-12 && (corner.y - GAP).abs() < 1e-12);
    }

    #[test]
    fn a_zone_moves_to_where_the_projector_is_sharp() {
        // The left half is soft: a zone wanted there goes right of the middle.
        let sharp = Sharpness::new(2, 1, vec![0.0, 1.0]);
        let want = Want {
            w: 0.2,
            h: 0.2,
            anchor: Vec2::new(0.3, 0.5),
        };
        let zone = place(want, &[], &sharp).unwrap();
        assert_eq!(sharp.over(zone), 1.0, "{zone:?}");
        assert!(zone.centre().x < 0.7, "no farther than it has to: {zone:?}");
    }

    #[test]
    fn many_zones_never_overlap_shrink_to_fit_and_a_full_surface_says_so() {
        let flat = Sharpness::flat();
        let wants: Vec<Want> = [(0.25, 0.2), (0.75, 0.2), (0.5, 0.8), (0.5, 0.5), (0.5, 0.5)]
            .iter()
            .map(|&(x, y)| Want {
                w: 0.4,
                h: 0.3,
                anchor: Vec2::new(x, y),
            })
            .collect();
        let zones = lay_out(&wants, &[], &flat);
        let placed: Vec<Zone> = zones.iter().flatten().copied().collect();
        assert_eq!(placed.len(), 5, "{zones:?}");
        for (i, a) in placed.iter().enumerate() {
            assert!(a.x >= GAP - 1e-9 && a.right() <= 1.0 - GAP + 1e-9);
            assert!(a.y >= GAP - 1e-9 && a.bottom() <= 1.0 - GAP + 1e-9);
            for b in &placed[i + 1..] {
                assert!(!a.overlaps(*b, GAP - 1e-9), "{a:?} {b:?}");
            }
        }
        assert!(placed.iter().any(|z| z.w < 0.4), "one had to shrink");
        // The same again gives the same: nothing random in it.
        assert_eq!(lay_out(&wants, &[], &flat), zones);
        // A surface that is all taken has no room, and the others are still placed.
        let full = [Zone::new(0.0, 0.0, 1.0, 1.0)];
        assert_eq!(lay_out(&wants[..1], &full, &flat), vec![None]);
    }

    #[test]
    fn sharp_bands_of_the_output_say_where_a_surface_is_sharp() {
        // A surface on the right half of the output; a sharp band across the output's top.
        let host = WarpKind::Quad(Quad {
            corners: [
                Vec2::new(0.5, 0.0),
                Vec2::new(1.0, 0.0),
                Vec2::new(1.0, 1.0),
                Vec2::new(0.5, 1.0),
            ],
        });
        assert_eq!(Sharpness::from_bands(&host, &[]), Sharpness::flat());
        let sharp = Sharpness::from_bands(&host, &[([0.0, 0.0, 1.0, 0.25], 0.9)]);
        assert_eq!(sharp.at(Vec2::new(0.5, 0.05)), 0.9);
        assert_eq!(sharp.at(Vec2::new(0.5, 0.9)), SOFT);
        // A better band where two meet wins; one off the surface changes nothing.
        let two = Sharpness::from_bands(
            &host,
            &[
                ([0.0, 0.0, 1.0, 0.25], 0.5),
                ([0.5, 0.0, 0.5, 0.5], 0.8),
                ([0.0, 0.6, 0.4, 0.4], 1.0),
            ],
        );
        assert_eq!(two.at(Vec2::new(0.5, 0.05)), 0.8);
        assert_eq!(two.at(Vec2::new(0.5, 0.9)), SOFT);
        // So a zone is placed in the band rather than below it.
        let want = Want {
            w: 0.3,
            h: 0.15,
            anchor: Vec2::new(0.5, 0.5),
        };
        let z = place(want, &[], &sharp).unwrap();
        assert!(z.bottom() <= 0.25 + 1e-9, "{z:?}");
    }
}
