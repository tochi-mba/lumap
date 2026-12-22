#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::super::architectural::sun_across;
use super::super::{render_live, render_sized, GeneratorSource};
use super::*;
use crate::timepiece::DEFAULT_SUN;
use crate::FrameSource;
use lumap_core::project::SourceKind;
use std::cell::Cell;

const WHITE: [f32; 4] = [1.0; 4];

const BEAT: AudioPulse = AudioPulse {
    env: 0.7,
    bass: 0.4,
    beat_phase: 0.0,
    beat_hit: 1.0,
};

/// The equinox, with the sun up from six to six, at `hour` o'clock.
fn at(hour: f64) -> ShowHour {
    ShowHour {
        seconds: hour * 3600.0,
        date: (2026, 3, 20),
        sun: DEFAULT_SUN,
    }
}

/// The summed light of one colour (0 red, 2 blue) of a picture, over the columns `cols`.
fn light(f: &Frame, part: usize, (from, to): (u32, u32)) -> u64 {
    let mut sum = 0;
    for y in 0..f.height {
        for x in from..to {
            sum += u64::from(f.pixel(i64::from(x), i64::from(y))[part]);
        }
    }
    sum
}

fn tuned(kind: GeneratorKind, t: f64, pulse: AudioPulse, tuning: Tuning) -> Frame {
    render_tuned(kind, t, WHITE, 96, 64, pulse, tuning)
}

#[test]
fn told_nothing_every_look_draws_what_it_always_drew() {
    for kind in GeneratorKind::ALL {
        for pulse in [AudioPulse::QUIET, BEAT] {
            assert_eq!(
                tuned(kind, 1.25, pulse, Tuning::default()),
                render_live(kind, 1.25, WHITE, 96, 64, pulse),
                "{kind:?}"
            );
        }
    }
}

#[test]
fn a_dial_at_its_default_draws_the_look_it_always_was() {
    for kind in GeneratorKind::ALL {
        let Some(dial) = kind.dial() else {
            continue;
        };
        for pulse in [AudioPulse::QUIET, BEAT] {
            let set = Tuning {
                dial: Some(dial.default),
                hour: None,
            };
            assert_eq!(
                tuned(kind, 2.5, pulse, set),
                render_live(kind, 2.5, WHITE, 96, 64, pulse),
                "{kind:?}"
            );
        }
    }
}

#[test]
fn more_stars_light_more_sky_and_none_light_none() {
    let sky = |dial: f32| {
        let set = Tuning {
            dial: Some(dial),
            hour: None,
        };
        render_tuned(
            GeneratorKind::Stars,
            3.0,
            WHITE,
            256,
            256,
            AudioPulse::QUIET,
            set,
        )
    };
    let usual = render_sized(GeneratorKind::Stars, 3.0, WHITE, 256, 256);
    assert_eq!(sky(0.5), usual);
    assert!(light(&sky(1.0), 0, (0, 256)) > light(&usual, 0, (0, 256)));
    assert!(light(&sky(0.25), 0, (0, 256)) < light(&usual, 0, (0, 256)));
    assert_eq!(light(&sky(0.0), 0, (0, 256)), 0, "no stars, no light");
}

#[test]
fn the_sun_stands_where_the_real_one_does_and_never_jumps() {
    assert_eq!(sun_across(at(6.0)), (-1.0, 0.0));
    let (across, high) = sun_across(at(12.0));
    assert_eq!((across, high), (0.0, 1.0));
    let (across, high) = sun_across(at(18.0));
    assert_eq!(across, 1.0);
    assert!(high.abs() < 1e-9);
    // Through the night it goes back under the horizon: right after sunset, left before
    // sunrise, under the middle at midnight.
    assert!(sun_across(at(18.01)).0 > 0.99);
    assert_eq!(sun_across(at(0.0)), (0.0, 0.0));
    assert!(sun_across(at(5.99)).0 < -0.99);
    // A minute never moves it far.
    for minute in 0..1440 {
        let (a, b) = (
            sun_across(at(f64::from(minute) / 60.0)),
            sun_across(at(f64::from(minute + 1) / 60.0)),
        );
        assert!(
            (a.0 - b.0).abs() < 0.01 && (a.1 - b.1).abs() < 0.01,
            "{minute}"
        );
    }
}

#[test]
fn the_sun_shafts_lean_with_the_hour_and_redden_when_low() {
    let shafts = |hour: Option<ShowHour>| {
        let set = Tuning { dial: None, hour };
        render_tuned(
            GeneratorKind::SunShafts,
            4.0,
            WHITE,
            128,
            128,
            AudioPulse::QUIET,
            set,
        )
    };
    assert_eq!(
        shafts(None),
        render_sized(GeneratorKind::SunShafts, 4.0, WHITE, 128, 128)
    );
    let morning = shafts(Some(at(7.0)));
    let evening = shafts(Some(at(17.0)));
    let noon = shafts(Some(at(12.0)));
    assert!(
        light(&morning, 0, (0, 64)) > light(&morning, 0, (64, 128)),
        "lit from the left"
    );
    assert!(
        light(&evening, 0, (64, 128)) > light(&evening, 0, (0, 64)),
        "lit from the right"
    );
    // Low light is redder: less blue to its red than at noon.
    let blue_to_red = |f: &Frame| light(f, 2, (0, 128)) as f64 / light(f, 0, (0, 128)) as f64;
    assert!(blue_to_red(&morning) < blue_to_red(&noon));
    // The same hour draws the same picture.
    assert_eq!(morning, shafts(Some(at(7.0))));
}

#[test]
fn a_look_hears_the_hour_only_if_it_knows_it() {
    let mut shafts = GeneratorSource::new(GeneratorKind::SunShafts, 1.0, WHITE);
    let plain = shafts.frame(4.0).unwrap();
    shafts.set_hour(Some(at(7.0)));
    let told = shafts.frame(4.5).unwrap();
    let (w, h) = shafts.size();
    let morning = Tuning {
        dial: None,
        hour: Some(at(7.0)),
    };
    assert_eq!(
        *told,
        render_tuned(
            GeneratorKind::SunShafts,
            4.5,
            WHITE,
            w,
            h,
            AudioPulse::QUIET,
            morning
        )
    );
    assert_ne!(
        *told,
        render_sized(GeneratorKind::SunShafts, 4.5, WHITE, w, h)
    );
    assert_eq!(
        *plain,
        render_sized(GeneratorKind::SunShafts, 4.0, WHITE, w, h)
    );
    // The stars do not know the hour: told it, they are the sky they always were.
    let mut stars = GeneratorSource::new(GeneratorKind::Stars, 1.0, WHITE);
    stars.set_hour(Some(at(7.0)));
    let (w, h) = stars.size();
    assert_eq!(
        *stars.frame(4.0).unwrap(),
        render_sized(GeneratorKind::Stars, 4.0, WHITE, w, h)
    );
}

fn look(pattern: GeneratorKind, dial: Option<f32>, restart_token: u32) -> SourceKind {
    SourceKind::Generator {
        pattern,
        speed: 1.0,
        color: WHITE,
        audio_reactive: false,
        beats_per_cycle: None,
        dial,
        restart_token,
    }
}

#[test]
fn start_again_runs_a_look_from_its_beginning_and_on_from_there() {
    let mut blocks = GeneratorSource::new(GeneratorKind::Blocks, 1.0, WHITE);
    let (w, h) = blocks.size();
    let _ = blocks.frame(10.0).unwrap();
    FrameSource::configure(&mut blocks, &look(GeneratorKind::Blocks, None, 1));
    assert_eq!(
        *blocks.frame(12.0).unwrap(),
        render_sized(GeneratorKind::Blocks, 0.0, WHITE, w, h),
        "from the top"
    );
    assert_eq!(
        *blocks.frame(13.0).unwrap(),
        render_sized(GeneratorKind::Blocks, 1.0, WHITE, w, h),
        "and on at its speed"
    );
    // Told the same again, it does not start again.
    FrameSource::configure(&mut blocks, &look(GeneratorKind::Blocks, None, 1));
    assert_eq!(
        *blocks.frame(14.0).unwrap(),
        render_sized(GeneratorKind::Blocks, 2.0, WHITE, w, h)
    );
    // A look opened again after a Start again does not start again by itself.
    let mut reopened = GeneratorSource::new(GeneratorKind::Blocks, 1.0, WHITE).with_dial(None, 3);
    FrameSource::configure(&mut reopened, &look(GeneratorKind::Blocks, None, 3));
    assert_eq!(
        *reopened.frame(5.0).unwrap(),
        render_sized(GeneratorKind::Blocks, 5.0, WHITE, w, h)
    );
}

#[test]
fn a_new_dial_draws_again_at_once() {
    let mut stars = GeneratorSource::new(GeneratorKind::Stars, 1.0, WHITE);
    let (w, h) = stars.size();
    let usual = stars.frame(1.0).unwrap();
    FrameSource::configure(&mut stars, &look(GeneratorKind::Stars, Some(1.0), 0));
    let more = stars.frame(1.0).unwrap();
    assert!(!Arc::ptr_eq(&usual, &more));
    let most = Tuning {
        dial: Some(1.0),
        hour: None,
    };
    assert_eq!(
        *more,
        render_tuned(
            GeneratorKind::Stars,
            1.0,
            WHITE,
            w,
            h,
            AudioPulse::QUIET,
            most
        )
    );
    assert_ne!(*more, *usual);
}

#[test]
fn a_timed_layer_lights_each_pixel_at_its_time() {
    let c = Canvas::new(4, 2);
    // Each pixel lights a second after the one to its left; the bottom row never does.
    let layer = Timed::new(&c, |u, v| {
        if v > 0.5 {
            (f64::NAN, 1.0)
        } else {
            ((u * 4.0).floor(), 0.5)
        }
    });
    assert_eq!(layer.lit(0, -0.1, 0.0), 0.0, "not yet");
    assert_eq!(layer.lit(0, 0.0, 0.0), 0.5, "at once without a soft edge");
    assert_eq!(layer.lit(2, 1.9, 0.0), 0.0);
    assert_eq!(layer.lit(2, 2.0, 1.0), 0.0, "a soft edge starts dark");
    assert_eq!(layer.lit(2, 2.5, 1.0), 0.25);
    assert_eq!(layer.lit(2, 3.0, 1.0), 0.5);
    assert_eq!(layer.lit(5, 1e9, 0.0), 0.0, "never");
}

#[test]
fn a_timed_layer_is_worked_out_once_a_size() {
    static KEPT: TimedLayer = TimedLayer::new();
    let made = Cell::new(0);
    let make = |c: &Canvas| {
        made.set(made.get() + 1);
        Timed::new(c, |u, _| (u, 1.0))
    };
    let small = Canvas::new(8, 8);
    let first = KEPT.get(&small, make);
    let again = KEPT.get(&small, make);
    assert!(Arc::ptr_eq(&first, &again));
    assert_eq!(made.get(), 1);
    let bigger = KEPT.get(&Canvas::new(16, 8), make);
    assert_eq!(made.get(), 2);
    assert_eq!((bigger.w, bigger.h), (16, 8));
    // A look shown at two sizes at once keeps both.
    assert!(Arc::ptr_eq(&first, &KEPT.get(&small, make)));
    assert!(Arc::ptr_eq(&bigger, &KEPT.get(&Canvas::new(16, 8), make)));
    assert_eq!(made.get(), 2);
    // A few more sizes and the oldest has made room; the newest are still there.
    for w in 20..20 + SIZES as u32 {
        let _ = KEPT.get(&Canvas::new(w, 8), make);
    }
    assert_eq!(made.get(), 2 + SIZES);
    let _ = KEPT.get(&Canvas::new(21, 8), make);
    assert_eq!(made.get(), 2 + SIZES);
    assert!(!Arc::ptr_eq(&first, &KEPT.get(&small, make)));
}

#[test]
fn a_size_being_worked_out_holds_up_no_other() {
    static KEPT: TimedLayer = TimedLayer::new();
    let flat = |c: &Canvas| Timed::new(c, |u, _| (u, 1.0));
    let (small, big) = (Canvas::new(8, 8), Canvas::new(16, 8));
    let ready = KEPT.get(&small, flat);
    let first = Cell::new(None);
    let layer = KEPT.get(&big, |c| {
        // While the big one is being worked out, from another thread: the small one is handed
        // over, and somebody else who wants the big one gets one of their own.
        let (sent, got) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let _ = sent.send((KEPT.get(&small, flat), KEPT.get(&big, flat)));
        });
        let (same, other) = got
            .recv_timeout(std::time::Duration::from_secs(20))
            .unwrap();
        assert!(Arc::ptr_eq(&ready, &same));
        first.set(Some(other));
        flat(c)
    });
    // The one that was there first is the one everybody has.
    assert!(Arc::ptr_eq(&layer, &first.take().unwrap()));
    assert!(Arc::ptr_eq(&layer, &KEPT.get(&big, flat)));
}

#[test]
fn a_relief_is_lit_from_the_upper_left() {
    let c = Canvas::new(16, 16);
    let flat = relief(&c, &vec![0.03; 256]);
    assert!(flat.iter().all(|v| *v == 1.0), "flat is as lit as it was");
    // Rising to the right, it faces the light; rising to the left it turns away, and is still
    // never under a third.
    let ramp =
        |rise: f64| -> Vec<f64> { (0..256).map(|i| rise * f64::from(i % 16) / 16.0).collect() };
    let faces = relief(&c, &ramp(0.05));
    let away = relief(&c, &ramp(-0.05));
    assert!(faces.iter().all(|v| *v > 1.0));
    assert!(away.iter().all(|v| *v < 1.0 && *v >= 1.0 / 3.0));
    // Rising downwards faces the light from above.
    let down: Vec<f64> = (0..256).map(|i| 0.05 * f64::from(i / 16) / 16.0).collect();
    assert!(relief(&c, &down).iter().all(|v| *v > 1.0));
    // A steep wall turned away is as dark as it gets, and no darker.
    let wall = relief(&c, &ramp(-50.0));
    assert!(wall.iter().all(|v| (*v - 1.0 / 3.0).abs() < 1e-9));
    // A height map of the wrong size is left flat.
    assert!(relief(&c, &[0.0; 3]).iter().all(|v| *v == 1.0));
}
