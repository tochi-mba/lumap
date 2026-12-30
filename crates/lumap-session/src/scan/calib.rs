//! Single-scan projective depth upgrade and Cauchy-loss refinement built on
//! [`lumap_vision::calib::upgrade`] and [`lumap_vision::calib::polish`].
//!
//! Fits the scan's two-view rule, room directions, and flat planes, checks [`Trust`], then
//! upgrades to an un-pinholed 3x3 projector matrix and refines planes jointly. Flat or parallel
//! walls fall back cleanly instead of producing invented depth.

use super::ScanData;
use lumap_core::geom::Vec2;
use lumap_vision::calib::directions::{
    extract_straight_lines, find_face_level, find_room_up, CameraIntrinsics,
};
use lumap_vision::calib::focal;
use lumap_vision::calib::polish::{polish_room, PolishReading, PolishState};
use lumap_vision::calib::trust::{self, FaceSeen, Knows, Trust};
use lumap_vision::calib::upgrade::{
    upgrade_from_trust, UpgradeError, UpgradedRoom, DEPTH_NOT_SURE, PARALLEL_FACES_REASON,
};
use lumap_vision::facets::Planes;
use lumap_vision::homography::{fit_relief_plane, TwoViewRule};
use lumap_vision::lens::{self, LensDistortion};
use lumap_vision::stereo_pose::MIN_POINTS;

/// Maximum number of largest flat faces inspected for single-scan depth.
const MAX_FACES: usize = 8;
/// Maximum correspondence readings passed into joint Cauchy polishing.
const MAX_POLISH_READINGS: usize = 240;
/// Minimum relief readings required on a face to estimate its plane vector `q`.
const MIN_FACE_READINGS: usize = 12;

/// Upgraded and jointly refined room geometry from a single scan.
#[derive(Debug, Clone, PartialEq)]
pub struct SingleScanDepth {
    /// Initial un-pinholed 3x3 projector upgrade from [`upgrade_from_trust`].
    pub upgraded: UpgradedRoom,
    /// Jointly refined projector matrix, epipole, and per-face plane vectors.
    pub polished: PolishState,
    /// Trust verdict that authorized this upgrade.
    pub trust: Trust,
}

/// Honest outcome of trying to recover 3D depth from one camera view.
#[derive(Debug, Clone, PartialEq)]
pub enum SingleScanOutcome {
    /// Depth was proved by multiple non-parallel faces and polished jointly.
    Known(Box<SingleScanDepth>),
    /// Multiple faces were seen, but depth could not be proved reliably.
    DepthUnsure(&'static str),
    /// The scan saw one flat wall or too few readings for single-view depth.
    FlatOrTooFew,
}

impl SingleScanOutcome {
    /// Plain-English short status heading when depth is unsure.
    #[must_use]
    pub const fn heading(&self) -> Option<&'static str> {
        match self {
            Self::DepthUnsure(_) => Some(DEPTH_NOT_SURE),
            Self::Known(_) | Self::FlatOrTooFew => None,
        }
    }

    /// Plain-English explanation and recovery step when depth is unsure.
    #[must_use]
    pub const fn reason(&self) -> Option<&'static str> {
        match self {
            Self::DepthUnsure(msg) => Some(msg),
            Self::Known(_) | Self::FlatOrTooFew => None,
        }
    }
}

fn sub3(a: [f64; 3], b: [f64; 3]) -> [f64; 3] {
    [a[0] - b[0], a[1] - b[1], a[2] - b[2]]
}

fn undistort_opt(lens: Option<&LensDistortion>, p: Vec2) -> Vec2 {
    lens.map_or(p, |l| l.undistort(p))
}

fn inside_polygon(p: Vec2, poly: &[Vec2]) -> bool {
    if poly.len() < 3 || !p.is_finite() {
        return false;
    }
    let mut inside = false;
    let mut j = poly.len() - 1;
    for (i, &pi) in poly.iter().enumerate() {
        let pj = poly[j];
        let crosses = (pi.y > p.y) != (pj.y > p.y);
        if crosses {
            let x_int = (pj.x - pi.x) * (p.y - pi.y) / (pj.y - pi.y) + pi.x;
            if p.x < x_int {
                inside = !inside;
            }
        }
        j = i;
    }
    inside
}

fn face_width_px(poly: &[Vec2]) -> f64 {
    let (mut lo, mut hi) = (f64::INFINITY, f64::NEG_INFINITY);
    for p in poly {
        if p.x.is_finite() {
            lo = lo.min(p.x);
            hi = hi.max(p.x);
        }
    }
    (hi - lo).max(0.0)
}

struct FittedFaces {
    qs: Vec<[f64; 3]>,
    orig_indices: Vec<usize>,
    readings: Vec<PolishReading>,
}

fn remap_fitted_readings(
    face_samples: Vec<Vec<(Vec2, f64)>>,
    raw_readings: Vec<PolishReading>,
) -> FittedFaces {
    let mut qs = Vec::new();
    let mut orig_indices = Vec::new();
    let mut remap = vec![None; face_samples.len()];
    for (orig, pts) in face_samples.into_iter().enumerate() {
        if pts.len() < MIN_FACE_READINGS {
            continue;
        }
        if let Some(q) = fit_relief_plane(&pts) {
            remap[orig] = Some(qs.len());
            qs.push(q);
            orig_indices.push(orig);
        }
    }
    let mut readings: Vec<PolishReading> = raw_readings
        .into_iter()
        .filter_map(|mut r| {
            let dense = (*remap.get(r.face)?)?;
            r.face = dense;
            Some(r)
        })
        .collect();
    if readings.len() > MAX_POLISH_READINGS {
        let stride = readings.len().div_ceil(MAX_POLISH_READINGS);
        readings = readings.into_iter().step_by(stride).collect();
    }
    FittedFaces {
        qs,
        orig_indices,
        readings,
    }
}

fn filter_readings_in_faces(
    readings: Vec<PolishReading>,
    orig_indices: &[usize],
    planes: &Planes,
    lens: Option<&LensDistortion>,
    camera: &CameraIntrinsics,
) -> Vec<PolishReading> {
    let polys: Vec<Vec<Vec<Vec2>>> = orig_indices
        .iter()
        .map(|&orig| {
            planes
                .faces
                .iter()
                .filter(|f| f.plane == orig && !f.outline.is_empty())
                .map(|f| f.outline.iter().map(|&v| undistort_opt(lens, v)).collect())
                .collect()
        })
        .collect();
    readings
        .into_iter()
        .filter(|r| {
            polys.get(r.face).is_some_and(|face_polys| {
                let p = camera.pixel(r.ray).unwrap_or(Vec2::ZERO);
                face_polys.iter().any(|poly| inside_polygon(p, poly))
            })
        })
        .collect()
}

fn fit_face_qs_and_readings(
    scan: &ScanData,
    rule: &TwoViewRule,
    lens: Option<&LensDistortion>,
    camera: &CameraIntrinsics,
    planes: &Planes,
    face_count: usize,
) -> FittedFaces {
    let mut face_samples: Vec<Vec<(Vec2, f64)>> = vec![Vec::new(); face_count];
    let mut raw_readings: Vec<PolishReading> = Vec::new();
    let step = (scan.corr.cam_w.max(1) / 48).max(1);
    for y in (0..scan.corr.cam_h).step_by(step as usize) {
        for x in (0..scan.corr.cam_w).step_by(step as usize) {
            let Some(plane_idx) = planes.at(x, y) else {
                continue;
            };
            if plane_idx >= face_count {
                continue;
            }
            let Some(proj) = scan.corr.get(x, y) else {
                continue;
            };
            let cam_u = undistort_opt(lens, Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5));
            let idx = y as usize * scan.corr.cam_w as usize + x as usize;
            let band = scan.corr.band.get(idx).copied().unwrap_or(0);
            let Some(relief) = rule.relief(cam_u, proj, band) else {
                continue;
            };
            if relief.misread || !relief.k.is_finite() {
                continue;
            }
            let ray = camera.ray(cam_u);
            if ray[2].abs() < 1e-6 {
                continue;
            }
            face_samples[plane_idx].push((Vec2::new(ray[0] / ray[2], ray[1] / ray[2]), relief.k));
            raw_readings.push(PolishReading {
                ray,
                proj,
                face: plane_idx,
                sigma_px: lumap_vision::correspondence::Correspondence::band_sigma(band).max(0.5),
            });
        }
    }
    remap_fitted_readings(face_samples, raw_readings)
}

fn honest_focal_error(known: Option<focal::FocalEstimate>) -> f64 {
    known.map_or(focal::GUESS_ERROR_SHARE, |e| {
        if e.error_share.is_finite() && e.error_share >= 0.0 {
            e.error_share
        } else {
            focal::GUESS_ERROR_SHARE
        }
    })
}

struct TrustContext {
    rule: TwoViewRule,
    planes: Planes,
    camera: CameraIntrinsics,
}

fn outcome_without_depth(knows: Knows) -> SingleScanOutcome {
    match knows {
        Knows::Disagrees(_) => SingleScanOutcome::DepthUnsure(knows.says()),
        Knows::FacesOnly | Knows::FacesUnchecked => {
            SingleScanOutcome::DepthUnsure(PARALLEL_FACES_REASON)
        }
        Knows::OneFlatWall | Knows::Nothing | Knows::Full | Knows::DepthUnsureTilt => {
            SingleScanOutcome::FlatOrTooFew
        }
    }
}

fn build_faces_seen(
    planes: &Planes,
    white: &lumap_vision::Gray,
    lens: Option<&LensDistortion>,
    camera: &CameraIntrinsics,
) -> (
    Option<lumap_vision::calib::directions::Direction3>,
    Vec<FaceSeen>,
) {
    if planes.faces.is_empty() {
        return (None, Vec::new());
    }
    let lines = extract_straight_lines(white, lens);
    let up = find_room_up(&lines, camera);
    let face_limit = planes.faces.len().min(MAX_FACES);
    let faces = planes.faces[..face_limit]
        .iter()
        .map(|face| {
            let outline: Vec<Vec2> = face
                .outline
                .iter()
                .map(|&p| undistort_opt(lens, p))
                .collect();
            let width = face_width_px(&outline);
            let level = up
                .as_ref()
                .and_then(|u| find_face_level(&lines, &outline, width, u, camera));
            FaceSeen {
                outline,
                upright: up.is_some(),
                level,
            }
        })
        .collect();
    (up, faces)
}

/// Fast faceless trust check that immediately classifies flat walls and sparse scans without
/// running plane fitting or straight-line extraction.
#[must_use]
pub fn quick_trust(scan: &ScanData, known: Option<focal::FocalEstimate>) -> Trust {
    let lens = scan.lens();
    let camera = CameraIntrinsics::with_lens(
        scan.corr.cam_w,
        scan.corr.cam_h,
        known.map(|e| e.focal_px),
        lens.as_ref(),
    );
    trust::judge(&trust::Scan {
        corr: &scan.corr,
        lens: lens.as_ref(),
        rule: None,
        camera,
        focal_error: honest_focal_error(known),
        up: None,
        faces: &[],
        last_time: None,
    })
}

fn evaluate_trust(
    scan: &ScanData,
    known: Option<focal::FocalEstimate>,
) -> (Trust, Option<TrustContext>) {
    let quick = quick_trust(scan, known);
    if quick.knows == Knows::OneFlatWall || quick.tested.readings < MIN_POINTS {
        return (quick, None);
    }
    let lens = scan.lens();
    let camera = CameraIntrinsics::with_lens(
        scan.corr.cam_w,
        scan.corr.cam_h,
        known.map(|e| e.focal_px),
        lens.as_ref(),
    );
    let focal_error = honest_focal_error(known);
    let rule = lens::fit_two_view_rule(&scan.corr, lens.as_ref());
    let planes = Planes::find(&scan.corr, lens.as_ref(), rule);
    let (up, faces_seen) = planes
        .as_ref()
        .map(|p| build_faces_seen(p, &scan.white, lens.as_ref(), &camera))
        .unwrap_or_default();
    let verdict = trust::judge(&trust::Scan {
        corr: &scan.corr,
        lens: lens.as_ref(),
        rule: rule.as_ref(),
        camera,
        focal_error,
        up: up.as_ref(),
        faces: &faces_seen,
        last_time: None,
    });
    let context = match (rule, planes) {
        (Some(rule), Some(planes)) => Some(TrustContext {
            rule,
            planes,
            camera,
        }),
        _ => None,
    };
    (verdict, context)
}

/// Judges how much `scan` can know of the room using its two-view rule, flat face outlines,
/// photo edge directions, and the camera's honest focal error.
#[must_use]
pub fn judge_scan_trust(scan: &ScanData, known: Option<focal::FocalEstimate>) -> Trust {
    evaluate_trust(scan, known).0
}

/// Attempts the single-scan projective upgrade (`upgrade_from_trust` + `polish_room`) on `scan`
/// using the camera's honest [`focal::FocalEstimate`] error share, always returning the computed
/// [`Trust`].
#[must_use]
pub fn try_single_scan_depth_with_lens(
    scan: &ScanData,
    known: Option<focal::FocalEstimate>,
) -> (SingleScanOutcome, Trust) {
    let (verdict, context) = evaluate_trust(scan, known);
    let Some(ctx) = context else {
        return (outcome_without_depth(verdict.knows), verdict);
    };
    if ctx.planes.flat.len() < 2 || ctx.planes.faces.len() < 2 || !verdict.knows.depth() {
        return (outcome_without_depth(verdict.knows), verdict);
    }
    let lens = scan.lens();
    let plane_count = ctx.planes.flat.len().min(MAX_FACES);
    let fitted = fit_face_qs_and_readings(
        scan,
        &ctx.rule,
        lens.as_ref(),
        &ctx.camera,
        &ctx.planes,
        plane_count,
    );
    let sample_ray = ctx.camera.ray(Vec2::new(ctx.camera.cx, ctx.camera.cy));
    let upgraded = match upgrade_from_trust(&ctx.rule, ctx.camera, &verdict, &fitted.qs, sample_ray)
    {
        Ok(room) => room,
        Err(UpgradeError::DepthNotSure(msg)) => {
            return (SingleScanOutcome::DepthUnsure(msg), verdict);
        }
        Err(UpgradeError::BadIntrinsics) => return (SingleScanOutcome::FlatOrTooFew, verdict),
    };
    let normals: Vec<[f64; 3]> = fitted
        .qs
        .iter()
        .map(|&q| sub3(q, upgraded.infinity))
        .collect();
    let valid_readings = filter_readings_in_faces(
        fitted.readings,
        &fitted.orig_indices,
        &ctx.planes,
        lens.as_ref(),
        &ctx.camera,
    );
    let initial = PolishState {
        projector_matrix: upgraded.projector_matrix,
        epipole: upgraded.epipole,
        normals,
    };
    let polished = polish_room(&initial, &valid_readings, &[]);
    (
        SingleScanOutcome::Known(Box::new(SingleScanDepth {
            upgraded,
            polished,
            trust: verdict,
        })),
        verdict,
    )
}

/// Attempts the single-scan projective upgrade (`upgrade_from_trust` + `polish_room`) on `scan`.
#[must_use]
pub fn try_single_scan_depth(scan: &ScanData, focal_px: Option<f64>) -> SingleScanOutcome {
    let known = focal_px.map(|f| focal::FocalEstimate {
        focal_px: f,
        error_share: 0.02,
        source: focal::FocalSource::TurnedPhone,
        k1: None,
    });
    try_single_scan_depth_with_lens(scan, known).0
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumap_vision::correspondence::Correspondence;
    use lumap_vision::{Gray, Rgba};

    #[test]
    fn flat_single_scan_reports_flat_or_too_few() {
        let (w, h) = (96u32, 54u32);
        let corr = Correspondence {
            cam_w: w,
            cam_h: h,
            proj_w: w,
            proj_h: h,
            proj: (0..h)
                .flat_map(|y| (0..w).map(move |x| [x as f32, y as f32]))
                .collect(),
            confidence: vec![200; (w * h) as usize],
            band: Vec::new(),
        };
        let grey = |v| Gray::from_fn(w, h, |_, _| v);
        let scan = ScanData::build(
            "left",
            std::env::temp_dir().join("lumap-calib-flat-test"),
            "Cam",
            corr,
            grey(200),
            grey(20),
            &Rgba::new(w, h),
            &lumap_vision::graycode::ScanStats::default(),
        );
        let (outcome, verdict) = try_single_scan_depth_with_lens(&scan, None);
        assert_eq!(outcome, SingleScanOutcome::FlatOrTooFew);
        assert_eq!(verdict.knows, Knows::OneFlatWall);
        assert_eq!(judge_scan_trust(&scan, None), verdict);
        assert_eq!(
            try_single_scan_depth(&scan, None),
            SingleScanOutcome::FlatOrTooFew
        );
        let unsure = SingleScanOutcome::DepthUnsure(PARALLEL_FACES_REASON);
        assert_eq!(unsure.heading(), Some(DEPTH_NOT_SURE));
        assert_eq!(unsure.reason(), Some(PARALLEL_FACES_REASON));
    }

    #[test]
    fn honest_focal_error_falls_back_to_guess_share_when_missing_or_invalid() {
        assert!((honest_focal_error(None) - focal::GUESS_ERROR_SHARE).abs() < 1e-12);
        let nan_est = focal::FocalEstimate {
            focal_px: 800.0,
            error_share: f64::NAN,
            source: focal::FocalSource::TurnedPhone,
            k1: None,
        };
        assert!((honest_focal_error(Some(nan_est)) - focal::GUESS_ERROR_SHARE).abs() < 1e-12);
        let neg_est = focal::FocalEstimate {
            error_share: -0.1,
            ..nan_est
        };
        assert!((honest_focal_error(Some(neg_est)) - focal::GUESS_ERROR_SHARE).abs() < 1e-12);
        let real_est = focal::FocalEstimate {
            error_share: 0.047,
            ..nan_est
        };
        assert!((honest_focal_error(Some(real_est)) - 0.047).abs() < 1e-12);
    }

    #[test]
    fn outcome_without_depth_keeps_disagreement_and_flat_distinction() {
        let disagrees = Knows::Disagrees(trust::Disagreement::FaceOffItsEdges);
        assert_eq!(
            outcome_without_depth(disagrees),
            SingleScanOutcome::DepthUnsure(disagrees.says())
        );
        assert_eq!(
            outcome_without_depth(Knows::FacesUnchecked),
            SingleScanOutcome::DepthUnsure(PARALLEL_FACES_REASON)
        );
        assert_eq!(
            outcome_without_depth(Knows::FacesOnly),
            SingleScanOutcome::DepthUnsure(PARALLEL_FACES_REASON)
        );
        assert_eq!(
            outcome_without_depth(Knows::OneFlatWall),
            SingleScanOutcome::FlatOrTooFew
        );
        assert_eq!(
            outcome_without_depth(Knows::Nothing),
            SingleScanOutcome::FlatOrTooFew
        );
    }

    #[test]
    fn remap_fitted_readings_drops_sparse_face_and_remaps_later_indices() {
        let samples_for = |a: f64, b: f64, c: f64, count: usize| -> Vec<(Vec2, f64)> {
            (0..count)
                .map(|i| {
                    let u = f64::from((i % 4) as u32) * 0.1 - 0.15;
                    let v = f64::from((i / 4) as u32) * 0.1 - 0.15;
                    (Vec2::new(u, v), a * u + b * v + c)
                })
                .collect()
        };
        let reading = |face: usize| PolishReading {
            ray: [0.0, 0.0, 1.0],
            proj: Vec2::new(10.0, 20.0),
            face,
            sigma_px: 0.5,
        };
        let face_samples = vec![
            samples_for(0.0, 0.0, 0.2, 3),   // skipped: too few
            samples_for(0.5, 0.0, 0.3, 16),  // becomes dense 0
            samples_for(0.0, -0.4, 0.6, 16), // becomes dense 1
        ];
        let raw = vec![reading(0), reading(1), reading(2)];
        let fitted = remap_fitted_readings(face_samples, raw);
        assert_eq!(fitted.qs.len(), 2);
        assert_eq!(fitted.orig_indices, vec![1, 2]);
        assert_eq!(
            fitted.readings.iter().map(|r| r.face).collect::<Vec<_>>(),
            vec![0, 1]
        );
    }
}
