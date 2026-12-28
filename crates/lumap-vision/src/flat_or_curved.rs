//! Statistical flat-vs-curved-vs-two-faces verdict from planar scan residuals
//! (`flat-or-curved-the-readings-decide`).
//!
//! Avoids duplicating `facets` homography fitting: accepts already-computed `(u, v, residual_px)`
//! plane leftovers over a face's local `[-1, 1] x [-1, 1]` frame, averages them onto an `8x8`
//! cell grid, and compares:
//! - A flat model (constant offset),
//! - A smooth quadratic bow model (6 parameters, F-test at `p < 0.01` plus `>= 0.3 px` gate),
//! - A two-face hinge crease model (vertical or horizontal split).
//!
//! Also checks camera-to-projector baseline geometry (`dz = Z^2 * px / (f * b)`): when the camera
//! stands too close to resolve a meaningful bow, reports [`FlatnessVerdict::LooksFlatFromHere`].

/// Grid cells per side used to average plane leftovers (`8x8 = 64` cells).
pub const GRID_SIDE: usize = 8;

/// Minimum populated grid cells required before issuing any verdict.
pub const MIN_ACTIVE_CELLS: usize = 16;

/// Minimum peak quadratic bow (camera pixels) required to call a face curved.
pub const MIN_BOW_PX: f64 = 0.3;

/// Secondary threshold (camera pixels) used when reporting share of face shifted noticeably.
pub const NOTICEABLE_SHIFT_PX: f64 = 0.5;

/// Smallest share of active cells shifting over [`NOTICEABLE_SHIFT_PX`] for mesh recommendation.
pub const MIN_MESH_AREA_SHARE: f64 = 0.05;

/// Button label offered beside `"Gently curved"`.
pub const FOLLOW_CURVE_LABEL: &str = "Follow the curve";

/// Button label offered beside `"Two faces"`.
pub const SPLIT_HERE_LABEL: &str = "Split it here";

/// One residual reading relative to a face's fitted plane.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlaneResidual {
    /// Normalised horizontal position on the face (`0.0..=1.0`).
    pub u: f64,
    /// Normalised vertical position on the face (`0.0..=1.0`).
    pub v: f64,
    /// Signed residual off the fitted plane, in camera pixels.
    pub residual_px: f64,
}

/// Optional camera-projector baseline geometry used to compute `dz = Z^2 * px / (f * b)`.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BaselineGeometry {
    /// Distance from projector/camera to the face (metres).
    pub distance_m: f64,
    /// Camera focal length (pixels).
    pub focal_px: f64,
    /// Sideways separation between camera and projector (metres).
    pub baseline_m: f64,
}

impl BaselineGeometry {
    /// Depth change in millimetres corresponding to `px` camera pixels at this geometry.
    #[must_use]
    pub fn depth_mm_for_px(self, px: f64) -> Option<f64> {
        if !self.distance_m.is_finite()
            || !self.focal_px.is_finite()
            || !self.baseline_m.is_finite()
            || !px.is_finite()
            || self.distance_m <= 0.0
            || self.focal_px <= 0.0
            || self.baseline_m <= 0.0
        {
            return None;
        }
        let dz_m =
            (self.distance_m * self.distance_m * px.abs()) / (self.focal_px * self.baseline_m);
        Some(dz_m * 1_000.0)
    }

    /// True when the baseline is too narrow to distinguish a 15 mm bow at [`MIN_BOW_PX`].
    #[must_use]
    pub fn too_close_to_tell(self) -> bool {
        self.depth_mm_for_px(MIN_BOW_PX).is_none_or(|mm| mm > 25.0)
    }
}

/// Axis along which a detected crease divides two flat faces.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CreaseAxis {
    /// Left and right halves meet at a vertical crease (`u` split).
    Vertical,
    /// Top and bottom halves meet at a horizontal crease (`v` split).
    Horizontal,
}

/// Plain-English verdict for one scanned face.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FlatnessVerdict {
    /// Plane explains the readings cleanly; keep four corners.
    Flat,
    /// Smooth bow proved statistically (`p < 0.01`) and practically (`>= 0.3 px`).
    GentlyCurved,
    /// Sharp hinge beats both flat and smooth curve; offer a split.
    TwoFaces(CreaseAxis),
    /// Camera stands too close to the projector to resolve gentle curvature.
    LooksFlatFromHere,
    /// Too few readings across the face; say nothing.
    NotEnoughReadings,
}

impl FlatnessVerdict {
    /// Main UI label (empty/`None` when too few readings to say anything).
    #[must_use]
    pub const fn label(self) -> Option<&'static str> {
        match self {
            Self::Flat => Some("Flat"),
            Self::GentlyCurved => Some("Gently curved"),
            Self::TwoFaces(_) => Some("Two faces"),
            Self::LooksFlatFromHere => Some("Looks flat from here."),
            Self::NotEnoughReadings => None,
        }
    }

    /// Optional one-click action button label offered beside the verdict.
    #[must_use]
    pub const fn action_label(self) -> Option<&'static str> {
        match self {
            Self::GentlyCurved => Some(FOLLOW_CURVE_LABEL),
            Self::TwoFaces(_) => Some(SPLIT_HERE_LABEL),
            Self::Flat | Self::LooksFlatFromHere | Self::NotEnoughReadings => None,
        }
    }
}

/// Full statistical report returned by [`classify_flat_or_curved`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FlatnessReport {
    /// Final verdict.
    pub verdict: FlatnessVerdict,
    /// Number of populated cells in the `8x8` residual grid.
    pub active_cells: usize,
    /// Estimated peak bow across active cells (camera pixels).
    pub peak_bow_px: f64,
    /// Estimated peak bow in millimetres when baseline geometry is known.
    pub peak_bow_mm: Option<f64>,
    /// Share of active cells shifted past [`NOTICEABLE_SHIFT_PX`].
    pub shifted_share: f64,
    /// F-statistic comparing quadratic bow against the flat constant model.
    pub f_stat_quad: f64,
    /// Critical F value at `p = 0.01` used for the decision.
    pub f_crit_01: f64,
    /// Bayesian information criterion improvement (`BIC_flat - BIC_quad`, positive favours curve).
    pub delta_bic: f64,
}

/// Classifies a face as flat, gently curved, two faces, blind-from-here, or undecided.
#[must_use]
pub fn classify_flat_or_curved(
    residuals: &[PlaneResidual],
    geometry: Option<BaselineGeometry>,
) -> FlatnessReport {
    if let Some(geom) = geometry {
        if geom.too_close_to_tell() {
            return empty_report(FlatnessVerdict::LooksFlatFromHere, 0);
        }
    }
    let cells = aggregate_grid(residuals);
    let n = cells.len();
    if n < MIN_ACTIVE_CELLS {
        return empty_report(FlatnessVerdict::NotEnoughReadings, n);
    }

    let mean = cells.iter().map(|c| c.2).sum::<f64>() / n as f64;
    let rss_flat: f64 = cells.iter().map(|c| (c.2 - mean).powi(2)).sum();
    let shifted_share = cells
        .iter()
        .filter(|c| (c.2 - mean).abs() > NOTICEABLE_SHIFT_PX)
        .count() as f64
        / n as f64;

    if rss_flat <= 1e-12 {
        return FlatnessReport {
            verdict: FlatnessVerdict::Flat,
            active_cells: n,
            peak_bow_px: 0.0,
            peak_bow_mm: geometry.and_then(|g| g.depth_mm_for_px(0.0)),
            shifted_share: 0.0,
            f_stat_quad: 0.0,
            f_crit_01: f_crit_01_df5(n.saturating_sub(6)),
            delta_bic: 0.0,
        };
    }

    let quad_rss = fit_quadratic_rss(&cells).unwrap_or((rss_flat, 0.0));
    let (rss_quad, peak_bow_px) = quad_rss;
    let df2 = n.saturating_sub(6);
    let f_crit = f_crit_01_df5(df2);
    let f_stat = if rss_quad > 1e-12 && df2 > 0 {
        ((rss_flat - rss_quad).max(0.0) / 5.0) / (rss_quad / df2 as f64)
    } else if rss_flat > 1e-12 && peak_bow_px >= MIN_BOW_PX {
        f64::INFINITY
    } else {
        0.0
    };
    let delta_bic = if rss_quad > 1e-12 {
        n as f64 * (rss_flat / rss_quad).max(1e-9).ln() - 5.0 * (n as f64).ln()
    } else {
        f64::INFINITY
    };

    let hinge_v = fit_hinge_rss(&cells, CreaseAxis::Vertical);
    let hinge_h = fit_hinge_rss(&cells, CreaseAxis::Horizontal);
    let best_hinge = match (hinge_v, hinge_h) {
        (Some(rv), Some(rh)) if rv <= rh => Some((CreaseAxis::Vertical, rv)),
        (_, Some(rh)) => Some((CreaseAxis::Horizontal, rh)),
        (Some(rv), None) => Some((CreaseAxis::Vertical, rv)),
        (None, None) => None,
    };

    let peak_bow_mm = geometry.and_then(|g| g.depth_mm_for_px(peak_bow_px));
    let verdict = if let Some((axis, rss_hinge)) = best_hinge {
        if peak_bow_px >= MIN_BOW_PX && rss_hinge < rss_quad * 0.55 && rss_hinge < rss_flat * 0.25 {
            FlatnessVerdict::TwoFaces(axis)
        } else if f_stat > f_crit && peak_bow_px >= MIN_BOW_PX {
            FlatnessVerdict::GentlyCurved
        } else {
            FlatnessVerdict::Flat
        }
    } else if f_stat > f_crit && peak_bow_px >= MIN_BOW_PX {
        FlatnessVerdict::GentlyCurved
    } else {
        FlatnessVerdict::Flat
    };

    FlatnessReport {
        verdict,
        active_cells: n,
        peak_bow_px,
        peak_bow_mm,
        shifted_share,
        f_stat_quad: f_stat,
        f_crit_01: f_crit,
        delta_bic,
    }
}

fn empty_report(verdict: FlatnessVerdict, active_cells: usize) -> FlatnessReport {
    FlatnessReport {
        verdict,
        active_cells,
        peak_bow_px: 0.0,
        peak_bow_mm: None,
        shifted_share: 0.0,
        f_stat_quad: 0.0,
        f_crit_01: 0.0,
        delta_bic: 0.0,
    }
}

/// Averages finite residuals onto an `8x8` grid mapped to `[-1, 1] x [-1, 1]`.
fn aggregate_grid(residuals: &[PlaneResidual]) -> Vec<(f64, f64, f64)> {
    let mut sum = [0.0_f64; GRID_SIDE * GRID_SIDE];
    let mut count = [0_usize; GRID_SIDE * GRID_SIDE];
    for r in residuals {
        if !r.u.is_finite() || !r.v.is_finite() || !r.residual_px.is_finite() {
            continue;
        }
        let cx = ((r.u.clamp(0.0, 0.999_999) * GRID_SIDE as f64) as usize).min(GRID_SIDE - 1);
        let cy = ((r.v.clamp(0.0, 0.999_999) * GRID_SIDE as f64) as usize).min(GRID_SIDE - 1);
        let idx = cy * GRID_SIDE + cx;
        sum[idx] += r.residual_px;
        count[idx] += 1;
    }
    let mut cells = Vec::new();
    for cy in 0..GRID_SIDE {
        let v = ((cy as f64 + 0.5) / GRID_SIDE as f64) * 2.0 - 1.0;
        for cx in 0..GRID_SIDE {
            let idx = cy * GRID_SIDE + cx;
            if count[idx] > 0 {
                let u = ((cx as f64 + 0.5) / GRID_SIDE as f64) * 2.0 - 1.0;
                cells.push((u, v, sum[idx] / count[idx] as f64));
            }
        }
    }
    cells
}

fn fit_quadratic_rss(cells: &[(f64, f64, f64)]) -> Option<(f64, f64)> {
    let mut ata = [[0.0_f64; 6]; 6];
    let mut atb = [0.0_f64; 6];
    for &(u, v, y) in cells {
        let phi = [1.0, u, v, u * u, u * v, v * v];
        for r in 0..6 {
            atb[r] += phi[r] * y;
            for c in 0..6 {
                ata[r][c] += phi[r] * phi[c];
            }
        }
    }
    let beta = solve_linear_6(&ata, &atb)?;
    let mut rss = 0.0_f64;
    let (mut min_pred, mut max_pred) = (f64::INFINITY, f64::NEG_INFINITY);
    for &(u, v, y) in cells {
        let phi = [1.0, u, v, u * u, u * v, v * v];
        let pred: f64 = (0..6).map(|i| beta[i] * phi[i]).sum();
        rss += (y - pred).powi(2);
        min_pred = min_pred.min(pred);
        max_pred = max_pred.max(pred);
    }
    Some((rss, max_pred - min_pred))
}

fn fit_hinge_rss(cells: &[(f64, f64, f64)], axis: CreaseAxis) -> Option<f64> {
    let mut ata = [[0.0_f64; 4]; 4];
    let mut atb = [0.0_f64; 4];
    for &(u, v, y) in cells {
        let (main, cross) = match axis {
            CreaseAxis::Vertical => (u, v),
            CreaseAxis::Horizontal => (v, u),
        };
        let phi = [1.0, main, main.abs(), cross];
        for r in 0..4 {
            atb[r] += phi[r] * y;
            for c in 0..4 {
                ata[r][c] += phi[r] * phi[c];
            }
        }
    }
    let beta = solve_linear_4(&ata, &atb)?;
    let mut rss = 0.0_f64;
    for &(u, v, y) in cells {
        let (main, cross) = match axis {
            CreaseAxis::Vertical => (u, v),
            CreaseAxis::Horizontal => (v, u),
        };
        let phi = [1.0, main, main.abs(), cross];
        let pred: f64 = (0..4).map(|i| beta[i] * phi[i]).sum();
        rss += (y - pred).powi(2);
    }
    Some(rss)
}

fn solve_linear_6(a_in: &[[f64; 6]; 6], b_in: &[f64; 6]) -> Option<[f64; 6]> {
    let mut a = *a_in;
    let mut b = *b_in;
    for col in 0..6 {
        let pivot = (col..6).max_by(|&i, &j| a[i][col].abs().total_cmp(&a[j][col].abs()))?;
        if a[pivot][col].abs() < 1e-12 || !a[pivot][col].is_finite() {
            return None;
        }
        a.swap(col, pivot);
        b.swap(col, pivot);
        let pivot_row = a[col];
        let diag = pivot_row[col];
        for r in (col + 1)..6 {
            let f = a[r][col] / diag;
            for (entry, &other) in a[r].iter_mut().zip(&pivot_row).skip(col) {
                *entry -= f * other;
            }
            b[r] -= f * b[col];
        }
    }
    let mut x = [0.0_f64; 6];
    for r in (0..6).rev() {
        let sum: f64 = ((r + 1)..6).map(|c| a[r][c] * x[c]).sum();
        x[r] = (b[r] - sum) / a[r][r];
        if !x[r].is_finite() {
            return None;
        }
    }
    Some(x)
}

fn solve_linear_4(a_in: &[[f64; 4]; 4], b_in: &[f64; 4]) -> Option<[f64; 4]> {
    let mut a = *a_in;
    let mut b = *b_in;
    for col in 0..4 {
        let pivot = (col..4).max_by(|&i, &j| a[i][col].abs().total_cmp(&a[j][col].abs()))?;
        if a[pivot][col].abs() < 1e-12 || !a[pivot][col].is_finite() {
            return None;
        }
        a.swap(col, pivot);
        b.swap(col, pivot);
        let pivot_row = a[col];
        let diag = pivot_row[col];
        for r in (col + 1)..4 {
            let f = a[r][col] / diag;
            for (entry, &other) in a[r].iter_mut().zip(&pivot_row).skip(col) {
                *entry -= f * other;
            }
            b[r] -= f * b[col];
        }
    }
    let mut x = [0.0_f64; 4];
    for r in (0..4).rev() {
        let sum: f64 = ((r + 1)..4).map(|c| a[r][c] * x[c]).sum();
        x[r] = (b[r] - sum) / a[r][r];
        if !x[r].is_finite() {
            return None;
        }
    }
    Some(x)
}

/// Conservative critical value `F_{0.01}(5, df2)` for the 5 extra quadratic terms.
fn f_crit_01_df5(df2: usize) -> f64 {
    match df2 {
        0..=10 => 5.64,
        11..=15 => 4.56,
        16..=20 => 4.10,
        21..=30 => 3.70,
        31..=45 => 3.45,
        _ => 3.34,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_grid(mut f: impl FnMut(f64, f64) -> f64) -> Vec<PlaneResidual> {
        let mut out = Vec::with_capacity(64);
        for iy in 0..8 {
            let v = (f64::from(iy) + 0.5) / 8.0;
            for ix in 0..8 {
                let u = (f64::from(ix) + 0.5) / 8.0;
                out.push(PlaneResidual {
                    u,
                    v,
                    residual_px: f(u, v),
                });
            }
        }
        out
    }

    #[test]
    fn flat_wall_stays_flat_and_bowed_panel_is_called_gently_curved() {
        let geom = BaselineGeometry {
            distance_m: 2.5,
            focal_px: 1_000.0,
            baseline_m: 0.5,
        };
        // Small flat-wall jitter well below 0.3 px.
        let mut idx = 0_u32;
        let flat = sample_grid(|_, _| {
            idx += 1;
            ((f64::from(idx) * 1.7).sin()) * 0.08
        });
        let rep_flat = classify_flat_or_curved(&flat, Some(geom));
        assert_eq!(rep_flat.verdict, FlatnessVerdict::Flat);
        assert_eq!(rep_flat.verdict.label(), Some("Flat"));
        assert_eq!(rep_flat.verdict.action_label(), None);

        // Smooth 0.9 px bow across the panel (~11 mm at 0.5 m baseline).
        let bowed = sample_grid(|u, v| {
            let x = u * 2.0 - 1.0;
            let y = v * 2.0 - 1.0;
            0.9 * (1.0 - x * x) - 0.15 * y * y
        });
        let rep_bow = classify_flat_or_curved(&bowed, Some(geom));
        assert_eq!(rep_bow.verdict, FlatnessVerdict::GentlyCurved);
        assert_eq!(rep_bow.verdict.action_label(), Some(FOLLOW_CURVE_LABEL));
        assert!(rep_bow.peak_bow_mm.is_some_and(|mm| mm > 8.0));
    }

    #[test]
    fn vertical_crease_reports_two_faces_with_split_action() {
        let hinge = sample_grid(|u, _| {
            let x = u * 2.0 - 1.0;
            1.4 * x.abs()
        });
        let rep = classify_flat_or_curved(&hinge, None);
        assert_eq!(rep.verdict, FlatnessVerdict::TwoFaces(CreaseAxis::Vertical));
        assert_eq!(rep.verdict.label(), Some("Two faces"));
        assert_eq!(rep.verdict.action_label(), Some(SPLIT_HERE_LABEL));
    }

    #[test]
    fn narrow_baseline_and_sparse_readings_stay_honest() {
        let narrow = BaselineGeometry {
            distance_m: 3.0,
            focal_px: 1_000.0,
            baseline_m: 0.05,
        };
        let data = sample_grid(|u, _| (u * 2.0 - 1.0).powi(2));
        assert_eq!(
            classify_flat_or_curved(&data, Some(narrow)).verdict,
            FlatnessVerdict::LooksFlatFromHere
        );

        let sparse = &data[..8];
        let rep = classify_flat_or_curved(sparse, None);
        assert_eq!(rep.verdict, FlatnessVerdict::NotEnoughReadings);
        assert_eq!(rep.verdict.label(), None);
    }
}
