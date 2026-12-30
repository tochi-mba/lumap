//! Fake-camera tests for the single-door second pass inside [`ScanSession`]
//! (`one-second-pass`).

#![allow(clippy::unwrap_used)]

use super::second_pass_run::Step;
use super::tests::{editor_with, session, CH, CW, PH, PW};
use super::*;
use lumap_sources::live_input::camera::{CameraBackend, CameraInfo, CaptureSettings, FakeCamera};
use lumap_vision::second_pass::{
    CellWish, WishKind, MAX_ROUNDS, MAX_SECOND_PASS_PHOTOS, MIN_CHANGE_HOLD_MS, MOVED_ONCE_LINE,
    PROGRESS_LINE,
};
use std::sync::Mutex;

fn wish(cx: u32, cy: u32, kind: WishKind, level: u8) -> CellWish {
    CellWish {
        cell_x: cx,
        cell_y: cy,
        kind,
        area_px: 4096.0,
        expected_error_drop: 1.8,
        suggested_level: level,
        finest_stripe_px: 8,
        knows_rough_place: true,
        axis_across: None,
    }
}

#[test]
fn second_pass_shows_progress_line_eta_caps_at_20_photos_and_completes() {
    let val = Arc::new(Mutex::new(140u8));
    let src = Arc::clone(&val);
    let cam = FakeCamera::stepped(
        vec![CameraInfo::new("sp-ok", "sp-ok")],
        Arc::new(move |_| {
            let v = *src.lock().unwrap();
            Frame::solid(CW, CH, [v, v, v, 255])
        }),
    );
    let stream = cam.open("sp-ok", &CaptureSettings::default()).unwrap();
    let mut editor = editor_with("p");
    let t0 = Instant::now();
    let mut s = session(t0);
    let white = Gray::from_fn(CW, CH, |_, _| 252);
    let black = Gray::from_fn(CW, CH, |_, _| 10);
    assert!(s
        .second_pass
        .try_begin_from_wb((PW, PH), &white, &black, None, None, t0));
    assert!(s.second_pass_active());
    assert_eq!(s.second_pass_line(), Some(PROGRESS_LINE));
    assert_eq!(s.second_pass_round(), 1);
    assert!(s.second_pass_eta().is_some());
    let (_, total) = s.second_pass_photos();
    assert!(total > 0 && total <= MAX_SECOND_PASS_PHOTOS);

    let mut now = t0;
    let mut finished = false;
    for _ in 0..200 {
        cam.advance();
        *val.lock().unwrap() = if s.second_pass_photos().0.is_multiple_of(2) {
            140
        } else {
            120
        };
        let step = s.second_pass.tick(
            &mut editor,
            stream.as_ref(),
            "p",
            Some(&white),
            Some(&black),
            Duration::from_millis(50),
            now,
        );
        if step == Step::Done {
            finished = true;
            break;
        }
        now += Duration::from_millis(MIN_CHANGE_HOLD_MS + 20);
    }
    assert!(finished);
    assert!(!s.second_pass_active());
    assert_eq!(s.second_pass_line(), None);
}

#[test]
fn cancel_blackout_and_show_mode_stop_second_pass_safely() {
    let t0 = Instant::now();
    let mut editor = editor_with("p");
    let mut s = session(t0);
    assert!(s.second_pass.begin_from_wishes(
        (256, 128),
        &[wish(0, 0, WishKind::Clipped, 110)],
        None,
        t0
    ));
    editor.scan_pattern = Some((
        "p".into(),
        Arc::new(Frame::solid(PW, PH, [100, 100, 100, 255])),
    ));
    s.cancel(&mut editor);
    assert!(!s.second_pass_active());
    assert!(editor.scan_pattern.is_none());
    assert_eq!(*s.phase(), Phase::Cancelled);

    // Blackout stops an active second pass immediately.
    let mut editor2 = editor_with("p");
    editor2.project.blackout = true;
    let mut s2 = session(t0);
    assert!(s2.second_pass.begin_from_wishes(
        (256, 128),
        &[wish(0, 0, WishKind::Glow, 150)],
        None,
        t0
    ));
    let fake = FakeCamera::stepped(
        vec![CameraInfo::new("cam", "cam")],
        Arc::new(|_| Frame::solid(CW, CH, [100, 100, 100, 255])),
    );
    let mut hub = CameraHub::new(Arc::new(fake));
    s2.tick(&mut editor2, &mut hub, t0);
    assert!(!s2.second_pass_active());
    assert!(matches!(s2.phase(), Phase::Failed(_)));

    // Show mode also stops an active second pass immediately.
    let mut editor3 = editor_with("p");
    editor3.show_mode = true;
    let mut s3 = session(t0);
    assert!(s3.second_pass.begin_from_wishes(
        (256, 128),
        &[wish(0, 0, WishKind::Coarse, 190)],
        None,
        t0
    ));
    let fake3 = FakeCamera::stepped(
        vec![CameraInfo::new("cam", "cam")],
        Arc::new(|_| Frame::solid(CW, CH, [100, 100, 100, 255])),
    );
    let mut hub3 = CameraHub::new(Arc::new(fake3));
    s3.tick(&mut editor3, &mut hub3, t0);
    assert!(!s3.second_pass_active());
    assert!(matches!(s3.phase(), Phase::Failed(_)));
}

#[test]
fn motion_shows_moved_notice_once_and_clean_room_skips_pass() {
    let t0 = Instant::now();
    let mut s_clean = session(t0);
    let clean_w = Gray::from_fn(CW, CH, |_, _| 180);
    let clean_b = Gray::from_fn(CW, CH, |_, _| 10);
    assert!(!s_clean
        .second_pass
        .try_begin_from_wb((PW, PH), &clean_w, &clean_b, None, None, t0));
    assert!(!s_clean.second_pass_active());

    // Motion breaks the sum check twice: MOVED_ONCE_LINE is raised once, then suppressed.
    let level = Arc::new(Mutex::new(250u8));
    let src = Arc::clone(&level);
    let cam = FakeCamera::stepped(
        vec![CameraInfo::new("sp-move", "sp-move")],
        Arc::new(move |_| {
            let v = *src.lock().unwrap();
            Frame::solid(CW, CH, [v, v, v, 255])
        }),
    );
    let stream = cam.open("sp-move", &CaptureSettings::default()).unwrap();
    let mut editor = editor_with("p");
    let mut s = session(t0);
    let white = Gray::from_fn(CW, CH, |_, _| 180);
    let black = Gray::from_fn(CW, CH, |_, _| 10);
    assert!(s.second_pass.begin_from_wishes(
        (256, 128),
        &[wish(0, 0, WishKind::Clipped, 110)],
        None,
        t0
    ));
    let mut now = t0;
    let mut saw_moved_count = 0usize;
    for _ in 0..16 {
        cam.advance();
        let _ = s.second_pass.tick(
            &mut editor,
            stream.as_ref(),
            "p",
            Some(&white),
            Some(&black),
            Duration::from_millis(20),
            now,
        );
        if let Some(line) = s.second_pass_moved_line() {
            assert_eq!(line, MOVED_ONCE_LINE);
            saw_moved_count += 1;
        }
        now += Duration::from_millis(MIN_CHANGE_HOLD_MS + 40);
    }
    assert_eq!(saw_moved_count, 1, "moved notice must be shown once");

    // Round gate enforces 2% minimum improvement and MAX_ROUNDS = 2.
    assert!(s.second_pass.may_run_next_round(2500.0, 100_000.0));
    assert!(!s.second_pass.may_run_next_round(1000.0, 100_000.0));
    assert_eq!(MAX_ROUNDS, 2);
}
