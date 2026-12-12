use super::*;
use crate::editor::Editor;
use eframe::egui;
use egui_kittest::kittest::Queryable;
use egui_kittest::Harness;
use lumap_core::project::demo_project;
use lumap_vision::graycode::{DecodeSettings, Decoder, GrayCode};
use lumap_vision::Gray;

fn render_shifted_pose(
    code: &GrayCode,
    cw: u32,
    ch: u32,
    map_fn: impl Fn(u32, u32) -> (f64, f64),
) -> Correspondence {
    let (pw, ph) = code.size();
    let frames: Vec<Gray> = code
        .frames()
        .iter()
        .map(|p| {
            let pf = code.render(p);
            Gray::from_fn(cw, ch, |cx, cy| {
                let (px, py) = map_fn(cx, cy);
                let ix = px.round().clamp(0.0, f64::from(pw - 1)) as u32;
                let iy = py.round().clamp(0.0, f64::from(ph - 1)) as u32;
                pf.get(ix, iy)
            })
        })
        .collect();
    let mut dec = Decoder::new(code, cw, ch);
    for (i, frame) in frames.iter().enumerate() {
        dec.add(i, frame);
    }
    dec.finish(&DecodeSettings::default()).correspondence
}

#[test]
fn daylight_low_lift_is_refused_and_spot_lag_is_measured() {
    // Late-afternoon daylight on the bed: only ~0.7-1.0 levels lift -> must be refused.
    let black = Gray::from_fn(40, 30, |_, _| 190);
    let daylight_white = Gray::from_fn(40, 30, |x, y| {
        if (8..32).contains(&x) && (6..24).contains(&y) && (x + y) % 2 == 0 {
            191
        } else {
            190
        }
    });
    let slow_lag_check = check_spot_before_scan(&daylight_white, &black, &[2950, 3000, 3100]);
    assert!(!slow_lag_check.good_spot);
    assert!(slow_lag_check.lift_levels < MIN_SPOT_LIFT_LEVELS);
    assert_eq!(slow_lag_check.measured_lag_ms, 3000);
    assert!(
        slow_lag_check
            .warnings
            .iter()
            .any(|w| w.contains("after dark")),
        "expected after-dark refusal: {:?}",
        slow_lag_check.warnings
    );

    // Close clean spot (~40 levels lift, well inside frame borders): accepted cleanly.
    let night_white = Gray::from_fn(40, 30, |x, y| {
        if (6..34).contains(&x) && (5..25).contains(&y) {
            230
        } else {
            20
        }
    });
    let night_black = Gray::from_fn(40, 30, |_, _| 20);
    let good = check_spot_before_scan(&night_white, &night_black, &[980, 1000, 1020]);
    assert!(good.good_spot, "warnings: {:?}", good.warnings);
    assert_eq!(good.measured_lag_ms, 1000);
}

#[test]
fn fake_rig_three_pose_walkaround_suggests_scans_and_fuses_within_one_pixel() {
    let code = GrayCode::new(32, 32);
    // Pose 1 (0°): camera (x, y) -> projector (x, y).
    let c1 = render_shifted_pose(&code, 32, 32, |x, y| (f64::from(x), f64::from(y)));
    // Pose 2 (-35°): shifted +2 px in x, +1 px in y.
    let c2 = render_shifted_pose(&code, 32, 32, |x, y| {
        (f64::from(x) + 2.0, f64::from(y) + 1.0)
    });
    // Pose 3 (+35°): shifted -2 px in x, +2 px in y (seat view).
    let c3 = render_shifted_pose(&code, 32, 32, |x, y| {
        (f64::from(x) - 2.0, f64::from(y) + 2.0)
    });

    let white = Gray::from_fn(32, 32, |_, _| 220);
    let black = Gray::from_fn(32, 32, |_, _| 20);

    let mut state = WalkaroundState::default();
    let s1 = state.record_spot(WalkaroundSpot {
        id: "spot-1".into(),
        label: "Front 0°".into(),
        azimuth_deg: 0.0,
        is_seat: false,
        lag_ms: 950,
        lift_levels: 40.0,
        corr: c1,
        white: white.clone(),
        black: black.clone(),
        coverage: 0.92,
    });
    assert!(s1.azimuth_deg.abs() >= 30.0);

    let s2 = state.record_spot(WalkaroundSpot {
        id: "spot-2".into(),
        label: "Left -35°".into(),
        azimuth_deg: -35.0,
        is_seat: false,
        lag_ms: 1400,
        lift_levels: 35.0,
        corr: c2,
        white: white.clone(),
        black: black.clone(),
        coverage: 0.88,
    });
    assert!(
        s2.azimuth_deg > 0.0,
        "expected right-side suggestion next: {s2:?}"
    );

    let _ = state.record_spot(WalkaroundSpot {
        id: "spot-3".into(),
        label: "Right seat +35°".into(),
        azimuth_deg: 35.0,
        is_seat: true,
        lag_ms: 2100,
        lift_levels: 32.0,
        corr: c3,
        white,
        black,
        coverage: 0.85,
    });

    // True object face in projector space: [10..20, 8..18].
    let truth = [[10.0, 8.0], [20.0, 8.0], [20.0, 18.0], [10.0, 18.0]];
    let fused = fuse_walkaround_faces(
        &state.spots,
        &[
            ("door", "spot-1", truth),
            (
                "door",
                "spot-2",
                [[8.0, 7.0], [18.0, 7.0], [18.0, 17.0], [8.0, 17.0]],
            ),
            (
                "door",
                "spot-3",
                [[12.0, 6.0], [22.0, 6.0], [22.0, 16.0], [12.0, 16.0]],
            ),
        ],
    );
    assert_eq!(fused.len(), 1);
    assert_eq!(fused[0].views_used, 3);
    assert!(!fused[0].flagged_disagreement);
    for (got, exp) in fused[0].corners_proj.iter().zip(truth.iter()) {
        let err = (got[0] - exp[0]).hypot(got[1] - exp[1]);
        assert!(err <= 1.0, "expected <= 1 px fit error, got {err:.2}");
    }

    assert!(state.preview.fly_to_seat("spot-3", &state.spots));
    assert_eq!(state.preview.active_seat.as_deref(), Some("spot-3"));
    assert_eq!(state.preview.orbit_yaw_deg, 35.0);
}

#[test]
fn walkaround_ui_captures_spots_marks_seat_and_flies_to_seat() {
    let app = crate::editor::ui_tests::app(Editor::new(demo_project(), None));
    let mut h = Harness::builder()
        .with_size(egui::Vec2::new(1400.0, 900.0))
        .build_ui_state(|ui, app: &mut crate::editor::LumapApp| app.frame(ui), app);
    crate::theme::apply(&h.ctx);
    h.run_steps(3);

    let click_label = |h: &mut Harness<'static, crate::editor::LumapApp>, label: &str| {
        let node = h.get_by_label(label);
        node.scroll_to_me();
        h.run_steps(4);
        h.get_by_label(label).click();
        h.run_steps(4);
    };

    click_label(&mut h, "1 Setup");
    click_label(&mut h, "Walkaround mode");
    assert!(
        h.state().panels.walkaround.enabled,
        "Walkaround mode checkbox should enable WalkaroundState"
    );
    click_label(&mut h, "Capture walkaround spot");
    assert_eq!(h.state().panels.walkaround.spots.len(), 1);

    click_label(&mut h, "I watch from here");
    assert!(h.state().panels.walkaround.spots[0].is_seat);

    click_label(&mut h, "Fly to seat");
    assert_eq!(
        h.state().panels.walkaround.preview.active_seat.as_deref(),
        Some("spot-1")
    );
}
