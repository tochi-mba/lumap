//! Per-reading error weighting for placing found surfaces (`finder-weighs-by-each-readings-error`).
//!
//! Reuses [`crate::reading_error::trust_at`] and [`crate::homography::PairTrust`] so surfaces
//! found over dark or glossy regions weigh every reading by its own error per axis, while older
//! scans without an error layer match band-only weighting bit for bit.

use crate::correspondence::Correspondence;
use crate::homography::{Limit, PairTrust};
use crate::reading_error::{error_at, trust_at, KIND_OLD};
use crate::Rgba;
use lumap_core::geom::Vec2;

/// One camera-to-projector sample carrying its per-axis [`PairTrust`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FinderWeightedSample {
    /// Camera pixel centre.
    pub cam: Vec2,
    /// Decoded projector coordinate.
    pub proj: Vec2,
    /// Per-axis weight and tolerance from [`trust_at`].
    pub trust: PairTrust,
}

/// Summary of how many samples used the scan's error layer versus legacy band fallback.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct FinderTrustStats {
    /// Number of valid correspondence samples collected.
    pub total_samples: usize,
    /// Samples weighted using a measured non-legacy error pixel.
    pub used_error_layer: usize,
    /// Samples that fell back to `Correspondence::band_weight`.
    pub used_band_fallback: usize,
    /// Mean weight on the horizontal axis.
    pub mean_weight_x: f64,
    /// Mean weight on the vertical axis.
    pub mean_weight_y: f64,
    /// Widest tolerance limit across all collected samples (projector pixels).
    pub max_limit_px: f64,
}

/// Comparison between legacy band-weighted and error-weighted surface corner placement.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WeightComparison {
    /// Root-mean-square corner error using band-only weights (projector pixels).
    pub band_rmse_px: f64,
    /// Root-mean-square corner error using per-reading error weights (projector pixels).
    pub error_rmse_px: f64,
    /// True when error-weighted placement is strictly closer to truth.
    pub improved: bool,
}

fn limit_max_px(limit: Limit) -> f64 {
    match limit {
        Limit::Round(r) => r,
        Limit::Axes([lx, ly]) => lx.max(ly),
    }
}

/// Collects valid correspondence samples weighed by `trust_at`.
///
/// When `error_layer` is `None`, every weight and tolerance matches the legacy band fallback
/// bit for bit.
#[must_use]
pub fn collect_finder_samples(
    corr: &Correspondence,
    error_layer: Option<&Rgba>,
    pixels: &[(u32, u32)],
    base_tol_px: f64,
) -> (Vec<FinderWeightedSample>, FinderTrustStats) {
    let mut samples = Vec::with_capacity(pixels.len());
    let mut used_error_layer = 0usize;
    let mut used_band_fallback = 0usize;
    let mut sum_wx = 0.0_f64;
    let mut sum_wy = 0.0_f64;
    let mut max_limit_px = 0.0_f64;

    for &(x, y) in pixels {
        if x >= corr.cam_w || y >= corr.cam_h {
            continue;
        }
        let idx = y as usize * corr.cam_w as usize + x as usize;
        let Some(&proj_raw) = corr.proj.get(idx) else {
            continue;
        };
        if !proj_raw[0].is_finite() || !proj_raw[1].is_finite() {
            continue;
        }
        let Some(trust) = trust_at(error_layer, corr, idx, base_tol_px) else {
            continue;
        };
        let from_error = error_layer
            .and_then(|layer| error_at(layer, corr, idx))
            .is_some_and(|e| e.kind() != KIND_OLD);
        if from_error {
            used_error_layer += 1;
        } else {
            used_band_fallback += 1;
        }
        sum_wx += trust.weight[0];
        sum_wy += trust.weight[1];
        max_limit_px = max_limit_px.max(limit_max_px(trust.limit));
        samples.push(FinderWeightedSample {
            cam: Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5),
            proj: Vec2::new(f64::from(proj_raw[0]), f64::from(proj_raw[1])),
            trust,
        });
    }

    let n = samples.len();
    let nf = u32::try_from(n).map_or(f64::from(u32::MAX), f64::from);
    let stats = FinderTrustStats {
        total_samples: n,
        used_error_layer,
        used_band_fallback,
        mean_weight_x: if n > 0 { sum_wx / nf } else { 0.0 },
        mean_weight_y: if n > 0 { sum_wy / nf } else { 0.0 },
        max_limit_px,
    };
    (samples, stats)
}

fn solve_3x3(a: [[f64; 3]; 3], b: [f64; 3]) -> Option<[f64; 3]> {
    let det = a[0][0] * (a[1][1] * a[2][2] - a[1][2] * a[2][1])
        - a[0][1] * (a[1][0] * a[2][2] - a[1][2] * a[2][0])
        + a[0][2] * (a[1][0] * a[2][1] - a[1][1] * a[2][0]);
    if !det.is_finite() || det.abs() < 1e-12 {
        return None;
    }
    let inv = 1.0 / det;
    let c00 = a[1][1] * a[2][2] - a[1][2] * a[2][1];
    let c01 = -(a[1][0] * a[2][2] - a[1][2] * a[2][0]);
    let c02 = a[1][0] * a[2][1] - a[1][1] * a[2][0];
    let c10 = -(a[0][1] * a[2][2] - a[0][2] * a[2][1]);
    let c11 = a[0][0] * a[2][2] - a[0][2] * a[2][0];
    let c12 = -(a[0][0] * a[2][1] - a[0][1] * a[2][0]);
    let c20 = a[0][1] * a[1][2] - a[0][2] * a[1][1];
    let c21 = -(a[0][0] * a[1][2] - a[0][2] * a[1][0]);
    let c22 = a[0][0] * a[1][1] - a[0][1] * a[1][0];
    Some([
        (c00 * b[0] + c10 * b[1] + c20 * b[2]) * inv,
        (c01 * b[0] + c11 * b[1] + c21 * b[2]) * inv,
        (c02 * b[0] + c12 * b[1] + c22 * b[2]) * inv,
    ])
}

fn solve_axis_affine(samples: &[FinderWeightedSample], axis: usize) -> Option<[f64; 3]> {
    let mut ata = [[0.0_f64; 3]; 3];
    let mut atb = [0.0_f64; 3];
    for s in samples {
        let w = s.trust.weight[axis.min(1)];
        if !w.is_finite() || w <= 0.0 {
            continue;
        }
        let row = [s.cam.x, s.cam.y, 1.0];
        let y = if axis == 0 { s.proj.x } else { s.proj.y };
        for r in 0..3 {
            atb[r] += w * row[r] * y;
            for c in 0..3 {
                ata[r][c] += w * row[r] * row[c];
            }
        }
    }
    solve_3x3(ata, atb)
}

/// Fits a per-axis weighted 2D affine map from camera points to projector coordinates.
#[must_use]
pub fn solve_weighted_affine(samples: &[FinderWeightedSample]) -> Option<[[f64; 3]; 2]> {
    if samples.len() < 3 {
        return None;
    }
    let rx = solve_axis_affine(samples, 0)?;
    let ry = solve_axis_affine(samples, 1)?;
    Some([rx, ry])
}

/// Maps a camera point through a fitted affine transform `[[ax, ay, a0], [bx, by, b0]]`.
#[must_use]
pub fn map_affine_point(m: [[f64; 3]; 2], p: Vec2) -> Vec2 {
    Vec2::new(
        m[0][0] * p.x + m[0][1] * p.y + m[0][2],
        m[1][0] * p.x + m[1][1] * p.y + m[1][2],
    )
}

/// Root-mean-square distance (projector pixels) between predicted and true corners.
#[must_use]
pub fn corner_rmse_px(predicted: &[Vec2], truth: &[Vec2]) -> f64 {
    let n = predicted.len().min(truth.len());
    if n == 0 {
        return 0.0;
    }
    let sq_sum: f64 = predicted[..n]
        .iter()
        .zip(&truth[..n])
        .map(|(a, b)| {
            let dx = a.x - b.x;
            let dy = a.y - b.y;
            dx * dx + dy * dy
        })
        .sum();
    let nf = u32::try_from(n).map_or(f64::from(u32::MAX), f64::from);
    (sq_sum / nf).sqrt()
}

/// Compares corner placement RMSE using legacy band weights versus per-reading error weights.
#[must_use]
pub fn compare_band_vs_error_rmse(
    corr: &Correspondence,
    error_layer: &Rgba,
    pixels: &[(u32, u32)],
    base_tol_px: f64,
    test_corners_cam: &[Vec2],
    true_corners_proj: &[Vec2],
) -> Option<WeightComparison> {
    let (band_samples, _) = collect_finder_samples(corr, None, pixels, base_tol_px);
    let (err_samples, _) = collect_finder_samples(corr, Some(error_layer), pixels, base_tol_px);
    let m_band = solve_weighted_affine(&band_samples)?;
    let m_err = solve_weighted_affine(&err_samples)?;
    let pred_band: Vec<Vec2> = test_corners_cam
        .iter()
        .map(|&p| map_affine_point(m_band, p))
        .collect();
    let pred_err: Vec<Vec2> = test_corners_cam
        .iter()
        .map(|&p| map_affine_point(m_err, p))
        .collect();
    let band_rmse_px = corner_rmse_px(&pred_band, true_corners_proj);
    let error_rmse_px = corner_rmse_px(&pred_err, true_corners_proj);
    Some(WeightComparison {
        band_rmse_px,
        error_rmse_px,
        improved: error_rmse_px < band_rmse_px,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::reading_error::{ReadingError, KIND_FIT};

    fn make_patch(
        w: u32,
        h: u32,
        bad_pixel: Option<(u32, u32, [f32; 2], ReadingError)>,
    ) -> (Correspondence, Rgba, Vec<(u32, u32)>) {
        let n = w as usize * h as usize;
        let mut proj = vec![[f32::NAN; 2]; n];
        let mut err_rgba = Rgba::new(w, h);
        let mut pixels = Vec::with_capacity(n);
        let good_err = ReadingError {
            sigma: [0.05, 0.05],
            wrong: 0.0,
            reason: KIND_FIT,
        }
        .encode();
        for y in 0..h {
            for x in 0..w {
                let i = y as usize * w as usize + x as usize;
                let cx = f64::from(x) + 0.5;
                let cy = f64::from(y) + 0.5;
                let tx = (10.0 + 2.0 * cx) as f32;
                let ty = (20.0 + 3.0 * cy) as f32;
                proj[i] = [tx, ty];
                err_rgba.set(x, y, good_err);
                pixels.push((x, y));
            }
        }
        if let Some((bx, by, bad_p, bad_e)) = bad_pixel {
            let i = by as usize * w as usize + bx as usize;
            proj[i] = bad_p;
            err_rgba.set(bx, by, bad_e.encode());
        }
        let corr = Correspondence {
            cam_w: w,
            cam_h: h,
            proj_w: 200,
            proj_h: 200,
            proj,
            confidence: vec![255; n],
            band: Vec::new(),
        };
        (corr, err_rgba, pixels)
    }

    #[test]
    fn scan_without_error_layer_matches_band_weights_bit_for_bit() {
        let (corr, _, pixels) = make_patch(4, 4, None);
        let (samples, stats) = collect_finder_samples(&corr, None, &pixels, 2.0);
        assert_eq!(stats.total_samples, 16);
        assert_eq!(stats.used_error_layer, 0);
        assert_eq!(stats.used_band_fallback, 16);
        let expected_w = Correspondence::band_weight(0);
        for s in &samples {
            assert_eq!(s.trust.weight[0].to_bits(), expected_w.to_bits());
            assert_eq!(s.trust.weight[1].to_bits(), expected_w.to_bits());
            assert_eq!(s.trust.limit, Limit::Round(2.0));
        }
    }

    #[test]
    fn bad_readings_with_honest_high_error_yield_corners_measurably_nearer_truth() {
        let bad_err = ReadingError {
            sigma: [25.0, 25.0],
            wrong: 0.5,
            reason: KIND_FIT,
        };
        let (corr, err_layer, pixels) =
            make_patch(5, 5, Some((4, 4, [150.0, 180.0], bad_err)));
        let corners_cam = [
            Vec2::new(0.5, 0.5),
            Vec2::new(4.5, 0.5),
            Vec2::new(4.5, 4.5),
            Vec2::new(0.5, 4.5),
        ];
        let corners_true: Vec<Vec2> = corners_cam
            .iter()
            .map(|c| Vec2::new(10.0 + 2.0 * c.x, 20.0 + 3.0 * c.y))
            .collect();
        let Some(cmp) = compare_band_vs_error_rmse(
            &corr,
            &err_layer,
            &pixels,
            2.0,
            &corners_cam,
            &corners_true,
        ) else {
            panic!("expected valid affine comparison");
        };
        assert!(
            cmp.improved && cmp.error_rmse_px < cmp.band_rmse_px * 0.05,
            "band_rmse={:.3} px, error_rmse={:.3} px",
            cmp.band_rmse_px,
            cmp.error_rmse_px
        );
    }

    #[test]
    fn per_axis_weights_downweight_only_noisy_axis() {
        let asym_err = ReadingError {
            sigma: [0.05, 10.0],
            wrong: 0.0,
            reason: KIND_FIT,
        };
        let (corr, err_layer, pixels) =
            make_patch(3, 3, Some((1, 1, [13.0, 24.5], asym_err)));
        let (samples, stats) = collect_finder_samples(&corr, Some(&err_layer), &pixels, 2.0);
        assert_eq!(stats.used_error_layer, 9);
        assert_eq!(stats.used_band_fallback, 0);
        let center = &samples[4];
        assert!(center.trust.weight[0] > center.trust.weight[1] * 100.0);
    }

    #[test]
    fn handles_empty_or_degenerate_samples_safely() {
        let (corr, _, _) = make_patch(3, 3, None);
        let (empty, stats) = collect_finder_samples(&corr, None, &[], 2.0);
        assert!(empty.is_empty());
        assert_eq!(stats.total_samples, 0);
        assert!(solve_weighted_affine(&empty).is_none());
        assert!(corner_rmse_px(&[], &[]).abs() < 1e-12);
    }
}