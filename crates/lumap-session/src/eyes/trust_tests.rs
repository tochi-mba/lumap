use super::*;
use crate::camera::fakes::eventually;
use crate::camera::CameraHub;
use crate::sighting::Check;
use lumap_core::project::{demo_project, CameraKind, CameraRole, CameraSlot};
use lumap_sources::live_input::camera::{CameraInfo, FakeCamera, FakeRig};
use lumap_sources::Frame;
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

const W: u32 = 128;
const H: u32 = 72;

fn run_check_with(
    editor: &mut Editor,
    cameras: &[(&str, bool)],
    projector: &str,
    bright_mode: bool,
) {
    run_check_part(editor, cameras, projector, bright_mode, false);
}

fn run_check_part(
    editor: &mut Editor,
    cameras: &[(&str, bool)],
    projector: &str,
    bright_mode: bool,
    half_only: bool,
) {
    let shown: Arc<Mutex<Vec<Option<Arc<Frame>>>>> = Arc::default();
    let fake_cams: Vec<FakeCamera> = cameras
        .iter()
        .map(|&(name, sees_proj)| {
            let shown = Arc::clone(&shown);
            FakeCamera::stepped(
                vec![CameraInfo::new(name, name)],
                Arc::new(move |n| {
                    let on = {
                        let s = shown.lock().unwrap();
                        (n as usize)
                            .checked_sub(4)
                            .and_then(|i| s.get(i).cloned().flatten())
                    };
                    let mut rgba = Vec::with_capacity((W * H * 4) as usize);
                    for y in 0..H {
                        for x in 0..W {
                            let base = 60.0
                                + 30.0 * (f64::from(x) / 9.0).sin() * (f64::from(y) / 7.0).cos();
                            let grain = f64::from((x * 31 + y * 17 + n as u32 * 13) % 5) - 2.0;
                            let mut v = if bright_mode { 250.0 } else { base + grain };
                            let in_wall = (32..96).contains(&x)
                                && (18..54).contains(&y)
                                && (!half_only || x < 64);
                            if sees_proj && in_wall && !bright_mode {
                                if let Some(f) = &on {
                                    let px = (x - 32) * f.width / 64;
                                    let py = (y - 18) * f.height / 36;
                                    v +=
                                        f64::from(f.rgba[((py * f.width + px) * 4) as usize]) * 0.5;
                                }
                            }
                            let u = v.clamp(0.0, 255.0) as u8;
                            rgba.extend_from_slice(&[u, u, u, 255]);
                        }
                    }
                    Frame {
                        width: W,
                        height: H,
                        rgba,
                    }
                }),
            )
        })
        .collect();
    let rig = Arc::new(FakeRig::new(fake_cams));
    let mut hub = CameraHub::new(Arc::clone(&rig) as Arc<_>);
    let start = Instant::now();
    for &(name, _) in cameras {
        assert!(eventually(|| hub.ensure(name, start).is_some()));
    }
    let mut check = Check::start(
        editor,
        cameras.iter().map(|&(n, _)| n.to_string()).collect(),
        &[projector.to_string()],
    );
    let mut now = start;
    let mut over = false;
    for _ in 0..600 {
        let on = editor.scan_pattern.as_ref().map(|(_, f)| Arc::clone(f));
        shown.lock().unwrap().push(on);
        for i in 0..cameras.len() {
            rig.camera(i).advance();
        }
        over = check.tick(editor, &mut hub, now);
        if over {
            break;
        }
        let asked = Instant::now();
        while !over && check.is_thinking() {
            assert!(asked.elapsed() < Duration::from_mins(1), "an answer");
            std::thread::sleep(Duration::from_millis(2));
            over = check.tick(editor, &mut hub, now);
        }
        if over {
            break;
        }
        now += Duration::from_millis(66);
    }
    assert!(over, "check must finish");
}

#[test]
#[allow(clippy::too_many_lines)]
fn every_row_of_the_trust_table_gives_the_right_answer() {
    let dir = tempfile::tempdir().unwrap();
    let mut p = demo_project();
    let mark = |called: &str, model: &str, conn: &str, w: u32, h: u32| {
        (
            Some(lumap_core::project::Placement {
                monitor: called.into(),
                x: 0,
                y: 0,
            }),
            Some(lumap_core::project::DisplayMark {
                called: called.into(),
                identity: lumap_core::project::DisplayIdentity::new(model, conn),
                width: w,
                height: h,
                standing: lumap_core::project::Standing::default(),
            }),
        )
    };
    let (lw, lh) = (p.outputs[0].width, p.outputs[0].height);
    (p.outputs[0].placement, p.outputs[0].display) =
        mark("DISPLAY1", "0123456789abcdef", "fedcba9876543210", lw, lh);
    let (rp, rd) = mark("DISPLAY2", "1111222233334444", "5555666677778888", lw, lh);
    p.outputs.push(lumap_core::project::Output {
        id: "right".into(),
        placement: rp,
        display: rd,
        ..p.outputs[0].clone()
    });
    p.camera.device = "main-cam".into();
    p.camera.views.push(CameraSlot {
        id: "side".into(),
        name: "Side camera".into(),
        kind: CameraKind::Device {
            device: "side-cam".into(),
        },
        role: CameraRole::SecondView,
        view: lumap_core::camview::CameraView::default(),
        beam_dimming: false,
        looks_at: None,
        night_vision: lumap_core::project::NightVisionMode::default(),
    });
    let mut e = Editor::new(p, None);
    e.sightings.sync(dir.path());
    let mut scan = crate::scan::leaning_scan("left");
    scan.stats.camera = "main-cam".into();
    e.scans.put(scan);

    // 1. Never proved.
    let t = trust(&e, "main-cam", "left", &CameraLiveStatus::default());
    assert_eq!(t.kind, TrustKind::NeverProved);
    assert_eq!(t.wall, WallTrust::None);
    assert!(t.presence);
    assert_eq!(t.action, Some("Check it"));

    // Run sighting check on left: main sees left, side does not see left.
    run_check_with(
        &mut e,
        &[("main-cam", true), ("side-cam", false)],
        "left",
        false,
    );

    // 2. Proved and scan is its own.
    let t = trust(&e, "main-cam", "left", &CameraLiveStatus::default());
    assert_eq!(t.kind, TrustKind::ProvedAndScanned);
    assert_eq!(t.wall, WallTrust::Exact);
    assert!(t.presence);

    // 3. Proved, not scanned (check main on right, which has no scan).
    run_check_with(
        &mut e,
        &[("main-cam", true), ("side-cam", true)],
        "right",
        false,
    );
    let t = trust(&e, "main-cam", "right", &CameraLiveStatus::default());
    assert_eq!(t.kind, TrustKind::SeesBoth);
    assert_eq!(t.wall, WallTrust::Rough);
    // On a single-projector setup, proved-not-scanned yields ProvedNotScanned.
    let t_side_right = trust(&e, "side-cam", "right", &CameraLiveStatus::default());
    assert_eq!(t_side_right.kind, TrustKind::ProvedNotScanned);
    assert_eq!(t_side_right.wall, WallTrust::Rough);

    // 4. Sees another projector (side sees right, not left).
    let t_side_left = trust(&e, "side-cam", "left", &CameraLiveStatus::default());
    assert_eq!(t_side_left.kind, TrustKind::SeesOtherProjector);
    assert_eq!(t_side_left.wall, WallTrust::None);
    assert!(t_side_left.why.contains("Sees right, not left"));

    // 5. Two projectors in view (main sees both left & right).
    let t_both = trust(&e, "main-cam", "left", &CameraLiveStatus::default());
    assert_eq!(t_both.kind, TrustKind::SeesBoth);
    assert_eq!(t_both.wall, WallTrust::Exact);

    // 5b. A legacy `None == None` display match never grants exact beam-mask trust.
    let mut e_legacy = Editor::new(demo_project(), None);
    e_legacy.sightings.sync(dir.path());
    e_legacy.project.camera.device = "legacy-cam".into();
    let mut legacy_scan = crate::scan::leaning_scan("left");
    legacy_scan.stats.camera = "legacy-cam".into();
    e_legacy.scans.put(legacy_scan);
    run_check_with(&mut e_legacy, &[("legacy-cam", true)], "left", false);
    assert!(!e_legacy.allows_beam_mask("legacy-cam", "left"));
    let t_legacy = trust(
        &e_legacy,
        "legacy-cam",
        "left",
        &CameraLiveStatus::default(),
    );
    assert_eq!(t_legacy.wall, WallTrust::Rough);
    assert_eq!(t_legacy.where_mask, None);
    assert_eq!(t_legacy.action, Some("Check it"));

    // 6. Does not see any projector.
    let mut away_proj = demo_project();
    away_proj.outputs.truncate(1);
    away_proj.camera.device = "away-cam".into();
    let mut e_away = Editor::new(away_proj, None);
    e_away.sightings.sync(dir.path());
    run_check_with(&mut e_away, &[("away-cam", false)], "left", false);
    let t_no = trust(&e_away, "away-cam", "left", &CameraLiveStatus::default());
    assert_eq!(t_no.kind, TrustKind::DoesNotSee);
    assert_eq!(t_no.wall, WallTrust::None);
    assert_eq!(t_no.action, Some("Aim it"));

    // 7. Cannot tell (daylight): uses rough last places while still room matches.
    let mut e_bright = Editor::new(demo_project(), None);
    e_bright.sightings.sync(dir.path());
    let mut scan_b = crate::scan::leaning_scan("left");
    scan_b.stats.camera = "bright-cam".into();
    e_bright.scans.put(scan_b);
    run_check_with(&mut e_bright, &[("bright-cam", true)], "left", true);
    let t_bright = trust(
        &e_bright,
        "bright-cam",
        "left",
        &CameraLiveStatus {
            still_room_matches: Some(true),
            checked_at: Some("18:05".into()),
            ..CameraLiveStatus::default()
        },
    );
    assert_eq!(t_bright.kind, TrustKind::CannotTell);
    assert_eq!(t_bright.wall, WallTrust::Rough);
    assert!(t_bright.why.contains("18:05"));

    // 8. Lost the proof (nudged).
    let t_lost = trust(
        &e,
        "side-cam",
        "right",
        &CameraLiveStatus {
            nudge_lost: true,
            takeover_camera: Some("The phone".into()),
            ..CameraLiveStatus::default()
        },
    );
    assert_eq!(t_lost.kind, TrustKind::LostProof);
    assert_eq!(t_lost.wall, WallTrust::None);
    assert!(t_lost.presence);
    assert!(t_lost.why.contains("The phone has taken over"));
    assert_eq!(t_lost.action, Some("Check it"));

    // 9. Being carried.
    let t_carry = trust(
        &e,
        "main-cam",
        "left",
        &CameraLiveStatus {
            being_carried: true,
            ..CameraLiveStatus::default()
        },
    );
    assert_eq!(t_carry.kind, TrustKind::BeingCarried);
    assert_eq!(t_carry.wall, WallTrust::None);
    assert!(!t_carry.presence);
    assert!(t_carry.cannot_say_empty);

    // 10. Seeing itself in a mirror.
    let t_ref = trust(
        &e,
        "main-cam",
        "left",
        &CameraLiveStatus {
            reflection: true,
            ..CameraLiveStatus::default()
        },
    );
    assert_eq!(t_ref.kind, TrustKind::SeeingReflection);
    assert_eq!(t_ref.wall, WallTrust::None);
    assert!(!t_ref.presence);

    // 11. Black, stuck, gone.
    let t_dead = trust(
        &e,
        "main-cam",
        "left",
        &CameraLiveStatus {
            healthy: false,
            ..CameraLiveStatus::default()
        },
    );
    assert_eq!(t_dead.kind, TrustKind::Unusable);
    assert_eq!(t_dead.wall, WallTrust::None);
    assert!(!t_dead.presence);
    assert!(t_dead.cannot_say_empty);

    // 12. Sees part of it (only half the squares seen).
    let mut part_proj = demo_project();
    part_proj.outputs.truncate(1);
    (part_proj.outputs[0].placement, part_proj.outputs[0].display) =
        mark("DISPLAY1", "0123456789abcdef", "fedcba9876543210", lw, lh);
    part_proj.camera.device = "part-cam".into();
    let mut e_part = Editor::new(part_proj, None);
    e_part.sightings.sync(dir.path());
    let mut scan_p = crate::scan::leaning_scan("left");
    scan_p.stats.camera = "part-cam".into();
    e_part.scans.put(scan_p);
    run_check_part(&mut e_part, &[("part-cam", true)], "left", false, true);
    let t_part = trust(&e_part, "part-cam", "left", &CameraLiveStatus::default());
    assert_eq!(t_part.kind, TrustKind::SeesPart);
    assert_eq!(t_part.wall, WallTrust::Exact);
    assert!(t_part.where_mask.is_some());

    // 13. Meant for people & Meant for a desk.
    e.edit(|p| p.camera.set_looks_at("side-cam", LooksAt::People));
    let t_ppl = trust(&e, "side-cam", "left", &CameraLiveStatus::default());
    assert_eq!(t_ppl.kind, TrustKind::MeantForPeople);
    assert_eq!(t_ppl.wall, WallTrust::None);
    assert!(t_ppl.presence);

    e.edit(|p| p.camera.set_looks_at("side-cam", LooksAt::Desk));
    let t_desk = trust(&e, "side-cam", "left", &CameraLiveStatus::default());
    assert_eq!(t_desk.kind, TrustKind::MeantForDesk);
    assert_eq!(t_desk.wall, WallTrust::None);
    assert!(!t_desk.presence);
    assert!(t_desk.desk_draw);
}

fn textured_room(shift_x: i64, shift_y: i64, brightness: f64) -> Gray {
    Gray::from_fn(240, 160, |x, y| {
        let sx = i64::from(x) - shift_x;
        let sy = i64::from(y) - shift_y;
        let wave = ((sx as f64 * 0.21).sin() * (sy as f64 * 0.17).cos() * 0.5 + 0.5) * 160.0;
        let stripe = if ((sx / 18) + (sy / 14)) % 2 == 0 {
            45.0
        } else {
            0.0
        };
        ((wave + stripe + 30.0) * brightness)
            .round()
            .clamp(0.0, 255.0) as u8
    })
}

fn blank_corr(w: u32, h: u32) -> lumap_vision::correspondence::Correspondence {
    lumap_vision::correspondence::Correspondence {
        cam_w: w,
        cam_h: h,
        proj_w: w,
        proj_h: h,
        proj: vec![[f32::NAN; 2]; (w * h) as usize],
        confidence: vec![255; (w * h) as usize],
        band: Vec::new(),
    }
}

#[test]
fn second_camera_moved_40_px_while_off_is_not_believed_for_hands() {
    let reference = textured_room(0, 0, 1.0);
    let moved = textured_room(40, 0, 1.0);
    let corr = blank_corr(reference.width, reference.height);
    let mut tracker = NudgeTracker::default();
    let t0 = Instant::now();

    assert_eq!(tracker.pose_state("side"), PoseState::Unconfirmed);
    assert!(!tracker.may_take_over("side"));

    tracker.update("side", 1, &reference, &reference, &corr, moved, t0);
    assert!(tracker.lost_proof("side"));
    assert!(tracker.untrusted("side"));
    assert!(!tracker.may_take_over("side"));
    assert!(matches!(
        tracker.pose_state("side"),
        PoseState::MovedFar | PoseState::LostMatch
    ));

    let mut p = demo_project();
    p.camera.device = "main-cam".into();
    let editor = Editor::new(p, None);
    let t = trust(
        &editor,
        "side",
        "left",
        &CameraLiveStatus {
            pose_state: Some(tracker.pose_state("side")),
            ..CameraLiveStatus::default()
        },
    );
    assert_eq!(t.kind, TrustKind::LostProof);
    assert_eq!(t.wall, WallTrust::None);
}

#[test]
fn second_camera_requires_positive_still_confirmation_and_dim_room_explains_why() {
    let reference = textured_room(0, 0, 1.0);
    let dark = textured_room(0, 0, 0.08);
    let corr = blank_corr(reference.width, reference.height);
    let mut tracker = NudgeTracker::default();
    let t0 = Instant::now();

    // First two frames stay Unconfirmed (fail-closed during the first half-second).
    for step in 0..2 {
        tracker.update(
            "side",
            1,
            &reference,
            &reference,
            &corr,
            reference.clone(),
            t0 + Duration::from_millis(step * 250),
        );
        assert_eq!(tracker.pose_state("side"), PoseState::Unconfirmed);
        assert!(!tracker.confirmed_still("side"));
        assert!(!tracker.may_take_over("side"));
    }

    // Third consecutive still frame confirms pose and allows handover.
    tracker.update(
        "side",
        1,
        &reference,
        &reference,
        &corr,
        reference.clone(),
        t0 + Duration::from_millis(500),
    );
    assert_eq!(tracker.pose_state("side"), PoseState::Still);
    assert!(tracker.confirmed_still("side"));
    assert!(tracker.may_take_over("side"));

    // Dim room never silently refuses without saying why in words.
    tracker.update_with_role(
        "dim-cam",
        GuardCameraRole::Main,
        1,
        &reference,
        &reference,
        &corr,
        dark,
        t0 + Duration::from_millis(600),
    );
    assert_eq!(tracker.pose_state("dim-cam"), PoseState::TooDimToConfirm);
    assert!(tracker.pose_reason("dim-cam").contains("too dim"));
    assert!(tracker.lost_proof("dim-cam"));

    let mut p = demo_project();
    p.camera.device = "dim-cam".into();
    let editor = Editor::new(p, None);
    let t = trust(
        &editor,
        "dim-cam",
        "left",
        &CameraLiveStatus {
            pose_state: Some(PoseState::TooDimToConfirm),
            ..CameraLiveStatus::default()
        },
    );
    assert_eq!(t.kind, TrustKind::CannotTell);
    assert_eq!(t.wall, WallTrust::None);
    assert!(t.why.contains("too dim"));

    // Resetting clears the still streak back to Unconfirmed.
    tracker.reset_camera("side");
    assert_eq!(tracker.pose_state("side"), PoseState::Unconfirmed);
    assert!(!tracker.may_take_over("side"));
}
