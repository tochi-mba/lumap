//! Shape-preserving Bezier mesh re-gridding, selected-point-only tangent handles, and plain
//! wording helpers (`editor-curves-keep-their-shape`).
//!
//! Avoids duplicating `BezierMesh` from `crate::warp`:
//! - [`resample_bezier_mesh`] fits a new `cols x rows` control-point grid to the exact surface of
//!   the old mesh via separable 1D least squares, keeping corners pinned and matching 200+ sample
//!   points to well under one projector pixel.
//! - [`visible_handles`] emits tangent handles only for the selected knot (instead of up to
//!   2,401 at once on a 16x16 mesh).
//! - [`apply_patches_state`] disables **Apply patches** with `"Already this size"` until the
//!   steppers differ from the current curve size.

use crate::geom::Vec2;
use crate::warp::{BezierMesh, WarpError};

/// Hover line explaining **Apply patches**.
pub const APPLY_PATCHES_HOVER: &str = "More or fewer points. The shape stays.";

/// Disabled reason when the steppers already match the curve's patch count.
pub const ALREADY_THIS_SIZE: &str = "Already this size";

/// Plain-English text replacing `"Corners locked by Room View"`.
pub const LOCKED_SCAN_LINE: &str =
    "This surface follows the room scan, so its corners cannot be dragged.";

/// Plain button label replacing `"Convert to Quad"`.
pub const UNLOCK_SCAN_BUTTON: &str = "Let me move it myself";

/// Helper note shown under [`UNLOCK_SCAN_BUTTON`].
pub const UNLOCK_SCAN_NOTE: &str = "It will stop following the scan. Ctrl+Z brings that back.";

/// Resamples `src` onto `new_cols x new_rows` patches while keeping its curved shape.
///
/// Uses separable 1D cubic Bezier least squares with corners pinned to `src`'s exact outer
/// corners. Works for both refining (`2x2 -> 4x4`) and coarsening (`4x4 -> 2x2`).
pub fn resample_bezier_mesh(
    src: &BezierMesh,
    new_cols: u32,
    new_rows: u32,
) -> Result<BezierMesh, WarpError> {
    src.validate()?;
    let target = BezierMesh::flat(new_cols, new_rows)?;
    if src.cols == new_cols && src.rows == new_rows {
        return Ok(src.clone());
    }

    let su_count = ((new_cols as usize) * 8 + 1).max(33);
    let sv_count = ((new_rows as usize) * 8 + 1).max(33);
    let us: Vec<f64> = (0..su_count)
        .map(|i| i as f64 / (su_count - 1) as f64)
        .collect();
    let vs: Vec<f64> = (0..sv_count)
        .map(|j| j as f64 / (sv_count - 1) as f64)
        .collect();

    let wu = target.width() as usize;
    let wv = target.height() as usize;
    let fit_u = build_basis_pseudoinverse(&us, new_cols, wu)?;
    let fit_v = build_basis_pseudoinverse(&vs, new_rows, wv)?;

    // Step 1: sample original mesh and fit each horizontal row onto `wu` control points.
    let mut row_fitted = vec![Vec2::ZERO; sv_count * wu];
    for (rj, &v) in vs.iter().enumerate() {
        for i in 0..wu {
            let mut sx = 0.0_f64;
            let mut sy = 0.0_f64;
            for (cu, &u) in us.iter().enumerate() {
                let pt = src.evaluate(u, v);
                let w = fit_u[i * su_count + cu];
                sx += w * pt.x;
                sy += w * pt.y;
            }
            row_fitted[rj * wu + i] = Vec2::new(sx, sy);
        }
    }

    // Step 2: fit each vertical column onto `wv` control points.
    let mut control_points = vec![Vec2::ZERO; wu * wv];
    for i in 0..wu {
        for j in 0..wv {
            let mut sx = 0.0_f64;
            let mut sy = 0.0_f64;
            for rj in 0..sv_count {
                let pt = row_fitted[rj * wu + i];
                let w = fit_v[j * sv_count + rj];
                sx += w * pt.x;
                sy += w * pt.y;
            }
            control_points[j * wu + i] = Vec2::new(sx, sy);
        }
    }

    // Pin the four exact outer corners so edges never drift by even a fraction of a pixel.
    let corners = src.outer_quad().corners;
    control_points[0] = corners[0];
    control_points[wu - 1] = corners[1];
    control_points[(wv - 1) * wu + (wu - 1)] = corners[2];
    control_points[(wv - 1) * wu] = corners[3];

    let out = BezierMesh {
        cols: new_cols,
        rows: new_rows,
        control_points,
    };
    out.validate()?;
    Ok(out)
}

/// Computes the maximum Euclidean deviation between `a` and `b` over a `grid_n x grid_n` grid.
#[must_use]
pub fn max_surface_error(a: &BezierMesh, b: &BezierMesh, grid_n: usize) -> f64 {
    let n = grid_n.max(2);
    let mut max_err = 0.0_f64;
    for j in 0..n {
        let v = j as f64 / (n - 1) as f64;
        for i in 0..n {
            let u = i as f64 / (n - 1) as f64;
            let err = a.evaluate(u, v).distance(b.evaluate(u, v));
            if err.is_finite() {
                max_err = max_err.max(err);
            }
        }
    }
    max_err
}

/// Visual role of one mesh control point on the editor canvas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum HandleKind {
    /// On-curve knot (unselected, shown as a small dot).
    KnotDot,
    /// On-curve knot currently selected.
    SelectedKnot,
    /// Off-curve tangent handle belonging to the selected knot.
    TangentHandle,
}

/// One control point chosen for drawing on the canvas.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct VisibleHandle {
    /// Control-point grid column (`0..=3*cols`).
    pub i: u32,
    /// Control-point grid row (`0..=3*rows`).
    pub j: u32,
    /// Draw role.
    pub kind: HandleKind,
}

/// Lists only the control handles that should be shown right now: every knot dot plus tangent
/// handles strictly for `selected_knot` (at most 4 tangents even on a 16x16 mesh).
#[must_use]
pub fn visible_handles(
    cols: u32,
    rows: u32,
    selected_knot: Option<(u32, u32)>,
) -> Vec<VisibleHandle> {
    let w = 3 * cols + 1;
    let h = 3 * rows + 1;
    let mut out = Vec::new();
    for j in 0..=rows {
        for i in 0..=cols {
            let ki = i * 3;
            let kj = j * 3;
            let is_selected = selected_knot == Some((ki, kj));
            out.push(VisibleHandle {
                i: ki,
                j: kj,
                kind: if is_selected {
                    HandleKind::SelectedKnot
                } else {
                    HandleKind::KnotDot
                },
            });
        }
    }
    if let Some((si, sj)) = selected_knot {
        if si < w && sj < h && si % 3 == 0 && sj % 3 == 0 {
            for (di, dj) in [(-1_i64, 0_i64), (1, 0), (0, -1), (0, 1)] {
                let ni = i64::from(si) + di;
                let nj = i64::from(sj) + dj;
                if ni >= 0 && nj >= 0 && ni < i64::from(w) && nj < i64::from(h) {
                    out.push(VisibleHandle {
                        i: ni as u32,
                        j: nj as u32,
                        kind: HandleKind::TangentHandle,
                    });
                }
            }
        }
    }
    out
}

/// Advances keyboard focus (`Tab` / `Shift+Tab`) to the next on-curve knot.
#[must_use]
pub fn tab_next_knot(
    current: Option<(u32, u32)>,
    cols: u32,
    rows: u32,
    forward: bool,
) -> (u32, u32) {
    let total_x = cols + 1;
    let total_y = rows + 1;
    let total = (total_x * total_y) as usize;
    let cur_idx = current.map_or(0, |(ci, cj)| {
        let kx = (ci / 3).min(cols);
        let ky = (cj / 3).min(rows);
        (ky * total_x + kx) as usize
    });
    let next_idx = if forward {
        (cur_idx + 1) % total
    } else {
        (cur_idx + total - 1) % total
    };
    let nx = (next_idx % total_x as usize) as u32;
    let ny = (next_idx / total_x as usize) as u32;
    (nx * 3, ny * 3)
}

/// Enable/disable state and hover tooltip for the **Apply patches** button.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct ApplyPatchesState {
    /// True only when the requested size differs from the curve's current size.
    pub enabled: bool,
    /// Tooltip / disabled explanation shown to the person.
    pub hint: &'static str,
}

/// Computes whether **Apply patches** should be enabled for the given stepper values.
#[must_use]
pub const fn apply_patches_state(
    current_cols: u32,
    current_rows: u32,
    requested_cols: u32,
    requested_rows: u32,
) -> ApplyPatchesState {
    if current_cols == requested_cols && current_rows == requested_rows {
        ApplyPatchesState {
            enabled: false,
            hint: ALREADY_THIS_SIZE,
        }
    } else {
        ApplyPatchesState {
            enabled: true,
            hint: APPLY_PATCHES_HOVER,
        }
    }
}

/// Computes the `k x m` Moore-Penrose-like normal-equation matrix `(A^T A)^{-1} A^T` for the
/// 1D piecewise cubic Bezier basis over `samples` in `[0, 1]`.
fn build_basis_pseudoinverse(
    samples: &[f64],
    patches: u32,
    k: usize,
) -> Result<Vec<f64>, WarpError> {
    let m = samples.len();
    let mut a = vec![0.0_f64; m * k];
    for (row, &u) in samples.iter().enumerate() {
        let su = u.clamp(0.0, 1.0) * f64::from(patches);
        let p = (su.floor() as u32).min(patches - 1);
        let t = su - f64::from(p);
        let b = bernstein(t);
        let base = (p * 3) as usize;
        for c in 0..4 {
            a[row * k + base + c] = b[c];
        }
    }

    let mut ata = vec![0.0_f64; k * k];
    for r in 0..k {
        for c in 0..k {
            let mut sum = 0.0_f64;
            for s in 0..m {
                sum += a[s * k + r] * a[s * k + c];
            }
            ata[r * k + c] = sum;
        }
        // Tiny Tikhonov ridge keeps near-empty patch ends strictly invertible.
        ata[r * k + r] += 1e-10;
    }

    let inv = invert_matrix(&ata, k)
        .ok_or_else(|| WarpError::InvalidMesh("could not solve curve resampling matrix".into()))?;
    let mut pinv = vec![0.0_f64; k * m];
    for r in 0..k {
        for s in 0..m {
            let mut sum = 0.0_f64;
            for c in 0..k {
                sum += inv[r * k + c] * a[s * k + c];
            }
            pinv[r * m + s] = sum;
        }
    }
    Ok(pinv)
}

fn invert_matrix(src: &[f64], n: usize) -> Option<Vec<f64>> {
    let mut m = src.to_vec();
    let mut inv = vec![0.0_f64; n * n];
    for i in 0..n {
        inv[i * n + i] = 1.0;
    }
    for col in 0..n {
        let pivot =
            (col..n).max_by(|&a, &b| m[a * n + col].abs().total_cmp(&m[b * n + col].abs()))?;
        let pv = m[pivot * n + col];
        if pv.abs() < 1e-14 || !pv.is_finite() {
            return None;
        }
        if pivot != col {
            for c in 0..n {
                m.swap(col * n + c, pivot * n + c);
                inv.swap(col * n + c, pivot * n + c);
            }
        }
        let diag = m[col * n + col];
        for c in 0..n {
            m[col * n + c] /= diag;
            inv[col * n + c] /= diag;
        }
        for r in 0..n {
            if r == col {
                continue;
            }
            let f = m[r * n + col];
            if f == 0.0 {
                continue;
            }
            for c in 0..n {
                m[r * n + c] -= f * m[col * n + c];
                inv[r * n + c] -= f * inv[col * n + c];
            }
        }
    }
    Some(inv)
}

#[inline]
fn bernstein(t: f64) -> [f64; 4] {
    let inv = 1.0 - t;
    [
        inv * inv * inv,
        3.0 * inv * inv * t,
        3.0 * inv * t * t,
        t * t * t,
    ]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn resamples_bent_2x2_mesh_to_4x4_within_one_pixel_over_200_points() {
        let mut src = BezierMesh::flat(2, 2).unwrap_or_else(|e| panic!("{e}"));
        // Bend interior control points strongly so flattening would fail visibly.
        for j in 0..src.height() {
            for i in 0..src.width() {
                if let Some(p) = src.point(i, j) {
                    let bend_x = 0.045 * (p.y * std::f64::consts::PI).sin();
                    let bend_y = -0.055 * (p.x * std::f64::consts::PI).sin();
                    src.set_point(i, j, Vec2::new(p.x + bend_x, p.y + bend_y));
                }
            }
        }
        let refined = resample_bezier_mesh(&src, 4, 4).unwrap_or_else(|e| panic!("{e}"));
        assert_eq!((refined.cols, refined.rows), (4, 4));

        // 15 x 15 = 225 points across the surface must match within 1 px on a 1920x1080 wall.
        let max_norm = max_surface_error(&src, &refined, 15);
        assert!(
            max_norm * 1920.0 < 1.0,
            "max error too large: {:.4} px",
            max_norm * 1920.0
        );
        assert_eq!(refined.outer_quad(), src.outer_quad());
    }

    #[test]
    fn only_selected_knot_shows_tangent_handles_even_on_16x16_mesh() {
        let handles = visible_handles(16, 16, Some((6, 6)));
        let tangents = handles
            .iter()
            .filter(|h| h.kind == HandleKind::TangentHandle)
            .count();
        let knots = handles
            .iter()
            .filter(|h| matches!(h.kind, HandleKind::KnotDot | HandleKind::SelectedKnot))
            .count();
        assert_eq!(tangents, 4);
        assert_eq!(knots, 17 * 17);

        // No selection shows zero tangents.
        assert_eq!(
            visible_handles(16, 16, None)
                .iter()
                .filter(|h| h.kind == HandleKind::TangentHandle)
                .count(),
            0
        );
        assert_eq!(tab_next_knot(Some((0, 0)), 2, 2, true), (3, 0));
        assert_eq!(tab_next_knot(Some((0, 0)), 2, 2, false), (6, 6));
    }

    #[test]
    fn apply_patches_state_disables_when_size_matches_and_enables_on_change() {
        assert_eq!(
            apply_patches_state(2, 2, 2, 2),
            ApplyPatchesState {
                enabled: false,
                hint: ALREADY_THIS_SIZE
            }
        );
        assert_eq!(
            apply_patches_state(2, 2, 4, 4),
            ApplyPatchesState {
                enabled: true,
                hint: APPLY_PATCHES_HOVER
            }
        );
    }
}
