#![allow(clippy::unwrap_used)]

use super::*;
use lumap_sources::live_input::camera::{CameraBackend, CameraInfo, CaptureSettings, FakeCamera};

const LAG: f64 = 0.2;

/// A side camera's view of the leaning test scan, its picture running `lag_s` behind.
fn side_with_lag(lag_s: f64) -> AuxScanView {
    let scan = crate::scan::leaning_scan("wall");
    let (cw, ch) = (scan.corr.cam_w, scan.corr.cam_h);
    AuxScanView {
        camera_id: "side".into(),
        camera_name: "Side".into(),
        role: lumap_core::project::CameraRole::SecondView,
        corr: scan.corr.clone(),
        map: scan.map.clone(),
        white: Gray::from_fn(cw, ch, |_, _| 200),
        black: Gray::from_fn(cw, ch, |_, _| 20),
        stats: scan.stats.clone(),
        lag_ms: (lag_s * 1000.0).round() as u64,
    }
}

fn side() -> AuxScanView {
    side_with_lag(LAG)
}

fn flat(v: u8) -> Gray {
    Gray::from_fn(RASTER.0, RASTER.1, |_, _| v)
}

/// The room as the camera sees it under `light` (0 to 255), with a person, 60 whatever the
/// light, in the middle of the picture when `somebody`.
fn room(light: u8, somebody: bool) -> Gray {
    let wall = 20 + (180 * u16::from(light) / 255) as u8;
    Gray::from_fn(160, 90, |x, y| {
        if somebody && (70..90).contains(&x) && (25..65).contains(&y) {
            60
        } else {
            wall
        }
    })
}

/// How much light gets through where the camera's pixel `(x, y)` looks.
fn pass(beam: &BeamRaster, x: u32, y: u32) -> f64 {
    let corr = side().corr;
    let p = corr.get(x, y).unwrap();
    beam.pass(p.x / f64::from(corr.proj_w), p.y / f64::from(corr.proj_h))
}

#[test]
fn the_light_is_off_behind_a_person_and_nowhere_else() {
    let mut judge = Judge::new(&side_with_lag(0.05)).unwrap();
    judge.note(0.0, &flat(255));
    let beam = judge.look(5.0, &room(255, true)).unwrap();
    assert_eq!((beam.width, beam.height), RASTER);
    assert!(pass(&beam, 80, 45) < 1e-9);
    assert!(pass(&beam, 30, 20) > 0.999);
    // An empty room under steady white dims nothing.
    let mut judge = Judge::new(&side()).unwrap();
    judge.note(0.0, &flat(255));
    let beam = judge.look(5.0, &room(255, false)).unwrap();
    assert!(beam.data.iter().all(|v| *v == 0));
}

#[test]
fn what_cannot_be_judged_is_not_judged() {
    let mut judge = Judge::new(&side()).unwrap();
    assert!(
        judge.look(1.0, &room(255, false)).is_none(),
        "nothing known"
    );
    judge.note(1.0, &flat(255));
    assert!(
        judge.look(1.1, &room(255, false)).is_none(),
        "the picture may be older than what is known"
    );
    assert!(judge.look(3.0, &room(255, false)).is_some());
    assert!(judge.look(3.0, &Gray::new(4, 4)).is_none(), "another size");
    let mut broken = side();
    broken.black = Gray::new(3, 3);
    assert!(Judge::new(&broken).is_none());
    assert!(watched_share(&broken).abs() < 1e-12);
    let share = watched_share(&side());
    assert!((0.5..=1.0).contains(&share), "{share}");
}

#[test]
fn a_change_on_the_wall_is_held_at_thirty_percent_while_the_camera_catches_up() {
    let mut judge = Judge::new(&side()).unwrap();
    judge.note(0.0, &flat(255));
    judge.note(5.0, &flat(0));
    // While the picture may be either white or black, the camera cannot tell: hold at 30 %,
    // never full light (beam-says-when-it-cannot-tell).
    for (t, light) in [(5.05, 255), (5.2, 255), (5.2, 0), (5.5, 0)] {
        let beam = judge.look(t, &room(light, false)).unwrap();
        assert!(
            beam.data.iter().all(|&v| v == DIM_30),
            "{t} {light}: expected DIM_30 ({DIM_30}), got {:?}",
            beam.data.iter().copied().min()
        );
    }
    // Long after, the old picture is somebody (or something) in the way -> dark.
    assert!(judge
        .look(7.0, &room(255, false))
        .unwrap()
        .data
        .contains(&DARK));
}

fn new_hold(lag: f64) -> Hold {
    Hold::new(
        RASTER,
        HOLD,
        HOLD_MAX,
        lag + RELAPSE,
        lag + LAG_SLACK + PROBE_SETTLE_SECS,
    )
}

#[test]
fn light_comes_back_slowly_and_slower_to_somebody_who_stayed() {
    let mut hold = new_hold(LAG);
    let n = RASTER.0 as usize * RASTER.1 as usize;
    let (somebody, nobody) = (vec![true; n], vec![false; n]);
    assert!(!hold.update(&nobody, 0.0)[0]);
    assert!(hold.update(&somebody, 10.0)[0]);
    assert!(hold.update(&nobody, 10.0 + HOLD - 0.1)[0], "still held");
    assert!(
        !hold.update(&nobody, 10.0 + HOLD + 0.1)[0],
        "light is tried"
    );
    // They are still there: the next wait is twice as long, and so on up to a limit.
    let mut t = 10.0 + HOLD + 0.3;
    let mut wait = HOLD * 2.0;
    for _ in 0..8 {
        assert!(hold.update(&somebody, t)[0]);
        assert!(hold.update(&nobody, t + wait - 0.1)[0], "held for {wait}");
        assert!(!hold.update(&nobody, t + wait + 0.1)[0]);
        t += wait + 0.3;
        wait = (wait * 2.0).min(HOLD_MAX);
    }
    // Somebody new much later waits the short time again.
    assert!(hold.update(&somebody, t + 100.0)[0]);
    assert!(!hold.update(&nobody, t + 100.0 + HOLD + 0.1)[0]);
}

#[test]
fn darkness_wins_where_two_cameras_disagree() {
    let clear = BeamRaster::new(2, 1, vec![0, 0]).unwrap();
    let left = BeamRaster::new(2, 1, vec![255, 0]).unwrap();
    assert_eq!(both(&clear, &left).data, vec![255, 0]);
    let all = both(&left, &dark());
    assert_eq!((all.width, all.data), (2, vec![255, 255]));
}

#[test]
fn ramp_rises_at_most_a_fifth_per_tenth_second_and_dark_comes_at_once() {
    let clear = ramp::dim_to(CLEAR);
    let mut state = ramp::RasterRamp::new_dark();
    let expected_bytes = [204u8, 153, 102, 51, 0];
    for (i, &want) in expected_bytes.iter().enumerate() {
        let out = state.step(&clear, 0.1, None);
        assert_eq!(out.data[0], want, "step {}: {:?}", i + 1, out);
        assert!(out.pass(0.5, 0.5) <= (f64::from(i as u8 + 1) * 0.2) + 1e-9);
    }
    // Also test the stateless pure ramp function at 0.1 s steps.
    let mut cur = dark();
    for &want in &expected_bytes {
        cur = ramp::ramp(&cur, &clear, 0.1);
        assert_eq!(cur.data[0], want);
    }
    // Darkness arrives in one step, never ramped.
    let dropped = state.step(&dark(), 0.001, None);
    assert_eq!(dropped.data[0], DARK);
    // High refresh rate (120 Hz) rises smoothly without stalling and takes >= 0.5 s.
    let mut hi = ramp::RasterRamp::new_dark();
    let dt = 1.0 / 120.0;
    let mut t = 0.0;
    for _ in 0..59 {
        let out = hi.step(&clear, dt, None);
        t += dt;
        assert!(out.data[0] > 0, "reached full too early at t={t:.4}");
    }
    let out = hi.step(&clear, dt, None);
    assert_eq!(out.data[0], 0, "should reach full at t=0.5 s");
}

#[test]
fn self_rising_hold_never_keeps_a_pixel_brighter_than_thirty_percent() {
    let mut state = ramp::RasterRamp::new_dark();
    let clear = ramp::dim_to(CLEAR);
    let dim = dim_30();
    // Bring the pixel to full light (0 < DIM_30).
    let _ = state.step_unclamped(&clear, RISE_SECS, None);
    assert_eq!(state.current().data[0], CLEAR);
    // With hold_mask = true and target = DIM_30, it drops immediately to DIM_30 (30 %).
    let dropped = state.step(&dim, 0.1, Some(&[true]));
    assert_eq!(dropped.data[0], DIM_30);
    // Even if target is CLEAR while cur < DIM_30, hold_mask falls back to DIM_30 (D1).
    let _ = state.step_unclamped(&clear, RISE_SECS, None);
    assert_eq!(state.current().data[0], CLEAR);
    let clamped = state.step(&clear, 0.1, Some(&[true]));
    assert_eq!(clamped.data[0], DIM_30);
    // During the upward ramp from dark/30 % (cur >= DIM_30), hold_mask freezes the level.
    state.reset_dark();
    let held = state.step(&clear, 0.1, Some(&[true]));
    assert_eq!(held.data[0], DARK);
}

#[test]
fn alternating_30fps_detection_never_switches_more_than_three_times_per_second() {
    let mut hold = new_hold(0.1);
    let mut state = ramp::RasterRamp::new_dark();
    let n = RASTER.0 as usize * RASTER.1 as usize;
    let somebody = vec![true; n];
    let nobody = vec![false; n];
    let dt = 1.0 / 30.0;
    let mut prev_lit = state.current().pass(0.5, 0.5) > 0.5;
    let mut switches = 0usize;
    let frames = 300; // 10 seconds at 30 fps
    for f in 0..frames {
        let t = f64::from(f) * dt;
        let seen = if f % 2 == 0 { &somebody } else { &nobody };
        let dark_mask = hold.update(seen, t);
        let want = if dark_mask[0] {
            dark()
        } else {
            ramp::dim_to(CLEAR)
        };
        let out = state.step(&want, dt, None);
        let lit = out.pass(0.5, 0.5) > 0.5;
        if lit != prev_lit {
            switches += 1;
            prev_lit = lit;
        }
    }
    let per_sec = switches as f64 / (f64::from(frames) * dt);
    assert!(
        per_sec <= MAX_SWITCHES_PER_SEC,
        "switched {per_sec:.2} times/s (> {MAX_SWITCHES_PER_SEC})"
    );
}

#[test]
fn show_jump_to_white_is_slowed_after_a_person_was_seen() {
    let mut prev = vec![0.0; 4];
    let white = vec![255u8; 4];
    // Step 1 (0.1 s): allowed brightness is 51/255 = 20 %.
    let cap = ramp::limit_show_jump(&mut prev, &white, 2, 2, 0.1);
    assert!((prev[0] - 51.0).abs() < 1e-6);
    let shown = 255.0 * cap.pass(0.5, 0.5);
    assert!(shown <= 51.0 + 1e-6, "shown {shown}");
    // After 4 more 0.1 s steps (total 0.5 s), full white is let through.
    let mut last = cap;
    for _ in 0..4 {
        last = ramp::limit_show_jump(&mut prev, &white, 2, 2, 0.1);
    }
    assert_eq!(last.data, vec![CLEAR; 4]);
}

#[test]
fn cannot_tell_holds_weak_cut_and_unseen_places_at_thirty_percent() {
    // 1. Shadow under 8 % light (white=200, black=20, 8 % = wall ~34, < 36 over black).
    let mut j = Judge::new(&side_with_lag(0.1)).unwrap();
    j.note(0.0, &flat(20)); // ~8 % of 255
    let low = j.look(2.0, &room(20, false)).unwrap();
    assert!(
        low.data.iter().all(|&v| v >= DIM_30),
        "8 % light must not pass > 30 %"
    );

    // 2. Cut from black to white.
    let mut j = Judge::new(&side_with_lag(0.1)).unwrap();
    j.note(0.0, &flat(0));
    j.note(2.0, &flat(255));
    let cut = j.look(2.1, &room(255, false)).unwrap();
    assert!(
        cut.data.iter().all(|&v| v >= DIM_30),
        "cut from black to white must not pass > 30 %"
    );

    // 3. Camera sees only half the picture.
    let mut half = side_with_lag(0.1);
    let (mw, mh) = (half.map.proj_w, half.map.proj_h);
    let half_w = half.map.proj_w / 2;
    let mut new_cam = Vec::with_capacity((mw * mh) as usize);
    for y in 0..mh {
        for x in 0..mw {
            let i = (y * mw + x) as usize;
            if x >= half_w {
                new_cam.push([f32::NAN, f32::NAN]);
            } else {
                new_cam.push(half.map.cam[i]);
            }
        }
    }
    half.map.cam = new_cam;
    let mut j = Judge::new(&half).unwrap();
    j.note(0.0, &flat(255));
    let res = j.look(2.0, &room(255, false)).unwrap();
    let right_pass = res.pass(0.85, 0.5);
    assert!(
        right_pass <= 0.30,
        "unseen half must be <= 30 %, got {right_pass}"
    );
    let left_pass = res.pass(0.15, 0.5);
    assert!(
        left_pass > 0.99,
        "watched steady white half should be clear, got {left_pass}"
    );

    // 4. Empty room under steady white clears within lag + 0.35 s.
    let mut j = Judge::new(&side_with_lag(0.1)).unwrap();
    j.note(0.0, &flat(255));
    let cleared = j.look(0.1 + LAG_SLACK + 0.01, &room(255, false)).unwrap();
    assert!(
        cleared.data.iter().all(|&v| v == CLEAR),
        "should clear right after lag + 0.35 s"
    );

    // 5. Weak projector (white - black < 120) is flagged.
    let mut weak = side_with_lag(0.1);
    weak.white = Gray::from_fn(weak.white.width, weak.white.height, |_, _| 100);
    assert!(is_weak_projector(&weak));
    assert!(!is_weak_projector(&side_with_lag(0.1)));
}

#[test]
fn empty_room_closed_loop_reaches_full_once_and_stays_there_at_all_lags() {
    for lag_s in [0.1_f64, 0.64, 1.5] {
        let lag_ms = (lag_s * 1000.0).round() as u64;
        let climb_secs = climb_rise_secs(window_width_secs(lag_ms));
        let mut j = Judge::new(&side_with_lag(lag_s)).unwrap();
        let mut state = ramp::RasterRamp::new_dark();
        let show = flat(255);
        let dt = 0.05;
        let mut reached_full = false;
        let mut full_at = 0.0;
        let mut t = 0.0;
        // Start with dark wall at t = 0 so the rise begins from 0 %.
        j.note_with_show(t, &flat(0), &show);
        for _ in 0..800 {
            t += dt;
            let cur = state.current();
            let light = (cur.pass(0.5, 0.5) * 255.0).round() as u8;
            let dimmed_pic = flat(light);
            j.note_with_show(t, &dimmed_pic, &show);
            // Camera observes what was on the wall `lag_s` seconds ago (or 0 before t=0).
            let obs_light = if t < lag_s {
                0
            } else {
                light_at(&j, t - lag_s)
            };
            let obs = room(obs_light, false);
            if let Some(detail) = j.look_detail(t, &obs) {
                let out =
                    state.step_paced(&detail.raster, dt, Some(&detail.self_rising), climb_secs);
                if out.data.iter().all(|&v| v == CLEAR) && !reached_full {
                    reached_full = true;
                    full_at = t;
                }
                if reached_full {
                    assert!(
                        out.data.iter().all(|&v| v == CLEAR),
                        "lag {lag_s}: dropped back from full at t={t:.2} (min pass {:.2})",
                        out.pass(0.5, 0.5)
                    );
                }
                if reached_full && t - full_at >= 20.0 {
                    break;
                }
            }
        }
        assert!(reached_full, "lag {lag_s}: never reached full");
        assert!(
            t - full_at >= 20.0,
            "lag {lag_s}: did not run 20 s past full (ran {:.2})",
            t - full_at
        );
    }
}

fn light_at(j: &Judge, t: f64) -> u8 {
    let g = j
        .shown
        .iter()
        .rev()
        .find(|(at, _)| *at <= t)
        .map_or(20, |(_, g)| g.get(80, 45));
    ((u16::from(g.saturating_sub(20)) * 255) / 180).min(255) as u8
}

#[test]
fn child_at_lens_and_room_light_take_whole_picture_to_ten_percent_at_once() {
    // 1. Drawn child at the lens: soft shadow covering > 45 % of the watched picture.
    let mut j = Judge::new(&side_with_lag(0.01)).unwrap();
    j.note(0.0, &flat(255));
    let child = Gray::from_fn(160, 90, |x, y| {
        if (45..155).contains(&x) && (5..85).contains(&y) {
            80
        } else {
            200
        }
    });
    let detail = j.look_detail(2.0, &child).unwrap();
    assert!(detail.very_close);
    let corner_pass = detail.raster.pass(0.02, 0.5);
    assert!(
        corner_pass > 0.0 && corner_pass <= 0.10,
        "rest of picture must drop to 10 %, got {corner_pass}"
    );
    assert!(
        detail.raster.pass(0.6, 0.5).abs() < 1e-6,
        "shadow stays dark"
    );

    // 2. Room light switched on: entire picture differs -> 10 % immediately; clears softly
    //    once the empty room is learnt again.
    let mut j = Judge::new(&side_with_lag(0.1)).unwrap();
    j.note(0.0, &flat(255));
    let bright_room = Gray::from_fn(160, 90, |_, _| 240);
    let detail = j.look_detail(2.0, &bright_room).unwrap();
    assert!(detail.very_close);
    assert!(detail.raster.data.iter().all(|&v| v >= DIM_10));

    // Re-learn empty room (new scan with white=240, black=60) and ramp back softly.
    let mut relearnt = side_with_lag(0.1);
    relearnt.white = Gray::from_fn(160, 90, |_, _| 240);
    relearnt.black = Gray::from_fn(160, 90, |_, _| 60);
    let mut j2 = Judge::new(&relearnt).unwrap();
    j2.note(0.0, &flat(255));
    let clear = j2.look(2.0, &bright_room).unwrap();
    let mut state = ramp::RasterRamp::new_dark();
    let _ = state.step(&dim_10(), 0.0, None);
    let first_step = state.step(&clear, 0.1, None);
    assert!(first_step.pass(0.5, 0.5) <= 0.30 + 1e-6);
    assert!(first_step.pass(0.5, 0.5) > 0.10);
}

#[test]
fn walking_person_at_1_4_mps_stays_covered_by_latency_scaled_patch() {
    let lag = 0.1;
    let w_m = patch_width_m(1.4, lag, 1.0 / 30.0, 1.5);
    assert!(w_m > 0.35, "expected > 0.35 m, got {w_m}");
    let cells = grow_cells_for_lag(lag, RASTER.0);
    assert!(cells > judge::MIN_GROW);
    assert_eq!(grow_cells(0.01, 2.5, RASTER.0), judge::MIN_GROW);

    // Simulate a person walking across a 2.5 m wide wall at 1.4 m/s with lag = 0.1 s.
    let speed_px_per_s = 1.4 / 2.5 * f64::from(RASTER.0);
    let dt = 1.0 / 30.0;
    let mut j = Judge::new(&side_with_lag(lag)).unwrap();
    j.note(0.0, &flat(255));
    let mut head_total = 0usize;
    let mut head_lit = 0usize;
    let mut old_grow_lit = 0usize;
    let mut t = 0.5;
    for step in 0..30 {
        t += dt;
        // True position now.
        let true_x = (30.0 + speed_px_per_s * (f64::from(step) * dt)).round() as i32;
        // Camera sees where they were `lag` seconds ago.
        let cam_x = (30.0 + speed_px_per_s * (f64::from(step) * dt - lag).max(0.0)).round() as i32;
        let obs = Gray::from_fn(160, 90, |x, y| {
            let xi = x as i32;
            if (cam_x - 4..=cam_x + 4).contains(&xi) && (30..50).contains(&y) {
                60
            } else {
                200
            }
        });
        let beam = j.look(t, &obs).unwrap();
        // Count after the first picture that could show them moving.
        if f64::from(step) * dt >= lag {
            for hx in (true_x - 4)..=(true_x + 4) {
                if (0..160).contains(&hx) {
                    head_total += 1;
                    let nx = (f64::from(hx) + 0.5) / 160.0;
                    if beam.pass(nx, 40.0 / 90.0) > 0.10 {
                        head_lit += 1;
                    }
                    // Compare against old fixed GROW = 3 around the camera-seen box.
                    if hx > cam_x + 4 + judge::MIN_GROW as i32 {
                        old_grow_lit += 1;
                    }
                }
            }
        }
    }
    assert!(head_total > 0);
    let share = head_lit as f64 / head_total as f64;
    assert!(
        share <= 0.02,
        "head lit {head_lit}/{head_total} ({:.1} % > 2 %)",
        share * 100.0
    );
    assert!(
        old_grow_lit as f64 / head_total as f64 > 0.02,
        "old GROW = 3 should have failed the walking check"
    );
}

#[test]
fn three_delay_modes_choose_correctly_and_dim_whole_picture_when_appropriate() {
    assert_eq!(delay_mode(100), DelayMode::Shape);
    assert_eq!(delay_mode(600), DelayMode::ShapeStandingDimMoving);
    assert_eq!(delay_mode(1600), DelayMode::DimWhole);
    assert_eq!(delay_mode(0), DelayMode::DimWhole);
    assert_eq!(
        delay_note(100),
        "Light stays off people. Quick turns may still catch some."
    );
    assert_eq!(
        delay_note(600),
        "This camera is 0.6 s behind: people walking are lit for a moment."
    );
    assert_eq!(
        delay_note(1600),
        "This camera is 1.6 s behind. It can dim the picture after you stepped in, not before. A webcam would be quicker."
    );
    assert!(delay_note(0).contains("not measured"));

    // Fast (0.1 s): shaped patch, corners stay lit.
    let mut j_fast = Judge::new(&side_with_lag(0.1)).unwrap();
    j_fast.note(0.0, &flat(255));
    let b_fast = j_fast.look(2.0, &room(255, true)).unwrap();
    assert!(b_fast.pass(0.5, 0.5) < 0.01);
    assert!(b_fast.pass(0.02, 0.02) > 0.99);

    // Middle (0.6 s): walking dims whole picture to 30 %, keeping the shape dark.
    let mut j_mid = Judge::new(&side_with_lag(0.6)).unwrap();
    j_mid.note(0.0, &flat(255));
    let _ = j_mid.look(2.0, &room(255, true)).unwrap();
    let walked = Gray::from_fn(160, 90, |x, y| {
        if (90..110).contains(&x) && (25..65).contains(&y) {
            60
        } else {
            200
        }
    });
    let b_mid = j_mid.look(2.2, &walked).unwrap();
    assert!(b_mid.pass(0.02, 0.02) <= 0.30);
    assert!(b_mid.pass(100.0 / 160.0, 45.0 / 90.0) < 0.01);

    // Slow (1.6 s): anybody in the beam dims whole picture to 30 %, keeping the shape dark.
    let mut j_slow = Judge::new(&side_with_lag(1.6)).unwrap();
    j_slow.note(0.0, &flat(255));
    let b_slow = j_slow.look(5.0, &room(255, true)).unwrap();
    assert!(b_slow.pass(0.02, 0.02) <= 0.30);
    assert!(b_slow.pass(0.5, 0.5) < 0.01);
}

#[test]
fn a_frozen_or_stopped_camera_stops_being_believed_and_reports_lost_with_held_dark() {
    let mut scan = crate::scan::leaning_scan("wall");
    scan.views.insert("side".into(), side());
    let scan = Arc::new(scan);
    // The picture flickers by a level, as a camera's does, until frame 1000, then repeats.
    let fake = FakeCamera::stepped(
        vec![CameraInfo::new("cam", "cam")],
        Arc::new(|n| Frame::solid(160, 90, [20 + (n.min(1000) % 2) as u8, 20, 20, 255])),
    );
    let stream = fake.open("cam", &CaptureSettings::default()).unwrap();
    let view = lumap_core::camview::CameraView::default();
    let mut watch = BeamWatch::start("side", view, Arc::clone(&stream));
    assert!(watch.watches(&stream));
    assert_eq!(watch.view(), view);
    assert!(watch.due(Instant::now()));
    assert!(
        watch.judge("wall", &scan, Instant::now()).is_none(),
        "nothing yet"
    );
    assert!(matches!(
        watch.judge_verdict("wall", &scan, Instant::now()),
        BeamVerdict::Unjudged
    ));
    let watched = Watched {
        projector: "wall".into(),
        scan: Arc::clone(&scan),
        scene: None,
    };
    let now = Instant::now();
    watch.watch(vec![watched], now);
    assert!(!watch.due(now) && watch.due(now + NOTE_EVERY));
    // The wall is black: camera cannot tell for a shadow, so it holds at 30 % (<= 0.30), never full.
    let deadline = Instant::now() + Duration::from_secs(20);
    let judged = loop {
        fake.advance();
        std::thread::sleep(Duration::from_millis(5));
        if let Some(beam) = watch.judge("wall", &scan, Instant::now()) {
            break beam;
        }
        assert!(Instant::now() < deadline, "never judged");
    };
    assert!(judged.data.iter().all(|&v| v == DIM_30));
    assert!(watch.judge("other", &scan, Instant::now()).is_none());
    // No new picture: judge() returns None, judge_verdict() returns Lost at 30 % (D1).
    let later = Instant::now() + STALE + Duration::from_millis(1);
    assert!(watch.judge("wall", &scan, later).is_none());
    assert!(matches!(
        watch.judge_verdict("wall", &scan, later),
        BeamVerdict::Lost { raster, .. } if raster.data.iter().all(|&v| v == DIM_30)
    ));
    // Unplugged: not believed from that moment, returns Lost at 30 % (D1).
    fake.fail("unplugged");
    assert!(watch.judge("wall", &scan, Instant::now()).is_none());
    assert!(matches!(
        watch.judge_verdict("wall", &scan, Instant::now()),
        BeamVerdict::Lost { .. }
    ));
}

#[test]
fn the_same_picture_again_is_no_news() {
    let mut scan = crate::scan::leaning_scan("wall");
    scan.views.insert("side".into(), side());
    let scan = Arc::new(scan);
    let fake = FakeCamera::stepped(
        vec![CameraInfo::new("cam", "cam")],
        Arc::new(|_| Frame::solid(160, 90, [20, 20, 20, 255])),
    );
    let stream = fake.open("cam", &CaptureSettings::default()).unwrap();
    let mut watch = BeamWatch::start("side", lumap_core::camview::CameraView::default(), stream);
    let watched = Watched {
        projector: "wall".into(),
        scan: Arc::clone(&scan),
        scene: None,
    };
    watch.watch(vec![watched], Instant::now());
    // Wait for the initial frame to be judged before repeating identical pictures.
    let deadline = Instant::now() + Duration::from_secs(20);
    let initial = loop {
        fake.advance();
        std::thread::sleep(Duration::from_millis(5));
        if let Some(beam) = watch.judge("wall", &scan, Instant::now()) {
            break beam;
        }
        assert!(Instant::now() < deadline, "initial frame was never judged");
    };
    assert!(initial.data.iter().all(|&v| v == DIM_30));
    // Repeating the same picture over and over may not keep the light on past STALE.
    let started = Instant::now();
    while started.elapsed() < STALE + Duration::from_millis(700) {
        fake.advance();
        std::thread::sleep(Duration::from_millis(10));
    }
    assert!(watch.judge("wall", &scan, Instant::now()).is_none());
}

/// Drawn room where a person blocks the beam (staying at ambient black `20`).
fn room_blocking(light: u8, somebody: bool) -> Gray {
    let wall = 20 + (180 * u16::from(light) / 255) as u8;
    Gray::from_fn(160, 90, |x, y| {
        if somebody && (70..90).contains(&x) && (25..65).contains(&y) {
            20
        } else {
            wall
        }
    })
}

#[test]
fn someone_standing_still_for_three_minutes_never_exceeds_twenty_percent() {
    let show = flat(255);
    for lag_s in [0.1_f64, 0.64, 1.5] {
        let lag_ms = (lag_s * 1000.0).round() as u64;
        let climb_secs = climb_rise_secs(window_width_secs(lag_ms));
        let mut j = Judge::new(&side_with_lag(lag_s)).unwrap();
        let mut state = ramp::RasterRamp::new_dark();
        // Start from a steady lit room already running before the person arrives at t = 0.
        let _ = state.step_unclamped(&ramp::dim_to(CLEAR), RISE_SECS, None);
        let dt = 0.05;
        for step in -40..=0 {
            let t = f64::from(step) * dt;
            j.note_with_show(t, &show, &show);
        }
        let mut cur_pass = state.current().pass(0.5, 0.5);
        let mut prev_light: Option<u8> = Some(255);
        let mut last_obs_key: Option<(u8, bool)> = None;
        let mut obs = Gray::new(160, 90);
        let mut detected_at: Option<f64> = None;
        let mut max_pass_after_detect = 0.0_f64;
        let mut saw_dark_after_probe = false;
        let mut saw_probe = false;
        let mut prev_lit = true;
        let mut switches = 0usize;
        // 180 seconds (3 minutes) with the person standing still the entire time.
        for step in 1..=3600 {
            let t = f64::from(step) * dt;
            let light = (cur_pass * 255.0).round() as u8;
            if prev_light != Some(light) {
                j.note_with_show(t, &flat(light), &show);
                prev_light = Some(light);
            }
            let obs_t = t - lag_s;
            let obs_light = if obs_t <= 0.0 {
                255
            } else {
                light_at(&j, obs_t)
            };
            let somebody = obs_t >= 0.0;
            if last_obs_key != Some((obs_light, somebody)) {
                obs = room_blocking(obs_light, somebody);
                last_obs_key = Some((obs_light, somebody));
            }
            if let Some(detail) = j.look_detail(t, &obs) {
                let out =
                    state.step_paced(&detail.raster, dt, Some(&detail.self_rising), climb_secs);
                let p = out.pass(0.5, 0.5);
                cur_pass = p;
                if detected_at.is_none() && p <= 0.01 {
                    detected_at = Some(t);
                }
                if let Some(det) = detected_at {
                    assert!(
                        p <= 0.20 + 1e-6,
                        "lag {lag_s}s: person flashed to {:.1}% at t={t:.2}s (detected at {det:.2}s)",
                        p * 100.0
                    );
                    max_pass_after_detect = max_pass_after_detect.max(p);
                    if p > 0.05 {
                        saw_probe = true;
                    } else if saw_probe {
                        saw_dark_after_probe = true;
                    }
                    let lit = p > 0.10;
                    if lit != prev_lit {
                        switches += 1;
                        prev_lit = lit;
                    }
                }
            }
        }
        assert!(detected_at.is_some(), "lag {lag_s}s: person never detected");
        assert!(
            saw_dark_after_probe,
            "lag {lag_s}s: probe never returned to dark"
        );
        let switches_per_sec = switches as f64 / 180.0;
        assert!(
            switches_per_sec <= MAX_SWITCHES_PER_SEC,
            "lag {lag_s}s: switched {switches_per_sec:.2}/s (> {MAX_SWITCHES_PER_SEC})"
        );
    }
}

#[test]
fn light_returns_within_a_few_seconds_after_person_leaves() {
    for lag_s in [0.1_f64, 0.64, 1.5] {
        let lag_ms = (lag_s * 1000.0).round() as u64;
        let climb_secs = climb_rise_secs(window_width_secs(lag_ms));
        let mut j = Judge::new(&side_with_lag(lag_s)).unwrap();
        let mut state = ramp::RasterRamp::new_dark();
        let show = flat(255);
        let _ = state.step_unclamped(&ramp::dim_to(CLEAR), RISE_SECS, None);
        let dt = 0.05;
        for step in -40..=0 {
            j.note_with_show(f64::from(step) * dt, &show, &show);
        }
        let mut detected_at: Option<f64> = None;
        let mut last_seen_at: Option<f64> = None;
        let mut cleared_at: Option<f64> = None;
        for step in 1..=320 {
            let t = f64::from(step) * dt;
            let cur = state.current();
            let light = (cur.pass(0.5, 0.5) * 255.0).round() as u8;
            j.note_with_show(t, &flat(light), &show);
            let obs_t = t - lag_s;
            let obs_light = if obs_t <= 0.0 {
                255
            } else {
                light_at(&j, obs_t)
            };
            // Person stands during [0.0, 2.0), then leaves.
            let somebody = (0.0..2.0).contains(&obs_t);
            let obs = room_blocking(obs_light, somebody);
            if let Some(detail) = j.look_detail(t, &obs) {
                if detail.person_seen {
                    last_seen_at = Some(t);
                }
                let out =
                    state.step_paced(&detail.raster, dt, Some(&detail.self_rising), climb_secs);
                let p = out.pass(0.5, 0.5);
                if detected_at.is_none() && p <= 0.01 {
                    detected_at = Some(t);
                }
                if detected_at.is_some() && detail.raster.pass(0.5, 0.5) > 0.99 {
                    cleared_at = Some(t);
                    break;
                }
            }
        }
        let det = detected_at.unwrap_or_else(|| panic!("lag {lag_s}s: never detected"));
        let last_seen = last_seen_at.unwrap_or(det);
        let clr = cleared_at.unwrap_or_else(|| panic!("lag {lag_s}s: never cleared after leaving"));
        let after_hold = clr - (last_seen + HOLD);
        assert!(
            after_hold <= lag_s + LAG_SLACK + PROBE_SETTLE_SECS + 0.5,
            "lag {lag_s}s: cleared {after_hold:.2}s after hold expired"
        );
    }
}

#[test]
fn probe_stays_dark_if_camera_is_unsure_or_lost_mid_probe() {
    let mut hold = new_hold(0.64);
    let n = RASTER.0 as usize * RASTER.1 as usize;
    let somebody = vec![Seen::Somebody; n];
    let unsure = vec![Seen::CannotTell; n];
    let (dark0, probe0) = hold.update_with_probe(&somebody, 1.0);
    assert!(dark0[0] && !probe0[0]);
    // At hold expiry, pixel enters Probing (never CLEAR).
    let (dark1, probe1) = hold.update_with_probe(&unsure, 1.0 + HOLD + 0.01);
    assert!(!dark1[0] && probe1[0]);
    // While probing, remaining_grown stays > 0 so a lost camera keeps the patch dark.
    assert!(hold.remaining_grown(1.0 + HOLD + 0.1, 3)[0] > 0.0);
    // After waiting the full camera lag with CannotTell, Hold drops back to dark (D1).
    let after_wait = 1.0 + HOLD + 0.01 + 0.64 + LAG_SLACK + PROBE_SETTLE_SECS + 0.05;
    let (dark2, probe2) = hold.update_with_probe(&unsure, after_wait);
    assert!(dark2[0] && !probe2[0]);
}

#[test]
fn a_held_worker_never_serves_a_stale_judgement_across_a_scan_or_view_change() {
    let mut scan1 = crate::scan::leaning_scan("wall");
    scan1.views.insert("side".into(), side());
    let scan1 = Arc::new(scan1);
    let mut scan2 = crate::scan::leaning_scan("wall");
    scan2.views.insert("side".into(), side());
    let scan2 = Arc::new(scan2);
    let fake = FakeCamera::stepped(
        vec![CameraInfo::new("cam", "cam")],
        Arc::new(|n| Frame::solid(160, 90, [20 + (n % 2) as u8, 20, 20, 255])),
    );
    let stream = fake.open("cam", &CaptureSettings::default()).unwrap();
    let hold = Arc::new(AtomicBool::new(false));
    let mut watch = BeamWatch::start_with_hold(
        "side",
        lumap_core::camview::CameraView::default(),
        Arc::clone(&stream),
        Arc::clone(&hold),
    );
    watch.watch(
        vec![Watched {
            projector: "wall".into(),
            scan: Arc::clone(&scan1),
            scene: None,
        }],
        Instant::now(),
    );
    let deadline = Instant::now() + Duration::from_secs(20);
    loop {
        fake.advance();
        std::thread::sleep(Duration::from_millis(5));
        if watch.judge("wall", &scan1, Instant::now()).is_some() {
            break;
        }
        assert!(Instant::now() < deadline, "never judged");
    }

    // Hold the worker back and swap the scan: the old judgement must not be returned.
    hold.store(true, Ordering::SeqCst);
    assert!(watch.watch_changed(&[("wall".into(), Arc::clone(&scan2))]));
    assert!(watch.judge("wall", &scan2, Instant::now()).is_none());
    watch.watch(
        vec![Watched {
            projector: "wall".into(),
            scan: Arc::clone(&scan2),
            scene: None,
        }],
        Instant::now(),
    );
    assert!(watch.judge("wall", &scan1, Instant::now()).is_none());
    assert!(watch.judge("wall", &scan2, Instant::now()).is_none());

    // Restarting for a turned view ignores the frame already seen before restart.
    let turned = lumap_core::camview::CameraView {
        mirror: true,
        ..lumap_core::camview::CameraView::default()
    };
    let mut restarted = BeamWatch::start("side", turned, Arc::clone(&stream));
    restarted.watch(
        vec![Watched {
            projector: "wall".into(),
            scan: Arc::clone(&scan2),
            scene: None,
        }],
        Instant::now(),
    );
    std::thread::sleep(Duration::from_millis(40));
    assert!(
        restarted.judge("wall", &scan2, Instant::now()).is_none(),
        "must wait for a frame captured after the view changed"
    );
}
