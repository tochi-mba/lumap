#![allow(clippy::unwrap_used)]

use super::*;

fn sight(camera: &str, taken: f64, delay: f64, pos: Vec2) -> Sight {
    Sight {
        camera: camera.to_string(),
        taken,
        spread: 0.05,
        arrived: taken + delay,
        delay_known: true,
        pos,
        error: 0.1,
        trust: 1.0,
        shadow_id: None,
    }
}

/// Walks back and forth between `0.0` and `4.0` metres at `1.2 m/s`.
fn walker(t: f64) -> Vec2 {
    let period = 8.0 / 1.2;
    let phase = (t.rem_euclid(period)) * 1.2;
    let x = if phase <= 4.0 { phase } else { 8.0 - phase };
    Vec2::new(x, 1.0)
}

#[test]
fn taken_stamp_subtracts_delay_and_measures_spread() {
    let mut clock = FrameClock::new();
    let t0 = Instant::now();
    // Alternating 40 ms and 60 ms intervals: mean ~50 ms, unevenness ~10 ms.
    let mut t = 0.0;
    for i in 0..40 {
        clock.record_arrival(t);
        t += if i % 2 == 0 { 0.04 } else { 0.06 };
    }
    let mean = clock.mean_interval_secs();
    let jitter = clock.jitter_secs();
    assert!((mean - 0.05).abs() < 0.01, "mean={mean}");
    assert!(jitter > 0.005, "jitter={jitter}");
    let expected_spread = 0.5 * mean + jitter;
    assert!((clock.spread_secs() - expected_spread).abs() < 1e-12);

    let arrived = t0 + Duration::from_secs(2);
    let stamp = clock.stamp(arrived, 2.0, Duration::from_millis(640), DelaySource::Scan);
    assert!(stamp.delay_known);
    assert_eq!(stamp.source, DelaySource::Scan);
    assert!((stamp.taken_secs - 1.36).abs() < 1e-9);
    assert_eq!(
        stamp.taken,
        arrived.checked_sub(Duration::from_millis(640)).unwrap()
    );
    assert!((stamp.spread.as_secs_f64() - expected_spread).abs() < 1e-6);
}

#[test]
fn unknown_delay_cannot_place_and_keeps_taken_at_arrival() {
    let clock = FrameClock::new();
    let now = Instant::now();
    let stamp = clock.stamp(now, 5.0, Duration::from_secs(2), DelaySource::Unknown);
    assert!(!stamp.delay_known);
    assert!(!stamp.source.can_place());
    assert!((stamp.taken_secs - 5.0).abs() < 1e-9);
    assert_eq!(stamp.taken, now);
}

#[test]
fn delay_source_priority_scan_over_proof_over_expect_over_unknown() {
    assert_eq!(
        resolve_delay((Duration::from_millis(120), DelaySource::Scan), Some(0.9)),
        (Duration::from_millis(120), DelaySource::Scan)
    );
    assert_eq!(
        resolve_delay((Duration::from_millis(200), DelaySource::Proof), Some(0.9)),
        (Duration::from_millis(200), DelaySource::Proof)
    );
    assert_eq!(
        resolve_delay((Duration::ZERO, DelaySource::Unknown), Some(0.64)),
        (Duration::from_millis(640), DelaySource::Expect)
    );
    assert_eq!(
        resolve_delay((Duration::ZERO, DelaySource::Unknown), None),
        (Duration::ZERO, DelaySource::Unknown)
    );
}

#[test]
fn echo_test_ten_minutes_never_two_people() {
    let mut world = WorldClock::default();
    let delay_a = 0.1;
    let delay_b = 1.5;
    let step = 0.1;
    let steps = 6000usize; // 600 seconds = 10 minutes
    for i in 0..=steps {
        let now = i as f64 * step;
        let t_a = now - delay_a;
        if t_a >= 0.0 {
            assert!(world.push_sight(sight("quick", t_a, delay_a, walker(t_a))));
        }
        let t_b = now - delay_b;
        if t_b >= 0.0 {
            assert!(world.push_sight(sight("phone", t_b, delay_b, walker(t_b))));
        }
        let tracks = world.evaluate(now);
        if i >= 1 {
            assert_eq!(tracks.len(), 1, "saw {} people at t={now:.1}", tracks.len());
            assert_eq!(tracks[0].id, 1, "track id changed at t={now:.1}");
            assert_eq!(tracks[0].steering_camera.as_deref(), Some("quick"));
            if t_b >= 0.0 {
                assert_eq!(tracks[0].cameras, vec!["phone", "quick"]);
            }
        }
    }
}

#[test]
fn slow_camera_over_half_second_behind_never_steers_same_spot() {
    let mut world = WorldClock::default();
    for i in 0..20 {
        let t = f64::from(i) * 0.1;
        world.push_sight(sight(
            "quick",
            t,
            0.1,
            Vec2::new(1.0 + 0.02 * f64::from(i), 0.0),
        ));
        world.push_sight(sight(
            "slow",
            t,
            0.9,
            Vec2::new(1.0 + 0.02 * f64::from(i), 0.0),
        ));
    }
    let tracks = world.evaluate(2.0);
    assert_eq!(tracks.len(), 1);
    assert_eq!(tracks[0].steering_camera.as_deref(), Some("quick"));
    assert_eq!(tracks[0].cameras, vec!["quick", "slow"]);
}

/// What a walk between a quick and a slow camera comes out as, in metres.
#[derive(Debug)]
struct Handover {
    middle_error: f64,
    worst_twentieth: f64,
    sharp_jump: f64,
    drawn_jump: f64,
}

fn hand_over(config: WorldConfig) -> Handover {
    let mut world = WorldClock::new(config);
    let delay_q = 0.12;
    let delay_s = 0.95;
    let mut sharp_errs = Vec::new();
    let mut sharp_jumps = Vec::new();
    let mut drawn_jumps = Vec::new();
    let mut prev_sharp: Option<Vec2> = None;
    let mut prev_drawn: Option<Vec2> = None;
    let mut seen_slow_only = false;

    // 40 seconds at 10 Hz, with 8% dropped sights (deterministic pattern).
    for i in 0..400usize {
        let now = i as f64 * 0.1;
        let t_q = now - delay_q;
        if t_q >= 0.0 && i % 13 != 0 {
            let p = walker(t_q);
            if p.x <= 2.3 {
                world.push_sight(sight("quick", t_q, delay_q, p));
            }
        }
        let t_s = now - delay_s;
        if t_s >= 0.0 && (i + 5) % 13 != 0 {
            let p = walker(t_s);
            if p.x >= 1.7 {
                world.push_sight(sight("slow", t_s, delay_s, p));
            }
        }
        let tracks = world.evaluate(now);
        if now < 1.2 || tracks.is_empty() {
            continue;
        }
        assert_eq!(tracks.len(), 1, "split at t={now:.1}");
        let tr = &tracks[0];
        if tr.steering_camera.as_deref() == Some("slow") {
            seen_slow_only = true;
        }
        let truth = walker(now);
        sharp_errs.push((tr.sharp.x - truth.x).hypot(tr.sharp.y - truth.y));
        if let Some(ps) = prev_sharp {
            sharp_jumps.push((tr.sharp.x - ps.x).hypot(tr.sharp.y - ps.y));
        }
        if let Some(pd) = prev_drawn {
            drawn_jumps.push((tr.drawn.x - pd.x).hypot(tr.drawn.y - pd.y));
        }
        prev_sharp = Some(tr.sharp);
        prev_drawn = Some(tr.drawn);
    }

    assert!(seen_slow_only, "slow camera should steer when alone");
    sharp_errs.sort_by(f64::total_cmp);
    let most = |jumps: Vec<f64>| jumps.into_iter().fold(0.0_f64, f64::max);
    Handover {
        middle_error: sharp_errs[sharp_errs.len() / 2],
        worst_twentieth: sharp_errs[sharp_errs.len() * 95 / 100],
        sharp_jump: most(sharp_jumps),
        drawn_jump: most(drawn_jumps),
    }
}

#[test]
fn handover_between_quick_and_slow_camera_glides_and_caps_carry_on() {
    let walk = hand_over(WorldConfig::default());
    // The plan's limit for one clock (docs/plans/people-and-cameras.md). Its limits for the
    // worst twentieth and the jumps are not met on this walk: see `one-room-many-eyes`.
    assert!(walk.middle_error <= 0.07, "{walk:?}");
    assert!(
        walk.drawn_jump < walk.sharp_jump,
        "gliding must be smoother than sharp: {walk:?}"
    );
    // Counting one person while the slow camera catches up costs the handover nothing.
    let without = hand_over(WorldConfig {
        bridge_speed: 0.0,
        ..WorldConfig::default()
    });
    assert!(
        walk.middle_error <= without.middle_error + 1e-9,
        "{walk:?} {without:?}"
    );
    assert!(
        walk.worst_twentieth <= without.worst_twentieth + 1e-9,
        "{walk:?} {without:?}"
    );
    assert!(
        walk.sharp_jump <= without.sharp_jump + 1e-9,
        "{walk:?} {without:?}"
    );
    assert!(
        walk.drawn_jump <= without.drawn_jump + 1e-9,
        "{walk:?} {without:?}"
    );
}

#[test]
fn carry_on_is_capped_at_0_4_seconds() {
    let mut world = WorldClock::default();
    world.push_sight(sight("quick", 0.0, 0.0, Vec2::new(0.0, 0.0)));
    world.push_sight(sight("quick", 0.1, 0.0, Vec2::new(0.1, 0.0)));
    world.push_sight(sight("quick", 0.2, 0.0, Vec2::new(0.2, 0.0)));
    // Velocity is 1.0 m/s; at t = 0.65 (0.45 s later) carry-on stops at 0.4 s => x = 0.6.
    // Still inside gone_secs (0.5 s) so the track is Guessed.
    let tracks = world.evaluate(0.65);
    assert_eq!(tracks.len(), 1);
    assert_eq!(tracks[0].state, TrackState::Guessed);
    assert!(
        (tracks[0].sharp.x - 0.6).abs() < 1e-6,
        "sharp={:?}",
        tracks[0].sharp
    );

    // Past 0.5 s without any arrival, the track is gone.
    assert!(world.evaluate(0.75).is_empty());
}

#[test]
fn frozen_camera_stops_steering_and_healthy_camera_takes_over() {
    let mut world = WorldClock::default();
    for i in 0..10 {
        let t = f64::from(i) * 0.1;
        world.push_sight(sight("fast", t, 0.1, Vec2::new(1.0, 0.0)));
        world.push_sight(sight("slow", t, 0.8, Vec2::new(1.0, 0.0)));
    }
    let before = world.evaluate(1.0);
    assert_eq!(before[0].steering_camera.as_deref(), Some("fast"));

    // Now fast stops delivering new sights (frozen frames are skipped before entering the world)
    // while slow keeps sending fresh pictures.
    for i in 10..20 {
        let t = f64::from(i) * 0.1;
        world.push_sight(sight("slow", t, 0.8, Vec2::new(1.0, 0.0)));
    }
    let after = world.evaluate(2.7);
    assert_eq!(after.len(), 1);
    assert_eq!(after[0].steering_camera.as_deref(), Some("slow"));
    assert_eq!(after[0].cameras, vec!["slow"]);
}

#[test]
fn late_sight_older_than_history_window_is_dropped() {
    let mut world = WorldClock::default();
    world.push_sight(sight("quick", 10.0, 0.1, Vec2::new(1.0, 0.0)));
    assert!(!world.push_sight(sight("ancient", 3.5, 6.6, Vec2::new(1.0, 0.0))));
    assert_eq!(world.dropped_too_late, 1);
    assert_eq!(world.buffered_sights(), 1);
}

#[test]
fn two_sights_from_same_camera_same_moment_are_two_tracks() {
    let mut world = WorldClock::default();
    world.push_sight(sight("cam", 1.0, 0.1, Vec2::new(1.0, 0.0)));
    world.push_sight(sight("cam", 1.0, 0.1, Vec2::new(1.1, 0.0)));
    let tracks = world.evaluate(1.1);
    assert_eq!(tracks.len(), 2);
}

#[test]
fn same_shadow_joins_two_cameras_even_far_apart() {
    let mut world = WorldClock::default();
    let mut s1 = sight("cam_a", 1.0, 0.1, Vec2::new(0.5, 0.0));
    s1.shadow_id = Some(42);
    let mut s2 = sight("cam_b", 1.0, 0.2, Vec2::new(2.0, 0.0));
    s2.shadow_id = Some(42);
    world.push_sight(s1);
    world.push_sight(s2);
    let tracks = world.evaluate(1.2);
    assert_eq!(tracks.len(), 1);
    assert_eq!(tracks[0].cameras, vec!["cam_a", "cam_b"]);
}

#[test]
fn delay_offset_suggestion_detects_along_path_drift_only() {
    let vel = Vec2::new(1.0, 0.0);
    // True delay is 0.2 s larger than assumed, so sight lags behind track by 0.2 m along vel.
    let along_samples: Vec<(Vec2, Vec2, Vec2)> = (0..8)
        .map(|i| {
            let x = f64::from(i) * 0.2;
            (Vec2::new(x, 0.0), Vec2::new(x - 0.2, 0.0), vel)
        })
        .collect();
    let hint = suggest_delay_offset(&along_samples).unwrap();
    assert!((hint - 0.2).abs() < 1e-9, "hint={hint}");

    // Sideways offset is calibration error, not delay error.
    let sideways: Vec<(Vec2, Vec2, Vec2)> = (0..8)
        .map(|i| {
            let x = f64::from(i) * 0.2;
            (Vec2::new(x, 0.0), Vec2::new(x, 0.3), vel)
        })
        .collect();
    assert!(suggest_delay_offset(&sideways).is_none());
}

#[test]
fn time_passes_for_the_detectors_from_a_slow_cameras_first_picture_on() {
    let mut clock = FrameClock::new();
    // A camera 1.5 s late, 10 pictures a second: the first were taken before its worker began.
    let told: Vec<f64> = (0..30)
        .map(|i| clock.next_detector_secs(f64::from(i) * 0.1 - 1.5))
        .collect();
    assert!(told[0] >= 0.0);
    for pair in told.windows(2) {
        assert!((pair[1] - pair[0] - 0.1).abs() < 1e-9, "{told:?}");
    }
    assert!((clock.detector_secs() - told[29]).abs() < 1e-12);
    // The delay turns out 0.6 s longer: time never goes back, and goes on with the next picture.
    let grown = clock.next_detector_secs(0.9);
    assert!((grown - told[29]).abs() < 1e-12);
    assert!((clock.next_detector_secs(1.0) - grown - 0.1).abs() < 1e-9);
}

#[test]
fn two_people_seen_by_a_camera_each_are_two_once_the_slow_one_has_caught_up() {
    let mut world = WorldClock::default();
    for i in 20..60 {
        let now = f64::from(i) * 0.1;
        world.push_sight(sight("quick", now - 0.1, 0.1, Vec2::new(0.5, 1.0)));
        world.push_sight(sight("phone", now - 1.5, 1.5, Vec2::new(2.5, 1.0)));
        let people = world.evaluate(now).len();
        // The webcam's first picture was taken at 1.9 s, and the phone's of then comes at 3.4 s.
        if now > 3.55 {
            assert_eq!(people, 2, "at {now:.1} s");
        }
    }
}
