//! Synthetic 3D rig and edge-case tests for post-bump realignment.

use super::*;
use crate::room_model::{build_model, CandidateFace, EdgeHint, LineKind};
use crate::testroom::Pinhole;

fn ray_hit(origin: [f64; 3], dir: [f64; 3]) -> Option<([f64; 3], f64)> {
    if dir[2] >= -1e-6 {
        return None;
    }
    let t = -origin[2] / dir[2];
    let mut hit = (t > 0.0).then(|| {
        let p = [origin[0] + dir[0] * t, origin[1] + dir[1] * t, 0.0];
        let patch = if (p[0] - 0.3).abs() < 0.22 && (p[1] - 1.25).abs() < 0.35 {
            0.18
        } else {
            0.0
        };
        (
            p,
            0.55 + 0.22 * (p[0] * 4.5).sin() * (p[1] * 3.8).cos() + patch,
        )
    });
    let tb = (0.35 - origin[2]) / dir[2];
    if tb > 0.0 && tb < t {
        let p = [origin[0] + dir[0] * tb, origin[1] + dir[1] * tb, 0.35];
        if (-0.70..=-0.15).contains(&p[0]) && (0.70..=1.50).contains(&p[1]) {
            hit = Some((p, 0.72));
        }
    }
    hit
}

fn cam_basis(cam: &Pinhole) -> (Vec2, Vec2, Vec2, f64) {
    let p0 = [cam.at[0], cam.at[1], cam.at[2] - 1.0];
    let b = cam.pixel(p0).unwrap();
    let ex = cam.pixel([p0[0] + 1e-3, p0[1], p0[2]]).unwrap() - b;
    let ey = cam.pixel([p0[0], p0[1] + 1e-3, p0[2]]).unwrap() - b;
    (b, ex, ey, ex.x * ey.y - ex.y * ey.x)
}

fn render_rig(
    proj: &Pinhole,
    cam: &Pinhole,
    pat: Option<&Gray>,
    amb: f64,
    person: Option<[u32; 4]>,
) -> Gray {
    let ((cw, ch), (b, ex, ey, det)) = (cam.size, cam_basis(cam));
    Gray::from_fn(cw, ch, |cx, cy| {
        if person.is_some_and(|[x0, y0, x1, y1]| (x0..x1).contains(&cx) && (y0..y1).contains(&cy)) {
            return 30 + ((cx * 5 + cy * 3) % 15) as u8;
        }
        let d = Vec2::new(f64::from(cx) + 0.5, f64::from(cy) + 0.5) - b;
        let Some((w, a)) = ray_hit(
            cam.at,
            [
                (d.x * ey.y - d.y * ey.x) / det * 1e-3,
                (ex.x * d.y - ex.y * d.x) / det * 1e-3,
                -1.0,
            ],
        ) else {
            return 10;
        };
        let light = proj
            .pixel(w)
            .filter(|p| {
                p.x >= 0.0
                    && p.y >= 0.0
                    && p.x < f64::from(proj.size.0)
                    && p.y < f64::from(proj.size.1)
            })
            .map_or(0.0, |p| pat.map_or(0.0, |g| g.sample(p.x, p.y)) * 0.72 * a);
        (35.0 * amb * a + light).clamp(0.0, 255.0) as u8
    })
}

fn bench_rig() -> (Pinhole, Pinhole, Correspondence, Gray, Gray) {
    let proj = Pinhole::new([-0.10, 1.20, 2.8], [0.0, 1.2, 0.0], 2.4, (640, 360), 0.0);
    let cam = Pinhole::new([0.10, 1.30, 2.9], [0.0, 1.2, 0.0], 3.0, (320, 180), 0.0);
    let ((cw, ch), (b, ex, ey, det)) = (cam.size, cam_basis(&cam));
    let mut map = vec![[f32::NAN; 2]; (cw * ch) as usize];
    for cy in 0..ch {
        for cx in 0..cw {
            let d = Vec2::new(f64::from(cx) + 0.5, f64::from(cy) + 0.5) - b;
            if let Some((w, _)) = ray_hit(
                cam.at,
                [
                    (d.x * ey.y - d.y * ey.x) / det * 1e-3,
                    (ex.x * d.y - ex.y * d.x) / det * 1e-3,
                    -1.0,
                ],
            ) {
                if let Some(p) = proj.pixel(w).filter(|p| {
                    p.x >= 0.0
                        && p.y >= 0.0
                        && p.x < f64::from(proj.size.0)
                        && p.y < f64::from(proj.size.1)
                }) {
                    map[cy as usize * cw as usize + cx as usize] = [p.x as f32, p.y as f32];
                }
            }
        }
    }
    let corr = Correspondence {
        cam_w: cw,
        cam_h: ch,
        proj_w: proj.size.0,
        proj_h: proj.size.1,
        proj: map,
        confidence: vec![240; (cw * ch) as usize],
        band: Vec::new(),
    };
    let wp = Gray::from_fn(proj.size.0, proj.size.1, |_, _| 255);
    (
        proj,
        cam,
        corr,
        render_rig(&proj, &cam, Some(&wp), 1.0, None),
        render_rig(&proj, &cam, None, 1.0, None),
    )
}

#[test]
fn a_bent_lens_does_not_change_the_drift() {
    let (w, h) = (320u32, 180u32);
    let lens = crate::lens::LensDistortion {
        k1: -0.25,
        k2: 0.05,
        ..crate::lens::LensDistortion::identity(w, h)
    };
    let scan = |shift: f64| {
        let proj: Vec<[f32; 2]> = (0..h)
            .flat_map(|y| (0..w).map(move |x| Vec2::new(f64::from(x), f64::from(y))))
            .map(|c| {
                let q = lens.undistort(c) * 2.0 + Vec2::new(shift, 0.0);
                if q.x >= 0.0 && q.y >= 0.0 && q.x < f64::from(2 * w) && q.y < f64::from(2 * h) {
                    [q.x as f32, q.y as f32]
                } else {
                    [f32::NAN; 2]
                }
            })
            .collect();
        Correspondence {
            cam_w: w,
            cam_h: h,
            proj_w: 2 * w,
            proj_h: 2 * h,
            confidence: vec![200; proj.len()],
            proj,
            band: Vec::new(),
        }
    };
    let old = scan(0.0).invert();
    // Commit 6211064c moved these from 1.0 / 0.6 to 1.8 / 1.5 beside the half-pixel fix in
    // `realign_point`: under k1 = -0.25 inversion rounding, still stays under what the Go live
    // check calls moved (about one camera pixel) and a 6 px shift stays within 1.5 projector px.
    assert!(drift(&old, &scan(0.0)).mean < 1.8 && (drift(&old, &scan(6.0)).mean - 6.0).abs() < 1.5);
}

#[test]
fn bumped_projector_turned_zoomed_and_pushed_recovers_to_subpixel_and_updates_room_model() {
    let (proj, cam, corr, scan_w, scan_b) = bench_rig();
    let spots = select_guard_spots(&corr, &scan_w, &scan_b, &[], 24);
    assert!(spots.len() >= 18);
    let (pp, mp) = dot_patterns(
        proj.size.0,
        proj.size.1,
        &spots,
        &DotPatternConfig::default(),
    );
    let bumped_p = Pinhole::new([-0.09, 1.205, 2.8], [0.05, 1.23, 0.0], 2.34, proj.size, 1.2);
    let bumped_c = Pinhole::new([0.10, 1.30, 2.9], [0.025, 1.21, 0.0], 3.0, cam.size, 0.5);
    let RealignVerdict::Repaired(res) = realign_from_dot_photos(
        &scan_w,
        &scan_b,
        &corr,
        &spots,
        &render_rig(&bumped_p, &bumped_c, Some(&pp), 1.35, None),
        &render_rig(&bumped_p, &bumped_c, Some(&mp), 1.35, None),
        &RealignSettings::default(),
    ) else {
        panic!("expected Repaired")
    };
    assert_eq!(res.subject, MovedSubject::Projector);
    assert!(res.rms_cam_px < 1.5, "{}", res.rms_cam_px);
    assert!(
        res.projector_move
            .map(proj.pixel([0.25, 1.25, 0.0]).unwrap())
            .unwrap()
            .distance(bumped_p.pixel([0.25, 1.25, 0.0]).unwrap())
            < 1.5 * proj_per_cam(&corr)
    );

    let hint = EdgeHint {
        kind: LineKind::Step,
        seen: 1.0,
        from: vec!["camera.png".into()],
        behind: None,
    };
    let model = build_model(
        "bench",
        None,
        vec![CandidateFace {
            id: Some("wall-panel".into()),
            outline: vec![
                Vec2::new(120.0, 80.0),
                Vec2::new(260.0, 80.0),
                Vec2::new(260.0, 200.0),
                Vec2::new(120.0, 200.0),
            ],
            curve: None,
            kind: "panel".into(),
            name: "Wall panel".into(),
            name_from: "bench".into(),
            size: None,
            sure: 0.95,
            plane_fit: None,
            edge_hints: vec![hint; 4],
        }],
    );
    let warped = warp_room_model(&model, &res.camera_move, &res.projector_move).unwrap();
    assert_eq!(warped.validate(), Ok(()));
    assert!(
        Vec2::new(warped.face[0].frame[0][0], warped.face[0].frame[0][1])
            .distance(res.projector_move.map(Vec2::new(120.0, 80.0)).unwrap())
            < 1e-6
    );

    let wp = Gray::from_fn(proj.size.0, proj.size.1, |_, _| 255);
    let wb = realign_from_white_black(
        &scan_w,
        &scan_b,
        &corr,
        &render_rig(&bumped_p, &bumped_c, Some(&wp), 1.2, None),
        &render_rig(&bumped_p, &bumped_c, None, 1.2, None),
        &RealignSettings::default(),
    );
    let RealignVerdict::Repaired(wres) = wb else {
        panic!("expected white/black Repaired, got {wb:?}")
    };
    assert!(
        wres.projector_move
            .map(proj.pixel([0.25, 1.25, 0.0]).unwrap())
            .unwrap()
            .distance(bumped_p.pixel([0.25, 1.25, 0.0]).unwrap())
            < 4.0 * proj_per_cam(&corr)
    );
}

#[test]
fn person_in_part_of_frame_is_ignored_while_heavy_occlusion_or_bad_capture_rejects() {
    let (proj, cam, corr, scan_w, scan_b) = bench_rig();
    let spots = select_guard_spots(&corr, &scan_w, &scan_b, &[], 24);
    let (pp, mp) = dot_patterns(
        proj.size.0,
        proj.size.1,
        &spots,
        &DotPatternConfig::default(),
    );
    let bumped = Pinhole::new([-0.10, 1.20, 2.8], [0.04, 1.22, 0.0], 2.4, proj.size, 0.0);
    let s = RealignSettings::default();
    assert!(matches!(
        realign_from_dot_photos(
            &scan_w,
            &scan_b,
            &corr,
            &spots,
            &render_rig(&bumped, &cam, Some(&pp), 1.0, Some([250, 115, 320, 180])),
            &render_rig(&bumped, &cam, Some(&mp), 1.0, Some([250, 115, 320, 180])),
            &s
        ),
        RealignVerdict::Repaired(_)
    ));
    assert!(matches!(
        realign_from_dot_photos(
            &scan_w,
            &scan_b,
            &corr,
            &spots,
            &render_rig(&bumped, &cam, Some(&pp), 1.0, Some([40, 20, 290, 165])),
            &render_rig(&bumped, &cam, Some(&mp), 1.0, Some([40, 20, 290, 165])),
            &s
        ),
        RealignVerdict::ScanAgain { .. }
    ));
    assert!(matches!(
        realign_from_dot_photos(
            &scan_w,
            &scan_b,
            &corr,
            &spots,
            &render_rig(&proj, &cam, Some(&pp), 1.6, None),
            &render_rig(&proj, &cam, Some(&mp), 1.6, None),
            &s
        ),
        RealignVerdict::Unchanged(_)
    ));
}

#[test]
fn single_moved_object_is_detected_without_corrupting_room() {
    let (proj, cam, corr, scan_w, scan_b) = bench_rig();
    let poly: Vec<[f64; 2]> = [
        [-0.70, 1.50, 0.35],
        [-0.15, 1.50, 0.35],
        [-0.15, 0.70, 0.35],
        [-0.70, 0.70, 0.35],
    ]
    .into_iter()
    .map(|w| {
        let p = proj.pixel(w).unwrap();
        [p.x, p.y]
    })
    .collect();
    let spots = select_guard_spots(&corr, &scan_w, &scan_b, &[("cabinet", &poly)], 24);
    assert!(
        spots
            .iter()
            .filter(|s| s.face_id.as_deref() == Some("cabinet"))
            .count()
            >= 3
    );
    let (pp, mp) = dot_patterns(
        proj.size.0,
        proj.size.1,
        &spots,
        &DotPatternConfig::default(),
    );
    let (mut pn, mut mn) = (
        render_rig(&proj, &cam, Some(&pp), 1.0, None),
        render_rig(&proj, &cam, Some(&mp), 1.0, None),
    );
    for s in spots
        .iter()
        .filter(|s| s.face_id.as_deref() == Some("cabinet"))
    {
        let (cx, cy) = (s.cam.x.round() as i64, s.cam.y.round() as i64);
        for dy in -4..=4 {
            for dx in -4..=4 {
                if dx * dx + dy * dy <= 16 {
                    let y = (cy + dy).clamp(0, i64::from(pn.height) - 1) as u32;
                    let x0 = (cx + dx).clamp(0, i64::from(pn.width) - 1) as u32;
                    let x1 = (cx + 22 + dx).clamp(0, i64::from(pn.width) - 1) as u32;
                    pn.set(x0, y, 110);
                    mn.set(x0, y, 110);
                    pn.set(x1, y, 230);
                    mn.set(x1, y, 20);
                }
            }
        }
    }
    let verdict = realign_from_dot_photos(
        &scan_w,
        &scan_b,
        &corr,
        &spots,
        &pn,
        &mn,
        &RealignSettings::default(),
    );
    assert!(
        matches!(
            verdict,
            RealignVerdict::ObjectMoved(RealignResult {
                subject: MovedSubject::Object { ref faces },
                ..
            }) if faces == &vec!["cabinet".to_string()]
        ),
        "{verdict:?}"
    );
}

/// A map of the rates bench's sizes (only its picture's size is read by the footprint check).
fn footprint_map() -> Correspondence {
    Correspondence {
        cam_w: 128,
        cam_h: 72,
        proj_w: 256,
        proj_h: 144,
        proj: vec![[f32::NAN; 2]; 128 * 72],
        confidence: vec![0; 128 * 72],
        band: Vec::new(),
    }
}

/// The projector's footprint corners in the camera, moved by `by` and scaled by `s` about the
/// picture's middle.
fn footprint(s: f64, by: Vec2) -> [Vec2; 4] {
    let mid = Vec2::new(64.0, 36.0);
    [
        Vec2::new(20.0, 10.0),
        Vec2::new(108.0, 10.0),
        Vec2::new(108.0, 62.0),
        Vec2::new(20.0, 62.0),
    ]
    .map(|c| mid + (c - mid).scale(s) + by)
}

#[test]
fn the_white_and_black_check_repairs_only_from_a_believed_camera_and_a_bump_sized_move() {
    let s = RealignSettings::default();
    let corr = footprint_map();
    let then = footprint(1.0, Vec2::ZERO);
    let moved = footprint(1.0, Vec2::new(3.0, 1.0));
    let knocked = Homography::from_points(then, moved).unwrap();
    let believed = |shift: f64| CameraMove::from_measure((Homography::identity(), 0.98, shift), &s);
    // A believed camera and a footprint moved a bump's worth: the projector is put back.
    let v = finish_white_black(&corr, believed(0.0), then, moved, &s);
    assert!(
        matches!(&v, RealignVerdict::Repaired(r) if r.subject == MovedSubject::Projector),
        "{v:?}"
    );
    // A camera move measured at 0.6 (a pulled cabinet drags the measure) is not believed, nor is
    // a camera that could not be measured, nor a low-correlation still reading (since white/black
    // has no guard dots to check `still_projector`): nothing is repaired.
    let dragged = CameraMove::from_measure((knocked, 0.6, 3.2), &s);
    let low_still = CameraMove::from_measure((Homography::identity(), 0.6, 0.4), &s);
    for cam in [dragged, low_still, CameraMove::unmeasured()] {
        let v = finish_white_black(&corr, cam, then, moved, &s);
        assert!(matches!(v, RealignVerdict::ScanAgain { .. }), "{v:?}");
        // With the footprint where the scan saw it, nothing moved.
        let v = finish_white_black(&corr, cam, then, then, &s);
        assert!(matches!(v, RealignVerdict::Unchanged(_)), "{v:?}");
    }
    // A footprint shrunk to 0.7 of its width is no bump: never repaired.
    let wild = footprint(0.7, Vec2::new(4.0, 2.0));
    let v = finish_white_black(&corr, believed(0.0), then, wild, &s);
    assert!(matches!(v, RealignVerdict::ScanAgain { .. }), "{v:?}");
}
