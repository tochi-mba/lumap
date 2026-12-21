use super::*;

#[test]
fn display_unplugged_says_closed_and_reopens_when_same_identity_returns() {
    let d1 = FakeScreenBackend::sample_display(1, r"\\.\DISPLAY1", 0, true);
    let d2 = FakeScreenBackend::sample_display(2, r"\\.\DISPLAY2", 1920, false);
    let fake = Arc::new(FakeScreenBackend::new(Vec::new(), vec![d1, d2.clone()]));
    let rt = ScreenRuntime::new(fake.clone());
    let mut s = ScreenSource::new(Arc::clone(&rt), "disp", ScreenShare::default());
    rt.attach(
        "disp",
        ScreenTarget::Display {
            hmonitor: 2,
            id: r"\\.\DISPLAY2".into(),
        },
        (1920, 1080),
        30,
        true,
        Some(r"\\.\DISPLAY2".into()),
        false,
    );
    let t0 = Instant::now();
    for _ in 0..20 {
        let _ = s.frame_at(t0);
        if rt.info("disp").status == ScreenStatus::Showing {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(rt.info("disp").status, ScreenStatus::Showing);

    fake.simulate_display_gone(r"\\.\DISPLAY2");
    let _ = s.frame_at(t0 + Duration::from_secs(1));
    assert_eq!(s.standby(), Some(Standby::Retrying("Closed".into())));

    let d2_reborn = FakeScreenBackend::sample_display(99, r"\\.\DISPLAY2", 1920, false);
    fake.simulate_display_back(d2_reborn);
    for _ in 0..20 {
        let _ = s.frame_at(t0 + Duration::from_secs(2));
        if rt.info("disp").status == ScreenStatus::Showing {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(rt.info("disp").status, ScreenStatus::Showing);
}

#[test]
fn source_starts_waiting_shares_one_capture_handles_resize_minimise_close_and_black_hint() {
    let win = FakeScreenBackend::sample_window(11, 200, "vlc.exe", "Movie");
    let disp = FakeScreenBackend::sample_display(1, r"\\.\DISPLAY1", 0, true);
    let fake = Arc::new(FakeScreenBackend::new(
        vec![win.clone()],
        vec![disp.clone()],
    ));
    let rt = ScreenRuntime::new(fake.clone());

    let mut s1 = ScreenSource::new(Arc::clone(&rt), "s1", ScreenShare::default());
    let mut s2 = ScreenSource::new(Arc::clone(&rt), "s2", ScreenShare::default());

    let t0 = Instant::now();
    let f0 = s1.frame_at(t0);
    assert_eq!(f0.pixel(0, 0), [0, 0, 0, 255]);
    assert_eq!(rt.info("s1").status, ScreenStatus::Waiting);
    assert_eq!(fake.opens(), 0);

    let target = ScreenTarget::Window { hwnd: 11, pid: 200 };
    rt.attach(
        "s1",
        target.clone(),
        (1280, 720),
        30,
        true,
        Some(disp.id.clone()),
        false,
    );
    rt.attach(
        "s2",
        target,
        (1280, 720),
        30,
        true,
        Some(disp.id.clone()),
        false,
    );
    for _ in 0..20 {
        let _ = s1.frame_at(t0);
        let _ = s2.frame_at(t0);
        if rt.info("s1").status == ScreenStatus::Showing
            && rt.info("s2").status == ScreenStatus::Showing
        {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(fake.opens(), 1);
    assert_eq!(rt.info("s1").status, ScreenStatus::Showing);
    assert_ne!(s1.frame_at(t0).pixel(0, 0), [0, 0, 0, 255]);

    let before_min = s1.frame_at(t0);
    fake.simulate_minimise(11, true);
    let after_min = s1.frame_at(t0);
    assert_eq!(after_min.pixel(0, 0), before_min.pixel(0, 0));
    assert_eq!(s1.standby(), Some(Standby::Retrying("Minimised".into())));
    fake.simulate_minimise(11, false);
    let _ = s1.frame_at(t0);

    fake.simulate_resize(11, 1600, 900);
    rt.update_attachment("s1", (1600, 900), 30, true);
    let _ = s1.frame_at(t0 + Duration::from_millis(100));
    let _ = s1.frame_at(t0 + Duration::from_millis(1200));
    for _ in 0..20 {
        let f = s1.frame_at(t0 + Duration::from_millis(1250));
        assert_ne!(
            f.pixel(0, 0),
            [0, 0, 0, 255],
            "must not go black during resize swap"
        );
        if rt.info("s1").size == Some((1600, 900)) {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(rt.info("s1").size, Some((1600, 900)));

    fake.set_solid_frame(
        ScreenTarget::Window { hwnd: 11, pid: 200 },
        Frame::solid(1600, 900, [0, 0, 0, 255]),
    );
    let _ = s1.frame_at(t0 + Duration::from_secs(2));
    assert!(!rt.info("s1").black_hint);
    let _ = s1.frame_at(t0 + Duration::from_secs(13));
    assert!(rt.info("s1").black_hint);

    fake.set_solid_frame(
        ScreenTarget::Window { hwnd: 11, pid: 200 },
        Frame::solid(1600, 900, [200, 200, 200, 255]),
    );
    let _ = s1.frame_at(t0 + Duration::from_secs(14));
    fake.simulate_close(11);
    let mid_fade = s1.frame_at(t0 + Duration::from_secs(15));
    assert_eq!(s1.standby(), Some(Standby::Retrying("Closed".into())));
    assert_eq!(mid_fade.pixel(0, 0)[0], 200);
    let faded = s1.frame_at(t0 + Duration::from_secs(16));
    assert_eq!(faded.pixel(0, 0), [0, 0, 0, 255]);
}

#[test]
fn pid_mismatch_and_non_windows_and_no_gfxcapture_report_plain_errors() {
    let win = FakeScreenBackend::sample_window(55, 777, "app.exe", "Title");
    let fake = Arc::new(FakeScreenBackend::new(vec![win], Vec::new()));
    let rt = ScreenRuntime::new(fake.clone());

    fake.simulate_pid_change(55, 888);
    let mut s = ScreenSource::new(Arc::clone(&rt), "s", ScreenShare::default());
    rt.attach(
        "s",
        ScreenTarget::Window { hwnd: 55, pid: 777 },
        (640, 360),
        30,
        true,
        None,
        false,
    );
    for _ in 0..20 {
        let _ = s.frame_at(Instant::now());
        if rt.info("s").error.is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(10));
    }
    assert_eq!(rt.info("s").error.as_deref(), Some(ERR_PID_MISMATCH));

    fake.set_gfxcapture_supported(false);
    assert_eq!(fake.check_capture_support().unwrap_err(), ERR_NO_GFXCAPTURE);

    fake.set_supported(false);
    let _ = s.frame_at(Instant::now());
    assert_eq!(rt.info("s").status, ScreenStatus::OnlyOnWindows);
    assert_eq!(rt.info("s").error.as_deref(), Some(ERR_ONLY_ON_WINDOWS));
}

#[cfg(target_os = "windows")]
#[test]
fn windows_listing_helper_starts_and_stops_cleanly() {
    let win_backend = win::WinScreenBackend::default();
    win_backend.set_listing_active(true);
    let deadline = Instant::now() + Duration::from_secs(6);
    let mut cat = ScreenCatalog::default();
    while Instant::now() < deadline {
        cat = win_backend.catalog();
        if !cat.displays.is_empty() || cat.error.is_some() {
            break;
        }
        std::thread::sleep(Duration::from_millis(100));
    }
    win_backend.set_listing_active(false);
    assert!(
        !cat.displays.is_empty() || cat.error.is_some(),
        "expected either monitors or a PowerShell blocked error"
    );
}

/// Polls `s` at `at` until no capture is being opened (two seconds of real time at most):
/// captures open on a thread of their own.
fn settle(s: &mut ScreenSource, at: Instant) {
    let deadline = Instant::now() + Duration::from_secs(2);
    loop {
        let _ = s.frame_at(at);
        if s.pending.is_none() || Instant::now() > deadline {
            return;
        }
        std::thread::sleep(Duration::from_millis(1));
    }
}

#[test]
fn a_capture_that_will_not_start_is_tried_again_after_the_camera_pauses_not_every_frame() {
    use crate::live_input::camera::{FIRST_RETRY, SLOWEST_RETRY};
    let d1 = FakeScreenBackend::sample_display(1, r"\\.\DISPLAY1", 0, true);
    let fake = Arc::new(FakeScreenBackend::new(Vec::new(), vec![d1]));
    fake.set_gfxcapture_supported(false);
    let rt = ScreenRuntime::new(fake.clone());
    let mut s = ScreenSource::new(Arc::clone(&rt), "refused", ScreenShare::default());
    rt.attach(
        "refused",
        ScreenTarget::Display {
            hmonitor: 1,
            id: r"\\.\DISPLAY1".into(),
        },
        (1920, 1080),
        30,
        false,
        Some(r"\\.\DISPLAY1".into()),
        false,
    );
    let t0 = Instant::now();
    settle(&mut s, t0);
    assert_eq!(fake.tries(), 1);
    assert_eq!(rt.info("refused").status, ScreenStatus::Closed);
    // A hundred frames inside the first pause try nothing.
    for ms in (0..FIRST_RETRY.as_millis()).step_by(20) {
        settle(&mut s, t0 + Duration::from_millis(ms as u64));
    }
    assert_eq!(
        fake.tries(),
        1,
        "a failed capture is not reopened every frame"
    );
    // Then one attempt, and the pause doubles up to the slowest.
    let second = t0 + FIRST_RETRY;
    settle(&mut s, second);
    assert_eq!(fake.tries(), 2);
    settle(&mut s, second + FIRST_RETRY);
    assert_eq!(fake.tries(), 2, "the second pause is longer");
    let third = second + FIRST_RETRY * 2;
    settle(&mut s, third);
    assert_eq!(fake.tries(), 3);
    settle(&mut s, third + SLOWEST_RETRY);
    assert_eq!(fake.tries(), 4);
    // Capture works again: the next attempt shows the display.
    fake.set_gfxcapture_supported(true);
    let back = third + SLOWEST_RETRY * 2;
    for _ in 0..20 {
        settle(&mut s, back);
        if rt.info("refused").status == ScreenStatus::Showing {
            break;
        }
    }
    assert_eq!(rt.info("refused").status, ScreenStatus::Showing);
    assert_eq!(fake.tries(), 5);
}
