//! A surface's outline as sides in projector pixels, and the surface moved by the sides'
//! shifts.
//!
//! What is checked is the edge of what the surface lights: its window mask when it has one
//! (the outline drawn round an object of any shape), otherwise its warp's own edge: a quad's
//! four sides, or a Bezier mesh's four boundary curves.

use super::{Shift, Side};
use lumap_core::geom::Vec2;
use lumap_core::mask::Mask;
use lumap_core::project::Surface;
use lumap_core::warp::{Quad, WarpKind};

/// A mask outline with this many points or fewer has straight sides from point to point;
/// one with more is a curve, checked in runs of points.
const FEW_POINTS: usize = 8;
/// Points per patch along a mesh's boundary curve.
const PER_PATCH: u32 = 12;
/// The furthest a corner may move by meeting its sides' new lines; further, the two are
/// almost parallel and the corner takes the mean of their ends' moves instead.
const MEET_FURTHEST: f64 = 40.0;

/// What an outline's sides belong to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Shape {
    /// A quad's corners, top-left first; side `i` runs from corner `i` to the next.
    Quad,
    /// A window mask: which of the surface's masks, and the mask point each side starts at.
    Window {
        /// Index into the surface's masks.
        mask: usize,
        /// The mask point each side starts at; it ends where the next starts.
        starts: Vec<usize>,
    },
    /// A Bezier mesh's boundary: top, right, bottom, left.
    Mesh,
}

/// A surface's outline.
#[derive(Debug, Clone, PartialEq)]
pub struct Outline {
    /// What the sides belong to.
    pub shape: Shape,
    /// The sides, round the outline in order.
    pub sides: Vec<Side>,
}

impl Outline {
    /// The whole outline as one closed ring of points, for drawing it as a line.
    pub fn ring(&self) -> Vec<Vec2> {
        self.sides
            .iter()
            .flat_map(|s| {
                s.points
                    .iter()
                    .take(s.points.len().saturating_sub(1))
                    .copied()
            })
            .collect()
    }

    /// The names of the sides, for people: top, right, bottom and left where the outline has
    /// four of them, numbers otherwise.
    pub fn side_names(&self) -> Vec<String> {
        if matches!(self.shape, Shape::Quad | Shape::Mesh) && self.sides.len() == 4 {
            return ["top", "right", "bottom", "left"]
                .iter()
                .map(|s| (*s).to_string())
                .collect();
        }
        (1..=self.sides.len())
            .map(|i| format!("side {i}"))
            .collect()
    }
}

/// Where the warp puts a point of the surface's own 0..1 space, in normalised output space.
fn warp_at(warp: &WarpKind, uv: Vec2) -> Option<Vec2> {
    match warp {
        WarpKind::Quad(q) => q.homography().ok()?.map(uv),
        WarpKind::Bezier(b) => Some(b.evaluate(uv.x, uv.y)),
    }
}

/// The point of the surface's own space the warp puts at `target` (normalised output space),
/// looked for from `from`.
fn unwarp(warp: &WarpKind, target: Vec2, from: Vec2) -> Option<Vec2> {
    match warp {
        WarpKind::Quad(q) => q.homography().ok()?.unmap(target),
        WarpKind::Bezier(b) => {
            // Newton's method on a numerical Jacobian: the moves are a few pixels.
            let mut uv = from;
            let h = 1e-4;
            for _ in 0..12 {
                let f = b.evaluate(uv.x, uv.y) - target;
                if f.length() < 1e-9 {
                    break;
                }
                let du = (b.evaluate(uv.x + h, uv.y) - b.evaluate(uv.x - h, uv.y)) * (0.5 / h);
                let dv = (b.evaluate(uv.x, uv.y + h) - b.evaluate(uv.x, uv.y - h)) * (0.5 / h);
                let det = du.cross(dv);
                if det.abs() < 1e-12 {
                    return None;
                }
                let step = Vec2::new(
                    (f.x * dv.y - f.y * dv.x) / det,
                    (du.x * f.y - du.y * f.x) / det,
                );
                uv = uv - step;
            }
            uv.is_finite().then_some(uv)
        }
    }
}

/// The outline of what `surface` lights, in the pixels of a projector of `size`. `None` when
/// its warp cannot be drawn.
pub fn outline_of(surface: &Surface, size: (u32, u32)) -> Option<Outline> {
    let (w, h) = (f64::from(size.0), f64::from(size.1));
    let px = |p: Vec2| Vec2::new(p.x * w, p.y * h);
    let warp = &surface.warp;
    let window = surface
        .masks
        .iter()
        .enumerate()
        .find(|(_, m)| !m.subtract && m.is_valid() && m.points.len() >= 3);
    if let Some((index, mask)) = window {
        let n = mask.points.len();
        let starts: Vec<usize> = if n <= FEW_POINTS {
            (0..n).collect()
        } else {
            let runs = (n / 6).clamp(4, 16);
            (0..runs).map(|k| k * n / runs).collect()
        };
        let flat = matches!(warp, WarpKind::Quad(_));
        let mut sides = Vec::with_capacity(starts.len());
        for (k, &start) in starts.iter().enumerate() {
            let end = starts[(k + 1) % starts.len()];
            let (a, b) = (mask.points[start], mask.points[end]);
            let side = if n <= FEW_POINTS && flat {
                Side {
                    points: vec![px(warp_at(warp, a)?), px(warp_at(warp, b)?)],
                    straight: true,
                }
            } else if n <= FEW_POINTS {
                let points = (0..=8)
                    .map(|j| warp_at(warp, a.lerp(b, f64::from(j) / 8.0)).map(px))
                    .collect::<Option<Vec<_>>>()?;
                Side {
                    points,
                    straight: false,
                }
            } else {
                let count = (end + n - start) % n;
                let points = (0..=count)
                    .map(|j| warp_at(warp, mask.points[(start + j) % n]).map(px))
                    .collect::<Option<Vec<_>>>()?;
                Side {
                    points,
                    straight: false,
                }
            };
            sides.push(side);
        }
        return Some(Outline {
            shape: Shape::Window {
                mask: index,
                starts,
            },
            sides,
        });
    }
    match warp {
        WarpKind::Quad(q) => {
            let c = q.corners.map(px);
            Some(Outline {
                shape: Shape::Quad,
                sides: (0..4)
                    .map(|i| Side {
                        points: vec![c[i], c[(i + 1) % 4]],
                        straight: true,
                    })
                    .collect(),
            })
        }
        WarpKind::Bezier(b) => {
            let curve = |count: u32, f: &dyn Fn(f64) -> Vec2| Side {
                points: (0..=count)
                    .map(|k| px(f(f64::from(k) / f64::from(count))))
                    .collect(),
                straight: false,
            };
            let (across, down) = (PER_PATCH * b.cols, PER_PATCH * b.rows);
            Some(Outline {
                shape: Shape::Mesh,
                sides: vec![
                    curve(across, &|s| b.evaluate(s, 0.0)),
                    curve(down, &|s| b.evaluate(1.0, s)),
                    curve(across, &|s| b.evaluate(1.0 - s, 1.0)),
                    curve(down, &|s| b.evaluate(0.0, 1.0 - s)),
                ],
            })
        }
    }
}

/// Where two lines, each through two points, meet: `None` when they are close to parallel.
fn meet(a: (Vec2, Vec2), b: (Vec2, Vec2)) -> Option<Vec2> {
    let (da, db) = (a.1 - a.0, b.1 - b.0);
    let den = da.cross(db);
    if den.abs() < 0.05 * da.length() * db.length() {
        return None;
    }
    let t = (b.0 - a.0).cross(db) / den;
    Some(a.0 + da * t)
}

/// The corners of a ring of straight sides moved by their shifts: each side's line moved, and
/// each corner where its two sides' new lines meet.
fn moved_corners(sides: &[Side], shifts: &[Shift]) -> Vec<Vec2> {
    let n = sides.len();
    let lines: Vec<(Vec2, Vec2)> = sides
        .iter()
        .zip(shifts)
        .map(|(side, shift)| (side.at(0.0) + shift.at(0.0), side.at(1.0) + shift.at(1.0)))
        .collect();
    (0..n)
        .map(|i| {
            let before = (i + n - 1) % n;
            let corner = sides[i].at(0.0);
            let mean = (lines[i].0 + lines[before].1) * 0.5;
            meet(lines[before], lines[i])
                .filter(|p| p.distance(corner) <= MEET_FURTHEST.max(2.0 * mean.distance(corner)))
                .unwrap_or(mean)
        })
        .collect()
}

/// Why a check's corrections do not fit the surface they are applied to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Mismatch {
    /// There is not one move for every side of the outline.
    Shifts {
        /// Sides in the outline.
        sides: usize,
        /// Moves given.
        shifts: usize,
    },
    /// The surface's outline is no longer the one that was checked: its mask, mesh or corners
    /// were changed, or it is another surface now.
    Changed,
}

impl std::fmt::Display for Mismatch {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Shifts { sides, shifts } => write!(
                f,
                "The check has {shifts} moves for an outline of {sides} sides."
            ),
            Self::Changed => f.write_str("The surface has changed since it was checked."),
        }
    }
}

impl std::error::Error for Mismatch {}

/// The surface's warp and masks with its outline moved by `shifts` (one per side of
/// `outline`, projector pixels), for a projector of `size`. `Ok(None)` when nothing moves or
/// the moved outline cannot be put back into the surface.
///
/// `outline` must be the surface's outline as it is now ([`outline_of`] for the same `size`):
/// corrections measured before the surface changed (a mask with fewer points, a moved corner,
/// another surface under the same id) are refused with [`Mismatch::Changed`], never applied to
/// the wrong points.
///
/// # Errors
///
/// [`Mismatch`] when the moves do not fit the outline or the outline does not fit the surface.
pub fn apply(
    surface: &Surface,
    outline: &Outline,
    shifts: &[Shift],
    size: (u32, u32),
) -> Result<Option<(WarpKind, Vec<Mask>)>, Mismatch> {
    if shifts.iter().all(Shift::is_none) {
        return Ok(None);
    }
    if shifts.len() != outline.sides.len() {
        return Err(Mismatch::Shifts {
            sides: outline.sides.len(),
            shifts: shifts.len(),
        });
    }
    if outline_of(surface, size).as_ref() != Some(outline) {
        return Err(Mismatch::Changed);
    }
    Ok(moved(surface, outline, shifts, size))
}

/// The surface moved by `shifts`, for an outline that is the surface's own and one shift per
/// side ([`apply`] has made sure of both, so every index below is in range).
fn moved(
    surface: &Surface,
    outline: &Outline,
    shifts: &[Shift],
    size: (u32, u32),
) -> Option<(WarpKind, Vec<Mask>)> {
    let (w, h) = (f64::from(size.0), f64::from(size.1));
    let norm = |p: Vec2| Vec2::new(p.x / w, p.y / h);
    let delta = |d: Vec2| Vec2::new(d.x / w, d.y / h);
    match &outline.shape {
        Shape::Quad => {
            let corners = moved_corners(&outline.sides, shifts);
            let mut quad = Quad::full_frame();
            for (i, c) in corners.iter().enumerate().take(4) {
                quad.set_corner(i, norm(*c));
            }
            quad.homography().ok()?;
            Some((WarpKind::Quad(quad), surface.masks.clone()))
        }
        Shape::Window { mask, starts } => {
            let old = surface.masks.get(*mask)?;
            let n = old.points.len();
            let moved: Vec<Vec2> = if outline.sides.iter().all(|s| s.straight) {
                // A few points, straight between: each is a corner.
                let mut out = vec![Vec2::ZERO; n];
                for (c, start) in moved_corners(&outline.sides, shifts).iter().zip(starts) {
                    *out.get_mut(*start)? = *c;
                }
                out
            } else {
                // Each point moves by its side's shift where it is along the side; a point two
                // sides share takes the mean of both.
                let mut sum = vec![(Vec2::ZERO, 0u32); n];
                for (k, (side, shift)) in outline.sides.iter().zip(shifts).enumerate() {
                    let (start, end) = (starts[k], starts[(k + 1) % starts.len()]);
                    let count = (end + n - start) % n;
                    let count = if count == 0 { n } else { count };
                    for j in 0..=count {
                        let s = j as f64 / count as f64;
                        let p = (start + j) % n;
                        let at = if side.points.len() == count + 1 {
                            side.points[j]
                        } else {
                            side.at(s)
                        };
                        sum[p].0 = sum[p].0 + at + shift.at(s);
                        sum[p].1 += 1;
                    }
                }
                sum.iter()
                    .map(|(p, c)| *p * (1.0 / f64::from((*c).max(1))))
                    .collect()
            };
            let points = moved
                .iter()
                .zip(&old.points)
                .map(|(p, from)| unwarp(&surface.warp, norm(*p), *from))
                .collect::<Option<Vec<_>>>()?;
            let mut masks = surface.masks.clone();
            masks[*mask].points = points;
            Some((surface.warp.clone(), masks))
        }
        Shape::Mesh => {
            let WarpKind::Bezier(b) = &surface.warp else {
                return None;
            };
            let (cw, ch) = (b.width(), b.height());
            let mut sum: Vec<(Vec2, u32)> = vec![(Vec2::ZERO, 0); (cw * ch) as usize];
            let mut add = |i: u32, j: u32, d: Vec2| {
                let slot = &mut sum[(j * cw + i) as usize];
                slot.0 = slot.0 + d;
                slot.1 += 1;
            };
            let along = |k: u32, count: u32| f64::from(k) / f64::from(count - 1);
            for i in 0..cw {
                add(i, 0, shifts[0].at(along(i, cw)));
                add(cw - 1 - i, ch - 1, shifts[2].at(along(i, cw)));
            }
            for j in 0..ch {
                add(cw - 1, j, shifts[1].at(along(j, ch)));
                add(0, ch - 1 - j, shifts[3].at(along(j, ch)));
            }
            let mut mesh = b.clone();
            for j in 0..ch {
                for i in 0..cw {
                    let (d, c) = sum[(j * cw + i) as usize];
                    if c > 0 {
                        if let Some(p) = mesh.point(i, j) {
                            mesh.set_point(i, j, p + delta(d * (1.0 / f64::from(c))));
                        }
                    }
                }
            }
            Some((WarpKind::Bezier(mesh), surface.masks.clone()))
        }
    }
}

/// Returns every `(surface_idx, corner_idx)` sharing the dragged quad corner within `tol`
/// (normalised output coordinates), including the dragged corner itself.
#[must_use]
pub fn shared_corner_followers(
    surfaces: &[Surface],
    surface_idx: usize,
    corner_idx: usize,
    tol: f64,
) -> Vec<(usize, usize)> {
    let Some(origin) = surfaces.get(surface_idx).and_then(|s| match &s.warp {
        WarpKind::Quad(q) => q.corners.get(corner_idx).copied(),
        WarpKind::Bezier(_) => None,
    }) else {
        return Vec::new();
    };
    let max_d = if tol.is_finite() { tol.max(0.0) } else { 0.0 };
    let mut moved = Vec::new();
    for (si, s) in surfaces.iter().enumerate() {
        let WarpKind::Quad(q) = &s.warp else {
            continue;
        };
        for (ci, &pt) in q.corners.iter().enumerate() {
            if pt.distance(origin) <= max_d {
                moved.push((si, ci));
            }
        }
    }
    moved
}

/// Moves a shared quad corner and every neighbouring quad corner sitting within `tol` by the
/// exact same normalised `delta`, so dragging one shared corner keeps neighbours locked together
/// with no gap or double-lit line. Returns all `(surface_idx, corner_idx)` pairs moved so the
/// caller can group them into one undo step.
pub fn move_shared_corner(
    surfaces: &mut [Surface],
    surface_idx: usize,
    corner_idx: usize,
    delta: Vec2,
    tol: f64,
) -> Vec<(usize, usize)> {
    if !delta.is_finite() {
        return Vec::new();
    }
    let Some(origin) = surfaces.get(surface_idx).and_then(|s| match &s.warp {
        WarpKind::Quad(q) => q.corners.get(corner_idx).copied(),
        WarpKind::Bezier(_) => None,
    }) else {
        return Vec::new();
    };
    let target = origin + delta;
    let followers = shared_corner_followers(surfaces, surface_idx, corner_idx, tol);
    for &(si, ci) in &followers {
        if let Some(WarpKind::Quad(q)) = surfaces.get_mut(si).map(|s| &mut s.warp) {
            q.set_corner(ci, target);
        }
    }
    followers
}

#[cfg(test)]
mod shared_corner_tests {
    use super::*;

    fn quad_surface(id: &str, corners: [Vec2; 4]) -> Surface {
        use lumap_core::project::{BlendMode, Crop, Fit};
        Surface {
            id: id.into(),
            output: "o".into(),
            source: "c".into(),
            z: 0,
            visible: true,
            opacity: 1.0,
            level: 1.0,
            source_quad: None,
            pins: Vec::new(),
            blend_mode: BlendMode::default(),
            crop: Crop::default(),
            fit: Fit::default(),
            warp: WarpKind::Quad(Quad { corners }),
            masks: Vec::new(),
            locked: false,
            face_anchor: None,
            nicknames: Vec::new(),
            room_edge: None,
            made_from: None,
            guessed: None,
        }
    }

    #[test]
    fn dragging_shared_corner_moves_neighbour_to_bit_identical_coords() {
        let mut surfaces = vec![
            quad_surface(
                "left",
                [
                    Vec2::new(0.0, 0.0),
                    Vec2::new(0.5, 0.0),
                    Vec2::new(0.5, 1.0),
                    Vec2::new(0.0, 1.0),
                ],
            ),
            quad_surface(
                "right",
                [
                    Vec2::new(0.5, 0.0),
                    Vec2::new(1.0, 0.0),
                    Vec2::new(1.0, 1.0),
                    Vec2::new(0.5, 1.0),
                ],
            ),
        ];
        let moved = move_shared_corner(&mut surfaces, 0, 1, Vec2::new(0.03, -0.01), 1e-4);
        assert_eq!(moved, vec![(0, 1), (1, 0)]);
        if let (WarpKind::Quad(a), WarpKind::Quad(b)) = (&surfaces[0].warp, &surfaces[1].warp) {
            assert_eq!(a.corners[1].x.to_bits(), b.corners[0].x.to_bits());
            assert_eq!(a.corners[1].y.to_bits(), b.corners[0].y.to_bits());
        } else {
            panic!("expected quads");
        }
    }
}
