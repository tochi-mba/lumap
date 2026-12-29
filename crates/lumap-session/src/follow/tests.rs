//! Unit tests for ambient following and post-bump homography realignment.

use super::*;
use crate::state::ambient_presence::PresenceReading;
use lumap_core::camview::CameraView;
use lumap_core::geom::Homography;
use lumap_core::project::{demo_project, Piece};
use lumap_core::warp::Quad;
use lumap_vision::correspondence::Correspondence;
use lumap_vision::graycode::ScanStats;
use lumap_vision::realign::{dot_patterns, GuardSpot, RealignSettings, RealignVerdict};
use lumap_vision::{Gray, Rgba};
use std::path::PathBuf;
use std::sync::Arc;

#[test]
fn a_check_is_due_every_ten_minutes_while_the_scene_is_up() {
    let mut w = FollowWatch::default();
    let t0 = Instant::now();
    assert!(!w.due(true, t0));
    assert!(!w.due(true, t0 + WATCH_EVERY / 2));
    assert!(w.due(true, t0 + WATCH_EVERY));
    assert!(!w.due(true, t0 + WATCH_EVERY + Duration::from_secs(1)));
    assert!(!w.due(false, t0 + WATCH_EVERY * 3));
    assert_eq!(
        w.next_check, None,
        "the scene went away: the wait starts again"
    );
    assert!(!w.due(true, t0 + WATCH_EVERY * 3));
    assert!(w.due(true, t0 + WATCH_EVERY * 4));
}

#[test]
fn something_in_the_light_is_asked_about_the_third_time_in_a_row() {
    let mut w = FollowWatch::default();
    assert!(!w.in_the_way("left", 1));
    assert!(!w.in_the_way("left", 1));
    w.way_is_free("left");
    assert!(!w.in_the_way("left", 1));
    assert!(!w.in_the_way("left", 1));
    assert!(!w.in_the_way("right", 1), "each projector on its own");
    assert!(w.in_the_way("left", 1));
    assert!(!w.in_the_way("left", 1), "asked once");
    assert!(!w.in_the_way("left", 2), "a new scan starts over");
    assert!(!w.in_the_way("left", 2));
    assert!(w.in_the_way("left", 2));
    w.leave_it("left", 2);
    assert!(w.is_left("left", 2));
    assert!(!w.is_left("left", 3) && !w.is_left("right", 2));
}

#[test]
fn lumap_lights_the_wall_by_itself_only_when_asked_to_and_never_in_the_dark() {
    let mut e = editor_with_a_piece();
    e.fixed_clock_secs = Some(14.0 * 3600.0);
    assert_eq!(e.check_waits(), Some("it is switched off"), "until asked");
    assert!(e.set_param(
        "/ambient/check_position",
        lumap_core::params::ParamValue::Bool(true)
    ));
    assert_eq!(e.check_waits(), None);
    e.project.blackout = true;
    assert_eq!(e.check_waits(), Some("the wall is blacked out"));
    e.project.blackout = false;
    let next = |e: &Editor| e.next_check_hour().map(|h| (h * 60.0).round());
    e.fixed_clock_secs = Some(23.5 * 3600.0);
    let all_day = e.project.ambient.pieces.clone();
    for piece in &mut e.project.ambient.pieces {
        piece.hours = Some(lumap_core::project::day_part("evening").unwrap().hours);
    }
    assert_eq!(next(&e), Some(20.0 * 60.0 + 10.0));
    e.project.ambient.level = 0.0;
    assert_eq!(next(&e), None, "it never draws");
    e.project.ambient.level = 1.0;
    e.project.ambient.pieces = all_day;
    e.fixed_clock_secs = Some(7.1 * 3600.0);
    e.preview_hour = Some(23.5);
    assert_eq!(e.check_waits(), None);
    e.preview_hour = None;
    e.project.ambient.presence.enabled = true;
    let still = |e: &mut Editor, t| e.feed_presence(t, Some(PresenceReading::default()));
    still(&mut e, 0.0);
    assert_eq!(e.check_waits(), None);
    for t in [200.0, 1000.0] {
        still(&mut e, t);
        assert_eq!(e.check_waits(), Some("the room rests"), "{t}");
    }
    e.project.ambient.presence.enabled = false;
    e.feed_presence(1001.0, None);
    assert_eq!(e.check_waits(), None);
    e.project.ambient.level = 0.0;
    assert_eq!(
        e.check_waits(),
        Some("the scene draws nothing at this hour"),
        "dimmed to nothing"
    );
}

/// The quiet hours of the room keep the white away, and so does the night whether they are kept
/// or not. Lifted for a party, they still do.
#[test]
fn the_white_check_waits_for_the_end_of_the_quiet_hours_and_of_the_night() {
    let mut e = editor_with_a_piece();
    e.project.ambient.check_position = true;
    for (kept, first) in [(true, 7.0), (false, 5.0)] {
        e.edit_quiet_hours(|q| q.on = kept);
        for (hour, night) in [
            (22.9, false),
            (23.0, true),
            (2.5, true),
            (first - 0.1, true),
            (first + 0.1, false),
        ] {
            e.fixed_clock_secs = Some(hour * 3600.0);
            let waits = night.then_some("it is night");
            assert_eq!(e.check_waits(), waits, "{hour}");
        }
        e.fixed_clock_secs = Some(23.5 * 3600.0);
        let next = e.next_check_hour().map(|h| (h * 60.0).round());
        assert_eq!(next, Some(first * 60.0 + 10.0));
        e.lift_quiet_for_tonight();
        assert_eq!(e.check_waits(), Some("it is night"), "lifted");
        e.keep_quiet_again();
    }
}

#[test]
fn a_slide_already_followed_is_not_followed_twice() {
    let mut w = FollowWatch::default();
    assert_eq!(w.unfollowed("left", 1, (12.0, -3.0)), (12.0, -3.0));
    w.followed_now("left", 1, (12.0, -3.0));
    assert_eq!(w.unfollowed("left", 1, (12.0, -3.0)), (0.0, 0.0));
    assert_eq!(w.unfollowed("left", 1, (15.0, -3.0)), (3.0, 0.0));
    assert_eq!(w.unfollowed("left", 2, (15.0, -3.0)), (15.0, -3.0));
    assert_eq!(w.unfollowed("right", 1, (4.0, 0.0)), (4.0, 0.0));
}

#[test]
fn a_slide_is_told_in_the_projectors_size_now() {
    assert_eq!(
        in_output_pixels((12.0, -4.5), (160, 90), (160, 90)),
        (12.0, -4.5)
    );
    let (dx, dy) = in_output_pixels((12.0, -4.5), (160, 90), (1920, 1080));
    assert!((dx - 144.0).abs() < 1e-9 && (dy + 54.0).abs() < 1e-9);
}

fn editor_with_a_piece() -> Editor {
    let mut p = demo_project();
    let src = p.sources[0].id.clone();
    let s = p.surfaces.iter_mut().find(|s| s.id == "wall-left").unwrap();
    s.warp = WarpKind::Quad(Quad {
        corners: [
            Vec2::new(0.8, 0.4),
            Vec2::new(0.95, 0.4),
            Vec2::new(0.95, 0.6),
            Vec2::new(0.8, 0.6),
        ],
    });
    p.ambient.put(Piece::new("leaves", "wall-left", &src));
    Editor::new(p, None)
}

#[test]
fn a_face_whose_middle_leaves_the_picture_has_fallen() {
    let e = editor_with_a_piece();
    assert!(fallen_faces(&e, "left", 192.0, 0.0).is_empty());
    assert!(fallen_faces(&e, "left", 0.0, 300.0).is_empty());
    assert_eq!(
        fallen_faces(&e, "left", -300.0, 0.0),
        vec!["wall-left".to_string()]
    );
    assert!(fallen_faces(&e, "right", -300.0, 0.0).is_empty());
    assert!(fallen_faces(&e, "nowhere", -300.0, 0.0).is_empty());
}

#[test]
fn bezier_mesh_refit_preserves_mesh_and_redesign_stores_camera_quad() {
    use lumap_core::warp::BezierMesh;
    use lumap_vision::follow::RedesignProposal;

    let mut p = demo_project();
    let out_id = p.outputs[0].id.clone();
    let src_id = p.sources[0].id.clone();
    let mut mesh = BezierMesh::flat(2, 1).unwrap();
    for pt in &mut mesh.control_points {
        pt.x = 0.2 + pt.x * 0.5;
        pt.y = 0.2 + pt.y * 0.5;
    }
    let s = p.surfaces.iter_mut().find(|s| s.id == "wall-left").unwrap();
    s.warp = WarpKind::Bezier(mesh.clone());
    s.face_anchor = Some(FaceAnchor {
        name: "wall-left".into(),
        camera_quad: [Vec2::ZERO; 4],
        area: 0.25,
    });
    p.ambient.put(Piece::new("leaves", "wall-left", &src_id));
    let mut e = Editor::new(p, None);

    let before_x = match &e.project.surface("wall-left").unwrap().warp {
        WarpKind::Bezier(b) => b.control_points[0].x,
        WarpKind::Quad(_) => panic!("expected Bezier"),
    };
    let outcome = evaluate_slide(&mut e, &out_id, 8.0, 0.0, Vec::new(), &[]);
    assert!(matches!(
        outcome,
        FollowOutcome::AutoRefitted { surfaces: 1, .. }
    ));
    match &e.project.surface("wall-left").unwrap().warp {
        WarpKind::Bezier(b) => {
            assert_eq!(b.control_points.len(), mesh.control_points.len());
            let pw = f64::from(e.project.output(&out_id).unwrap().width);
            assert!((b.control_points[0].x - (before_x - 8.0 / pw)).abs() < 1e-6);
        }
        WarpKind::Quad(_) => panic!("mesh turned into quad"),
    }

    let scan = crate::scan::leaning_scan(&out_id);
    let cw = f64::from(scan.corr.cam_w);
    let ch = f64::from(scan.corr.cam_h);
    let target_quad = [
        Vec2::new(0.2, 0.2),
        Vec2::new(0.6, 0.2),
        Vec2::new(0.6, 0.6),
        Vec2::new(0.2, 0.6),
    ];
    let expected_cam = scan
        .map
        .sample(Vec2::new(
            target_quad[0].x * f64::from(scan.map.proj_w),
            target_quad[0].y * f64::from(scan.map.proj_h),
        ))
        .unwrap();
    e.scans.put(scan);
    let alert = MovedAlert {
        projector: out_id,
        dx_proj: 40.0,
        dy_proj: 0.0,
        px: 40.0,
        missing_faces: Vec::new(),
        stopped_pieces: vec!["leaves".into()],
        proposals: vec![RedesignProposal {
            piece_id: "leaves".into(),
            surface_id: "wall-left".into(),
            target_face: "door-panel".into(),
            target_quad,
            score: 0.9,
            words: "about the same size, sharp, flat".into(),
        }],
        wizard_open: false,
    };
    apply_redesign(&mut e, &alert);
    let anchor = e
        .project
        .surface("wall-left")
        .unwrap()
        .face_anchor
        .as_ref()
        .unwrap();
    assert!((anchor.camera_quad[0].x - expected_cam.x / cw).abs() < 1e-6);
    assert!((anchor.camera_quad[0].y - expected_cam.y / ch).abs() < 1e-6);
    assert!(
        (anchor.camera_quad[0] - target_quad[0]).length() > 0.01,
        "camera_quad must differ from projector target_quad"
    );
}

fn rig_fixture() -> (Editor, String, Vec<GuardSpot>, Gray, Gray, Homography) {
    let mut e = Editor::new(demo_project(), None);
    let out = e.project.outputs[0].clone();
    let (pw, ph) = (out.width, out.height);
    let (cw, ch) = (320u32, 180u32);
    let true_p = Homography::from_points(
        [
            Vec2::ZERO,
            Vec2::new(f64::from(pw), 0.0),
            Vec2::new(f64::from(pw), f64::from(ph)),
            Vec2::new(0.0, f64::from(ph)),
        ],
        [
            Vec2::new(28.0, 12.0),
            Vec2::new(f64::from(pw) - 18.0, 18.0),
            Vec2::new(f64::from(pw) - 12.0, f64::from(ph) - 14.0),
            Vec2::new(22.0, f64::from(ph) - 10.0),
        ],
    )
    .unwrap();
    let wall = |cx: f64, cy: f64| {
        95.0 + 35.0 * (cx * 0.05).sin() * (cy * 0.06).cos()
            + if (80.0..180.0).contains(&cx) && (40.0..150.0).contains(&cy) {
                45.0
            } else {
                0.0
            }
    };
    let mut map = vec![[f32::NAN; 2]; (cw * ch) as usize];
    let (sx, sy) = (f64::from(pw) / f64::from(cw), f64::from(ph) / f64::from(ch));
    for y in 0..ch {
        for x in 0..cw {
            map[y as usize * cw as usize + x as usize] = [
                ((f64::from(x) + 0.5) * sx) as f32,
                ((f64::from(y) + 0.5) * sy) as f32,
            ];
        }
    }
    let corr = Correspondence {
        cam_w: cw,
        cam_h: ch,
        proj_w: pw,
        proj_h: ph,
        proj: map,
        confidence: vec![240; (cw * ch) as usize],
        band: Vec::new(),
    };
    let scan_w = Gray::from_fn(cw, ch, |x, y| {
        (0.3 * wall(f64::from(x), f64::from(y)) + 160.0).clamp(0.0, 255.0) as u8
    });
    let scan_b = Gray::from_fn(cw, ch, |x, y| {
        (0.3 * wall(f64::from(x), f64::from(y)) + 20.0).clamp(0.0, 255.0) as u8
    });
    let rgba = Rgba::from_fn(cw, ch, |x, y| {
        let v = scan_w.get(x, y);
        [v, v, v, 255]
    });
    e.scans.put(ScanData::build(
        &out.id,
        PathBuf::new(),
        "cam",
        corr,
        scan_w,
        scan_b,
        &rgba,
        &ScanStats::default(),
    ));
    e.edit(|p| {
        p.surfaces[0].face_anchor = Some(FaceAnchor {
            name: "panel".into(),
            camera_quad: [
                Vec2::new(0.2, 0.2),
                Vec2::new(0.5, 0.2),
                Vec2::new(0.5, 0.5),
                Vec2::new(0.2, 0.5),
            ],
            area: 0.09,
        });
        let mut s2 = p.surfaces[0].clone();
        s2.id = "dome".into();
        s2.warp = WarpKind::Bezier(lumap_core::warp::BezierMesh::flat(1, 1).unwrap());
        p.surfaces.push(s2);
    });
    let spots = select_guard_spots_for_editor(&e, &out.id, 24);
    let (pp, mp) = dot_patterns(
        pw,
        ph,
        &spots,
        &lumap_vision::realign::DotPatternConfig::default(),
    );
    let render = |pat: &Gray| {
        Gray::from_fn(cw, ch, |x, y| {
            let c = Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
            let pv = true_p.map(Vec2::new(c.x * sx, c.y * sy)).unwrap();
            (0.35 * wall(c.x, c.y) + 0.55 * pat.sample(pv.x, pv.y) + 15.0).clamp(0.0, 255.0) as u8
        })
    };
    (e, out.id, spots, render(&pp), render(&mp), true_p)
}

fn assert_carried_matches_bump(old_scan: &ScanData, carried: &ScanData, true_p: &Homography) {
    let (cw, ch) = (old_scan.corr.cam_w, old_scan.corr.cam_h);
    let mut checked = 0usize;
    for gy in 0..8u32 {
        let cy = 10 + gy * (ch - 20) / 7;
        for gx in 0..10u32 {
            let cx = 10 + gx * (cw - 20) / 9;
            let Some(old_p) = old_scan.corr.get(cx, cy) else {
                continue;
            };
            let want = true_p.map(old_p).unwrap();
            let got = carried.corr.get(cx, cy).unwrap();
            assert!(
                got.distance(want) < 2.0,
                "corr ({cx}, {cy}): got {got:?}, expected {want:?} (d={:.2})",
                got.distance(want)
            );
            let cam_px = Vec2::new(f64::from(cx) + 0.5, f64::from(cy) + 0.5);
            let back = carried.map.sample(want).unwrap();
            assert!(
                back.distance(cam_px) < 1.5,
                "map ({cx}, {cy}): got {back:?}, expected {cam_px:?} (d={:.2})",
                back.distance(cam_px)
            );
            checked += 1;
        }
    }
    assert!(checked >= 40, "only checked {checked} grid points");
}

#[test]
fn realign_after_bump_refits_quad_and_bezier_once_and_restores_cleanly() {
    let (mut e, out_id, spots, pn, mn, true_p) = rig_fixture();
    let old_scan = e.scans.get(&out_id).unwrap();
    let orig_surf = e.project.surfaces.clone();
    let report = realign_after_bump(
        &mut e,
        &out_id,
        &spots,
        &pn,
        &mn,
        &RealignSettings::default(),
    );
    assert!(
        matches!(report.verdict, RealignVerdict::Repaired(_)),
        "{:?}",
        report.verdict
    );
    assert_eq!(report.refitted_surfaces, 2);
    assert!(matches!(
        e.project.surface("dome").unwrap().warp,
        WarpKind::Bezier(_)
    ));
    assert_eq!(report.room_model.as_ref().unwrap().validate(), Ok(()));
    let (pw, ph) = (
        f64::from(e.project.output(&out_id).unwrap().width),
        f64::from(e.project.output(&out_id).unwrap().height),
    );
    let mut checked_surfaces = 0usize;
    let mut checked_points = 0usize;
    for (orig, now) in orig_surf.iter().zip(&e.project.surfaces) {
        if orig.output == out_id {
            let (orig_pts, now_pts) = (orig.warp.points(), now.warp.points());
            assert_eq!(orig_pts.len(), now_pts.len(), "{}", orig.id);
            for (i, (op, np)) in orig_pts.iter().zip(&now_pts).enumerate() {
                let expected = true_p.map(Vec2::new(op.x * pw, op.y * ph)).unwrap();
                let got = Vec2::new(np.x * pw, np.y * ph);
                assert!(
                    got.distance(expected) < 2.0,
                    "{} point {i}: got {got:?}, expected {expected:?} (d={:.2})",
                    orig.id,
                    got.distance(expected)
                );
                checked_points += 1;
            }
            checked_surfaces += 1;
        } else {
            assert_eq!(
                now.warp, orig.warp,
                "{} on another projector stayed put",
                orig.id
            );
        }
    }
    assert_eq!(checked_surfaces, 2);
    assert_eq!(checked_points, 20, "4 quad corners + 16 Bezier points");
    let carried = e.scans.get(&out_id).unwrap();
    assert_carried_matches_bump(&old_scan, &carried, &true_p);
    let (again_spots, _) = guard_spots_for_put_back(&e, &out_id).unwrap();
    let (pn2, mn2) = rig_dot_photos(&e, &out_id, &again_spots, &true_p);
    let second = solve_put_back(
        &carried,
        &again_spots,
        &pn2,
        &mn2,
        &RealignSettings::default(),
    );
    assert!(
        matches!(second.verdict, RealignVerdict::Unchanged(_)),
        "second check after put-back: {:?}",
        second.verdict
    );
    assert!(restore_bumped_realign(&mut e, report.backup.unwrap()));
    assert_eq!(e.project.surfaces, orig_surf);
}

#[test]
fn realign_after_bump_rejects_bad_capture_without_corrupting_state() {
    let (mut e, out_id, spots, _, _, _) = rig_fixture();
    let orig_surf = e.project.surfaces.clone();
    let blank = Gray::from_fn(320, 180, |_, _| 90);
    let report = realign_after_bump(
        &mut e,
        &out_id,
        &spots,
        &blank,
        &blank,
        &RealignSettings::default(),
    );
    assert!(matches!(report.verdict, RealignVerdict::ScanAgain { .. }));
    assert_eq!(report.refitted_surfaces, 0);
    assert!(report.backup.is_none());
    assert_eq!(e.project.surfaces, orig_surf);
}

/// The two dot photos the fixture's camera takes of `spots` with the projector bumped by
/// `true_p` (the same wall and the same light as `rig_fixture`).
fn rig_dot_photos(
    e: &Editor,
    out_id: &str,
    spots: &[GuardSpot],
    true_p: &Homography,
) -> (Gray, Gray) {
    let out = e.project.output(out_id).unwrap();
    let (pw, ph) = (out.width, out.height);
    let (cw, ch) = (320u32, 180u32);
    let (sx, sy) = (f64::from(pw) / f64::from(cw), f64::from(ph) / f64::from(ch));
    let wall = |cx: f64, cy: f64| {
        95.0 + 35.0 * (cx * 0.05).sin() * (cy * 0.06).cos()
            + if (80.0..180.0).contains(&cx) && (40.0..150.0).contains(&cy) {
                45.0
            } else {
                0.0
            }
    };
    let (pp, mp) = dot_patterns(
        pw,
        ph,
        spots,
        &lumap_vision::realign::DotPatternConfig::default(),
    );
    let render = |pat: &Gray| {
        Gray::from_fn(cw, ch, |x, y| {
            let c = Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
            let pv = true_p.map(Vec2::new(c.x * sx, c.y * sy)).unwrap();
            (0.35 * wall(c.x, c.y) + 0.55 * pat.sample(pv.x, pv.y) + 15.0).clamp(0.0, 255.0) as u8
        })
    };
    (render(&pp), render(&mp))
}

#[test]
fn a_put_back_uses_the_spots_the_scan_kept_and_moves_every_surface_in_one_undo_step() {
    let (mut e, out_id, _, _, _, true_p) = rig_fixture();
    let scan = e.scans.get(&out_id).unwrap();
    assert_eq!(
        scan.stats.guards.len(),
        crate::scan::guard_spots::GUARD_COUNT
    );
    let (spots, from) = guard_spots_for_put_back(&e, &out_id).unwrap();
    assert_eq!(from, crate::scan::guard_spots::GuardSource::Kept);
    // The panel (surface 0, anchored) gets the spots it needs to tell when it alone moved.
    let on_panel = spots
        .iter()
        .filter(|s| s.face_id.as_deref() == Some("panel"))
        .count();
    assert!(on_panel >= 2, "{on_panel} spots on the panel");
    let orig = e.project.surfaces.clone();
    let steps = e.history.undo_len();
    let (pn, mn) = rig_dot_photos(&e, &out_id, &spots, &true_p);
    // The slow half runs without the editor (a worker thread in the app).
    let solved = solve_put_back(&scan, &spots, &pn, &mn, &RealignSettings::default());
    assert!(
        matches!(solved.verdict, RealignVerdict::Repaired(_)),
        "{:?}",
        solved.verdict
    );
    assert_eq!(e.project.surfaces, orig, "solving changes nothing");
    let report = apply_put_back(&mut e, &out_id, &scan, solved);
    assert_eq!(report.refitted_surfaces, 2);
    assert!(report.photo.is_some());
    assert_eq!(e.history.undo_len(), steps + 1, "one undo step");
    // The step is tagged, so that the app's scan can follow it through Undo and Redo.
    let step = report.step.unwrap();
    assert_eq!(e.history.tagged(step), lumap_core::undo::Tagged::Done);
    assert!(matches!(
        e.project.surface("dome").unwrap().warp,
        WarpKind::Bezier(_)
    ));
    // The carried scan replaced the old one, with spots of its own.
    let carried = e.scans.get(&out_id).unwrap();
    assert!(!Arc::ptr_eq(&carried, &scan));
    assert!(!carried.stats.guards.is_empty());
    // Taking it back: the one step, and the old scan.
    let backup = report.backup.unwrap();
    assert!(backup.applied_edit());
    let old = backup_scan(&backup);
    assert!(restore_with_scan(&mut e, true, old));
    assert_eq!(e.project.surfaces, orig);
    assert_eq!(e.history.undo_len(), steps);
    assert_eq!(e.history.tagged(step), lumap_core::undo::Tagged::Undone);
}

/// A camera move (the projector stayed): every point of every surface stays exactly where it
/// was, so with no surface anchored to the camera's picture no step is recorded at all, and
/// with one the step only carries its anchor.
#[test]
fn a_camera_move_records_a_step_only_when_an_anchor_changes() {
    let mut e = Editor::new(demo_project(), None);
    let out = e.project.outputs[0].id.clone();
    let corners = [
        Vec2::ZERO,
        Vec2::new(1.0, 0.0),
        Vec2::new(1.0, 1.0),
        Vec2::new(0.0, 1.0),
    ];
    let nudged = corners.map(|c| Vec2::new(c.x + 6.0, c.y + 4.0));
    let cam_move = Homography::from_points(corners, nudged).unwrap();
    // Warps whose corners are not round numbers: a rounding away would show.
    e.edit(|p| {
        for s in p.surfaces.iter_mut().filter(|s| s.output == out) {
            s.face_anchor = None;
            if let WarpKind::Quad(q) = &mut s.warp {
                for c in &mut q.corners {
                    c.x = c.x * 0.97 + 0.0123;
                    c.y = c.y * 0.93 + 0.0071;
                }
            }
        }
    });
    let before = e.project.clone();
    let steps = e.history.undo_len();
    let n =
        apply_homography_refit(&mut e, &out, &cam_move, &Homography::identity(), false).unwrap();
    assert_eq!(n, 0, "nothing changed");
    assert_eq!(e.project, before);
    assert_eq!(e.history.undo_len(), steps, "no step for nothing");

    let first = e
        .project
        .surfaces
        .iter()
        .position(|s| s.output == out)
        .unwrap();
    e.edit(|p| {
        p.surfaces[first].face_anchor = Some(FaceAnchor {
            name: "panel".into(),
            camera_quad: [
                Vec2::new(0.2, 0.2),
                Vec2::new(0.5, 0.2),
                Vec2::new(0.5, 0.5),
                Vec2::new(0.2, 0.5),
            ],
            area: 0.09,
        });
    });
    let warps: Vec<WarpKind> = e.project.surfaces.iter().map(|s| s.warp.clone()).collect();
    let steps = e.history.undo_len();
    let n =
        apply_homography_refit(&mut e, &out, &cam_move, &Homography::identity(), false).unwrap();
    assert_eq!(n, 1, "only the anchored surface");
    assert_eq!(e.history.undo_len(), steps + 1);
    let now: Vec<WarpKind> = e.project.surfaces.iter().map(|s| s.warp.clone()).collect();
    assert_eq!(now, warps, "no surface moved");
    let anchor = e.project.surfaces[first].face_anchor.clone().unwrap();
    assert!(anchor.camera_quad[0].distance(Vec2::new(0.2, 0.2)) > 1e-3);
    assert!(
        (anchor.area - 0.09).abs() < 1e-15,
        "the surface did not move: its area stays"
    );
}

/// What the decoder measured of the light stays with the carried scan: a shadow that only
/// glows with bounced light is still not reached after a put-back.
#[test]
fn a_put_back_keeps_the_scans_direct_light_and_glow() {
    let (mut e, out_id, _, _, _, true_p) = rig_fixture();
    let old = e.scans.get(&out_id).unwrap();
    let (cw, ch) = (old.corr.cam_w, old.corr.cam_h);
    let shadow = |x: u32, y: u32| (100..140).contains(&x) && (60..100).contains(&y);
    let rgba = Rgba::from_fn(cw, ch, |x, y| {
        let v = old.white.get(x, y);
        [v, v, v, 255]
    });
    let mut lit = ScanData::build(
        &out_id,
        PathBuf::new(),
        "cam",
        old.corr.clone(),
        old.white.clone(),
        old.black.clone(),
        &rgba,
        &ScanStats::default(),
    );
    lit.set_light(crate::scan::light::ScanLight {
        direct: Gray::from_fn(cw, ch, |x, y| if shadow(x, y) { 0 } else { 120 }),
        glow: Gray::from_fn(cw, ch, |x, y| if shadow(x, y) { 255 } else { 0 }),
        ..Default::default()
    });
    assert_eq!(lit.unreached.mask.get(120, 80), 255, "the fixture's shadow");
    e.scans.put(lit);
    let (spots, _) = guard_spots_for_put_back(&e, &out_id).unwrap();
    let (pn, mn) = rig_dot_photos(&e, &out_id, &spots, &true_p);
    let report = realign_after_bump(
        &mut e,
        &out_id,
        &spots,
        &pn,
        &mn,
        &RealignSettings::default(),
    );
    assert!(
        matches!(report.verdict, RealignVerdict::Repaired(_)),
        "{:?}",
        report.verdict
    );
    let carried = e.scans.get(&out_id).unwrap();
    assert!(carried.light.is_known(), "the direct light was kept");
    assert!(carried.light.direct.get(120, 80) <= 2);
    assert!(carried.light.direct.get(30, 30) >= 110);
    assert_eq!(carried.light.glow.get(120, 80), 255);
    assert_eq!(carried.light.glow.get(30, 30), 0);
    assert_eq!(
        carried.unreached.mask.get(120, 80),
        255,
        "the glowing shadow is still not reached"
    );
    assert_eq!(carried.unreached.mask.get(30, 30), 0);
}

#[test]
fn a_scan_made_before_spots_were_kept_chooses_them_from_its_photos_and_still_puts_it_back() {
    let (mut e, out_id, _, _, _, true_p) = rig_fixture();
    let old = e.scans.get(&out_id).unwrap();
    let rgba = Rgba::from_fn(old.white.width, old.white.height, |x, y| {
        let v = old.white.get(x, y);
        [v, v, v, 255]
    });
    let mut older = ScanData::build(
        &out_id,
        PathBuf::new(),
        "cam",
        old.corr.clone(),
        old.white.clone(),
        old.black.clone(),
        &rgba,
        &ScanStats::default(),
    );
    older.stats.guards.clear();
    e.scans.put(older);
    let (spots, from) = guard_spots_for_put_back(&e, &out_id).unwrap();
    assert_eq!(from, crate::scan::guard_spots::GuardSource::ChosenNow);
    assert!(spots.len() >= crate::scan::guard_spots::GUARD_COUNT);
    let (pn, mn) = rig_dot_photos(&e, &out_id, &spots, &true_p);
    let report = realign_after_bump(
        &mut e,
        &out_id,
        &spots,
        &pn,
        &mn,
        &RealignSettings::default(),
    );
    assert!(
        matches!(report.verdict, RealignVerdict::Repaired(_)),
        "{:?}",
        report.verdict
    );
    assert_eq!(report.refitted_surfaces, 2);
}

#[test]
fn a_put_back_during_a_running_show_moves_nothing() {
    let (mut e, out_id, spots, pn, mn, _) = rig_fixture();
    let scan = e.scans.get(&out_id).unwrap();
    let orig = e.project.surfaces.clone();
    let solved = solve_put_back(&scan, &spots, &pn, &mn, &RealignSettings::default());
    assert!(matches!(solved.verdict, RealignVerdict::Repaired(_)));
    e.store_cue("One", 0.0);
    e.store_cue("Two", 0.0);
    e.show_mode = true;
    assert!(e.cue_go(0, 0.0));
    e.tick_ambient(0.1);
    assert!(!e.wall_can_be_borrowed(), "the show has the room");
    let report = apply_put_back(&mut e, &out_id, &scan, solved);
    assert!(matches!(report.verdict, RealignVerdict::ScanAgain { .. }));
    assert_eq!(e.project.surfaces, orig);
    assert!(
        Arc::ptr_eq(&e.scans.get(&out_id).unwrap(), &scan),
        "the scan stays"
    );
}

/// The camera's picture was turned and its sides cut after the scan: the photos are compared as
/// they are, and what is put in place, and taken back, is the whole of the scan as it was taken.
#[test]
fn a_put_back_through_a_turned_and_cut_picture_carries_the_whole_scan() {
    let (mut e, out_id, _, _, _, true_p) = rig_fixture();
    let raw = (320, 180);
    let first = e.scans.get(&out_id).unwrap();
    let view = CameraView {
        crop: Some([16, 0, 304, 180]),
        ..CameraView::default().turned(90)
    };
    e.set_camera_view(view, Some(raw));
    let settle = |e: &mut Editor| {
        let until = Instant::now() + Duration::from_mins(2);
        while e.scans.any_loading() && Instant::now() < until {
            e.scans.receive();
            std::thread::sleep(Duration::from_millis(5));
        }
        assert!(!e.scans.any_loading());
    };
    settle(&mut e);
    let (spots, _) = guard_spots_for_put_back(&e, &out_id).unwrap();
    let (pn, mn) = rig_dot_photos(&e, &out_id, &spots, &true_p);
    let (w, h) = view.size(raw);
    let seen = |photo: &Gray| {
        Gray::from_fn(w, h, |x, y| {
            let (rx, ry) = view.to_raw(raw, x, y);
            photo.get(rx, ry)
        })
    };
    let settings = RealignSettings::default();
    let report = realign_after_bump(&mut e, &out_id, &spots, &seen(&pn), &seen(&mn), &settings);
    assert!(
        matches!(report.verdict, RealignVerdict::Repaired(_)),
        "{:?}",
        report.verdict
    );
    let whole = |scan: &ScanData| {
        assert_eq!(scan.stats.view, CameraView::default());
        assert_eq!((scan.corr.cam_w, scan.corr.cam_h), raw);
        // Cut off on either side while the picture was put back.
        assert!(scan.corr.get(8, 90).is_some() && scan.corr.get(310, 90).is_some());
    };
    let carried = e.scans.as_taken(&out_id).unwrap();
    whole(&carried);
    // The projector moved and the camera did not: what a camera pixel looks at moved with it.
    for (x, y) in [(8, 90), (160, 40), (250, 120)] {
        let want = true_p.map(first.corr.get(x, y).unwrap()).unwrap();
        let got = carried.corr.get(x, y).unwrap();
        assert!(
            got.distance(want) < 12.0,
            "({x}, {y}): {got:?}, not {want:?}"
        );
    }
    whole(&backup_scan(report.backup.as_ref().unwrap()));
    settle(&mut e);
    assert_eq!(e.scans.get(&out_id).unwrap().stats.view, view);
}

#[test]
fn bump_alert_only_pauses_visible_pieces_and_reset_clears_transient_hides() {
    use lumap_core::bumped_pieces::{BumpChoice, PieceVisibilitySnapshot};

    let mut p = demo_project();
    let out_id = p.outputs[0].id.clone();
    let src_id = p.sources[0].id.clone();
    p.ambient.put(Piece::new("shown", "wall-left", &src_id));
    let mut hidden = Piece::new("manual-hidden", "wall-left", &src_id);
    hidden.visible = false;
    p.ambient.put(hidden);
    let mut e = Editor::new(p, None);
    let steps = e.history.undo_len();

    let outcome = evaluate_slide(&mut e, &out_id, 40.0, 0.0, Vec::new(), &[]);
    let FollowOutcome::Alerted(alert) = outcome else {
        panic!("expected alert");
    };
    assert_eq!(alert.stopped_pieces, vec!["shown".to_string()]);
    assert_eq!(e.history.undo_len(), steps, "alert records no undo step");
    assert!(e.project.ambient.piece("shown").unwrap().visible);
    assert!(!e.project.ambient.piece("manual-hidden").unwrap().visible);

    // Ignoring adds no undo step and leaves saved flags untouched.
    ignore_alert(&mut e, &alert);
    assert_eq!(e.history.undo_len(), steps);
    assert!(e.project.ambient.piece("shown").unwrap().visible);
    assert!(!e.project.ambient.piece("manual-hidden").unwrap().visible);

    // FollowWatch transient hiding lifecycle (including show-change reset).
    let mut watch = FollowWatch::default();
    let snaps = vec![
        PieceVisibilitySnapshot {
            id: "shown".into(),
            projector: out_id.clone(),
            saved_visible: true,
        },
        PieceVisibilitySnapshot {
            id: "manual-hidden".into(),
            projector: out_id.clone(),
            saved_visible: false,
        },
    ];
    watch.begin_bump_alert(&out_id, &snaps);
    assert!(watch.bump_hide.is_waiting());
    assert!(!watch.bump_hide.render_state("shown", true, false).draw);
    assert!(
        !watch
            .bump_hide
            .render_state("manual-hidden", false, false)
            .draw
    );
    watch.reset_bump_for_show_change();
    assert!(!watch.bump_hide.is_waiting());
    assert!(watch.bump_hide.render_state("shown", true, false).draw);
    assert!(
        !watch
            .bump_hide
            .render_state("manual-hidden", false, false)
            .draw
    );

    // Answering LeaveIt keeps manual-hidden off and fades shown back softly.
    watch.begin_bump_alert(&out_id, &snaps);
    watch.answer_bump_alert(BumpChoice::LeaveIt);
    let t0 = Instant::now();
    watch.step_bump_fade(t0, false);
    watch.step_bump_fade(t0 + Duration::from_millis(750), false);
    let mid = watch.bump_hide.render_state("shown", true, false);
    assert!(mid.draw && mid.gain > 0.0 && mid.gain < 1.0);
    assert!(
        !watch
            .bump_hide
            .render_state("manual-hidden", false, false)
            .draw
    );
}

#[test]
fn apply_put_back_reviving_never_shows_a_manually_hidden_piece() {
    let (mut e, out_id, spots, pn, mn, _) = rig_fixture();
    let src_id = e.project.sources[0].id.clone();
    let mut hidden = Piece::new("manual-hidden", "wall-left", &src_id);
    hidden.visible = false;
    e.project.ambient.put(hidden);
    let scan = e.scans.get(&out_id).unwrap();
    let solved = solve_put_back(&scan, &spots, &pn, &mn, &RealignSettings::default());
    let _ = apply_put_back_reviving(
        &mut e,
        &out_id,
        &scan,
        solved,
        &["manual-hidden".to_string()],
    );
    assert!(!e.project.ambient.piece("manual-hidden").unwrap().visible);
}
