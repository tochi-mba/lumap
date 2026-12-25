//! When Last Light goes down, how long the night lasts and when it comes up again: the one rule
//! the light on the wall and the words on its card both follow.

use super::{Bedtime, ClockTime, LastLightConfig, NightOver};
use crate::project::Hours;
use crate::sun::{format_hour, SunTimes};

/// The earliest hour the light comes up by itself, with no `Wake me` time.
const MORNING_HOUR: f64 = 8.0;
/// The shortest night that ends by itself, in hours: a bedtime late in the night, or by day,
/// has its morning later than the others.
const SHORTEST_NIGHT: f64 = 7.0;
/// How long before its own time an empty room may bring the sunset forward, in hours.
const EARLIEST_BY_EMPTY: f64 = 3.0;
/// When the sun counts as setting where it does not set today.
const NO_SUNSET_HOUR: f64 = 18.0;

/// One night of a Last Light, in local hours of the day (`0.0..24.0`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NightPlan {
    /// When it starts to go down.
    pub starts: f64,
    /// When it is dark.
    pub dark: f64,
    /// When it starts to come up.
    pub morning: f64,
    /// When it is all the way up.
    pub full: f64,
    /// True when a `Wake me` time set the morning.
    pub wakes: bool,
    /// From the start to the dark, in hours.
    down: f64,
    /// From the start to the first light of the morning, in hours.
    until_morning: f64,
    /// From the first light of the morning to all of it, in hours.
    up: f64,
}

impl NightPlan {
    /// How dark it is `since` hours after this night's start: 0 by day, 1 at night.
    fn dark_after(&self, since: f64) -> f64 {
        if since < self.down {
            since / self.down
        } else if since < self.until_morning {
            1.0
        } else {
            1.0 - (since - self.until_morning) / self.up
        }
        .clamp(0.0, 1.0)
    }

    /// Six moments that show the whole night, with their hours.
    #[must_use]
    pub fn moments(&self) -> [(&'static str, f64); 6] {
        let at = |since: f64| (self.starts + since).rem_euclid(24.0);
        let night = (self.until_morning - self.down) * 0.5;
        [
            ("Evening", at(-0.1)),
            ("Half way", at(self.down * 0.5)),
            ("Last light", at(self.down * 0.85)),
            ("Night", at(self.down + night)),
            ("First light", at(self.until_morning + self.up * 0.3)),
            ("Day", at(self.until_morning + self.up + 0.1)),
        ]
    }

    /// Tonight in plain words, with its times.
    #[must_use]
    pub fn says(&self) -> String {
        let [starts, dark, morning, full] =
            [self.starts, self.dark, self.morning, self.full].map(format_hour);
        let night = format!("Goes down from {starts} to {dark}, stays dark, ");
        if self.wakes {
            format!("{night}comes up from {morning} and is all the way up at {full} to wake you.")
        } else {
            format!("{night}comes up slowly after {morning} and is all the way up at {full}.")
        }
    }
}

/// Where in its day a Last Light is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LastLightPhase {
    /// The soft wash of the day (cooler at noon, warmer late in the afternoon).
    Daylight,
    /// The sunset (`progress` `0.0 -> 1.0`).
    EveningSunset {
        /// How far down it is (`0.0` = start, `1.0` = dark).
        progress: f32,
    },
    /// Black but for the small amber night glow.
    NightGlow,
    /// The morning, the sunset backwards (`progress` `1.0 -> 0.0`).
    MorningWake {
        /// How dark it still is (`1.0` = dark, `0.0` = all the way up).
        progress: f32,
    },
}

/// What a Last Light shows at a moment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LastLightMoment {
    /// Where in its day it is.
    pub phase: LastLightPhase,
    /// How dark it is: 0 by day, 1 when only the night glow is left.
    pub progress: f32,
    /// The colour of the day's wash, in linear light (`0.0..=1.0`).
    pub day_rgb: [f32; 3],
    /// How bright the night glow is at night (`0.0..=0.15` of the picture's range).
    pub night_glow_level: f32,
    /// Where the night glow is, `[x, y]` in `[0, 1]^2`.
    pub night_glow_pos: [f32; 2],
    /// What the room's night does to the picture after it is drawn.
    pub over: NightOver,
}

impl LastLightConfig {
    /// The bedtime in local hours (`0.0..24.0`): when it is dark. With [`Bedtime::RealSunset`]
    /// the sunset is when it starts, so it is dark once it has gone down.
    #[must_use]
    pub fn resolve_bedtime_hour(&self, sun: Option<SunTimes>) -> f64 {
        match self.bedtime {
            Bedtime::Clock(t) => t.decimal_hour(),
            Bedtime::RealSunset => {
                let sunset = sun.map_or(NO_SUNSET_HOUR, |s| s.sunset);
                (sunset + f64::from(self.sanitised().takes_minutes) / 60.0).rem_euclid(24.0)
            }
        }
    }

    /// Tonight's times, for today's `sun` (`None` where it does not rise or set).
    #[must_use]
    pub fn night_plan(&self, sun: Option<SunTimes>) -> NightPlan {
        let cfg = self.sanitised();
        let down = f64::from(cfg.takes_minutes) / 60.0;
        let dark = cfg.resolve_bedtime_hour(sun);
        let starts = (dark - down).rem_euclid(24.0);
        // The night's length, from the dark to the first light, and how long the light takes.
        let (night, up) = match cfg.wake_me.map(ClockTime::decimal_hour) {
            Some(wake) => {
                let to_wake = (wake - dark).rem_euclid(24.0);
                let up = down.min(to_wake).max(1.0 / 60.0);
                ((to_wake - up).max(0.0), up)
            }
            None => (cfg.night_without_wake(dark, sun), down),
        };
        let until_morning = down + night;
        let at = |since: f64| (starts + since).rem_euclid(24.0);
        NightPlan {
            starts,
            dark,
            morning: at(until_morning),
            full: at(until_morning + up),
            wakes: cfg.wake_me.is_some(),
            down,
            until_morning,
            up,
        }
    }

    /// How many hours after `dark` the light comes up by itself: at sunrise or 08:00, whichever
    /// is later, and never before [`SHORTEST_NIGHT`]. A bedtime set on the clock between 08:00
    /// and 16:00 is somebody who sleeps by day: not dark until the next morning.
    fn night_without_wake(&self, dark: f64, sun: Option<SunTimes>) -> f64 {
        let by_day = matches!(self.bedtime, Bedtime::Clock(_)) && (8.0..16.0).contains(&dark);
        if by_day {
            return SHORTEST_NIGHT;
        }
        // A sunrise after noon is one of a place whose clock is far from its sun.
        let sunrise = sun.map_or(MORNING_HOUR, |s| s.sunrise.rem_euclid(24.0));
        let morning = if sunrise < 12.0 {
            sunrise.max(MORNING_HOUR)
        } else {
            MORNING_HOUR
        };
        (morning - dark).rem_euclid(24.0).max(SHORTEST_NIGHT)
    }

    /// The hours it is not simply day: from the start of the sunset until it is all the way up.
    #[must_use]
    pub fn active_hours(&self, sun: Option<SunTimes>) -> Hours {
        let plan = self.night_plan(sun);
        Hours {
            from: plan.starts,
            until: plan.full,
        }
    }

    /// What it shows at local `hour` (`0.0..24.0`), with today's sun and the minutes the room
    /// has been seen empty. Once they reach [`LastLightConfig::early_empty_minutes`], in the
    /// hours before its time, the sunset starts, at its own pace.
    #[must_use]
    pub fn evaluate_at(
        &self,
        hour: f64,
        sun: Option<SunTimes>,
        empty_minutes: f64,
    ) -> LastLightMoment {
        let cfg = self.sanitised();
        let h = if hour.is_finite() {
            hour.rem_euclid(24.0)
        } else {
            12.0
        };
        let plan = cfg.night_plan(sun);
        let since = (h - plan.starts).rem_euclid(24.0);
        // A morning may still be coming up when the next evening starts (a far north winter).
        let (tonight, last_night) = (plan.dark_after(since), plan.dark_after(since + 24.0));
        let mut dark = tonight.max(last_night);
        let mut evening = since < plan.until_morning;
        let from_earliest = (h - plan.starts + EARLIEST_BY_EMPTY).rem_euclid(24.0);
        if from_earliest < EARLIEST_BY_EMPTY + plan.down {
            let empty = (empty_minutes - f64::from(cfg.early_empty_minutes)) / 60.0;
            let early = (empty.min(from_earliest) / plan.down).clamp(0.0, 1.0);
            if early > dark {
                (dark, evening) = (early, true);
            }
        }
        let progress = dark as f32;
        let phase = if progress <= 0.0 {
            LastLightPhase::Daylight
        } else if progress >= 1.0 {
            LastLightPhase::NightGlow
        } else if evening {
            LastLightPhase::EveningSunset { progress }
        } else {
            LastLightPhase::MorningWake { progress }
        };
        LastLightMoment {
            phase,
            progress,
            day_rgb: day_rgb(h, sun),
            night_glow_level: cfg.night_glow_pct / 100.0,
            night_glow_pos: cfg.night_glow_pos,
            over: NightOver::default(),
        }
    }
}

/// The colour of the day's wash in linear light: about 5000 K at noon, 2700 K towards evening.
fn day_rgb(hour: f64, sun: Option<SunTimes>) -> [f32; 3] {
    const NOON: [f32; 3] = [1.0, 0.78, 0.60];
    const LATE: [f32; 3] = [1.0, 0.417, 0.100];
    let noon = sun.map_or(12.5, |s| s.sunrise + s.daylight_hours() * 0.5);
    let away = (hour - noon).rem_euclid(24.0);
    let late = (away.min(24.0 - away) / 7.0).clamp(0.0, 1.0) as f32;
    let late = super::smoothstep(late);
    [0, 1, 2].map(|k| NOON[k] + (LATE[k] - NOON[k]) * late)
}
