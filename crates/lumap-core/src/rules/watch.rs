//! The edge detectors that turn what the room reads every frame (the clock, the sun, the
//! battery, the Wi-Fi, the camera, the music) into the [`RuleEvent`]s rules wait for. Each one
//! is pure and fed by hand, so every trigger can be tested without a real clock or device; the
//! first reading of each only sets where it starts, so nothing fires because the app opened.

use super::RuleEvent;
use crate::room_clock::Passed;

/// Weekday names, Monday first, as `RuleTrigger::Schedule` spells them.
pub const WEEKDAYS: [&str; 7] = [
    "Monday",
    "Tuesday",
    "Wednesday",
    "Thursday",
    "Friday",
    "Saturday",
    "Sunday",
];

/// The weekday of a local day counted from 1970-01-01 (a Thursday).
#[must_use]
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub fn weekday_name(local_day: i64) -> &'static str {
    WEEKDAYS[(local_day + 3).rem_euclid(7) as usize]
}

/// True when `hour` lies between `sunrise` (inclusive) and `sunset` (exclusive), all in local
/// decimal hours; a sunset past midnight wraps.
#[must_use]
pub fn sun_up(hour: f64, sunrise: f64, sunset: f64) -> bool {
    let (h, r, s) = (
        hour.rem_euclid(24.0),
        sunrise.rem_euclid(24.0),
        sunset.rem_euclid(24.0),
    );
    if r <= s {
        h >= r && h < s
    } else {
        h >= r || h < s
    }
}

/// Says `"sunrise"` or `"sunset"` when the sun's state changes.
#[derive(Debug, Clone, Default)]
pub struct SunWatch {
    up: Option<bool>,
}

impl SunWatch {
    /// Takes the sun's state now; the event when it just rose or set.
    pub fn tick(&mut self, up: bool) -> Option<RuleEvent> {
        let before = self.up.replace(up)?;
        (before != up).then(|| RuleEvent::SunEvent {
            event: if up { "sunrise" } else { "sunset" }.to_string(),
        })
    }
}

/// The event of a local minute that has passed ([`crate::room_clock::RoomClock`] gives each one
/// once), with its weekday.
#[must_use]
#[allow(clippy::cast_possible_truncation)]
pub fn clock_tick(at: Passed) -> RuleEvent {
    let minute = at.minute % 1440;
    RuleEvent::ClockTick {
        weekday: weekday_name(at.day).to_string(),
        hour: (minute / 60) as u8,
        minute: (minute % 60) as u8,
    }
}

/// Says a battery's new charge, with the charge before while it was on its battery.
#[derive(Debug, Clone, Default)]
pub struct BatteryWatch {
    last: Option<(u8, bool)>,
}

impl BatteryWatch {
    /// Takes `(percent, charging)`, or `None` when the battery cannot be read (which changes
    /// nothing: a reading that fails is not a battery that changed).
    pub fn tick(&mut self, power: Option<(u8, bool)>) -> Option<RuleEvent> {
        let (percent, charging) = power?;
        let percent = percent.min(100);
        let before = self.last.replace((percent, charging));
        if before == Some((percent, charging)) {
            return None;
        }
        Some(RuleEvent::BatteryLow {
            percent,
            charging,
            from: before.and_then(|(p, was_charging)| (!was_charging).then_some(p)),
        })
    }
}

/// Says when the Wi-Fi drops.
#[derive(Debug, Clone, Default)]
pub struct WifiWatch {
    connected: Option<bool>,
}

impl WifiWatch {
    /// Takes whether the Wi-Fi is connected (`None` when it cannot be read).
    pub fn tick(&mut self, connected: Option<bool>) -> Option<RuleEvent> {
        let now = connected?;
        let before = self.connected.replace(now)?;
        (before && !now).then_some(RuleEvent::WifiLost)
    }
}

/// Counts the minutes a watched room has been quiet, and says when someone comes back.
#[derive(Debug, Clone, Default)]
pub struct RoomWatch {
    quiet_since: Option<f64>,
    said: u32,
    last: Option<f64>,
}

impl RoomWatch {
    /// Takes the time, whether the camera is watching the room at all, and whether anyone
    /// is moving in it now. A room nobody watches is never said to be empty.
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    pub fn tick(&mut self, now: f64, watching: bool, active: bool) -> Option<RuleEvent> {
        self.last = Some(now).filter(|t| t.is_finite());
        if !watching || !now.is_finite() {
            self.quiet_since = None;
            self.said = 0;
            return None;
        }
        if active {
            let back = self.said > 0;
            self.quiet_since = Some(now);
            self.said = 0;
            return back.then_some(RuleEvent::RoomActive);
        }
        let since = *self.quiet_since.get_or_insert(now);
        let minutes = ((now - since).max(0.0) / 60.0)
            .floor()
            .min(f64::from(u32::MAX)) as u32;
        if minutes <= self.said {
            return None;
        }
        let from = std::mem::replace(&mut self.said, minutes);
        Some(RuleEvent::RoomEmpty { minutes, from })
    }

    /// The camera is busy with something else until `now`: that time counts as nothing, and the
    /// quiet minutes go on from where they were.
    pub fn pause(&mut self, now: f64) {
        let skipped = self.last.map_or(0.0, |t| (now - t).max(0.0));
        self.last = Some(now).filter(|t| t.is_finite());
        self.quiet_since = self.quiet_since.map(|t| t + skipped);
    }

    /// Whole minutes of quiet so far.
    #[must_use]
    pub const fn quiet_minutes(&self) -> u32 {
        self.said
    }
}

/// Says when the music starts, stops or changes song.
#[derive(Debug, Clone, Default)]
pub struct MusicWatch {
    last: Option<(bool, String)>,
}

impl MusicWatch {
    /// Takes whether music plays and the song's name (`""` when none is known).
    pub fn tick(&mut self, playing: bool, song: &str) -> Option<RuleEvent> {
        let now = (playing, song.trim().to_string());
        let before = self.last.replace(now.clone())?;
        (before != now).then_some(RuleEvent::MusicChanged {
            playing: now.0,
            song: now.1,
        })
    }
}

/// If `trigger` is a `Schedule` that fell in the skipped sleep window `(prev_total_min .. now_total_min - still_runs]`
/// (capped at 24h), returns how many minutes late it was at `now_total_min`.
#[must_use]
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub fn missed_schedule_minutes(
    trigger: &super::RuleTrigger,
    prev_total_min: i64,
    now_total_min: i64,
    still_runs_min: u32,
) -> Option<u32> {
    let super::RuleTrigger::Schedule {
        weekday,
        hour,
        minute,
    } = trigger
    else {
        return None;
    };
    let still = i64::from(still_runs_min);
    if now_total_min - prev_total_min <= still || *hour >= 24 || *minute >= 60 {
        return None;
    }
    let skipped_end = now_total_min - still;
    let skipped_start = (prev_total_min + 1).max(now_total_min - 1440);
    if skipped_start >= skipped_end {
        return None;
    }
    let first_day = skipped_start.div_euclid(1440);
    let last_day = (skipped_end - 1).div_euclid(1440);
    let sched_mod = i64::from(*hour) * 60 + i64::from(*minute);
    let mut best_late = None;
    for day in first_day..=last_day {
        let day_name = weekday_name(day);
        let day_ok = weekday.as_deref().is_none_or(|w| {
            let w = w.trim();
            w.is_empty()
                || day_name
                    .to_ascii_lowercase()
                    .starts_with(&w.to_ascii_lowercase())
        });
        if !day_ok {
            continue;
        }
        let sched_total = day * 1440 + sched_mod;
        if sched_total >= skipped_start && sched_total < skipped_end {
            let late = (now_total_min - sched_total) as u32;
            best_late = Some(best_late.map_or(late, |cur: u32| cur.min(late)));
        }
    }
    best_late
}

/// How bright a surface flash is `elapsed` seconds into a flash of `total` seconds, `0..=1`:
/// up in a tenth of a second, a slow pulse while it holds, and down over its last 0.4 s.
#[must_use]
pub fn flash_level(elapsed: f64, total: f64) -> f64 {
    if !elapsed.is_finite() || !total.is_finite() || elapsed < 0.0 || elapsed >= total {
        return 0.0;
    }
    let rise = (elapsed / 0.1).min(1.0);
    let fall = ((total - elapsed) / 0.4).min(1.0);
    let pulse = 0.8 + 0.2 * (elapsed * std::f64::consts::TAU * 2.0).cos();
    (rise.min(fall) * pulse).clamp(0.0, 1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn weekdays_and_the_sun_follow_the_calendar() {
        assert_eq!(weekday_name(0), "Thursday");
        assert_eq!(weekday_name(1), "Friday");
        assert_eq!(weekday_name(-1), "Wednesday");
        // 2026-12-18 is a Friday: 20_805 days after 1970-01-01.
        assert_eq!(weekday_name(20_805), "Friday");
        assert!(sun_up(12.0, 7.0, 18.0));
        assert!(!sun_up(18.0, 7.0, 18.0));
        assert!(!sun_up(6.9, 7.0, 18.0));
        // A midnight sun that sets after midnight.
        assert!(sun_up(0.5, 4.0, 1.0));
        assert!(!sun_up(2.0, 4.0, 1.0));
    }

    #[test]
    fn the_sun_watch_says_sunset_and_sunrise_once() {
        let mut w = SunWatch::default();
        assert_eq!(w.tick(true), None);
        assert_eq!(w.tick(true), None);
        assert_eq!(
            w.tick(false),
            Some(RuleEvent::SunEvent {
                event: "sunset".into()
            })
        );
        assert_eq!(w.tick(false), None);
        assert_eq!(
            w.tick(true),
            Some(RuleEvent::SunEvent {
                event: "sunrise".into()
            })
        );
    }

    #[test]
    fn a_minute_that_passed_is_said_with_its_weekday() {
        assert_eq!(
            clock_tick(Passed {
                day: 20_805,
                minute: 1260,
                late: 0,
            }),
            RuleEvent::ClockTick {
                weekday: "Friday".into(),
                hour: 21,
                minute: 0,
            }
        );
    }

    #[test]
    fn the_battery_watch_carries_the_charge_before() {
        let mut w = BatteryWatch::default();
        assert_eq!(
            w.tick(Some((25, false))),
            Some(RuleEvent::BatteryLow {
                percent: 25,
                charging: false,
                from: None,
            })
        );
        assert_eq!(w.tick(Some((25, false))), None);
        assert_eq!(w.tick(None), None);
        assert_eq!(
            w.tick(Some((19, false))),
            Some(RuleEvent::BatteryLow {
                percent: 19,
                charging: false,
                from: Some(25),
            })
        );
        assert_eq!(
            w.tick(Some((19, true))),
            Some(RuleEvent::BatteryLow {
                percent: 19,
                charging: true,
                from: Some(19),
            })
        );
        assert_eq!(
            w.tick(Some((18, false))),
            Some(RuleEvent::BatteryLow {
                percent: 18,
                charging: false,
                from: None,
            })
        );
    }

    #[test]
    fn the_wifi_watch_says_only_a_drop() {
        let mut w = WifiWatch::default();
        assert_eq!(w.tick(Some(false)), None);
        assert_eq!(w.tick(Some(true)), None);
        assert_eq!(w.tick(None), None);
        assert_eq!(w.tick(Some(false)), Some(RuleEvent::WifiLost));
        assert_eq!(w.tick(Some(false)), None);
    }

    #[test]
    fn the_room_watch_counts_quiet_minutes_and_says_who_comes_back() {
        let mut w = RoomWatch::default();
        assert_eq!(w.tick(0.0, true, true), None);
        assert_eq!(w.tick(30.0, true, false), None);
        assert_eq!(
            w.tick(91.0, true, false),
            Some(RuleEvent::RoomEmpty {
                minutes: 1,
                from: 0
            })
        );
        assert_eq!(w.tick(100.0, true, false), None);
        // A stalled frame skips a minute: the count says where it came from.
        assert_eq!(
            w.tick(215.0, true, false),
            Some(RuleEvent::RoomEmpty {
                minutes: 3,
                from: 1
            })
        );
        assert_eq!(w.quiet_minutes(), 3);
        assert_eq!(w.tick(220.0, true, true), Some(RuleEvent::RoomActive));
        assert_eq!(w.tick(221.0, true, true), None);
        // A camera that stops watching forgets the quiet.
        assert_eq!(w.tick(250.0, true, false), None);
        assert_eq!(w.tick(500.0, false, false), None);
        assert_eq!(w.tick(510.0, true, false), None);
        assert_eq!(w.quiet_minutes(), 0);
    }

    #[test]
    fn a_busy_camera_keeps_the_quiet_minutes() {
        let mut w = RoomWatch::default();
        assert_eq!(w.tick(0.0, true, true), None);
        assert_eq!(w.tick(50.0, true, false), None);
        // Ten seconds of it looking at something else do not count, and lose nothing.
        w.pause(55.0);
        w.pause(60.0);
        assert_eq!(w.tick(65.0, true, false), None, "55 s of quiet so far");
        assert_eq!(
            w.tick(71.0, true, false),
            Some(RuleEvent::RoomEmpty {
                minutes: 1,
                from: 0
            })
        );
    }

    #[test]
    fn the_music_watch_says_start_stop_and_new_songs() {
        let mut w = MusicWatch::default();
        assert_eq!(w.tick(false, ""), None);
        assert_eq!(
            w.tick(true, "Song A"),
            Some(RuleEvent::MusicChanged {
                playing: true,
                song: "Song A".into()
            })
        );
        assert_eq!(w.tick(true, " Song A "), None);
        assert_eq!(
            w.tick(true, "Song B"),
            Some(RuleEvent::MusicChanged {
                playing: true,
                song: "Song B".into()
            })
        );
    }

    #[test]
    fn a_flash_rises_pulses_and_falls() {
        assert!(flash_level(0.0, 2.0).abs() < 1e-9);
        assert!(flash_level(-1.0, 2.0).abs() < 1e-9);
        assert!(flash_level(2.0, 2.0).abs() < 1e-9);
        assert!(flash_level(f64::NAN, 2.0).abs() < 1e-9);
        let held = flash_level(0.5, 2.0);
        assert!((0.6..=1.0).contains(&held), "{held}");
        let late = flash_level(1.9, 2.0);
        assert!(late < 0.3, "{late}");
    }

    #[test]
    fn missed_schedule_detects_older_skipped_minutes_after_sleep() {
        use crate::rules::RuleTrigger;
        let trig = RuleTrigger::Schedule {
            weekday: Some("Friday".into()),
            hour: 20,
            minute: 0,
        };
        let friday = 20_805_i64 * 1440;
        // Slept from 19:00 to 21:05 -> 20:00 was missed by 65 min (> 10 min).
        assert_eq!(
            missed_schedule_minutes(&trig, friday + 19 * 60, friday + 21 * 60 + 5, 10),
            Some(65)
        );
        // Slept from 20:58 to 21:05 -> 21:00 is within 10 min, not skipped.
        let nine = RuleTrigger::Schedule {
            weekday: None,
            hour: 21,
            minute: 0,
        };
        assert_eq!(
            missed_schedule_minutes(&nine, friday + 20 * 60 + 58, friday + 21 * 60 + 5, 10),
            None
        );
    }
}
