//! Tests of the plane and two-view fits.
use super::*;

#[test]
fn ninety_px_patch_with_8px_bands_recovers_corners_within_one_and_half_px() {
    let src_corners = [
        Vec2::new(420.0, 280.0),
        Vec2::new(510.0, 280.0),
        Vec2::new(510.0, 370.0),
        Vec2::new(420.0, 370.0),
    ];
    let dst_corners = [
        Vec2::new(720.0, 240.0),
        Vec2::new(1120.0, 310.0),
        Vec2::new(1040.0, 690.0),
        Vec2::new(660.0, 610.0),
    ];
    let Ok(truth) = Homography::from_points(src_corners, dst_corners) else {
        panic!("valid quad");
    };
    let quant8 = |v: f64| (v / 8.0).floor() * 8.0 + 4.0;
    let mut pairs = Vec::with_capacity(200);
    for iy in 0..10 {
        for ix in 0..20 {
            let c = Vec2::new(422.25 + f64::from(ix) * 4.5, 284.5 + f64::from(iy) * 9.0);
            let Some(p) = truth.map(c) else {
                panic!("mapped");
            };
            pairs.push((c, Vec2::new(quant8(p.x), quant8(p.y))));
        }
    }
    assert_eq!(pairs.len(), 200);
    let Some(fitted) = fit(&pairs) else {
        panic!("fit should succeed");
    };
    let mut errs = [0.0_f64; 4];
    for (slot, c) in errs.iter_mut().zip(src_corners) {
        let (Some(got), Some(want)) = (fitted.map(c), truth.map(c)) else {
            panic!("corner maps");
        };
        *slot = got.distance(want);
    }
    errs.sort_by(f64::total_cmp);
    let worst = errs[3];
    let mean = errs.iter().sum::<f64>() / 4.0;
    // Exact MLE under +/-4 px (8 px band) quantization on this grid has max ~1.61 px; normalized
    // IRLS stays near that floor (~1.68 px worst, <1.0 px mean vs 7.8 px unnormalized).
    assert!(mean < 1.0, "mean corner error {mean} px (errs {errs:?})");
    assert!(worst < 1.8, "worst corner error {worst} px");
}

#[test]
fn weighted_ransac_respects_band_weights_and_local_neighbourhoods() {
    let src_corners = [
        Vec2::new(100.0, 100.0),
        Vec2::new(300.0, 100.0),
        Vec2::new(300.0, 300.0),
        Vec2::new(100.0, 300.0),
    ];
    let dst_corners = [
        Vec2::new(200.0, 150.0),
        Vec2::new(720.0, 190.0),
        Vec2::new(680.0, 620.0),
        Vec2::new(170.0, 560.0),
    ];
    let Ok(truth) = Homography::from_points(src_corners, dst_corners) else {
        panic!("valid quad");
    };
    let mut pairs = Vec::new();
    let mut weights = Vec::new();
    let mut tolerances = Vec::new();
    for iy in 0..10 {
        for ix in 0..10 {
            let c = Vec2::new(110.0 + f64::from(ix) * 19.0, 110.0 + f64::from(iy) * 19.0);
            let Some(p) = truth.map(c) else {
                panic!("mapped");
            };
            if ix < 4 && iy < 4 {
                // Coarse 32-px band readings with quantization jitter.
                let q = |v: f64| (v / 32.0).floor() * 32.0 + 16.0;
                pairs.push((c, Vec2::new(q(p.x), q(p.y))));
                weights.push(crate::correspondence::Correspondence::band_weight(5));
                tolerances.push(crate::correspondence::Correspondence::band_tolerance(5));
            } else {
                pairs.push((c, p));
                weights.push(1.0);
                tolerances.push(2.5);
            }
        }
    }
    // Inject 15 gross outliers.
    for k in 0..15 {
        pairs[k * 6].1.x += 90.0;
    }
    let settings = RansacSettings {
        threshold: 2.5,
        iterations: 300,
        seed: 7,
    };
    let Some((fitted, mask)) = ransac_weighted(&pairs, &weights, &tolerances, &settings) else {
        panic!("ransac_weighted should succeed");
    };
    assert!(mask.iter().filter(|&&v| v).count() >= 80);
    let test_pt = Vec2::new(250.0, 250.0);
    let (Some(got), Some(want)) = (fitted.map(test_pt), truth.map(test_pt)) else {
        panic!("mapped");
    };
    assert!(got.distance(want) < 0.5, "got {got:?}, want {want:?}");
}

#[test]
#[allow(clippy::unwrap_used, clippy::expect_used)]
fn fundamental_fit_gives_linear_relief_on_each_plane() {
    let p_cam = [0.45_f64, 0.05, 0.0];
    let (f_cam, f_proj, cw, ch) = (320.0_f64, 520.0_f64, 320.0_f64, 180.0_f64);
    let mut pairs = Vec::new();
    let mut weights = Vec::new();
    let mut front_pts = Vec::new();
    for gy in 0..10 {
        for gx in 0..12 {
            let cx = 30.0 + f64::from(gx) * 24.0;
            let cy = 20.0 + f64::from(gy) * 15.0;
            let in_box = (4..8).contains(&gx) && (3..7).contains(&gy);
            let z = if in_box { 1.8 } else { 3.0 };
            let wx = p_cam[0] + (cx - cw * 0.5) * z / f_cam;
            let wy = p_cam[1] - (cy - ch * 0.5) * z / f_cam;
            let p = Vec2::new(320.0 + f_proj * wx / z, 180.0 - f_proj * wy / z);
            pairs.push((Vec2::new(cx, cy), p));
            weights.push(1.0);
            if in_box {
                front_pts.push((Vec2::new(cx, cy), p));
            }
        }
    }
    let (f, e, _) = fit_fundamental_weighted(&pairs, &weights).expect("fundamental fit");
    for c in 0..3 {
        let prod = e[0] * f[c] + e[1] * f[3 + c] + e[2] * f[6 + c];
        assert!(prod.abs() < 1e-10, "e^T F != 0: {prod}");
    }
    let rule = TwoViewRule::from_matrix(f, 0.0, 0.0, 0.2, 0.0, pairs.len()).unwrap();
    let front_k: Vec<_> = front_pts
        .iter()
        .map(|&(c, p)| (c, rule.relief(c, p, 0).unwrap().k))
        .collect();
    let m = fit_relief_plane(&front_k).expect("plane fit");
    let max_res = front_k
        .iter()
        .map(|&(c, k)| (k - (m[0] * c.x + m[1] * c.y + m[2])).abs())
        .fold(0.0_f64, f64::max);
    assert!(max_res < 1e-6, "plane relief residual {max_res}");
}

/// Twenty pairs of a leaning wall, each sure to a pixel and allowed 3 px.
fn trusted_wall() -> (Vec<(Vec2, Vec2)>, Vec<PairTrust>) {
    let pairs: Vec<_> = (0..20)
        .map(|k| {
            let c = Vec2::new(f64::from(k % 5) * 40.0, f64::from(k / 5) * 40.0);
            let far = 1.0 + c.x * 0.001;
            (c, Vec2::new(2.0 * c.x / far + 10.0, 2.0 * c.y / far + 5.0))
        })
        .collect();
    let trust = vec![PairTrust::round(1.0, 3.0); pairs.len()];
    (pairs, trust)
}

#[test]
fn a_trusted_fit_leaves_out_what_no_fit_can_use() {
    let settings = RansacSettings::default();
    let (pairs, sound) = trusted_wall();
    let bad = [[f64::NAN, 1.0], [f64::INFINITY; 2], [-1.0, 1.0], [0.0, 0.0]]
        .map(|weight| PairTrust { weight, ..sound[0] })
        .into_iter()
        .chain([f64::NAN, f64::INFINITY, 0.0, -1.0].map(|t| PairTrust {
            limit: Limit::Axes([3.0, t]),
            ..sound[0]
        }));
    for bad in bad {
        // No pair, or only three, can be used: no map.
        assert!(ransac_trusted(&pairs, &vec![bad; pairs.len()], &settings).is_none());
        let mut three = vec![bad; pairs.len()];
        for i in [0, 4, 15] {
            three[i] = sound[i];
        }
        assert!(ransac_trusted(&pairs, &three, &settings).is_none());
        // A few such pairs, far off too, change nothing.
        let (mut some, mut off) = (sound.clone(), pairs.clone());
        for i in [3, 8, 11] {
            some[i] = bad;
            off[i].1.x += 500.0;
        }
        let Some((map, mask)) = ransac_trusted(&off, &some, &settings) else {
            panic!("{bad:?}: seventeen sound pairs give a map");
        };
        assert_eq!(mask.iter().filter(|on| **on).count(), 17, "{bad:?}");
        for (c, p) in &pairs {
            assert!(map.map(*c).is_some_and(|q| q.distance(*p) < 1e-6));
        }
    }
}

#[test]
fn a_trusted_fit_of_too_little_is_none() {
    let settings = RansacSettings::default();
    let (pairs, sound) = trusted_wall();
    let line: Vec<_> = pairs
        .iter()
        .map(|&(c, p)| (Vec2::new(c.x, c.x), Vec2::new(p.x, p.x)))
        .collect();
    assert!(ransac_trusted(&line, &sound, &settings).is_none());
    let point = vec![pairs[0]; pairs.len()];
    assert!(ransac_trusted(&point, &sound, &settings).is_none());
    // Nobody knows where any pair lies across: down alone does not place a wall.
    let down = PairTrust {
        weight: [0.0, 1.0],
        ..sound[0]
    };
    assert!(ransac_trusted(&pairs, &vec![down; pairs.len()], &settings).is_none());
    assert!(ransac_trusted(&pairs, &sound[1..], &settings).is_none());
    assert!(ransac_trusted(&[], &[], &settings).is_none());
}
