//! A plane fitted by every reading's own error lies nearer the truth than one fitted by bands:
//! on made readings where the bad ones are known, and on the drawn rooms through the decoder.
#![allow(clippy::unwrap_used)]

use super::tests::{room, ROOMS};
use super::*;
use crate::homography::{ransac_trusted, RansacSettings};
use crate::screen::{wall_with_errors, wall_with_lens};
use lumap_core::geom::{Homography, Vec2};

const CAM: (u32, u32) = (320, 180);
const PROJ: (u32, u32) = (640, 360);

/// A projector aimed at the wall from the side.
fn leaning() -> Homography {
    let (w, h) = (f64::from(PROJ.0), f64::from(PROJ.1));
    Homography::from_points(
        [
            Vec2::new(40.0, 30.0),
            Vec2::new(290.0, 12.0),
            Vec2::new(300.0, 170.0),
            Vec2::new(30.0, 140.0),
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

/// A scan of that wall with an error picture. Camera pixels left of 110 (about a quarter of the
/// wall) are off by `off` and say `sigma`; the rest are off by at most 0.1 px and say 0.1. No
/// reading has a band, so by bands all count alike.
fn made(off: [f64; 2], sigma: [f64; 2]) -> (Correspondence, Rgba) {
    let truth = leaning();
    let (mut proj, mut layer) = (Vec::new(), Vec::new());
    for y in 0..CAM.1 {
        for x in 0..CAM.0 {
            let c = Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
            let p = truth.map(c).unwrap();
            let lit =
                (0.0..f64::from(PROJ.0)).contains(&p.x) && (0.0..f64::from(PROJ.1)).contains(&p.y);
            if !lit {
                proj.push([f32::NAN; 2]);
                layer.extend([0u8; 4]);
                continue;
            }
            let jitter = f64::from((x * 7 + y * 13) % 5) * 0.05 - 0.1;
            let (miss, says) = if x < 110 {
                (off, sigma)
            } else {
                ([jitter, -jitter], [0.1; 2])
            };
            proj.push([(p.x + miss[0]) as f32, (p.y + miss[1]) as f32]);
            layer.extend(
                ReadingError {
                    sigma: says,
                    wrong: 0.0,
                    reason: KIND_FIT,
                }
                .encode(),
            );
        }
    }
    let corr = Correspondence {
        cam_w: CAM.0,
        cam_h: CAM.1,
        proj_w: PROJ.0,
        proj_h: PROJ.1,
        confidence: vec![255; proj.len()],
        band: Vec::new(),
        proj,
    };
    let layer = Rgba {
        width: CAM.0,
        height: CAM.1,
        data: layer,
    };
    (corr, layer)
}

/// How far `map` lies from the truth over the wall, root mean square, projector pixels.
fn miss(map: &Homography, at: impl Iterator<Item = (Vec2, Vec2)>) -> f64 {
    let (mut sum, mut n) = (0.0, 0.0);
    for (c, want) in at {
        sum += map.map(c).unwrap().distance(want).powi(2);
        n += 1.0;
    }
    f64::sqrt(sum / n)
}

fn over_the_wall(truth: &Homography) -> impl Iterator<Item = (Vec2, Vec2)> + '_ {
    (0..15).flat_map(move |j| {
        (0..20).filter_map(move |i| {
            let c = Vec2::new(45.0 + f64::from(i) * 12.5, 32.0 + f64::from(j) * 7.5);
            truth.map(c).map(|p| (c, p))
        })
    })
}

#[test]
fn a_bad_quarter_that_says_so_no_longer_bends_the_wall() {
    // 2 px is inside what any reading may miss the wall by (0.6 % of 640 is 3.8), so the search
    // cannot throw the bad quarter out: only the weights can keep it from pulling.
    // Measured 2026-12-22: 1.303 px by bands, 0.432 px by errors.
    let (corr, layer) = made([2.0, -2.0], [2.5; 2]);
    let truth = leaning();
    let by_band = miss(
        &wall_with_lens(&corr, None).unwrap().map,
        over_the_wall(&truth),
    );
    let by_error = miss(
        &wall_with_errors(&corr, None, Some(&layer)).unwrap().map,
        over_the_wall(&truth),
    );
    assert!(by_band > 0.5, "the bad quarter must pull: {by_band:.3}");
    assert!(
        by_error < by_band / 2.0,
        "{by_error:.3} px by errors, {by_band:.3} by bands"
    );
}

#[test]
fn a_reading_unsure_across_still_counts_down() {
    // Every reading of the top half is lost across (20 px off) and right down. With one weight
    // for both axes the top half has to be thrown away whole or believed whole.
    // Measured 2026-12-22: 0.0005 px off down with a weight an axis, 0.0030 px with one.
    let truth = leaning();
    let (mut pairs, mut each, mut worse) = (Vec::new(), Vec::new(), Vec::new());
    for (k, (c, p)) in over_the_wall(&truth).enumerate() {
        let top = c.y < 85.0;
        // Right down to 0.3 px, all of them, by a fixed pattern.
        let down = f64::from((k * 7 % 11) as u32) * 0.06 - 0.3;
        let across = if top { [20.0, -20.0, 12.0][k % 3] } else { 0.0 };
        pairs.push((c, p + Vec2::new(across, if top { 0.0 } else { down })));
        let s = if top { [20.0, 0.1] } else { [0.3, 0.3] };
        let w = s.map(|s: f64| 1.0 / (s * s));
        each.push(PairTrust {
            weight: w,
            limit: Limit::Axes([60.0, 3.0]),
        });
        worse.push(PairTrust {
            weight: [w[0].min(w[1]); 2],
            limit: Limit::Axes([60.0, 3.0]),
        });
    }
    let settings = RansacSettings::default();
    let down = |trust: &[PairTrust]| {
        let (h, _) = ransac_trusted(&pairs, trust, &settings).unwrap();
        let (mut sum, mut n) = (0.0, 0.0);
        for (c, p) in over_the_wall(&truth).filter(|(c, _)| c.y < 85.0) {
            sum += (h.map(c).unwrap().y - p.y).powi(2);
            n += 1.0;
        }
        f64::sqrt(sum / n)
    };
    let (own, one) = (down(&each), down(&worse));
    assert!(own < one / 2.0, "{own:.4} px, {one:.4} px");
}

#[test]
fn a_scan_without_errors_gives_the_very_same_wall() {
    let (mut corr, layer) = made([1.0, 0.0], [1.0; 2]);
    // Bands of every width, so the weights and limits they give are compared too.
    corr.band = (0..corr.proj.len()).map(|i| (i % 6) as u8).collect();
    let plain = wall_with_lens(&corr, None).unwrap();
    let empty = Rgba {
        width: 0,
        height: 0,
        data: Vec::new(),
    };
    let without = wall_with_errors(&corr, None, Some(&empty)).unwrap();
    assert_eq!(plain.map, without.map);
    assert_eq!(plain.cells, without.cells);
    // And the error picture does change it, or this test would compare nothing.
    let with = wall_with_errors(&corr, None, Some(&layer)).unwrap();
    assert_ne!(plain.map, with.map);
}

#[test]
fn what_a_reading_may_miss_by_follows_its_kind() {
    let (mut corr, _) = made([0.0; 2], [1.0; 2]);
    let i = 90 * CAM.0 as usize + 160;
    corr.set_band(i, 5);
    let trust = |sigma: [f64; 2], reason: u8, wrong: f64| {
        let mut layer = Rgba {
            width: CAM.0,
            height: CAM.1,
            data: vec![0; corr.proj.len() * 4],
        };
        let e = ReadingError {
            sigma,
            wrong,
            reason,
        };
        layer.data[i * 4..i * 4 + 4].copy_from_slice(&e.encode());
        trust_at(Some(&layer), &corr, i, 4.0).unwrap()
    };
    // From the band alone: half of 32 px and 2.
    let band = trust_at(None, &corr, i, 4.0).unwrap();
    assert_eq!(band.limit, Limit::Round(18.0));
    assert_eq!(band, trust([1.0; 2], KIND_OLD, 0.0));
    // On a stripe's edge across, in the middle of the band down: only down may miss by 18 px.
    let edge = trust([0.6, 32.0 / 12f64.sqrt()], KIND_BAND | FLAG_MIXED, 0.0);
    let Limit::Axes([x, y]) = edge.limit else {
        panic!("{edge:?}");
    };
    assert!((x - 4.0).abs() < 1e-9, "{x}");
    assert!((y - 18.0).abs() < 0.6, "{y}");
    assert!(edge.weight[0] > 50.0 * edge.weight[1], "{edge:?}");
    // One that is probably wrong counts for as much as it is right.
    let (sure, doubtful) = (
        trust([0.1; 2], KIND_FIT, 0.0),
        trust([0.1; 2], KIND_FIT, 0.5),
    );
    let share = doubtful.both() / sure.both();
    assert!((share - 0.5).abs() < 0.02, "{share}");
    // No reading, no trust.
    assert!(trust_at(None, &corr, 0, 4.0).is_none());
}

/// The drawn rooms read well enough that the half pixel every plane is given outweighs almost
/// every reading's own error, so there is little to win in them: this is that nothing is lost.
/// What is won where readings are bad is measured on the made scans above.
#[test]
fn a_well_read_drawn_room_keeps_as_good_a_wall_by_its_errors() {
    let (mut report, mut judged, mut worse) = (Vec::new(), 0usize, 0usize);
    for k in 0..ROOMS {
        let r = room(k);
        let corr = &r.scan.correspondence;
        let at = || {
            r.truth.iter().enumerate().map(|(i, t)| {
                let (x, y) = (i as u32 % corr.cam_w, i as u32 / corr.cam_w);
                (
                    Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5),
                    Vec2::new(t[0], t[1]),
                )
            })
        };
        // A room the decoder does not read has no wall, or one tens of pixels off: that is the
        // coverage bench's to fail for (`reading_error_tests.rs`), and it would drown the rest.
        let bands = wall_with_lens(corr, None).map(|w| miss(&w.map, at()));
        let Some(bands) = bands.filter(|b| *b < 1.0) else {
            report.push(format!("room {k}: not read"));
            continue;
        };
        let errors = miss(
            &wall_with_errors(corr, None, Some(&r.scan.error))
                .unwrap()
                .map,
            at(),
        );
        judged += 1;
        // A tenth: these walls lie within 0.04 px, where a few readings more or less show.
        worse += usize::from(errors > 1.1 * bands);
        report.push(format!(
            "room {k}: {bands:.4} px by bands, {errors:.4} px by errors"
        ));
    }
    assert!(judged >= 8, "{}", report.join("\n"));
    assert_eq!(worse, 0, "{}", report.join("\n"));
}

#[test]
fn local_map_with_errors_downweights_bad_readings_and_matches_band_when_none() {
    let (mut corr, layer) = made([2.0, -2.0], [5.0, 5.0]);
    corr.band = (0..corr.proj.len()).map(|i| (i % 4) as u8).collect();
    let at = Vec2::new(112.0, 90.0);
    let truth = leaning().map(at).unwrap();
    let plain = crate::outline::local_map(&corr, at, 12.0).unwrap();
    let none = crate::outline::local_map_with_errors(&corr, at, 12.0, None).unwrap();
    assert_eq!(plain, none);
    let empty = Rgba {
        width: 0,
        height: 0,
        data: Vec::new(),
    };
    assert_eq!(
        plain,
        crate::outline::local_map_with_errors(&corr, at, 12.0, Some(&empty)).unwrap()
    );
    let by_error = crate::outline::local_map_with_errors(&corr, at, 12.0, Some(&layer)).unwrap();
    let band_miss = plain.0.distance(truth);
    let error_miss = by_error.0.distance(truth);
    assert!(
        error_miss < band_miss / 3.0,
        "local_map error_miss={error_miss:.3} px, band_miss={band_miss:.3} px"
    );
}

#[test]
fn steps_with_errors_matches_steps_when_none_and_forgets_cleaned_outliers() {
    let (mut corr, mut layer) = made([0.0, 0.0], [0.1, 0.1]);
    corr.band = (0..corr.proj.len()).map(|i| (i % 4) as u8).collect();
    let plain = crate::depth::steps(&corr);
    assert_eq!(plain, crate::depth::steps_with_errors(&corr, None));

    // Confirm `outline::corrected_with_errors` also matches `corrected` when `errors` is `None`.
    let drawn = [
        Vec2::new(120.0, 80.0),
        Vec2::new(280.0, 80.0),
        Vec2::new(280.0, 200.0),
        Vec2::new(120.0, 200.0),
    ];
    let measured = crate::outline::Offsets {
        points: vec![
            Vec2::new(160.0, 90.0),
            Vec2::new(180.0, 90.0),
            Vec2::new(180.0, 110.0),
            Vec2::new(160.0, 110.0),
        ],
        median: 1.5,
        worst: 1.5,
        seen: 1.0,
        offsets: vec![Some(1.5); 4],
    };
    assert_eq!(
        crate::outline::corrected(&drawn, &measured, &corr),
        crate::outline::corrected_with_errors(&drawn, &measured, &corr, None)
    );

    // Replace one reading with a wild value carrying a tiny sigma; `forget_moved` drops its stale
    // error entry once `corr.clean()` removes/moves it.
    let i = 90 * CAM.0 as usize + 160;
    let orig = corr.proj;
    let mut moved = orig.clone();
    moved[i] = [10.0, 10.0];
    let tiny = ReadingError {
        sigma: [0.02, 0.02],
        wrong: 0.0,
        reason: KIND_FIT,
    }
    .encode();
    layer.data[i * 4..i * 4 + 4].copy_from_slice(&tiny);
    let cleaned = forget_moved(&layer, &orig, &moved);
    corr.proj = moved;
    assert_eq!(error_at(&cleaned, &corr, i).unwrap().kind(), KIND_OLD);
    let with_err = crate::depth::steps_with_errors(&corr, Some(&layer));
    assert_eq!(with_err.size, plain.size);
    assert_eq!(with_err.spacing, plain.spacing);
}

#[test]
fn relief_with_errors_projects_sigma_and_flags_true_misread_without_overflagging_good_wall() {
    // Rank-2 F with vertical epipolar lines `proj.x = cam.x`, so normal is `[1, 0]`.
    let rule = crate::homography::TwoViewRule::from_matrix(
        [0.0, 0.0, 1.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0],
        0.1,
        0.1,
        0.2,
        0.0,
        200,
    )
    .unwrap();
    let cam = Vec2::new(100.5, 90.5);
    let on_line = Vec2::new(100.5, 110.5);
    assert_eq!(
        rule.relief(cam, on_line, 2),
        rule.relief_with_errors(cam, on_line, 2, None)
    );

    // Good reading off by 0.3 px on a 0.1 px wall: within `3 * hypot(0.1, PLANE_PX)`, not misread.
    let good = rule
        .relief_with_errors(cam, Vec2::new(100.8, 110.5), 2, Some([0.1, 0.1]))
        .unwrap();
    assert!(!good.misread, "good wall reading should not be flagged");

    // True 2.0 px misread on a 0.1 px wall: over `3 * hypot(0.1, PLANE_PX)`, flagged.
    let bad = rule
        .relief_with_errors(cam, Vec2::new(102.5, 110.5), 2, Some([0.1, 0.1]))
        .unwrap();
    assert!(bad.misread, "2 px off-line reading must be flagged");

    // Anisotropic projection onto vertical epipolar line normal `[1, 0]`.
    let sure_x = rule
        .relief_with_errors(cam, on_line, 2, Some([0.2, 5.0]))
        .unwrap();
    let sure_y = rule
        .relief_with_errors(cam, on_line, 2, Some([5.0, 0.2]))
        .unwrap();
    let ratio = sure_y.error / sure_x.error;
    assert!(
        (ratio - 25.0).abs() < 1e-6,
        "expected 25x ratio, got {ratio}"
    );

    // `ReliefMap::from_corr_with_errors` matches `from_corr` bit-for-bit when `errors` is `None`.
    let (corr, _) = made([0.0, 0.0], [0.1, 0.1]);
    let plain_map = crate::lens::ReliefMap::from_corr(&corr, None, rule);
    let none_map = crate::lens::ReliefMap::from_corr_with_errors(&corr, None, rule, None);
    assert_eq!(plain_map.cam_w, none_map.cam_w);
    assert_eq!(plain_map.cam_h, none_map.cam_h);
    assert_eq!(plain_map.rule, none_map.rule);
    assert_eq!(plain_map.misread, none_map.misread);
    assert!(plain_map
        .k
        .iter()
        .zip(&none_map.k)
        .all(|(a, b)| a.to_bits() == b.to_bits()));
    assert!(plain_map
        .error
        .iter()
        .zip(&none_map.error)
        .all(|(a, b)| a.to_bits() == b.to_bits()));
}

#[test]
fn flat_wall_lens_fit_with_errors_beats_bands_on_bad_patch_and_matches_when_none() {
    let truth = leaning();
    let true_k1 = -0.25;
    let bent = crate::lens::LensDistortion {
        k1: true_k1,
        k2: 0.0,
        ..crate::lens::LensDistortion::identity(CAM.0, CAM.1)
    };
    let (mut proj, mut layer, mut clean_proj, mut uniform) =
        (Vec::new(), Vec::new(), Vec::new(), Vec::new());
    for y in 0..CAM.1 {
        for x in 0..CAM.0 {
            let c = Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
            let p = truth.map(bent.undistort(c)).unwrap();
            let lit =
                (0.0..f64::from(PROJ.0)).contains(&p.x) && (0.0..f64::from(PROJ.1)).contains(&p.y);
            if !lit {
                proj.push([f32::NAN; 2]);
                clean_proj.push([f32::NAN; 2]);
                layer.extend([0u8; 4]);
                uniform.extend([0u8; 4]);
                continue;
            }
            let (miss, says) = if x < 105 {
                ([3.0, -3.0], [4.0, 4.0])
            } else {
                ([0.0, 0.0], [0.1, 0.1])
            };
            proj.push([(p.x + miss[0]) as f32, (p.y + miss[1]) as f32]);
            clean_proj.push([p.x as f32, p.y as f32]);
            layer.extend(
                ReadingError {
                    sigma: says,
                    wrong: 0.0,
                    reason: KIND_FIT,
                }
                .encode(),
            );
            uniform.extend(
                ReadingError {
                    sigma: [0.5, 0.5],
                    wrong: 0.0,
                    reason: KIND_FIT,
                }
                .encode(),
            );
        }
    }
    let corr_clean = Correspondence {
        cam_w: CAM.0,
        cam_h: CAM.1,
        proj_w: PROJ.0,
        proj_h: PROJ.1,
        confidence: vec![255; clean_proj.len()],
        band: vec![3; clean_proj.len()],
        proj: clean_proj,
    };
    let corr = Correspondence {
        cam_w: CAM.0,
        cam_h: CAM.1,
        proj_w: PROJ.0,
        proj_h: PROJ.1,
        confidence: vec![255; proj.len()],
        band: vec![3; proj.len()],
        proj,
    };
    let err_layer = Rgba {
        width: CAM.0,
        height: CAM.1,
        data: layer,
    };
    let uni_layer = Rgba {
        width: CAM.0,
        height: CAM.1,
        data: uniform,
    };

    let by_band = crate::lens::fit_from_scan_with_photo(&corr, None).unwrap();
    let by_none = crate::lens::fit_from_scan_with_errors(&corr, None, None).unwrap();
    assert_eq!(by_band, by_none);

    let by_err = crate::lens::fit_from_scan_with_errors(&corr, None, Some(&err_layer)).unwrap();
    let err_miss = (by_err.lens.k1 - true_k1).abs();
    let band_miss = (by_band.lens.k1 - true_k1).abs();
    assert!(
        err_miss < band_miss,
        "lens k1 error_miss={err_miss:.4} (k1={:.4}) vs band_miss={band_miss:.4} (k1={:.4})",
        by_err.lens.k1,
        by_band.lens.k1
    );

    // On a clean wall where both paths take `fit_flat_wall_inner`, uniform errors match equal bands.
    let clean_band = crate::lens::fit_from_scan_with_photo(&corr_clean, None).unwrap();
    let clean_uni =
        crate::lens::fit_from_scan_with_errors(&corr_clean, None, Some(&uni_layer)).unwrap();
    assert!(
        (clean_uni.lens.k1 - clean_band.lens.k1).abs() < 0.01,
        "uniform={:.4} vs band={:.4}",
        clean_uni.lens.k1,
        clean_band.lens.k1
    );
}

#[test]
fn relief_map_with_errors_flags_more_true_misreads_without_extra_false_flags() {
    let (w, h) = (40u32, 3u32);
    let n = (w * h) as usize;
    let rule = crate::homography::TwoViewRule::from_matrix(
        [0.0, 0.0, 1.0, 0.0, 0.0, 0.0, -1.0, 0.0, 0.0],
        0.1,
        0.1,
        0.2,
        0.0,
        200,
    )
    .unwrap();
    let rows = [
        (0.2_f64, 0.1_f64, false),
        (2.5, 0.1, true),
        (3.5, 2.0, false),
    ];
    let mut proj = Vec::with_capacity(n);
    let mut layer = Vec::with_capacity(n * 4);
    let mut truth = Vec::with_capacity(n);
    for (y, &(dx, sigma, bad)) in rows.iter().enumerate() {
        for x in 0..w {
            let px = f64::from(x) + 0.5 + dx;
            let py = f64::from(y as u32) + 0.5;
            proj.push([px as f32, py as f32]);
            layer.extend(
                ReadingError {
                    sigma: [sigma, sigma],
                    wrong: 0.0,
                    reason: KIND_FIT,
                }
                .encode(),
            );
            truth.push(bad);
        }
    }
    let corr = Correspondence {
        cam_w: w,
        cam_h: h,
        proj_w: w + 10,
        proj_h: h + 10,
        confidence: vec![255; n],
        band: vec![1; n],
        proj,
    };
    let err_layer = Rgba {
        width: w,
        height: h,
        data: layer,
    };
    let rates = |flags: &[bool]| -> (f64, f64) {
        let (mut tp, mut pos, mut fp, mut neg) = (0usize, 0usize, 0usize, 0usize);
        for (&f, &is_bad) in flags.iter().zip(&truth) {
            if is_bad {
                pos += 1;
                if f {
                    tp += 1;
                }
            } else {
                neg += 1;
                if f {
                    fp += 1;
                }
            }
        }
        (tp as f64 / pos as f64, fp as f64 / neg as f64)
    };
    let by_band = crate::lens::ReliefMap::from_corr(&corr, None, rule);
    let by_err = crate::lens::ReliefMap::from_corr_with_errors(&corr, None, rule, Some(&err_layer));
    let (band_tp, band_fp) = rates(&by_band.misread);
    let (err_tp, err_fp) = rates(&by_err.misread);
    assert!(
        err_tp > band_tp && err_fp <= band_fp,
        "err=({err_tp:.2}, {err_fp:.2}) vs band=({band_tp:.2}, {band_fp:.2})"
    );
    assert!((err_tp - 1.0).abs() < 1e-12 && err_fp.abs() < 1e-12);
    assert!(band_tp.abs() < 1e-12 && (band_fp - 0.5).abs() < 1e-12);
}
