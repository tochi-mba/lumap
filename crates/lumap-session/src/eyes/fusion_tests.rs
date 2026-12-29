#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::*;
use crate::scan::leaning_scan;
use crate::scan::multicam::AuxScanView;
use crate::vision::DelaySource;
use lumap_core::project::CameraRole;
use lumap_vision::gestures::HandPose;
use std::time::Duration;

const MAIN: &str = "cam";
const SIDE: &str = "Side cam (fusion test)";
const SIZE: (u32, u32) = (160, 90);

fn two_cam_scan() -> ScanData {
    let mut scan = leaning_scan("wall");
    let side = leaning_scan("wall");
    let mut stats = side.stats.clone();
    stats.camera = SIDE.into();
    scan.views.insert(
        "side".into(),
        AuxScanView {
            camera_id: "side".into(),
            camera_name: "Side cam".into(),
            role: CameraRole::SecondView,
            corr: side.corr.clone(),
            map: side.map.clone(),
            white: side.white.clone(),
            black: side.black.clone(),
            stats,
            lag_ms: 80,
        },
    );
    scan
}

fn hand_at(x: f64, y: f64, palm: f64, handedness: f64, track: u32, carried: bool) -> HandPose {
    let mut lm = [Vec2::new(x, y); 21];
    // Wrist at y + palm, MCP knuckles (5, 9, 13, 17) across x; pinch point at (x, y).
    lm[0] = Vec2::new(x, y + palm);
    lm[5] = Vec2::new(x - palm * 0.3, y);
    lm[9] = Vec2::new(x, y);
    lm[13] = Vec2::new(x + palm * 0.3, y);
    lm[17] = Vec2::new(x + palm * 0.5, y);
    lm[4] = Vec2::new(x, y);
    lm[8] = Vec2::new(x, y);
    HandPose {
        landmarks: lm,
        handedness,
        score: 0.95,
        track,
        carried,
    }
}

fn report(camera: &str, at: Instant, taken_secs: f64, hands: Vec<HandPose>) -> Seen {
    Seen {
        camera: camera.into(),
        size: SIZE,
        hands,
        at: Some(at),
        taken: at.checked_sub(Duration::from_millis(80)),
        taken_secs: Some(taken_secs),
        taken_spread: Some(Duration::from_millis(20)),
        delay_known: true,
        delay_source: DelaySource::Scan,
        ..Seen::default()
    }
}

#[test]
fn covering_camera_a_continues_hand_tracking_from_camera_b() {
    let scan = two_cam_scan();
    let mut fusion = RoomFusion::default();
    let t0 = Instant::now() + Duration::from_secs(5);
    let main_seen = report(
        MAIN,
        t0,
        1.0,
        vec![hand_at(80.0, 45.0, 48.0, 1.0, 1, false)],
    );
    let side_seen = report(
        SIDE,
        t0,
        1.0,
        vec![hand_at(80.0, 45.0, 48.0, 1.0, 2, false)],
    );

    let both = fusion
        .best_hand_on(
            "wall",
            &scan,
            &[&main_seen, &side_seen],
            |_| true,
            None,
            None,
            t0,
            1.0,
        )
        .unwrap();
    assert_eq!(both.camera, MAIN);

    // Main camera is covered: its hand disappears and lens_covered is true.
    let mut main_covered = report(MAIN, t0 + Duration::from_millis(100), 1.1, Vec::new());
    main_covered.lens_covered = true;
    let side_live = report(
        SIDE,
        t0 + Duration::from_millis(100),
        1.1,
        vec![hand_at(82.0, 45.0, 48.0, 1.0, 2, false)],
    );
    let continued = fusion
        .best_hand_on(
            "wall",
            &scan,
            &[&main_covered, &side_live],
            |_| true,
            None,
            None,
            t0 + Duration::from_millis(100),
            1.1,
        )
        .unwrap();
    assert_eq!(continued.camera, SIDE);
    assert!(continued.norm_pos.is_finite());

    // RoomClock also retains the track when camera B reports it.
    assert!(fusion.take_report("wall", &main_seen, &scan, true));
    assert!(fusion.take_report("wall", &side_live, &scan, true));
    let snap = fusion.evaluate_wall("wall", t0 + Duration::from_millis(120));
    assert_eq!(snap.hands.len(), 1);
}

#[test]
fn trust_scoring_prefers_proved_larger_fresher_camera_and_rejects_unproved() {
    let scan = two_cam_scan();
    let mut fusion = WallFusion::default();
    let t0 = Instant::now() + Duration::from_secs(5);
    // Main sees a tiny distant hand (16 px < 40 px); Side sees a clear 50 px hand.
    let tiny_main = report(
        MAIN,
        t0,
        1.0,
        vec![hand_at(80.0, 45.0, 16.0, 1.0, 1, false)],
    );
    let clear_side = report(
        SIDE,
        t0,
        1.0,
        vec![hand_at(80.0, 45.0, 50.0, 1.0, 2, false)],
    );
    let pick = fusion
        .select_best_hand(
            &scan,
            &[&tiny_main, &clear_side],
            |_| true,
            None,
            None,
            t0,
            1.0,
        )
        .unwrap();
    assert_eq!(pick.camera, SIDE);

    // If Side loses proof (nudged), Main takes over immediately.
    let fallback = fusion
        .select_best_hand(
            &scan,
            &[&tiny_main, &clear_side],
            |cam| cam != SIDE,
            None,
            None,
            t0,
            1.0,
        )
        .unwrap();
    assert_eq!(fallback.camera, MAIN);

    // Dark/covered camera yields zero exposure trust.
    let mut dark_main = tiny_main;
    dark_main.cannot_see = true;
    assert!(fusion
        .select_best_hand(
            &scan,
            &[&dark_main, &clear_side],
            |cam| cam != SIDE,
            None,
            None,
            t0,
            1.0,
        )
        .is_none());
}

#[test]
fn two_cameras_disagreeing_never_average_and_emit_check_sentence_after_one_second() {
    let scan = two_cam_scan();
    let mut fusion = WallFusion::default();
    let t0 = Instant::now() + Duration::from_secs(5);
    let main_r = report(
        MAIN,
        t0,
        1.0,
        vec![hand_at(70.0, 45.0, 50.0, 1.0, 1, false)],
    );
    let side_r = report(
        SIDE,
        t0,
        1.0,
        vec![hand_at(82.0, 45.0, 50.0, 1.0, 2, false)],
    );

    let first = fusion
        .select_best_hand(
            &scan,
            &[&main_r, &side_r],
            |_| true,
            None,
            Some("the door"),
            t0,
            1.0,
        )
        .unwrap();
    assert_eq!(first.camera, MAIN);
    assert!(fusion.disagreement_sentence().is_none());

    let later = t0 + Duration::from_millis(1200);
    let main_2 = report(
        MAIN,
        later,
        2.2,
        vec![hand_at(70.0, 45.0, 50.0, 1.0, 1, false)],
    );
    let side_2 = report(
        SIDE,
        later,
        2.2,
        vec![hand_at(82.0, 45.0, 50.0, 1.0, 2, false)],
    );
    let held = fusion
        .select_best_hand(
            &scan,
            &[&main_2, &side_2],
            |_| true,
            None,
            Some("the door"),
            later,
            2.2,
        )
        .unwrap();
    // Never averaged: matches main camera's exact position.
    assert_eq!(held.camera, MAIN);
    assert!((held.norm_pos.x - first.norm_pos.x).abs() < 1e-6);
    let notice = fusion.disagreement_sentence().unwrap();
    assert!(notice.starts_with("Two cameras disagree by "), "{notice}");
    assert!(notice.ends_with("near the door. Check them."), "{notice}");
}

#[test]
fn mirrored_camera_map_swaps_handedness_and_flags_isolated_mirror_patch() {
    let (w, h) = (24_u32, 24_u32);
    let mut proj = Vec::with_capacity((w * h) as usize);
    for y in 0..h {
        for x in 0..w {
            // Mirrored globally: image right moves projector left.
            proj.push([(w - 1 - x) as f32, y as f32]);
        }
    }
    let mut corr = Correspondence {
        cam_w: w,
        cam_h: h,
        proj_w: w,
        proj_h: h,
        proj,
        confidence: vec![255; (w * h) as usize],
        band: Vec::new(),
    };
    let (kind, patches) = map_handedness(&corr);
    assert_eq!(kind, Handedness::Mirrored);
    assert!(patches.is_empty());
    assert!((hand_handedness_for_wall(&corr, 0.0) - 1.0).abs() < 1e-9);

    // Insert a flipped 2x2 patch (an isolated mirror on the wall).
    corr.proj[0] = [0.0, 0.0];
    corr.proj[2] = [2.0, 0.0];
    corr.proj[2 * w as usize] = [0.0, 2.0];
    let (kind2, mirror_ids) = map_handedness(&corr);
    assert_eq!(kind2, Handedness::Mirrored);
    assert!(!mirror_ids.is_empty());
}

#[test]
fn multiple_hands_deduplicate_and_cap_two_per_person() {
    let scan = two_cam_scan();
    let mut fusion = RoomFusion::default();
    let t0 = Instant::now() + Duration::from_secs(5);
    let main_r = report(
        MAIN,
        t0,
        1.0,
        vec![hand_at(80.0, 45.0, 48.0, 1.0, 1, false)],
    );
    let side_r = report(
        SIDE,
        t0,
        1.0,
        vec![hand_at(81.0, 45.0, 48.0, 1.0, 2, false)],
    );
    assert_eq!(fusion.merged_hand_count(&scan, &[&main_r, &side_r], t0), 1);

    let person = PersonView {
        id: 1,
        sharp: Vec2::new(1.0, 1.0),
        drawn: Vec2::new(1.0, 1.0),
        vel: Vec2::ZERO,
        state: crate::vision::TrackState::Seen,
        cameras: vec![MAIN.into()],
        steering_camera: Some(MAIN.into()),
        count_only: false,
        off_wall_cm: None,
    };
    let cands = [
        HandCandidate {
            hand_id: 1,
            x: 95.0,
            y: 90.0,
            confidence: 0.95,
        },
        HandCandidate {
            hand_id: 2,
            x: 110.0,
            y: 95.0,
            confidence: 0.85,
        },
        HandCandidate {
            hand_id: 3,
            x: 100.0,
            y: 100.0,
            confidence: 0.4,
        },
    ];
    let assigned = assign_wall_hands(&[person], &cands);
    assert_eq!(assigned.assigned, vec![(1, 1), (2, 1)]);
    assert_eq!(assigned.waiting, vec![3]);
}

#[test]
fn guessed_and_gone_tracks_keep_beam_dimming_held() {
    let scan = two_cam_scan();
    let mut fusion = RoomFusion::default();
    let t0 = Instant::now() + Duration::from_secs(5);
    let light = Seen {
        camera: MAIN.into(),
        size: SIZE,
        spot: Some((Vec2::new(80.0, 45.0), 1.0)),
        at: Some(t0),
        taken: t0.checked_sub(Duration::from_millis(80)),
        taken_secs: Some(1.0),
        delay_known: true,
        delay_source: DelaySource::Scan,
        ..Seen::default()
    };
    assert!(fusion.take_report("wall", &light, &scan, true));
    let _ = fusion.evaluate_wall("wall", t0);
    assert!(fusion.keep_dimmed("wall"));

    // 0.35 s later the track is Guessed (no fresh frame): dimming must remain held.
    let guessed_at = t0 + Duration::from_millis(350);
    let snap = fusion.evaluate_wall("wall", guessed_at);
    assert_eq!(snap.people.len(), 1);
    assert!(snap.people[0].is_unsure());
    assert!(fusion.keep_dimmed("wall"));
    assert!(!fusion.osc_messages("wall").is_empty());
}
