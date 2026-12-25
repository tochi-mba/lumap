use super::*;
use lumap_core::command::{Actor, Command, CommandEnvelope};
use lumap_core::geom::Vec2;
use lumap_core::project::{demo_project, Piece};
use std::sync::Arc;

#[test]
fn cannot_see_holds_last_state_and_other_signs_count_as_someone() {
    let mut p = demo_project();
    let surf = p.surfaces[0].id.clone();
    let src = p.sources[0].id.clone();
    p.ambient.pieces.push(Piece::new("art", &surf, &src));
    p.ambient.enabled = true;
    p.ambient.presence = PresenceConfig {
        enabled: true,
        rest_after_secs: 10.0,
        dark_after_secs: 25.0,
        wake_secs: 0.0,
        ..PresenceConfig::default()
    };
    let mut e = Editor::new(p, None);

    e.feed_presence(
        0.0,
        Some(PresenceReading {
            motion: 0.3,
            at: None,
        }),
    );
    assert!(e.presence.seeing_someone);
    e.feed_presence(12.0, Some(PresenceReading::default()));
    assert_eq!(e.presence_state(), PresenceState::Resting);
    assert!(!e.presence.seeing_someone);

    // Picture too dark to judge: holds Resting indefinitely rather than going Dark.
    e.feed_presence(40.0, Some(PresenceReading::cannot_see()));
    assert!(e.presence.cannot_see);
    assert_eq!(e.presence_state(), PresenceState::Resting);

    // Normal picture again -> reaches Dark, offering faint floor glow.
    e.feed_presence(70.0, Some(PresenceReading::default()));
    assert_eq!(e.presence_state(), PresenceState::Dark);
    assert!((e.dark_floor_glow() - DARK_FLOOR_GLOW).abs() < 1e-9);

    // Hands count as somebody too, waking the room.
    e.hand_cursor
        .insert("left".into(), (Vec2::new(0.5, 0.5), false));
    e.feed_presence(71.0, Some(PresenceReading::default()));
    assert!(e.presence.seeing_someone);
    assert_eq!(e.presence_state(), PresenceState::Greeting);
    assert_eq!(e.dark_floor_glow(), 0.0);
    e.hand_cursor.clear();

    // Phone remote action also counts as somebody there.
    let _ = e.dispatch(
        CommandEnvelope::new(Actor::PhoneRemote, Command::ToggleAmbient),
        72.0,
    );
    e.feed_presence(72.5, Some(PresenceReading::default()));
    assert!(e.presence.seeing_someone);

    // Controller button press also counts.
    e.game.gamepad_state.connected = true;
    e.game.gamepad_state.buttons.0 = 1;
    e.feed_presence(73.0, Some(PresenceReading::default()));
    assert!(e.presence.seeing_someone);
}

#[test]
fn moving_look_over_expect_reaches_dark_without_false_wakes() {
    use lumap_vision::correspondence::Correspondence;
    use lumap_vision::expect::{Expect, ScanView, SHOWN_H, SHOWN_W};
    use lumap_vision::motion::MotionDetector;
    use lumap_vision::Gray;

    let mut p = demo_project();
    let surf = p.surfaces[0].id.clone();
    let src = p.sources[0].id.clone();
    p.ambient.pieces.push(Piece::new("art", &surf, &src));
    p.ambient.enabled = true;
    p.ambient.presence = PresenceConfig {
        enabled: true,
        rest_after_secs: 180.0,
        dark_after_secs: 900.0,
        wake_secs: 0.4,
        ..PresenceConfig::default()
    };
    let mut e = Editor::new(p, None);

    let mut proj = Vec::with_capacity((SHOWN_W * SHOWN_H) as usize);
    for y in 0..SHOWN_H {
        for x in 0..SHOWN_W {
            proj.push([x as f32 + 0.5, y as f32 + 0.5]);
        }
    }
    let scan = ScanView {
        corr: Arc::new(Correspondence {
            cam_w: SHOWN_W,
            cam_h: SHOWN_H,
            proj_w: SHOWN_W,
            proj_h: SHOWN_H,
            proj,
            confidence: vec![255; (SHOWN_W * SHOWN_H) as usize],
            band: Vec::new(),
        }),
        white: Arc::new(Gray::from_fn(SHOWN_W, SHOWN_H, |_, _| 210)),
        black: Arc::new(Gray::from_fn(SHOWN_W, SHOWN_H, |_, _| 25)),
    };
    let mut exp = Expect::new();
    exp.set_scan("left", scan.clone(), Some(1.5));
    let mut det = MotionDetector::new(SHOWN_W, SHOWN_H);

    let look = |t: f64| {
        Gray::from_fn(SHOWN_W, SHOWN_H, |x, _| {
            let cx = ((t * 0.5).sin() * 0.5 + 0.5) * f64::from(SHOWN_W);
            let d = (f64::from(x) - cx).abs();
            (35.0 + (1.0 - (d / 25.0).min(1.0)) * 200.0) as u8
        })
    };

    // Simulate 16 minutes at 2 Hz (every 0.5 s) with a moving look 1.5 s late and nobody there.
    for step in 0..=1920 {
        let t = f64::from(step) * 0.5;
        exp.push_shown("left", &look(t), t);
        let s_cam = look((t - 1.5).max(0.0));
        let cam = Gray::from_fn(SHOWN_W, SHOWN_H, |x, y| {
            let b = f64::from(scan.black.get(x, y));
            let w = f64::from(scan.white.get(x, y));
            let s = f64::from(s_cam.get(x, y)) / 255.0;
            (b + (w - b) * s).clamp(0.0, 255.0) as u8
        });
        let range = exp.observe(&cam, t);
        det.update_expected(&cam, range.as_ref(), t);
        let (energy, centre) = det.presence();
        e.feed_presence(
            t,
            Some(PresenceReading {
                motion: energy,
                at: centre.map(|c| [c.x, c.y]),
            }),
        );
    }
    assert_eq!(e.presence_state(), PresenceState::Dark);
}

#[test]
fn presence_settles_1s_enter_4s_leave_and_never_evicts_user_messages() {
    use lumap_core::companion::CompanionEventKind;
    use std::time::Instant;

    let mut e = Editor::new(demo_project(), None);
    e.companion_settings(|c| c.enabled = true);
    e.project.ambient.presence.enabled = true;
    e.project.ambient.presence.wake_secs = 0.0;
    let t0 = Instant::now();

    e.push_companion_event(CompanionEventKind::UserMessage, "Remember keys", None, None);

    e.feed_presence(
        0.0,
        Some(PresenceReading {
            motion: 0.4,
            at: Some([0.3, 0.5]),
        }),
    );
    e.tick_companion(t0, 0.0, None);
    assert!(!e.companion.person_settled);
    e.tick_companion(t0, 0.6, None);
    assert!(!e.companion.person_settled);
    e.feed_presence(
        0.7,
        Some(PresenceReading {
            motion: 0.0,
            at: None,
        }),
    );
    e.tick_companion(t0, 0.7, None);
    e.feed_presence(
        1.0,
        Some(PresenceReading {
            motion: 0.4,
            at: Some([0.3, 0.5]),
        }),
    );
    e.tick_companion(t0, 1.0, None);
    e.tick_companion(t0, 1.9, None);
    assert!(!e.companion.person_settled);
    e.tick_companion(t0, 2.0, None);
    assert!(e.companion.person_settled);
    assert_eq!(e.companion.presence_events.len(), 1);
    assert_eq!(
        e.companion.presence_events[0].kind,
        CompanionEventKind::PersonEntered
    );

    e.feed_presence(
        3.0,
        Some(PresenceReading {
            motion: 0.0,
            at: None,
        }),
    );
    e.tick_companion(t0, 3.0, None);
    e.tick_companion(t0, 6.5, None);
    assert!(e.companion.person_settled, "must wait 4 s to settle leave");
    e.tick_companion(t0, 7.0, None);
    assert!(!e.companion.person_settled);
    assert_eq!(e.companion.presence_events.len(), 2);
    assert_eq!(
        e.companion.presence_events[1].kind,
        CompanionEventKind::PersonLeft
    );

    for i in 0..80_u64 {
        e.push_companion_event(
            CompanionEventKind::PersonEntered,
            format!("enter {i}"),
            None,
            None,
        );
        e.push_companion_event(
            CompanionEventKind::PersonLeft,
            format!("leave {i}"),
            None,
            None,
        );
    }
    assert!(e
        .companion
        .events
        .iter()
        .any(|ev| ev.message == "Remember keys"));
}

#[test]
fn beside_user_stays_beside_retired_toward_user_and_dims_face_in_front() {
    use lumap_core::companion::FollowCameraMode;
    use std::time::Instant;
    let mut e = Editor::new(demo_project(), None);
    e.companion_settings(|c| {
        c.enabled = true;
        c.follow_camera = FollowCameraMode::TowardUser;
    });
    e.project.ambient.presence.enabled = true;
    e.project.ambient.presence.wake_secs = 0.0;
    let t0 = Instant::now();

    e.companion.position = [0.5, 0.5];
    e.feed_presence(
        0.0,
        Some(PresenceReading {
            motion: 0.5,
            at: Some([0.5, 0.5]),
        }),
    );
    e.tick_companion(t0, 0.0, None);
    assert!(e.companion.face_dimmed);
    assert!(f32::from_bits(e.companion.face_light.load(Ordering::Relaxed)) < 0.5);
    assert!((e.companion.target[0] - 0.5).abs() >= 0.15);

    let ray = e.point_companion_to("left", [0.8, 0.2], "light switch");
    assert!(e.active_pointing_ray(0.5).is_some());
    assert!((ray.expires_at - 2.0).abs() < 1e-6);
    e.tick_companion(t0, 2.5, None);
    assert!(e.active_pointing_ray(2.5).is_none());
}
