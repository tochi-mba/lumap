#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::settle::{DOWN_SECS, UP_SECS};
use super::*;
use crate::params::{ParamAddress, ParamPatch, ParamValue};
use crate::sun::{sun_times, SunTimes};

/// `HH:MM` as an hour of the day.
fn hm(hour: u8, minute: u8) -> f64 {
    ClockTime::new(hour, minute).decimal_hour()
}

fn clock(hour: u8, minute: u8) -> LastLightConfig {
    LastLightConfig {
        bedtime: Bedtime::Clock(ClockTime::new(hour, minute)),
        ..LastLightConfig::default()
    }
}

fn dark_at(cfg: &LastLightConfig, hour: f64, sun: Option<SunTimes>) -> f32 {
    cfg.evaluate_at(hour, sun, 0.0).progress
}

fn sun(sunrise: f64, sunset: f64) -> SunTimes {
    SunTimes { sunrise, sunset }
}

fn close(a: f32, b: f32) -> bool {
    (a - b).abs() < 1e-3
}

/// Every minute from `from` for `minutes`.
fn minutes(from: f64, minutes: u32) -> impl Iterator<Item = f64> {
    (0..minutes).map(move |m| (from + f64::from(m) / 60.0).rem_euclid(24.0))
}

#[test]
fn with_no_wake_time_it_stays_dark_until_eight_and_only_then_comes_up() {
    let cfg = clock(23, 0);
    // The old fault: 06:31 was full daylight.
    for hour in minutes(hm(23, 0), 9 * 60) {
        assert_eq!(dark_at(&cfg, hour, None), 1.0, "at {hour}");
        assert_eq!(
            cfg.evaluate_at(hour, None, 0.0).phase,
            LastLightPhase::NightGlow
        );
    }
    assert!(close(dark_at(&cfg, hm(8, 15), None), 0.5));
    assert_eq!(dark_at(&cfg, hm(8, 31), None), 0.0);
    assert_eq!(dark_at(&cfg, hm(22, 29), None), 0.0);
    assert!(close(dark_at(&cfg, hm(22, 45), None), 0.5));
}

#[test]
fn a_late_sunrise_keeps_the_night_and_an_early_one_does_not_end_it() {
    let cfg = clock(23, 0);
    // A northern winter: the sun is up at 09:10.
    let winter = Some(sun(hm(9, 10), hm(15, 20)));
    assert_eq!(dark_at(&cfg, hm(9, 9), winter), 1.0);
    assert!(close(dark_at(&cfg, hm(9, 25), winter), 0.5));
    // A summer night ends at 04:43 outside, and at 08:00 in here.
    let summer = Some(sun(hm(4, 43), hm(21, 21)));
    assert_eq!(dark_at(&cfg, hm(4, 50), summer), 1.0);
    assert_eq!(dark_at(&cfg, hm(7, 59), summer), 1.0);
}

#[test]
fn a_wake_time_is_when_it_is_all_the_way_up() {
    let mut cfg = clock(23, 0);
    cfg.wake_me = Some(ClockTime::new(6, 45));
    assert_eq!(dark_at(&cfg, hm(6, 14), None), 1.0);
    assert!(close(dark_at(&cfg, hm(6, 30), None), 0.5));
    assert!(matches!(
        cfg.evaluate_at(hm(6, 30), None, 0.0).phase,
        LastLightPhase::MorningWake { .. }
    ));
    assert_eq!(dark_at(&cfg, hm(6, 46), None), 0.0);
    // Woken twenty minutes after bedtime with half an hour to come up: it takes what there is.
    cfg.wake_me = Some(ClockTime::new(23, 20));
    assert!(close(dark_at(&cfg, hm(23, 10), None), 0.5));
    assert_eq!(dark_at(&cfg, hm(23, 21), None), 0.0);
}

#[test]
fn a_bedtime_after_midnight_has_its_evening_before_it_and_its_morning_after() {
    let cfg = clock(0, 15);
    assert_eq!(dark_at(&cfg, hm(23, 44), None), 0.0);
    assert!(close(dark_at(&cfg, hm(0, 0), None), 0.5), "over midnight");
    assert_eq!(dark_at(&cfg, hm(0, 16), None), 1.0);
    assert_eq!(dark_at(&cfg, hm(7, 59), None), 1.0);
    // Late in the night, or by day: seven hours of dark at least.
    assert_eq!(dark_at(&clock(4, 0), hm(10, 59), None), 1.0);
    assert!(close(dark_at(&clock(4, 0), hm(11, 15), None), 0.5));
    let by_day = clock(9, 0);
    assert_eq!(dark_at(&by_day, hm(15, 59), None), 1.0);
    assert_eq!(dark_at(&by_day, hm(16, 31), None), 0.0);
}

#[test]
fn a_real_sunset_is_when_it_starts_and_the_night_then_lasts_until_morning() {
    let cfg = LastLightConfig {
        bedtime: Bedtime::RealSunset,
        ..LastLightConfig::default()
    };
    // London in December: 08:05 to 15:54.
    let december = Some(sun(hm(8, 5), hm(15, 54)));
    assert_eq!(dark_at(&cfg, hm(15, 53), december), 0.0, "still day");
    assert!(close(dark_at(&cfg, hm(16, 9), december), 0.5));
    assert_eq!(dark_at(&cfg, hm(16, 25), december), 1.0);
    // The old fault: it was all the way up again at 23:30.
    assert_eq!(dark_at(&cfg, hm(23, 30), december), 1.0);
    assert_eq!(dark_at(&cfg, hm(8, 4), december), 1.0);
    assert!(close(dark_at(&cfg, hm(8, 20), december), 0.5));
    // A summer sunset near midnight, and one after it.
    let june = Some(sun(hm(3, 5), hm(23, 50)));
    assert!(close(dark_at(&cfg, hm(0, 5), june), 0.5));
    let later = Some(sun(hm(2, 0), hm(0, 40)));
    assert_eq!(dark_at(&cfg, hm(0, 39), later), 0.0);
    assert_eq!(dark_at(&cfg, hm(7, 59), later), 1.0);
}

#[test]
fn a_place_with_no_sunset_or_no_sunrise_still_has_its_evening_and_its_morning() {
    // Tromso in June and in December: the sun does neither.
    assert_eq!(sun_times(69.65, 18.96, 2026, 6, 21, 2.0), None);
    assert_eq!(sun_times(69.65, 18.96, 2026, 12, 21, 1.0), None);
    let real = LastLightConfig {
        bedtime: Bedtime::RealSunset,
        ..LastLightConfig::default()
    };
    assert_eq!(dark_at(&real, hm(17, 59), None), 0.0);
    assert_eq!(dark_at(&real, hm(18, 31), None), 1.0);
    assert_eq!(dark_at(&real, hm(7, 59), None), 1.0);
    assert_eq!(dark_at(&real, hm(8, 31), None), 0.0);
    // A day so short that the morning is still coming up as the sun sets again.
    let short = Some(sun(hm(11, 30), hm(11, 50)));
    for hour in minutes(0.0, 24 * 60) {
        let step = dark_at(&real, hour + 1.0 / 60.0, short) - dark_at(&real, hour, short);
        assert!(step.abs() < 0.04, "a jump of {step} at {hour}");
    }
}

#[test]
fn no_minute_of_any_day_is_a_jump() {
    let bedtimes = [(23, 0), (0, 0), (0, 15), (4, 0), (9, 0), (16, 0), (20, 30)];
    let wakes = [
        None,
        Some(ClockTime::new(7, 0)),
        Some(ClockTime::new(5, 10)),
    ];
    for (h, m) in bedtimes {
        for wake_me in wakes {
            let cfg = LastLightConfig {
                wake_me,
                ..clock(h, m)
            };
            for hour in minutes(0.0, 24 * 60) {
                let step = dark_at(&cfg, hour + 1.0 / 60.0, None) - dark_at(&cfg, hour, None);
                assert!(step.abs() < 0.04, "{h}:{m} {wake_me:?}: {step} at {hour}");
            }
        }
    }
    // The clocks go forward at 02:00 and back at 03:00: dark before and after.
    let cfg = clock(23, 0);
    for hour in [1.99, 2.0, 3.0, 3.01] {
        assert_eq!(dark_at(&cfg, hour, None), 1.0);
    }
}

#[test]
fn an_empty_room_starts_the_sunset_at_its_beginning_and_at_its_own_pace() {
    let cfg = clock(23, 0);
    let at = |hour, empty| cfg.evaluate_at(hour, None, empty).progress;
    // The old fault: half an hour empty began it part of the way down.
    assert_eq!(at(hm(21, 30), 29.0), 0.0);
    assert_eq!(at(hm(21, 30), 30.0), 0.0);
    assert!(close(at(hm(21, 45), 45.0), 0.5));
    assert_eq!(at(hm(22, 0), 60.0), 1.0);
    // Empty all day: not before the last three hours, and from the beginning there too.
    assert_eq!(at(hm(17, 0), 480.0), 0.0);
    assert_eq!(at(hm(19, 29), 600.0), 0.0);
    assert!(close(at(hm(19, 45), 615.0), 0.5));
    // Somebody back before bedtime has the clock's evening again; after it, the night.
    assert_eq!(at(hm(22, 10), 0.0), 0.0);
    assert_eq!(at(hm(23, 30), 0.0), 1.0);
}

#[test]
fn the_plan_says_tonight_in_real_times() {
    let mut cfg = clock(23, 0);
    assert_eq!(
        cfg.night_plan(None).says(),
        "Goes down from 22:30 to 23:00, stays dark, comes up slowly after 08:00 and is all the \
         way up at 08:30."
    );
    cfg.wake_me = Some(ClockTime::new(6, 45));
    assert_eq!(
        cfg.night_plan(None).says(),
        "Goes down from 22:30 to 23:00, stays dark, comes up from 06:15 and is all the way up at \
         06:45 to wake you."
    );
    let hours = cfg.active_hours(None);
    assert!((hours.from - hm(22, 30)).abs() < 1e-9 && (hours.until - hm(6, 45)).abs() < 1e-9);
    let dark: Vec<f32> = clock(23, 0)
        .night_plan(None)
        .moments()
        .iter()
        .map(|(_, hour)| dark_at(&clock(23, 0), *hour, None))
        .collect();
    assert_eq!((dark[0], dark[3], dark[5]), (0.0, 1.0, 0.0));
    assert!(dark[1] > 0.4 && dark[2] > dark[1] && dark[4] < 1.0);
}

#[test]
fn it_never_moves_at_a_jump_and_starts_dark() {
    let mut settle = Settle::default();
    assert_eq!(settle.step(0.0, 0.0), 1.0, "a start is dark");
    // All the way up takes a minute, in steps of a frame.
    let mut seconds = 0.0;
    while settle.step(0.0, 0.05) > 0.0 {
        seconds += 0.05;
    }
    assert!((seconds - UP_SECS).abs() < 0.2, "{seconds} s");
    // Down is quicker, and a stalled computer does not come back to a lit wall.
    let mut settle = Settle::default();
    assert!(
        settle.step(0.0, 3600.0) > 0.98,
        "an hour asleep is one step"
    );
    assert_eq!(settle.step(1.0, DOWN_SECS), 1.0);
    // Its own sunset and morning, five minutes at the quickest, are never held back.
    let mut settle = Settle::default();
    for s in 0..=300 {
        let target = 1.0 - s as f32 / 300.0;
        assert!(close(settle.step(target, 1.0), target));
    }
    assert!(settle.step(0.0, f64::NAN) >= 0.0);
}

fn moment(progress: f32) -> LastLightMoment {
    LastLightMoment {
        progress,
        ..LastLightConfig::default().evaluate_at(20.0, None, 0.0)
    }
}

fn ledges() -> LastLightScan {
    let level = |y: f32| LedgeSpan {
        a: [0.3, y],
        b: [0.7, y],
        score: 1.0,
    };
    LastLightScan {
        ledges: vec![level(0.70), level(0.22)],
        relief: None,
    }
}

fn px(rgba: &[u8], w: u32, at: [u32; 2]) -> [u8; 3] {
    let i = ((at[1] * w + at[0]) * 4) as usize;
    [rgba[i], rgba[i + 1], rgba[i + 2]]
}

fn light(rgba: &[u8]) -> u64 {
    rgba.chunks_exact(4)
        .map(|p| u64::from(p[0]) + u64::from(p[1]) + u64::from(p[2]))
        .sum()
}

#[test]
fn without_a_scan_the_light_lasts_the_whole_sunset() {
    let plain = LastLightScan::plain();
    let (w, h) = (128, 72);
    let of = |p: f32| {
        let no_glow = LastLightMoment {
            night_glow_level: 0.0,
            ..moment(p)
        };
        light(&plain.render_rgba(&no_glow, w, h))
    };
    let full = of(0.15);
    // The old fault: nothing was left at half time.
    assert!(of(0.5) * 4 > full, "half way: {} of {full}", of(0.5));
    assert!(of(0.8) * 40 > full, "near the end: {} of {full}", of(0.8));
    for step in 3..20 {
        let p = step as f32 / 20.0;
        assert!(of(p + 0.05) <= of(p), "brighter again at {p}");
    }
    assert_eq!(of(1.0), 0, "and then all black");
}

#[test]
fn the_ledges_hold_the_last_light_the_highest_longest() {
    let scan = ledges();
    let (w, h) = (128, 72);
    let red = |p: f32, y: u32| {
        let no_glow = LastLightMoment {
            night_glow_level: 0.0,
            ..moment(p)
        };
        px(&scan.render_rgba(&no_glow, w, h), w, [64, y])[0]
    };
    let (low, high) = (50, 15);
    assert!(red(0.65, low) > 60 && red(0.65, high) > 60, "both hold it");
    assert!(red(0.92, low) < 5, "the low one let go: {}", red(0.92, low));
    assert!(red(0.85, high) > 60, "the high one has not");
    assert_eq!(red(1.0, high), 0);
}

#[test]
fn it_is_black_at_the_edges_and_the_night_glow_is_round_on_every_shape() {
    for (w, h) in [(256, 72), (72, 160), (100, 100)] {
        for p in [0.0, 0.3, 0.7, 1.0] {
            let rgba = ledges().render_rgba(&moment(p), w, h);
            for corner in [[0, 0], [w - 1, 0], [0, h - 1], [w - 1, h - 1], [w / 2, 0]] {
                let seen = px(&rgba, w, corner);
                assert!(seen.iter().all(|v| *v <= 3), "{w}x{h} at {p}: {seen:?}");
            }
        }
        let night = ledges().render_rgba(&moment(1.0), w, h);
        let lit = |x: u32, y: u32| px(&night, w, [x, y])[0] >= 8;
        let across = (0..w).filter(|x| (0..h).any(|y| lit(*x, y))).count();
        let down = (0..h).filter(|y| (0..w).any(|x| lit(x, *y))).count();
        assert!(across.abs_diff(down) <= 2, "{across} by {down} on {w}x{h}");
        assert!(across > 8, "a glow to see: {across}");
        let brightest = night.chunks_exact(4).map(|p| p[0]).max().unwrap();
        assert!((25..=40).contains(&brightest), "{brightest}");
        assert!(night.chunks_exact(4).all(|p| p[2] == 0), "no blue at night");
    }
}

#[test]
fn no_step_of_the_sunset_is_a_flash() {
    for scan in [LastLightScan::plain(), ledges()] {
        let of = |p: f32| scan.render_rgba(&moment(p), 64, 36);
        for step in 0..200 {
            let (a, b) = (of(step as f32 / 200.0), of((step + 1) as f32 / 200.0));
            let most = a.iter().zip(&b).map(|(a, b)| a.abs_diff(*b)).max().unwrap();
            assert!(most < 24, "{most} at step {step}");
        }
    }
}

#[test]
fn the_rooms_own_night_does_not_dim_it_twice() {
    let glow = |over: NightOver| {
        let night = LastLightMoment {
            over,
            ..moment(1.0)
        };
        let rgba = LastLightScan::plain().render_rgba(&night, 100, 100);
        f32::from(rgba.chunks_exact(4).map(|p| p[0]).max().unwrap()) * over.dims_to
    };
    let own = glow(NightOver::default());
    let dimmed = glow(NightOver {
        dims_to: 0.3,
        path_light: 0.0,
    });
    assert!((own - dimmed).abs() < 2.0, "{own} and {dimmed} on the wall");
    // A Path Light lights a wall this light left black, no brighter than it asks for.
    let path = glow(NightOver {
        dims_to: 0.1,
        path_light: 0.1,
    });
    assert!((path - 25.5).abs() < 2.0, "{path}");
}

#[test]
fn config_roundtrips_in_project_extra() {
    let mut project = Project::default();
    let cfg = LastLightConfig {
        bedtime: Bedtime::RealSunset,
        takes_minutes: 45,
        wake_me: Some(ClockTime::new(7, 15)),
        night_glow_pct: 8.0,
        ..Default::default()
    };
    cfg.save_to_project_extra(&mut project);
    assert_eq!(LastLightConfig::from_project_extra(&project), cfg);
}

#[test]
fn an_old_show_keeps_its_times_and_its_glow() {
    let old: toml::Table = toml::from_str(
        "takes_minutes = 40\nnight_glow_pct = 5.0\nearly_empty_minutes = 30\n\
         night_glow_pos = [0.5, 0.9]\n[bedtime]\nmode = \"clock\"\nhour = 22\nminute = 15\n\
         [wake_me]\nhour = 6\nminute = 50\n",
    )
    .unwrap();
    let mut project = Project::default();
    let table = toml::Value::Table(old);
    project.extra.insert(LAST_LIGHT_EXTRA_KEY.into(), table);
    let cfg = LastLightConfig::from_project_extra(&project);
    assert_eq!(cfg.night_glow_pct, 5.0);
    let plan = cfg.night_plan(None);
    let times = [plan.starts, plan.dark, plan.morning, plan.full];
    let said = [hm(21, 35), hm(22, 15), hm(6, 10), hm(6, 50)];
    for (is, was) in times.iter().zip(said) {
        assert!((is - was).abs() < 1e-9, "{times:?}");
    }
}

#[test]
fn its_settings_are_values_with_addresses() {
    let mut project = Project::default();
    let address = |what: &str| ParamAddress::parse(&format!("/ambient/last_light/{what}")).unwrap();
    let mut send = |what: &str, value: ParamValue| {
        let sent = project.apply_patch(&ParamPatch {
            address: address(what),
            value,
        });
        sent.map(|()| project.get_param(&address(what)))
    };
    let number = |v: f64| Some(ParamValue::Number(v));
    assert_eq!(
        send("bedtime", ParamValue::Number(1335.0)).unwrap(),
        number(1335.0)
    );
    assert_eq!(
        send("takes", ParamValue::Number(500.0)).unwrap(),
        number(90.0)
    );
    assert_eq!(send("glow", ParamValue::Number(-3.0)).unwrap(), number(0.0));
    assert_eq!(
        send("wake", ParamValue::Number(420.0)).unwrap(),
        number(420.0)
    );
    let on = ParamValue::Bool(true);
    assert_eq!(send("real_sunset", on.clone()).unwrap(), Some(on));
    assert!(send("takes", ParamValue::Text("long".into())).is_err());
    assert!(send("nothing", ParamValue::Number(1.0)).is_err());
    let cfg = LastLightConfig::from_project_extra(&project);
    assert_eq!(cfg.bedtime, Bedtime::RealSunset);
    assert_eq!((cfg.takes_minutes, cfg.night_glow_pct), (90, 0.0));
    assert_eq!(cfg.wake_me, Some(ClockTime::new(7, 0)));
}
