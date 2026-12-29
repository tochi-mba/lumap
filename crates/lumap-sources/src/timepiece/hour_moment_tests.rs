//! Unit tests for aspect-preserving clock surfaces and calm hour moments across all faces.

#![allow(clippy::expect_used, clippy::unwrap_used)]

use super::hour_moment::{apply_hour_moment, moment_cache_key};
use super::{ClockSource, Look, WallClock};
use crate::{Frame, FrameSource, ShownPlace};
use lumap_core::clock_hour_moment::{
    moment_kind_for, HourMomentFrame, HourMomentSettings, HourMomentStyle, MAX_HOUR_MOMENT_SECS,
};
use lumap_core::project::ClockFace;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Instant;

struct SharedClock(Arc<AtomicU64>);

impl WallClock for SharedClock {
    fn seconds_of_day(&mut self) -> f64 {
        f64::from_bits(self.0.load(Ordering::Relaxed))
    }

    fn unix_secs(&mut self) -> i64 {
        super::FIXED_DATE_UNIX
    }

    fn utc_offset(&mut self) -> i32 {
        0
    }
}

fn make_source(face: ClockFace, color: [f32; 4], secs: f64) -> (ClockSource, Arc<AtomicU64>) {
    let time = Arc::new(AtomicU64::new(secs.to_bits()));
    let look = Look {
        face,
        seconds: true,
        hours24: true,
        color,
        glow: 0.0,
        wide: false,
    };
    let mut src = ClockSource::new(look, Box::new(SharedClock(Arc::clone(&time))));
    src.set_shown_place(Some(ShownPlace {
        aspect: 1.0,
        short: 200.0,
    }));
    (src, time)
}

fn lit_bounds(frame: &Frame) -> Option<(u32, u32, u32, u32)> {
    let (mut min_x, mut min_y, mut max_x, mut max_y) = (u32::MAX, u32::MAX, 0, 0);
    for y in 0..frame.height {
        for x in 0..frame.width {
            let idx = ((y * frame.width + x) * 4 + 3) as usize;
            if frame.rgba[idx] > 0 {
                min_x = min_x.min(x);
                min_y = min_y.min(y);
                max_x = max_x.max(x);
                max_y = max_y.max(y);
            }
        }
    }
    (min_x <= max_x).then_some((min_x, min_y, max_x, max_y))
}

#[test]
fn every_face_runs_calm_hour_moment_and_returns_byte_exact() {
    let warm = [0.85, 0.72, 0.56, 1.0];
    let start = 12.0 * 3600.0 + 59.0 * 60.0 + 59.0;
    for face in ClockFace::ALL {
        let (mut src, time) = make_source(face, warm, start);
        let _before = src.frame(0.0).unwrap();
        assert!(!src.is_hour_moment_active(), "{face:?} idle at 12:59:59");

        let mut active_seen = false;
        let mut diff_seen = false;
        let mut ended_at = None;
        let mut peak_white = false;

        let mut step = 0;
        while step <= 22 {
            let s = start + f64::from(step) * 0.5;
            time.store(s.to_bits(), Ordering::Relaxed);
            let frame = src.frame(0.0).unwrap();
            let active = src.is_hour_moment_active();
            if step == 2 {
                // 13:00:00 exact hour crossing.
                assert!(active, "{face:?} must start at 13:00:00");
                active_seen = true;
            }
            if active {
                for px in frame.rgba.chunks_exact(4) {
                    if px[3] > 0 && px[0] == 255 && px[1] == 255 && px[2] == 255 {
                        peak_white = true;
                    }
                }
            }
            if step == 6 {
                // 13:00:02: compare with a fresh resting clock at the exact same second.
                let (mut fresh, _) = make_source(face, warm, s);
                let resting = fresh.frame(0.0).unwrap();
                if frame.rgba != resting.rgba {
                    diff_seen = true;
                }
            }
            if active_seen && !active && ended_at.is_none() {
                ended_at = Some(s - (13.0 * 3600.0));
            }
            step += 1;
        }
        assert!(active_seen, "{face:?} never activated");
        assert!(
            diff_seen,
            "{face:?} showed no visible hour moment at 13:00:02"
        );
        assert!(!peak_white, "{face:?} spiked to full white during moment");
        let dur = ended_at.expect("moment must end before 13:00:10");
        assert!(
            dur <= MAX_HOUR_MOMENT_SECS + 0.01,
            "{face:?} ran too long: {dur}s"
        );

        let end_s = start + 11.0; // 13:00:10
        let final_frame = src.frame(0.0).unwrap();
        let (mut fresh, _) = make_source(face, warm, end_s);
        let fresh_resting = fresh.frame(0.0).unwrap();
        assert_eq!(
            final_frame.rgba, fresh_resting.rgba,
            "{face:?} did not return byte-exact after hour moment"
        );
    }
}

#[test]
fn hour_moment_respects_night_hours_also_at_night_cue_holding_and_sound() {
    let before = 12.0 * 3600.0 + 59.0 * 60.0 + 59.0;
    let on_hour: f64 = 13.0 * 3600.0;

    // Night hours without also_at_night suppress the moment.
    let (mut night, time) = make_source(ClockFace::Analog, [0.9, 0.8, 0.7, 1.0], before);
    night.set_night_hours(true);
    let _ = night.frame(0.0).unwrap();
    time.store(on_hour.to_bits(), Ordering::Relaxed);
    let _ = night.frame(0.0).unwrap();
    assert!(!night.is_hour_moment_active());
    assert!(!night.take_hour_sound_trigger());

    // Allowing also_at_night lets it fire.
    let (mut night_ok, time_ok) = make_source(ClockFace::Analog, [0.9, 0.8, 0.7, 1.0], before);
    night_ok.set_night_hours(true);
    night_ok.set_hour_moment_settings(HourMomentSettings {
        also_at_night: true,
        sound_enabled: true,
        ..HourMomentSettings::default()
    });
    let _ = night_ok.frame(0.0).unwrap();
    time_ok.store(on_hour.to_bits(), Ordering::Relaxed);
    let _ = night_ok.frame(0.0).unwrap();
    assert!(night_ok.is_hour_moment_active());
    assert!(night_ok.take_hour_sound_trigger());
    assert!(!night_ok.take_hour_sound_trigger());

    // Cue holding the clock suppresses the moment.
    let (mut held, time_held) = make_source(ClockFace::Orbit, [0.9, 0.8, 0.7, 1.0], before);
    held.set_cue_holding(true);
    let _ = held.frame(0.0).unwrap();
    time_held.store(on_hour.to_bits(), Ordering::Relaxed);
    let _ = held.frame(0.0).unwrap();
    assert!(!held.is_hour_moment_active());

    // Switching Mark the hour off suppresses the moment.
    let (mut off, time_off) = make_source(ClockFace::Pulse, [0.9, 0.8, 0.7, 1.0], before);
    off.set_hour_moment_settings(HourMomentSettings {
        mark_the_hour: false,
        ..HourMomentSettings::default()
    });
    let _ = off.frame(0.0).unwrap();
    time_off.store(on_hour.to_bits(), Ordering::Relaxed);
    let _ = off.frame(0.0).unwrap();
    assert!(!off.is_hour_moment_active());
}

#[test]
fn every_face_keeps_round_dial_or_unstretched_bounds_on_1_to_3_and_3_to_1() {
    // At the top of the minute Orbit lights its full 60-dot ring so its dial bounds are symmetric.
    let at = 10.0 * 3600.0 + 10.0 * 60.0;
    for aspect in [1.0 / 3.0, 3.0] {
        for face in ClockFace::ALL {
            let (mut src, _) = make_source(face, [1.0, 0.9, 0.8, 1.0], at);
            src.set_shown_place(Some(ShownPlace {
                aspect,
                short: 200.0,
            }));
            let frame = src.frame(0.0).unwrap();
            let bounds = lit_bounds(&frame).expect("face must draw visible pixels");
            let bw = bounds.2 - bounds.0 + 1;
            let bh = bounds.3 - bounds.1 + 1;
            assert!(bounds.2 < frame.width && bounds.3 < frame.height);
            if matches!(face, ClockFace::Analog | ClockFace::Orbit) {
                let diff = bw.abs_diff(bh);
                assert!(
                    diff <= 2,
                    "{face:?} dial stretched on aspect {aspect}: {bw}x{bh}"
                );
            }
        }
    }
}

#[test]
fn sixty_frames_of_clock_and_hour_moment_complete_quickly() {
    let start = 12.0 * 3600.0 + 59.0 * 60.0 + 59.0;
    let (mut src, time) = make_source(ClockFace::Orbit, [0.85, 0.75, 0.65, 1.0], start);
    let _ = src.frame(0.0).unwrap();
    let expected_w = ShownPlace {
        aspect: 1.0,
        short: 200.0,
    }
    .picture()
    .0;
    let t0 = Instant::now();
    for i in 0..60 {
        let s = 13.0 * 3600.0 + f64::from(i) * 0.08;
        time.store(s.to_bits(), Ordering::Relaxed);
        let frame = src.frame(0.0).unwrap();
        assert_eq!(frame.width, expected_w);
    }
    let avg_ms = t0.elapsed().as_secs_f64() * 1000.0 / 60.0;
    let limit_ms = if cfg!(debug_assertions) { 50.0 } else { 1.0 };
    assert!(
        avg_ms < limit_ms,
        "average clock + hour moment frame took {avg_ms:.3} ms (limit {limit_ms:.1} ms)"
    );
}

#[test]
fn hour_moment_styles_and_cache_key_are_well_behaved() {
    let base = vec![100, 100, 100, 200, 0, 0, 0, 0];
    let mut idle_frame = Frame {
        width: 2,
        height: 1,
        rgba: base.clone(),
    };
    let idle = HourMomentFrame::idle(ClockFace::Word);
    apply_hour_moment(&mut idle_frame, idle, HourMomentStyle::Sweep, [1.0; 4]);
    assert_eq!(idle_frame.rgba, base);

    let active = HourMomentFrame {
        active: true,
        progress: 0.5,
        brightness_boost: 0.25,
        kind: moment_kind_for(ClockFace::Word),
        trigger_sound: false,
    };
    let mut sweep = Frame {
        width: 2,
        height: 1,
        rgba: base.clone(),
    };
    let mut chime = Frame {
        width: 2,
        height: 1,
        rgba: base,
    };
    apply_hour_moment(&mut sweep, active, HourMomentStyle::Sweep, [1.0; 4]);
    apply_hour_moment(&mut chime, active, HourMomentStyle::LightChime, [1.0; 4]);
    assert_eq!(&sweep.rgba[4..8], &[0, 0, 0, 0]);
    assert_eq!(&chime.rgba[4..8], &[0, 0, 0, 0]);
    assert_ne!(moment_cache_key(100, 0.0), moment_cache_key(100, 0.5));
    assert_ne!(moment_cache_key(100, 0.5), moment_cache_key(101, 0.5));
}
