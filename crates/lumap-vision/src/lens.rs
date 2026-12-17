//! Radial lens distortion estimation from a projector structured-light scan of a flat wall,
//! with zero checkerboard calibration needed.
//!
//! Straight projector rows and columns on a flat wall must decode onto a planar homography in
//! undistorted camera space. Searching a two-parameter Brown-Conrady radial model `(k1, k2)` to
//! minimise observed camera reprojection residual removes wide-angle barrel or pincushion bend so
//! homography-based tools (outline fitting, drift shift, and wall-plane fits) stay accurate.

use crate::correspondence::Correspondence;
use crate::homography;
use lumap_core::geom::Vec2;

/// Two-term radial lens distortion model centered near the optical center of the camera frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LensDistortion {
    /// Quadratic radial distortion coefficient (`< 0` barrel, `> 0` pincushion).
    pub k1: f64,
    /// Quartic radial distortion coefficient.
    pub k2: f64,
    /// Distortion centre X in camera pixels.
    pub cx: f64,
    /// Distortion centre Y in camera pixels.
    pub cy: f64,
    /// Radius normalisation scale in camera pixels (`max(cam_w, cam_h) * 0.5`).
    pub scale: f64,
}

impl LensDistortion {
    /// Zero-distortion identity model for a camera image of size `cam_w x cam_h`.
    #[must_use]
    pub fn identity(cam_w: u32, cam_h: u32) -> Self {
        let w = f64::from(cam_w.max(1));
        let h = f64::from(cam_h.max(1));
        Self {
            k1: 0.0,
            k2: 0.0,
            cx: w * 0.5,
            cy: h * 0.5,
            scale: w.max(h) * 0.5,
        }
    }

    /// True when both radial coefficients are negligibly small.
    #[must_use]
    pub fn is_identity(&self) -> bool {
        self.k1.abs() < 1e-6 && self.k2.abs() < 1e-6
    }

    /// Applies radial distortion to an ideal (undistorted) camera coordinate.
    #[must_use]
    pub fn distort(&self, p: Vec2) -> Vec2 {
        if !p.is_finite() || self.scale <= 1e-9 || self.is_identity() {
            return p;
        }
        let xn = (p.x - self.cx) / self.scale;
        let yn = (p.y - self.cy) / self.scale;
        let r2 = (xn * xn + yn * yn).min(16.0);
        let factor = (1.0 + self.k1 * r2 + self.k2 * r2 * r2).max(0.05);
        Vec2::new(
            self.cx + xn * factor * self.scale,
            self.cy + yn * factor * self.scale,
        )
    }

    /// Removes radial distortion from an observed camera coordinate via 1D Newton-Raphson.
    #[must_use]
    pub fn undistort(&self, p: Vec2) -> Vec2 {
        if !p.is_finite() || self.scale <= 1e-9 || self.is_identity() {
            return p;
        }
        let xdn = (p.x - self.cx) / self.scale;
        let ydn = (p.y - self.cy) / self.scale;
        let rd = xdn.hypot(ydn);
        if !rd.is_finite() || rd < 1e-12 {
            return p;
        }
        let mut r = rd.min(4.0);
        for _ in 0..7 {
            let r2 = r * r;
            let f = r * (1.0 + self.k1 * r2 + self.k2 * r2 * r2) - rd;
            let df = (1.0 + 3.0 * self.k1 * r2 + 5.0 * self.k2 * r2 * r2).max(0.1);
            r = (r - f / df).clamp(0.0, 4.0);
        }
        let ratio = r / rd;
        Vec2::new(
            self.cx + xdn * ratio * self.scale,
            self.cy + ydn * ratio * self.scale,
        )
    }
}

/// Result of estimating [`LensDistortion`] from a structured-light correspondence map.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LensFit {
    /// Best-fit radial distortion model (or identity when undistortion gave no improvement).
    pub lens: LensDistortion,
    /// Planar homography RMS residual in observed camera pixels before undistortion.
    pub rms_before: f64,
    /// Planar homography RMS residual in observed camera pixels after applying `lens`.
    pub rms_after: f64,
    /// Number of correspondence samples used for fitting.
    pub samples: usize,
}

fn evaluate_rms(
    pairs: &[(Vec2, Vec2)],
    weights: &[f64],
    base: LensDistortion,
    k1: f64,
    k2: f64,
) -> Option<f64> {
    let lens = LensDistortion { k1, k2, ..base };
    let mut cam_to_proj = Vec::with_capacity(pairs.len());
    for &(cam, proj) in pairs {
        let u = lens.undistort(cam);
        if !u.is_finite() {
            return None;
        }
        cam_to_proj.push((proj, u));
    }
    let h = homography::fit_weighted(&cam_to_proj, weights)?;
    let mut err_sq = 0.0;
    let mut w_sum = 0.0;
    for (&(cam, proj), &w) in pairs.iter().zip(weights) {
        let u_pred = h.map(proj)?;
        let d_pred = lens.distort(u_pred);
        if !d_pred.is_finite() {
            return None;
        }
        let dx = d_pred.x - cam.x;
        let dy = d_pred.y - cam.y;
        err_sq += w * (dx * dx + dy * dy);
        w_sum += w;
    }
    (w_sum > 0.0).then(|| (err_sq / w_sum).sqrt())
}

fn filter_dominant_wall(
    clean: &Correspondence,
    pairs: Vec<(Vec2, Vec2)>,
    weights: Vec<f64>,
    tols: &[f64],
) -> (Vec<(Vec2, Vec2)>, Vec<f64>) {
    let diag = f64::from(clean.cam_w.max(clean.cam_h));
    let reversed: Vec<(Vec2, Vec2)> = pairs.iter().map(|&(cam, proj)| (proj, cam)).collect();
    if let Some((_, inliers)) = homography::ransac_weighted(
        &reversed,
        &weights,
        tols,
        &homography::RansacSettings {
            threshold: (diag * 0.045).max(8.0),
            iterations: 120,
            seed: 7,
        },
    ) {
        let mut f_pairs = Vec::new();
        let mut f_weights = Vec::new();
        for ((&p, &w), keep) in pairs.iter().zip(&weights).zip(inliers) {
            if keep {
                f_pairs.push(p);
                f_weights.push(w);
            }
        }
        if f_pairs.len() >= 24 {
            return (f_pairs, f_weights);
        }
    }
    (pairs, weights)
}

/// Fits a camera's radial distortion `(k1, k2)` directly from a structured-light [`Correspondence`].
#[must_use]
pub fn fit_from_scan(corr: &Correspondence) -> Option<LensFit> {
    let clean = corr.clean();
    let step_x = (clean.cam_w / 28).max(2);
    let step_y = (clean.cam_h / 20).max(2);
    let diag = f64::from(clean.cam_w.max(clean.cam_h));
    let base_tol = (diag * 0.045).max(8.0);
    let mut all_pairs = Vec::new();
    let mut all_weights = Vec::new();
    let mut all_tols = Vec::new();
    for y in (0..clean.cam_h).step_by(step_y as usize) {
        for x in (0..clean.cam_w).step_by(step_x as usize) {
            if let Some(proj) = clean.get(x, y) {
                if clean.agrees(x, y, proj) {
                    let b = clean.band(y as usize * clean.cam_w as usize + x as usize);
                    all_pairs.push((Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5), proj));
                    all_weights.push(Correspondence::band_weight(b));
                    all_tols.push(if b > 0 {
                        base_tol.max(Correspondence::band_tolerance(b))
                    } else {
                        base_tol
                    });
                }
            }
        }
    }
    if all_pairs.len() < 24 {
        return None;
    }

    let base = LensDistortion::identity(clean.cam_w, clean.cam_h);
    let (active_pairs, active_weights) =
        filter_dominant_wall(&clean, all_pairs, all_weights, &all_tols);

    let rms_before = evaluate_rms(&active_pairs, &active_weights, base, 0.0, 0.0)?;
    let mut best_k1 = 0.0_f64;
    let mut best_k2 = 0.0_f64;
    let mut best_rms = rms_before;

    for &k1 in &[-0.48, -0.32, -0.18, -0.08, 0.0, 0.08, 0.18, 0.32, 0.48] {
        for &k2 in &[-0.12, 0.0, 0.12] {
            if let Some(rms) = evaluate_rms(&active_pairs, &active_weights, base, k1, k2) {
                if rms < best_rms {
                    best_rms = rms;
                    best_k1 = k1;
                    best_k2 = k2;
                }
            }
        }
    }

    // Fine coordinate pattern search around the best coarse seed.
    let mut step1 = 0.08;
    let mut step2 = 0.06;
    for _ in 0..7 {
        let mut improved = false;
        for &(d1, d2) in &[
            (step1, 0.0),
            (-step1, 0.0),
            (0.0, step2),
            (0.0, -step2),
            (step1, step2),
            (-step1, -step2),
        ] {
            let c1 = (best_k1 + d1).clamp(-0.65, 0.65);
            let c2 = (best_k2 + d2).clamp(-0.35, 0.35);
            if let Some(rms) = evaluate_rms(&active_pairs, &active_weights, base, c1, c2) {
                if rms + 1e-6 < best_rms {
                    best_rms = rms;
                    best_k1 = c1;
                    best_k2 = c2;
                    improved = true;
                }
            }
        }
        if !improved {
            step1 *= 0.5;
            step2 *= 0.5;
        }
    }

    if rms_before - best_rms < 0.12 {
        return Some(LensFit {
            lens: base,
            rms_before,
            rms_after: rms_before,
            samples: active_pairs.len(),
        });
    }

    Some(LensFit {
        lens: LensDistortion {
            k1: best_k1,
            k2: best_k2,
            ..base
        },
        rms_before,
        rms_after: best_rms,
        samples: active_pairs.len(),
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::expect_used)]
mod tests {
    use super::*;
    use lumap_core::geom::Homography;

    #[test]
    fn distort_and_undistort_round_trip() {
        let lens = LensDistortion {
            k1: -0.25,
            k2: 0.05,
            cx: 320.0,
            cy: 180.0,
            scale: 320.0,
        };
        for y in (20..340).step_by(40) {
            for x in (20..620).step_by(40) {
                let p = Vec2::new(f64::from(x), f64::from(y));
                let back = lens.undistort(lens.distort(p));
                assert!(
                    back.distance(p) < 1e-4,
                    "round-trip drift at {p:?}: {back:?}"
                );
            }
        }
    }

    #[test]
    fn synthetic_barrel_distorted_scan_straightens_within_half_pixel() {
        let (cw, ch, pw, ph) = (320u32, 180u32, 640u32, 360u32);
        let wall_in_cam = [
            Vec2::new(40.0, 20.0),
            Vec2::new(285.0, 14.0),
            Vec2::new(290.0, 166.0),
            Vec2::new(35.0, 158.0),
        ];
        let proj_corners = [
            Vec2::new(0.0, 0.0),
            Vec2::new(f64::from(pw), 0.0),
            Vec2::new(f64::from(pw), f64::from(ph)),
            Vec2::new(0.0, f64::from(ph)),
        ];
        let ideal_cam_to_proj = Homography::from_points(wall_in_cam, proj_corners).unwrap();
        let true_lens = LensDistortion {
            k1: -0.25,
            k2: 0.05,
            cx: f64::from(cw) * 0.5,
            cy: f64::from(ch) * 0.5,
            scale: f64::from(cw.max(ch)) * 0.5,
        };

        let mut proj = vec![[f32::NAN, f32::NAN]; (cw * ch) as usize];
        for y in 0..ch {
            for x in 0..cw {
                let cam_obs = Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
                let cam_ideal = true_lens.undistort(cam_obs);
                if let Some(p) = ideal_cam_to_proj.map(cam_ideal) {
                    if (0.0..f64::from(pw)).contains(&p.x) && (0.0..f64::from(ph)).contains(&p.y) {
                        proj[y as usize * cw as usize + x as usize] = [p.x as f32, p.y as f32];
                    }
                }
            }
        }

        let corr = Correspondence {
            cam_w: cw,
            cam_h: ch,
            proj_w: pw,
            proj_h: ph,
            confidence: vec![255; proj.len()],
            band: Vec::new(),
            proj,
        };

        let fit = fit_from_scan(&corr).expect("fit_from_scan succeeds");
        assert!(
            fit.rms_before > 1.5,
            "expected pre-fit barrel residual > 1.5 px, got {}",
            fit.rms_before
        );
        assert!(
            fit.rms_after < 0.5,
            "expected post-fit residual < 0.5 px, got {}",
            fit.rms_after
        );
        assert!(!fit.lens.is_identity());

        // Also check homography::fit_undistorted straightens camera->projector within 0.5 px.
        let mut pairs = Vec::new();
        for y in (30..150).step_by(20) {
            for x in (50..270).step_by(20) {
                if let Some(p) = corr.get(x, y) {
                    pairs.push((Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5), p));
                }
            }
        }
        let h = homography::fit_undistorted(&pairs, &fit.lens).unwrap();
        for &(cam, expected_proj) in &pairs {
            let mapped = h.map(fit.lens.undistort(cam)).unwrap();
            assert!(
                mapped.distance(expected_proj) < 0.5,
                "undistorted homography error {} px",
                mapped.distance(expected_proj)
            );
        }
    }
}
