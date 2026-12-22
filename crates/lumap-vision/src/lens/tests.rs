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

/// The projector pixel the synthetic room puts behind the ideal (undistorted) camera point
/// `c`: a back wall at 3.0, a side wall slanting from 1.6 to 3.2 on the left and a box at 1.85,
/// seen by a camera 0.45 across and 0.05 up from the projector.
fn room_point(c: Vec2) -> Vec2 {
    let (nx, ny) = ((c.x - 160.0) / 320.0, (90.0 - c.y) / 320.0);
    let z = if nx < -0.2 {
        (2.8 / (1.0 - 0.6 * (nx + 0.2))).clamp(1.6, 3.2)
    } else if (0.05..0.32).contains(&nx) && (-0.18..0.18).contains(&ny) {
        1.85
    } else {
        3.0
    };
    Vec2::new(
        320.0 + 520.0 * (0.45 + nx * z) / z,
        180.0 - 520.0 * (0.05 + ny * z) / z,
    )
}

/// The room's map through `lens`, read in bands of `2^band` px, with one reading in
/// `mis_mod` thrown 90 px right and 55 px up; and, per camera pixel, whether it was thrown.
fn make_room_marked(
    lens: LensDistortion,
    band: u8,
    mis_mod: Option<u64>,
) -> (Correspondence, Vec<bool>) {
    let (q, mut rng, mut planted) = (Correspondence::band_width(band), 123_u64, Vec::new());
    let corr = make_corr(320, 180, band, |cam| {
        let p = room_point(lens.undistort(cam));
        let qt = |v: f64| {
            if band == 0 {
                v
            } else {
                (v / q).floor() * q + q * 0.5
            }
        };
        let thrown = mis_mod.is_some_and(|m| next_rng(&mut rng).is_multiple_of(m));
        planted.push(thrown);
        Some(if thrown {
            Vec2::new(p.x + 90.0, p.y - 55.0)
        } else {
            Vec2::new(qt(p.x), qt(p.y))
        })
    });
    (corr, planted)
}

fn make_room(lens: LensDistortion, band: u8, mis_mod: Option<u64>) -> Correspondence {
    make_room_marked(lens, band, mis_mod).0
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

/// Stage 1's acceptance: two planes (and a slanted side wall), 8 px bands, 5 % misreads.
/// Every good reading's true projector point lies within 0.3 px (median) of the line the fitted
/// rule and lens give it; 95 % of the planted misreads are flagged, under 1 % of good ones.
#[test]
fn eight_px_bands_and_five_percent_misreads_give_the_rule_within_0_3_px_and_flag_95_percent() {
    let truth = LensDistortion::identity(320, 180).with_k1(0.03);
    let (corr, planted) = make_room_marked(truth, 3, Some(20));
    let fit = fit_from_scan(&corr).expect("8px band room");
    let rule = fit.rule.expect("two planes give a rule");
    let relief = ReliefMap::from_corr(&corr, Some(&fit.lens), rule);
    let (mut dist, mut thrown, mut caught, mut good, mut false_flags) =
        (Vec::new(), 0usize, 0usize, 0usize, 0usize);
    for (i, &bad) in planted.iter().enumerate() {
        let (x, y) = ((i % 320) as u32, (i / 320) as u32);
        if corr.get(x, y).is_none() {
            continue;
        }
        let flag = usize::from(relief.misread[i]);
        if bad {
            (thrown, caught) = (thrown + 1, caught + flag);
            continue;
        }
        (good, false_flags) = (good + 1, false_flags + flag);
        let cam = Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
        let true_p = room_point(truth.undistort(cam));
        if let Some(d) = rule.epipolar_error_px(fit.lens.undistort(cam), true_p) {
            dist.push(d.abs());
        }
    }
    assert!(thrown > 1000 && good > 20_000 && dist.len() * 10 > good * 9);
    dist.sort_by(f64::total_cmp);
    let middle = dist[dist.len() / 2];
    assert!(
        middle < 0.3,
        "rule is {middle:.3} projector px off the truth"
    );
    assert!(
        caught * 100 >= thrown * 95,
        "{caught} of {thrown} misreads flagged"
    );
    assert!(
        false_flags * 100 <= good,
        "{false_flags} of {good} good readings flagged"
    );
}

#[test]
fn a_second_bend_term_or_a_moved_centre_needs_the_f_test_at_1_percent() {
    // 5000 readings: one more number must cut the misfit by over 6.64 / 4991 of it.
    assert!(!f_test_1pct(100.0, 99.9, 5000, 8, 1));
    assert!(f_test_1pct(100.0, 99.8, 5000, 8, 1));
    // Two more numbers (the centre's x and y): over 2 * 4.61 / 4989 of it.
    assert!(!f_test_1pct(100.0, 99.85, 5000, 9, 2));
    assert!(f_test_1pct(100.0, 99.7, 5000, 9, 2));
    // No gain, or too few readings to tell, never adds a term.
    assert!(!f_test_1pct(100.0, 100.0, 5000, 8, 1));
    assert!(!f_test_1pct(100.0, 1.0, 13, 8, 1));
}

/// Readings 8 px wide err together, whole rows of them the same way, and the F-tests for `k1` and
/// `k2` count them as if each erred alone. That noise must still not bend a straight lens. In the
/// whole picture the search for `k2` finds nothing to gain; with only the middle read it does, and
/// the F-test is what refuses it.
#[test]
fn eight_px_bands_alone_add_no_second_bend_term_to_a_straight_lens() {
    let straight = LensDistortion::identity(320, 180);
    let whole = make_room(straight, 3, None);
    let mut middle = whole.clone();
    for (i, p) in middle.proj.iter_mut().enumerate() {
        if !(40..280).contains(&(i % 320)) || !(30..150).contains(&(i / 320)) {
            *p = [f32::NAN; 2];
        }
    }
    for (name, corr) in [("whole", whole), ("middle", middle)] {
        let fit = fit_from_scan(&corr).expect("8px band room");
        assert!(fit.rule.is_some(), "{name}: not fitted as a room");
        assert_eq!(fit.lens, straight, "{name}");
    }
}

/// The centre is only looked for once a bend is kept, so this room has one (`k1` alone). The
/// search then finds a centre some 17 px off that fits the bands a little better.
#[test]
fn eight_px_bands_do_not_move_the_centre_of_a_real_bend() {
    let id = LensDistortion::identity(320, 180);
    let fit = fit_from_scan(&make_room(id.with_k1(0.03), 3, Some(20))).expect("8px band room");
    assert!(fit.rule.is_some() && !fit.lens.is_identity());
    // `k2` is 0 and the centre is the picture's own: only `k1` differs from no bend.
    assert_eq!(fit.lens, id.with_k1(fit.lens.k1));
}

/// With one misread in ten the same search found a centre 13 px off that passed the F-test while
/// it took every reading as erring alone. Turned on its side the room's stripes err down columns
/// instead, and with one in nine that centre was 19 px off.
#[test]
fn readings_that_err_together_do_not_move_the_centre_in_rows_or_columns() {
    let id = LensDistortion::identity(320, 180);
    let fit = fit_from_scan(&make_room(id.with_k1(0.03), 3, Some(10))).expect("8px band room");
    assert!(fit.rule.is_some() && !fit.lens.is_identity());
    assert_eq!(fit.lens, id.with_k1(fit.lens.k1), "rows");

    let room = make_room(id.with_k1(0.03), 3, Some(9));
    let mut side = Correspondence {
        cam_w: room.cam_h,
        cam_h: room.cam_w,
        proj_w: room.proj_h,
        proj_h: room.proj_w,
        ..room.clone()
    };
    for (i, p) in room.proj.iter().enumerate() {
        side.proj[(i % 320) * 180 + i / 320] = [p[1], p[0]];
    }
    let id = LensDistortion::identity(180, 320);
    let fit = fit_from_scan(&side).expect("8px band room on its side");
    assert!(fit.rule.is_some() && !fit.lens.is_identity());
    assert_eq!(fit.lens, id.with_k1(fit.lens.k1), "columns");
}

/// The same stripes and misreads through a lens whose centre really is off: it is still found,
/// nearer the true one than the middle of the picture is.
#[test]
fn a_centre_that_is_really_off_is_still_found_in_8_px_bands() {
    let id = LensDistortion::identity(320, 180);
    let truth = LensDistortion {
        cx: 176.0,
        cy: 82.0,
        ..id.with_k1(-0.1)
    };
    let fit = fit_from_scan(&make_room(truth, 3, Some(10))).expect("8px band room");
    assert!(fit.rule.is_some() && (fit.lens.k1 + 0.1).abs() < 0.02);
    let off = |lens: LensDistortion| (lens.cx - truth.cx).hypot(lens.cy - truth.cy);
    assert!(off(fit.lens) < 0.8 * off(id), "{:?}", fit.lens);
}

#[test]
fn a_bend_that_explains_nothing_is_refused() {
    // The saved case: 31.7 px off without a bend, 29.7 with one, readings good to about 1.
    assert!(!explains(31.7, 29.7, 1.2, 1280.0));
    // A bend that halves the error and still misses by far more than the readings do.
    assert!(!explains(20.0, 10.0, 1.2, 1280.0));
    // One that leaves what the readings are off by themselves is kept; one that gains nothing
    // is not.
    assert!(explains(9.0, 1.1, 1.2, 1280.0));
    assert!(explains(9.0, 3.4, 1.2, 1280.0));
    assert!(!explains(1.0, 0.95, 1.2, 1280.0));
    // The saved case with coarse readings, good to 12 pixels: 29.7 is within three times that,
    // and the bend still took away a sixteenth of the misfit only.
    assert!(!explains(31.7, 29.7, 12.0, 1280.0));
    assert!(explains(31.7, 14.0, 12.0, 1280.0));

    // Readings good to one projector pixel, two of them to a camera pixel: half a pixel.
    let pairs: Vec<(Vec2, Vec2)> = (0..100)
        .map(|i| {
            let c = Vec2::new(f64::from(i % 10), f64::from(i / 10));
            (c, Vec2::new(c.x * 2.0, c.y * 2.0))
        })
        .collect();
    let own = own_error(&pairs, &[1.0; 100]);
    assert!((own - 0.5).abs() < 1e-9, "{own}");

    // A wall that is waves all over, up to 60 projector pixels deep: whatever is fitted to it,
    // no bend is kept that misses by more than the readings do.
    let waves = make_corr(320, 180, 0, |c| {
        Some(Vec2::new(
            c.x * 2.0 + 60.0 * (c.y / 23.0).sin(),
            c.y * 2.0 + 60.0 * (c.x / 31.0).sin(),
        ))
    });
    if let Some((fit, _)) = fit_flat_wall_inner(&waves) {
        assert!(fit.lens.is_identity() || fit.rms_after <= 1.5, "{fit:?}");
    }
}

#[test]
fn a_flat_fit_speaks_for_a_room_only_when_most_of_it_is_that_flat() {
    let base = LensDistortion::identity(320, 180);
    let flat = make_fit(
        base.with_k1(-0.2),
        (6.0, 1.0),
        90,
        0.02,
        LensSource::FlatWall,
        None,
    );
    // A box and a shelf before a wall: the wall's own bend still holds.
    assert_eq!(flat_fit_of_a_room(&flat, base, 0.3), flat);
    // Most of the room lies elsewhere: the bend is one plane's, and the lens stays unknown.
    let kept = flat_fit_of_a_room(&flat, base, 0.7);
    assert!(kept.lens.is_identity() && kept.from == LensSource::Identity);
    assert!((kept.rms_after - 6.0).abs() < 1e-12 && kept.error == 0.0);
}
