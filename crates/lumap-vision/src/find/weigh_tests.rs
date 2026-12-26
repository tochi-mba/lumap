//! Error-weighted plane carry tests for found surfaces.
#![allow(clippy::unwrap_used)]

use super::*;
use crate::reading_error::{ReadingError, KIND_FIT, KIND_OLD};

const CAM: (u32, u32) = (320, 180);
const PROJ: (u32, u32) = (640, 360);

fn leaning() -> Homography {
    let (w, h) = (f64::from(PROJ.0), f64::from(PROJ.1));
    Homography::from_points(
        [
            Vec2::new(40.0, 24.0),
            Vec2::new(288.0, 14.0),
            Vec2::new(296.0, 166.0),
            Vec2::new(32.0, 146.0),
        ],
        [
            Vec2::new(0.0, 0.0),
            Vec2::new(w, 0.0),
            Vec2::new(w, h),
            Vec2::new(0.0, h),
        ],
    )
    .unwrap()
}

fn outline_quad() -> [Vec2; 4] {
    [
        Vec2::new(80.0, 44.0),
        Vec2::new(220.0, 40.0),
        Vec2::new(224.0, 130.0),
        Vec2::new(76.0, 126.0),
    ]
}

fn legacy_plane(found: &[(Vec2, Vec2, u8, usize)], map: &Correspondence) -> (Homography, f64) {
    let every = found.len().div_ceil(READINGS).max(1);
    let some: Vec<&(Vec2, Vec2, u8, usize)> = found.iter().step_by(every).collect();
    let near = (f64::from(map.proj_w.max(map.proj_h)) * 0.002).max(3.0);
    let pairs: Vec<(Vec2, Vec2)> = some.iter().map(|r| (r.0, r.1)).collect();
    let weights: Vec<f64> = some
        .iter()
        .map(|r| Correspondence::band_weight(r.2))
        .collect();
    let limits: Vec<f64> = some
        .iter()
        .map(|r| near.max(Correspondence::band_width(r.2) * 0.75))
        .collect();
    let settings = RansacSettings {
        threshold: near,
        iterations: 200,
        seed: 7,
    };
    let (plane, fits) = homography::ransac_weighted(&pairs, &weights, &limits, &settings).unwrap();
    let all: f64 = weights.iter().sum();
    let on: f64 = weights
        .iter()
        .zip(&fits)
        .filter(|(_, ok)| **ok)
        .map(|(w, _)| w)
        .sum();
    (plane, on / all.max(1e-9))
}

fn synthetic(
    off: [f64; 2],
    bad_sigma: [f64; 2],
    bad_wrong: f64,
    bad_reason: u8,
    bands: bool,
) -> (Correspondence, Rgba, Homography) {
    let truth = leaning();
    let n = (CAM.0 * CAM.1) as usize;
    let mut proj = Vec::with_capacity(n);
    let mut band = if bands {
        Vec::with_capacity(n)
    } else {
        Vec::new()
    };
    let mut data = Vec::with_capacity(n * 4);
    for y in 0..CAM.1 {
        for x in 0..CAM.0 {
            let c = Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
            let p = truth.map(c).unwrap();
            let lit =
                (0.0..f64::from(PROJ.0)).contains(&p.x) && (0.0..f64::from(PROJ.1)).contains(&p.y);
            if !lit {
                proj.push([f32::NAN; 2]);
                if bands {
                    band.push(0);
                }
                data.extend([0u8; 4]);
                continue;
            }
            let jitter = f64::from((x * 7 + y * 13) % 5) * 0.05 - 0.1;
            let in_bad_patch = x < 126;
            let (miss, err) = if in_bad_patch {
                (
                    off,
                    ReadingError {
                        sigma: bad_sigma,
                        wrong: bad_wrong,
                        reason: bad_reason,
                    },
                )
            } else {
                (
                    [jitter, -jitter],
                    ReadingError {
                        sigma: [0.1, 0.1],
                        wrong: 0.0,
                        reason: KIND_FIT,
                    },
                )
            };
            proj.push([(p.x + miss[0]) as f32, (p.y + miss[1]) as f32]);
            if bands {
                band.push(((x + y) % 5) as u8);
            }
            data.extend(err.encode());
        }
    }
    let corr = Correspondence {
        cam_w: CAM.0,
        cam_h: CAM.1,
        proj_w: PROJ.0,
        proj_h: PROJ.1,
        confidence: vec![255; n],
        band,
        proj,
    };
    let layer = Rgba {
        width: CAM.0,
        height: CAM.1,
        data,
    };
    (corr, layer, truth)
}

fn corner_rms(points: &[Vec2], outline: &[Vec2], truth: &Homography) -> f64 {
    let sum: f64 = points
        .iter()
        .zip(outline)
        .map(|(got, cam)| got.distance(truth.map(*cam).unwrap()).powi(2))
        .sum();
    (sum / outline.len() as f64).sqrt()
}

fn samples_inside(outline: &[Vec2], map: &Correspondence) -> Vec<(Vec2, Vec2, u8, usize)> {
    places(&grown(outline, 0.94), (map.cam_w, map.cam_h))
        .into_iter()
        .filter_map(|(x, y)| {
            let at = Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
            let i = (y * map.cam_w + x) as usize;
            Some((at, map.get(x, y)?, map.band(i), i))
        })
        .collect()
}

#[test]
fn without_errors_or_with_old_layer_plane_and_corners_match_band_fit_bit_for_bit() {
    let (corr, _, _) = synthetic([0.8, -0.5], [1.0, 1.0], 0.0, KIND_OLD, true);
    let outline = outline_quad();
    let found = samples_inside(&outline, &corr);
    let (legacy_h, legacy_on) = legacy_plane(&found, &corr);
    let (none_h, none_on) = plane_with_errors(&found, &corr, None).unwrap();

    for (a, b) in legacy_h.matrix().0.iter().zip(none_h.matrix().0.iter()) {
        assert_eq!(a.to_bits(), b.to_bits());
    }
    assert_eq!(legacy_on.to_bits(), none_on.to_bits());

    let old_layer = Rgba {
        width: corr.cam_w,
        height: corr.cam_h,
        data: ReadingError::from_band(0)
            .encode()
            .repeat((corr.cam_w * corr.cam_h) as usize),
    };
    let (old_h, old_on) = plane_with_errors(&found, &corr, Some(&old_layer)).unwrap();
    for (a, b) in legacy_h.matrix().0.iter().zip(old_h.matrix().0.iter()) {
        assert_eq!(a.to_bits(), b.to_bits());
    }
    assert_eq!(legacy_on.to_bits(), old_on.to_bits());

    let carried_none = carry_with_errors(&outline, &corr, None).unwrap();
    let carried_old = carry_with_errors(&outline, &corr, Some(&old_layer)).unwrap();
    assert_eq!(carried_none.placed.to_bits(), carried_old.placed.to_bits());
    assert_eq!(
        carried_none.on_plane.to_bits(),
        carried_old.on_plane.to_bits()
    );
    for (a, b) in carried_none.points.iter().zip(&carried_old.points) {
        assert_eq!(a.x.to_bits(), b.x.to_bits());
        assert_eq!(a.y.to_bits(), b.y.to_bits());
    }
}

#[test]
fn error_weighted_carry_places_corners_nearer_truth_than_bands() {
    let (corr, layer, truth) = synthetic([1.6, -1.2], [5.0, 5.0], 0.0, KIND_FIT, false);
    let outline = outline_quad();
    let by_bands = carry_with_errors(&outline, &corr, None).unwrap();
    let by_errors = carry_with_errors(&outline, &corr, Some(&layer)).unwrap();

    let band_err = corner_rms(&by_bands.points, &outline, &truth);
    let error_err = corner_rms(&by_errors.points, &outline, &truth);
    assert!(
        error_err * 3.0 < band_err && error_err < 0.35,
        "expected error-weighted corners much closer to truth: \
         by_errors={error_err:.4} px vs by_bands={band_err:.4} px"
    );
}

#[test]
fn error_weighted_carry_downweights_readings_flagged_as_likely_wrong() {
    let (corr, layer, truth) = synthetic([1.6, -1.2], [0.2, 0.2], 0.95, KIND_FIT, false);
    let outline = outline_quad();
    let by_bands = carry_with_errors(&outline, &corr, None).unwrap();
    let by_errors = carry_with_errors(&outline, &corr, Some(&layer)).unwrap();

    let band_err = corner_rms(&by_bands.points, &outline, &truth);
    let error_err = corner_rms(&by_errors.points, &outline, &truth);
    assert!(
        error_err * 1.5 < band_err && error_err < 1.1,
        "expected wrong-probability down-weighting closer to truth: \
         by_errors={error_err:.4} px vs by_bands={band_err:.4} px"
    );
    let (corr_99, layer_99, truth_99) =
        synthetic([1.6, -1.2], [0.2, 0.2], 0.99, KIND_FIT, false);
    let by_errors_99 = carry_with_errors(&outline, &corr_99, Some(&layer_99)).unwrap();
    let error_err_99 = corner_rms(&by_errors_99.points, &outline, &truth_99);
    assert!(
        error_err_99 < 0.15,
        "expected near-certain misreads (0.99) dropped to < 0.15 px, got {error_err_99:.4} px"
    );
}
