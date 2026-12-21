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

#[test]
fn last_light_source_shrinks_monotonically_to_night_glow() {
    let mut src = LastLightSource::new();
    src.set_scan(
        vec![
            LastLightLedge {
                a: [0.2, 0.70],
                b: [0.8, 0.70],
            },
            LastLightLedge {
                a: [0.2, 0.22],
                b: [0.8, 0.22],
            },
        ],
        None,
    );
    src.set_hour_override(Some(22.90));
    let late = src.frame(0.0).unwrap();
    let upper = middle(&late, 0.22);
    let lower = middle(&late, 0.70);
    assert!(upper[0] > 180, "upper ledge bright: {upper:?}");
    assert_eq!(lower, [0, 0, 0, 255], "lower ledge already dark");

    src.set_hour_override(Some(23.50));
    let night = src.frame(2.0).unwrap();
    assert_eq!(middle(&night, 0.22), [0, 0, 0, 255]);
    let glow = middle(&night, 0.90);
    assert!(glow[0] > 0 && glow[2] == 0);
}

#[test]
fn last_light_goes_by_the_local_hour_of_the_show_not_utc() {
    // 18:30 UTC is 23:30 five hours east: after the 23:00 bedtime there, daylight in London.
    let mut src = LastLightSource::new();
    src.set_hour(Some(show_hour(18.5, 5)));
    let east = src.frame(0.0).unwrap();
    assert_eq!(middle(&east, 0.3), [0, 0, 0, 255], "night, five hours east");

    src.set_hour(Some(show_hour(18.5, 0)));
    let london = src.frame(5.0).unwrap();
    assert!(middle(&london, 0.3)[0] > 180, "still day in London");

    // 23:30 UTC is 18:30 five hours west: day there, though UTC is past bedtime.
    src.set_hour(Some(show_hour(23.5, -5)));
    let west = src.frame(10.0).unwrap();
    assert!(middle(&west, 0.3)[0] > 180, "day, five hours west");
}

#[test]
fn the_hour_reaches_last_light_through_the_solid_source_that_hosts_it() {
    let mut project = Project::default();
    mark_last_light_source(&mut project, "ll");
    let mut src = SoftSolidSource::new("ll".into(), [1.0; 4]);
    src.configure_project(&project);
    src.set_hour(Some(show_hour(18.5, 5)));
    let night = src.frame(0.0).unwrap();
    assert_eq!(middle(&night, 0.3), [0, 0, 0, 255], "23:30 local: night");
    src.set_hour(Some(show_hour(9.0, 5)));
    let day = src.frame(5.0).unwrap();
    assert!(middle(&day, 0.3)[0] > 180, "14:00 local: day");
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
    for (t, utc, offset) in [
        (0.0, 19.0, 1),
        (5.0, 20.6, 0),
        (10.0, 3.0, 3),
        (15.0, 12.0, -2),
    ] {
        let hour = show_hour(utc, offset);
        src.set_hour(Some(hour));
        let frame = src.frame(t).unwrap();
        let moment = config.evaluate_at(hour.hour(), Some(hour.sun), 45);
        let rule = LastLightScan::plain().render_rgba(&moment, frame.width, frame.height);
        assert_eq!(frame.rgba, rule, "at {} local", hour.hour());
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
    // 22:00 is daylight for a 23:00 bedtime; an hour empty brings the sunset half way up.
    let mut src = SoftSolidSource::new("ll".into(), [1.0; 4]);
    let room = Arc::new(LastLightRoom {
        empty_minutes: 60,
        scans: HashMap::new(),
    });
    src.set_last_light_room(&room);
    let mut project = Project::default();
    mark_last_light_source(&mut project, "ll");
    src.configure_project(&project);
    src.set_hour(Some(show_hour(22.0, 0)));
    let early = src.frame(0.0).unwrap();
    let floor = early.pixel(0, i64::from(early.height) - 1);
    assert_eq!(floor, [0, 0, 0, 255], "the floor went dark early");

    src.set_last_light_room(&Arc::new(LastLightRoom::default()));
    let day = src.frame(0.0).unwrap();
    assert!(day.pixel(0, i64::from(day.height) - 1)[0] > 150, "daylight");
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
