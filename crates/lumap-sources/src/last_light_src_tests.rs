#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::*;
use crate::solid_soft::SoftSolidSource;
use crate::timepiece::FIXED_DATE_UNIX;
use lumap_core::last_light::{Bedtime, ClockTime};

/// Greenwich, so the sun is up from about six to six on the equinox.
const GREENWICH: SunLocation = SunLocation {
    latitude: 51.5,
    longitude: 0.0,
};

/// Midnight UTC on the day a clock held still reads (the March equinox, 2026).
fn midnight_utc() -> f64 {
    (FIXED_DATE_UNIX.div_euclid(86_400) * 86_400) as f64
}

/// The hour of a show `offset_hours` east of UTC when UTC reads `utc_hour`.
fn show_hour(utc_hour: f64, offset_hours: i32) -> ShowHour {
    ShowHour::at(
        midnight_utc() + utc_hour * 3600.0,
        offset_hours * 3600,
        GREENWICH,
    )
}

fn middle(frame: &Frame, ny: f32) -> [u8; 4] {
    frame.pixel(
        i64::from(frame.width / 2),
        (ny * frame.height as f32) as i64,
    )
}

/// The picture after `seconds` more of a show told `hour` all along, frame by frame, from `t`.
fn after(
    src: &mut dyn FrameSource,
    t: &mut f64,
    seconds: f64,
    hour: impl Fn(f64) -> ShowHour,
) -> Arc<Frame> {
    let end = *t + seconds;
    let from = *t;
    while *t < end {
        *t += 0.25;
        src.set_hour(Some(hour(*t - from)));
        let _ = src.frame(*t);
    }
    src.frame(*t).unwrap()
}

/// The same with the hour held.
fn held(src: &mut dyn FrameSource, t: &mut f64, seconds: f64, hour: ShowHour) -> Arc<Frame> {
    after(src, t, seconds, |_| hour)
}

/// How bright the middle of the wall is, away from the night glow.
fn wall(frame: &Frame) -> u8 {
    middle(frame, 0.45)[0]
}

#[test]
fn a_preview_hour_is_drawn_at_once_with_the_light_on_its_ledges() {
    let mut src = LastLightSource::new();
    let ledge = |y: f32| LastLightLedge {
        a: [0.2, y],
        b: [0.8, y],
    };
    src.set_scan(vec![ledge(0.70), ledge(0.22)], None);
    src.set_hour_override(Some(22.95));
    let late = src.frame(0.0).unwrap();
    assert!(middle(&late, 0.22)[0] > 25, "the high ledge holds light");
    assert!(middle(&late, 0.60)[0] < 5, "the low one has let go");

    src.set_hour_override(Some(23.50));
    let night = src.frame(0.0).unwrap();
    assert_eq!(middle(&night, 0.22), [0, 0, 0, 255]);
    let glow = middle(&night, 0.84);
    assert!(glow[0] > 20 && glow[2] == 0, "{glow:?}");
}

#[test]
fn last_light_goes_by_the_local_hour_of_the_show_not_utc() {
    // 18:30 UTC is 23:30 five hours east: after the 23:00 bedtime there, daylight in London.
    let mut src = LastLightSource::new();
    let mut t = 0.0;
    let east = held(&mut src, &mut t, 70.0, show_hour(18.5, 5));
    assert_eq!(wall(&east), 0, "night, five hours east");
    let london = held(&mut src, &mut t, 70.0, show_hour(18.5, 0));
    assert!(wall(&london) > 120, "still day in London");
    // 23:30 UTC is 18:30 five hours west: day there, though UTC is past bedtime.
    let west = held(&mut src, &mut t, 70.0, show_hour(23.5, -5));
    assert!(wall(&west) > 120, "day, five hours west");
}

#[test]
fn a_start_in_the_night_never_lights_the_wall_not_for_a_frame() {
    // 02:00 local, the way the app opens a show: made from its kind, then told the project.
    let mut project = Project::default();
    mark_last_light_source(&mut project, "ll");
    project.sources.push(lumap_core::project::Source {
        id: "ll".into(),
        kind: lumap_core::project::SourceKind::Solid { color: [1.0; 4] },
    });
    let (mut set, errors) = SourceSet::open(&project, std::path::Path::new("."));
    assert!(errors.is_empty());
    set.set_hour(Some(show_hour(2.0, 0)));
    for i in 0..40 {
        set.set_time(f64::from(i) * 0.1);
        set.poll_now();
        let frame = set.frame("ll").unwrap();
        assert!(wall(frame) == 0, "lit at frame {i}: {}", wall(frame));
    }
}

#[test]
fn a_new_bedtime_in_the_night_comes_up_over_a_minute() {
    let mut src = LastLightSource::new();
    let mut t = 0.0;
    let two = show_hour(2.0, 0);
    let night = held(&mut src, &mut t, 5.0, two);
    assert_eq!(wall(&night), 0);
    // Somebody sets a bedtime of 04:00: by the clock it is day again.
    src.set_config(&LastLightConfig {
        bedtime: Bedtime::Clock(ClockTime::new(4, 0)),
        ..LastLightConfig::default()
    });
    let mut before = 0;
    for second in 0..60 {
        let now = wall(&held(&mut src, &mut t, 1.0, two));
        assert!(now.abs_diff(before) < 40, "{before} to {now} at {second} s");
        before = now;
        if second == 10 {
            assert!(now < 60, "ten seconds in it is still dim: {now}");
        }
    }
    assert!(wall(&held(&mut src, &mut t, 5.0, two)) > 120);
}

#[test]
fn the_clock_unknown_or_the_room_asleep_keep_it_dark() {
    let noon = show_hour(12.0, 0);
    for room in [
        LastLightRoom {
            clock_waits: true,
            ..LastLightRoom::default()
        },
        LastLightRoom {
            asleep: true,
            ..LastLightRoom::default()
        },
    ] {
        let mut src = LastLightSource::new();
        let mut t = 0.0;
        src.take_room(&room, "ll");
        assert_eq!(wall(&held(&mut src, &mut t, 30.0, noon)), 0);
        // Let go, it comes up from the dark, not at once.
        src.take_room(&LastLightRoom::default(), "ll");
        assert!(wall(&held(&mut src, &mut t, 2.0, noon)) < 40);
        assert!(wall(&held(&mut src, &mut t, 60.0, noon)) > 120);
    }
}

#[test]
fn it_keeps_going_while_a_show_has_its_place() {
    let mut project = Project::default();
    mark_last_light_source(&mut project, "ll");
    let mut src = SoftSolidSource::new("ll".into(), [1.0; 4]);
    src.configure_project(&project);
    assert!(src.is_live() && !src.rests(), "no picture kept from before");
}

#[test]
fn the_hour_reaches_last_light_through_the_solid_source_that_hosts_it() {
    let mut project = Project::default();
    mark_last_light_source(&mut project, "ll");
    let mut src = SoftSolidSource::new("ll".into(), [1.0; 4]);
    src.configure_project(&project);
    let mut t = 0.0;
    let night = held(&mut src, &mut t, 5.0, show_hour(18.5, 5));
    assert_eq!(wall(&night), 0, "23:30 local: night");
    let day = held(&mut src, &mut t, 70.0, show_hour(9.0, 5));
    assert!(wall(&day) > 120, "14:00 local: day");
}

#[test]
fn the_source_draws_exactly_what_the_one_rule_says() {
    let config = LastLightConfig {
        bedtime: Bedtime::Clock(ClockTime::new(21, 0)),
        takes_minutes: 60,
        wake_me: Some(ClockTime::new(6, 30)),
        early_empty_minutes: 60,
        ..LastLightConfig::default()
    };
    let mut project = Project::default();
    config.save_to_project_extra(&mut project);
    let mut src = LastLightSource::new();
    src.configure_project(&project);
    // 45 minutes empty is under this room's 60: the sunset does not start early.
    src.set_presence_empty_minutes(45);
    // Sunset at 20:00 and 20:36, the wake ramp at 06:00, daylight at 10:00, local.
    let mut t = 0.0;
    for (utc, offset) in [(19.0, 1), (20.6, 0), (3.0, 3), (12.0, -2)] {
        let hour = show_hour(utc, offset);
        let frame = held(&mut src, &mut t, 70.0, hour);
        let moment = config.evaluate_at(hour.hour(), Some(hour.sun), 45.0);
        let rule = LastLightScan::plain().render_rgba(&moment, frame.width, frame.height);
        let most = frame.rgba.iter().zip(&rule).map(|(a, b)| a.abs_diff(*b));
        assert!(most.max().unwrap() <= 2, "at {} local", hour.hour());
    }
}

#[test]
fn the_settings_written_by_the_design_panel_are_the_ones_last_light_reads() {
    let mut project = Project::default();
    let params = LastLightParams {
        real_sunset: true,
        takes_minutes: 45,
        wake_me: Some((7, 15)),
        night_glow_pct: 8.0,
        ..LastLightParams::default()
    };
    params.write_to_project(&mut project);
    let read = LastLightConfig::from_project_extra(&project);
    assert_eq!(read.bedtime, Bedtime::RealSunset);
    assert_eq!(read.takes_minutes, 45);
    assert_eq!(read.wake_me, Some(ClockTime::new(7, 15)));
    assert_eq!(read.night_glow_pct, 8.0);

    let clock = LastLightParams {
        bedtime_hour: 22,
        bedtime_minute: 40,
        wake_me: None,
        ..LastLightParams::default()
    };
    clock.write_to_project(&mut project);
    let read = LastLightConfig::from_project_extra(&project);
    assert_eq!(read.bedtime, Bedtime::Clock(ClockTime::new(22, 40)));
    assert_eq!(read.wake_me, None);
}

#[test]
fn a_room_told_before_the_solid_became_last_light_still_reaches_it() {
    // 22:00 is daylight for a 23:00 bedtime; an hour empty brought all of the sunset forward.
    let mut src = SoftSolidSource::new("ll".into(), [1.0; 4]);
    let room = Arc::new(LastLightRoom {
        empty_minutes: 60,
        ..LastLightRoom::default()
    });
    src.set_last_light_room(&room);
    let mut project = Project::default();
    mark_last_light_source(&mut project, "ll");
    src.configure_project(&project);
    let mut t = 0.0;
    let ten = show_hour(22.0, 0);
    assert_eq!(wall(&held(&mut src, &mut t, 70.0, ten)), 0, "dark early");

    // Somebody comes back: a minute to all the light, not a frame.
    src.set_last_light_room(&Arc::new(LastLightRoom::default()));
    assert!(wall(&held(&mut src, &mut t, 1.0, ten)) < 40, "not at once");
    assert!(wall(&held(&mut src, &mut t, 60.0, ten)) > 120, "daylight");
}

#[test]
fn new_settings_reach_the_light_on_the_content_thread() {
    // The stamp that decides whether the thread is told of a changed show.
    let mut project = Project::default();
    project.sources.push(lumap_core::project::Source {
        id: "ll".into(),
        kind: lumap_core::project::SourceKind::Solid { color: [1.0; 4] },
    });
    mark_last_light_source(&mut project, "ll");
    let before = crate::content_thread::SyncStamp::of(&project);
    LastLightParams {
        bedtime_hour: 21,
        ..LastLightParams::default()
    }
    .write_to_project(&mut project);
    assert!(before != crate::content_thread::SyncStamp::of(&project));
}

#[test]
fn the_design_panel_reads_last_light_settings_exactly_as_the_light_does() {
    let mut project = Project::default();
    let config = LastLightConfig {
        bedtime: Bedtime::Clock(ClockTime::new(21, 50)),
        takes_minutes: 60,
        wake_me: Some(ClockTime::new(6, 30)),
        night_glow_pct: 12.0,
        night_glow_pos: [0.2, 0.7],
        ..LastLightConfig::default()
    };
    config.save_to_project_extra(&mut project);
    let panel = LastLightParams::from_project(&project);
    let light = LastLightConfig::from_project_extra(&project);
    assert_eq!(panel, LastLightParams::from_config(&light, None));
    assert_eq!((panel.bedtime_hour, panel.bedtime_minute), (21, 50));
    assert!(!panel.real_sunset);
    assert_eq!(panel.takes_minutes, 60);
    assert_eq!(panel.wake_me, Some((6, 30)));
    assert_eq!(panel.night_glow_pct, 12.0);
    assert_eq!(
        panel.night_glow_pos,
        [0.2, 0.7],
        "the glow sits where the light puts it"
    );

    // A table the light cannot read plays the defaults; the panel shows those, not its own guess.
    let bad = serde_json::json!({ "takes_minutes": "long", "night_glow_pct": 9.0 });
    project.extra.insert(
        LAST_LIGHT_EXTRA_KEY.into(),
        serde_json::from_value(bad).unwrap(),
    );
    assert_eq!(
        LastLightParams::from_project(&project),
        LastLightParams::default()
    );

    // What the panel writes, it reads back unchanged.
    let edited = LastLightParams {
        real_sunset: true,
        takes_minutes: 20,
        wake_me: None,
        night_glow_pct: 3.0,
        ..LastLightParams::default()
    };
    let mut fresh = Project::default();
    edited.write_to_project(&mut fresh);
    assert_eq!(LastLightParams::from_project(&fresh), edited);
}
