#![allow(clippy::unwrap_used)]

use super::*;
use crate::camera::fakes::eventually;
use lumap_core::project::{CameraKind, CameraRole};
use lumap_sources::live_input::camera::{CameraInfo, FakeCamera, FakeRig};
use lumap_vision::graycode::GrayCode;

fn slot(id: &str, device: &str) -> CameraSlot {
    CameraSlot {
        id: id.into(),
        name: format!("{id} camera"),
        kind: CameraKind::Device {
            device: device.into(),
        },
        role: CameraRole::SecondView,
        view: lumap_core::camview::CameraView::default(),
        beam_dimming: false,
        looks_at: None,
        night_vision: lumap_core::project::NightVisionMode::default(),
    }
}

fn grey(v: u8) -> FakeCamera {
    FakeCamera::stepped(
        vec![],
        Arc::new(move |_| Frame::solid(16, 9, [v, v, v, 255])),
    )
}

/// Two stepped fake cameras, "quick cam" and "slow cam", open in a hub.
fn two_cameras() -> (Arc<FakeRig>, CameraHub) {
    let named = |name: &str, v: u8| {
        FakeCamera::stepped(
            vec![CameraInfo::new(name, name)],
            Arc::new(move |_| Frame::solid(16, 9, [v, v, v, 255])),
        )
    };
    let rig = Arc::new(FakeRig::new(vec![
        named("quick cam (extra test)", 90),
        named("slow cam (extra test)", 120),
    ]));
    let mut hub = CameraHub::new(Arc::clone(&rig) as Arc<_>);
    let t = Instant::now();
    for name in ["quick cam (extra test)", "slow cam (extra test)"] {
        assert!(eventually(|| hub.ensure(name, t).is_some()));
    }
    (rig, hub)
}

#[test]
fn with_no_extra_camera_nothing_waits() {
    let mut none = ExtraCams::new(Vec::new());
    assert!(none.is_empty());
    assert!(none.done(0) && none.done(17));
    assert!(none.pairs().is_empty() && none.lost().is_empty() && none.status().is_empty());
    let hub = CameraHub::new(Arc::new(grey(0)));
    let now = Instant::now();
    none.tick(
        &hub,
        Moment {
            now,
            led: Some(now),
            up: Some((0, now)),
            frames: 3,
        },
        None,
    );
    assert!(none.done(0));
}

#[test]
fn each_camera_photographs_a_pattern_only_once_its_own_lag_has_passed() {
    let (rig, hub) = two_cameras();
    let mut cams = ExtraCams::new(vec![
        slot("quick", "quick cam (extra test)"),
        slot("slow", "slow cam (extra test)"),
    ]);
    // Lags as the white measured them: 300 ms and 1000 ms.
    cams.cams[0].lag = Some(Duration::from_millis(300));
    cams.cams[1].lag = Some(Duration::from_secs(1));
    let code = GrayCode::new(8, 8);
    let mut mc = MultiCamCapture::new(code, &cams.pairs());
    let led = Instant::now();
    let t0 = led + Duration::from_secs(2);
    // The lead-in: both cameras send pictures before the stripes, so both take part.
    rig.camera(0).advance();
    rig.camera(1).advance();
    cams.tick(
        &hub,
        Moment {
            now: led,
            led: Some(led),
            up: None,
            frames: 3,
        },
        Some(&mut mc),
    );
    let at = |ms: u64, cams: &mut ExtraCams, mc: &mut MultiCamCapture| {
        rig.camera(0).advance();
        rig.camera(1).advance();
        cams.tick(
            &hub,
            Moment {
                now: t0 + Duration::from_millis(ms),
                led: Some(led),
                up: Some((2, t0)),
                frames: 3,
            },
            Some(mc),
        );
    };
    // Before either is due, neither photographs; the pattern is not done.
    for ms in [0, 100, 200, 400] {
        at(ms, &mut cams, &mut mc);
    }
    assert_eq!(
        cams.cams[0].collected.len(),
        0,
        "300 + 200 ms settle not yet passed"
    );
    // From 500 ms the quick camera collects its three frames; the slow one still waits.
    for ms in [500, 533, 566] {
        at(ms, &mut cams, &mut mc);
    }
    assert_eq!(cams.cams[0].done_for, Some(2));
    assert_eq!(cams.cams[1].done_for, None);
    assert!(cams.cams[1].collected.is_empty());
    assert!(!cams.done(2), "held for the slower camera");
    // The slow camera is due at 1200 ms.
    for ms in [900, 1100, 1199] {
        at(ms, &mut cams, &mut mc);
    }
    assert_eq!(cams.cams[1].done_for, None);
    for ms in [1200, 1233, 1266] {
        at(ms, &mut cams, &mut mc);
    }
    assert!(cams.done(2));
    assert!(cams.lost().is_empty());
    assert_eq!(mc.cameras(), vec!["quick", "slow"]);
    // Later frames of the same pattern change nothing.
    at(1300, &mut cams, &mut mc);
    assert!(cams.done(2));
}

#[test]
fn the_white_times_each_camera_and_a_camera_that_freezes_is_left_out() {
    let (rig, hub) = two_cameras();
    let mut cams = ExtraCams::new(vec![slot("quick", "quick cam (extra test)")]);
    let mut mc = MultiCamCapture::new(GrayCode::new(8, 8), &cams.pairs());
    let t0 = Instant::now();
    let ms = |m: u64| t0 + Duration::from_millis(m);
    // A camera with no picture by the first stripe would be out; this one sends frames.
    rig.camera(0).advance();
    cams.tick(
        &hub,
        Moment {
            now: ms(0),
            led: Some(ms(0)),
            up: None,
            frames: 3,
        },
        Some(&mut mc),
    );
    assert_eq!(cams.cams[0].samples.len(), 1);
    // White goes up at 1000 ms; no brighter picture yet, so no lag.
    rig.camera(0).advance();
    cams.tick(
        &hub,
        Moment {
            now: ms(1100),
            led: Some(ms(0)),
            up: Some((0, ms(1000))),
            frames: 3,
        },
        Some(&mut mc),
    );
    assert_eq!(cams.cams[0].lag, None);
    assert!(cams.lost().is_empty());
    // The picture stops changing for longer than a stall: frozen, left out, never failing.
    cams.tick(
        &hub,
        Moment {
            now: ms(1100) + STALL,
            led: Some(ms(0)),
            up: Some((0, ms(1000))),
            frames: 3,
        },
        Some(&mut mc),
    );
    let lost = cams.lost();
    assert_eq!(lost.len(), 1);
    assert!(
        lost[0].starts_with("quick camera was left out"),
        "{}",
        lost[0]
    );
    assert!(lost[0].contains("froze"));
    assert!(cams.done(0), "a lost camera holds nothing up");
    assert!(mc.cameras().is_empty());
    assert!(cams.pairs().is_empty());
}

#[test]
fn the_lag_is_where_the_white_first_shows_brighter() {
    // Black at 20 until the projector turned white at 1500 ms; seen at 2400 ms.
    let samples = [
        (0, 20.0),
        (700, 21.0),
        (1600, 22.0),
        (2400, 90.0),
        (2500, 95.0),
    ];
    assert_eq!(lag_from(&samples, 1500), Some(900));
    assert_eq!(lag_from(&samples[..3], 1500), None);
    assert_eq!(lag_from(&[], 1500), None);
    assert_eq!(
        super::super::multicam::measure_lag_ms(&samples[..3], 1500),
        200
    );
    let lit = Frame::solid(8, 8, [200, 200, 200, 255]);
    assert!((mean_brightness(&lit) - 199.0).abs() < 2.0);
    assert!(mean_brightness(&Frame::solid(0, 0, [0; 4])).abs() < f64::EPSILON);
}
