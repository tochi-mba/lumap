#![allow(clippy::unwrap_used, clippy::expect_used)]

use super::plumb::fit_plumb_line;
use super::*;
use lumap_core::geom::Homography;

fn make_corr(
    cw: u32,
    ch: u32,
    band: u8,
    mut map: impl FnMut(Vec2) -> Option<Vec2>,
) -> Correspondence {
    let mut proj = vec![[f32::NAN, f32::NAN]; (cw * ch) as usize];
    for (i, slot) in proj.iter_mut().enumerate() {
        let c = Vec2::new(
            (i % cw as usize) as f64 + 0.5,
            (i / cw as usize) as f64 + 0.5,
        );
        if let Some(p) =
            map(c).filter(|p| (0.0..640.0).contains(&p.x) && (0.0..360.0).contains(&p.y))
        {
            *slot = [p.x as f32, p.y as f32];
        }
    }
    let n = proj.len();
    Correspondence {
        cam_w: cw,
        cam_h: ch,
        proj_w: 640,
        proj_h: 360,
        confidence: vec![255; n],
        band: if band > 0 { vec![band; n] } else { Vec::new() },
        proj,
    }
}

fn make_room(lens: LensDistortion, band: u8, mis_mod: Option<u64>) -> Correspondence {
    let (q, mut rng) = (Correspondence::band_width(band), 123_u64);
    make_corr(320, 180, band, |cam| {
        let c = lens.undistort(cam);
        let (nx, ny) = ((c.x - 160.0) / 320.0, (90.0 - c.y) / 320.0);
        let z = if nx < -0.2 {
            (2.8 / (1.0 - 0.6 * (nx + 0.2))).clamp(1.6, 3.2)
        } else if (0.05..0.32).contains(&nx) && (-0.18..0.18).contains(&ny) {
            1.85
        } else {
            3.0
        };
        let (px, py) = (
            320.0 + 520.0 * (0.45 + nx * z) / z,
            180.0 - 520.0 * (0.05 + ny * z) / z,
        );
        let qt = |v: f64| {
            if band == 0 {
                v
            } else {
                (v / q).floor() * q + q * 0.5
            }
        };
        Some(
            if mis_mod.is_some_and(|m| next_rng(&mut rng).is_multiple_of(m)) {
                Vec2::new(px + 90.0, py - 55.0)
            } else {
                Vec2::new(qt(px), qt(py))
            },
        )
    })
}

#[test]
fn distort_and_undistort_round_trip() {
    let mut lens = LensDistortion::identity(640, 360);
    (lens.k1, lens.k2) = (-0.25, 0.05);
    for y in (20..340).step_by(40) {
        for x in (20..620).step_by(40) {
            let p = Vec2::new(f64::from(x), f64::from(y));
            assert!(lens.undistort(lens.distort(p)).distance(p) < 1e-4);
        }
    }
}

#[test]
fn synthetic_barrel_distorted_scan_straightens_within_half_pixel() {
    let wall = [
        Vec2::new(40.0, 20.0),
        Vec2::new(285.0, 14.0),
        Vec2::new(290.0, 166.0),
        Vec2::new(35.0, 158.0),
    ];
    let dst = [
        Vec2::ZERO,
        Vec2::new(640.0, 0.0),
        Vec2::new(640.0, 360.0),
        Vec2::new(0.0, 360.0),
    ];
    let ideal = Homography::from_points(wall, dst).unwrap();
    let mut tl = LensDistortion::identity(320, 180);
    (tl.k1, tl.k2) = (-0.25, 0.05);
    let corr = make_corr(320, 180, 0, |c| ideal.map(tl.undistort(c)));
    let fit = fit_from_scan(&corr).expect("fit_from_scan succeeds");
    assert!(fit.rms_before > 1.5 && fit.rms_after < 0.5 && !fit.lens.is_identity());
    assert!(fit.from == LensSource::FlatWall && fit.rule.is_none());
    let mut pairs = Vec::new();
    for y in (30..150).step_by(20) {
        for x in (50..270).step_by(20) {
            if let Some(p) = corr.get(x, y) {
                pairs.push((Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5), p));
            }
        }
    }
    let h = homography::fit_undistorted(&pairs, &fit.lens).unwrap();
    assert!(pairs
        .iter()
        .all(|&(c, w)| h.map(fit.lens.undistort(c)).unwrap().distance(w) < 0.5));
}

#[test]
fn multi_plane_room_and_plumb_edges_recover_k1_0_03_and_relief() {
    let id = LensDistortion::identity(320, 180);
    let fit = fit_from_scan(&make_room(id.with_k1(0.03), 0, None)).expect("joint room");
    assert!((fit.lens.k1 - 0.03).abs() <= 0.003 && fit.rule.is_some() && fit.error < 0.01);
    let fit_zero = fit_from_scan(&make_room(id, 0, None)).expect("zero-bend");
    assert!(fit_zero.lens.is_identity() && fit_zero.rule.is_some());

    let (w, h) = (640u32, 360u32);
    let tl = LensDistortion::identity(w, h).with_k1(0.03);
    let photo = Gray::from_fn(w, h, |x, y| {
        let p = tl.undistort(Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5));
        if p.x > 60.0 && p.x < 580.0 && p.y > 40.0 && p.y < 320.0 {
            200
        } else {
            40
        }
    });
    let plumb = fit_plumb_line(&photo, LensDistortion::identity(w, h)).expect("plumb");
    assert!((plumb.k1 - 0.03).abs() <= 0.005 && plumb.spread_parts >= 3);

    let combined = fit_from_scan_with_photo(&make_room(id.with_k1(0.03), 0, None), Some(&photo))
        .expect("photo-checked room fit");
    assert!((combined.lens.k1 - 0.03).abs() <= 0.005);

    let corr = make_room(id.with_k1(0.03), 3, Some(20));
    let fit_band = fit_from_scan(&corr).expect("8px band room");
    let relief = ReliefMap::from_corr(&corr, Some(&fit_band.lens), fit_band.rule.expect("rule"));
    assert_eq!(
        (relief.picture().width, relief.picture().height),
        (320, 180)
    );
    let (b, w_pt) = (
        relief.get(200, 90).expect("box"),
        relief.get(280, 30).expect("wall"),
    );
    assert!((b.k - w_pt.k).abs() > 1e-4 && b.error.is_finite() && b.error > 0.0);
}
