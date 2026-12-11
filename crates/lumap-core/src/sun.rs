//! Local solar times computed without internet via the NOAA solar position equations.
//!
//! When [`SunSchedule::Solar`] is chosen on a show's [`crate::project::Ambient`], the eight fixed
//! day parts (`dawn` through `night`) follow today's actual sunrise and sunset at the room's
//! latitude/longitude (or a timezone-based estimate), so dusk and golden hour shift with the
//! seasons instead of assuming sunset is always 18:00.

use crate::project::{day_part_at, DayPart, Hours, DAY_PARTS};
use serde::{Deserialize, Serialize};

/// Astronomical solar twilight zenith (degrees): centre of sun 0.833° below horizon.
const ZENITH_RAD: f64 = 90.833 * std::f64::consts::PI / 180.0;

/// Whether ambient day parts keep fixed clock hours or follow the real local sun.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SunSchedule {
    /// Traditional fixed clock brackets (`Dawn 5-7`, `Golden 16-18`, `Dusk 18-20`, ...).
    #[default]
    Fixed,
    /// Anchor `Dawn`, `Golden hour`, `Dusk`, and `Night` to today's calculated sunrise & sunset.
    Solar,
}

impl SunSchedule {
    /// Human-readable label shown in the Ambient card.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Fixed => "Fixed hours",
            Self::Solar => "Follow real sun",
        }
    }
}

/// Geographic coordinates used for local sunrise and sunset calculations.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct SunLocation {
    /// Degrees north (`-90.0..=90.0`).
    pub latitude: f64,
    /// Degrees east (`-180.0..=180.0`).
    pub longitude: f64,
}

impl Default for SunLocation {
    fn default() -> Self {
        Self {
            latitude: 51.5,
            longitude: 0.0,
        }
    }
}

impl SunLocation {
    /// Rough timezone-derived guess (`longitude = offset_hours * 15`, mid-latitude `45° N`) so a
    /// user who has not entered coordinates yet gets sensible seasonal solar times immediately.
    #[must_use]
    pub fn from_utc_offset(utc_offset_seconds: i32) -> Self {
        let hours = f64::from(utc_offset_seconds) / 3600.0;
        Self {
            latitude: 45.0,
            longitude: (hours * 15.0).clamp(-180.0, 180.0),
        }
    }
}

/// Local sunrise and sunset hours in `0.0..24.0`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct SunTimes {
    /// Sunrise hour in local decimal hours (e.g. `7.92` = 07:55).
    pub sunrise: f64,
    /// Sunset hour in local decimal hours (e.g. `15.88` = 15:53).
    pub sunset: f64,
}

impl SunTimes {
    /// Length of daylight in hours.
    #[must_use]
    pub fn daylight_hours(self) -> f64 {
        (self.sunset - self.sunrise).rem_euclid(24.0)
    }
}

/// Converts Unix epoch seconds and UTC offset into local `(year, month, day)`.
#[must_use]
pub fn civil_from_unix_secs(unix_secs: i64, utc_offset_secs: i32) -> (i32, u32, u32) {
    let local_secs = unix_secs.saturating_add(i64::from(utc_offset_secs));
    let days = local_secs.div_euclid(86_400) + 719_468;
    let era = days.div_euclid(146_097);
    let doe = days - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let y = yoe + era * 400;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = doy - (153 * mp + 2) / 5 + 1;
    let m = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = y + i64::from(m <= 2);
    (year as i32, m as u32, d as u32)
}

/// 1-based ordinal day of the year (`1..=366`).
#[must_use]
pub fn day_of_year(year: i32, month: u32, day: u32) -> u32 {
    let leap = (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0);
    let n1 = (275 * month) / 9;
    let n2 = (month + 9) / 12;
    let n3 = 1 + u32::from(!leap);
    (n1 - (n2 * n3) + day).saturating_sub(30).max(1)
}

/// Computes local sunrise and sunset hours for `(latitude, longitude)` on `(year, month, day)`
/// using the NOAA solar position equations. Returns `None` during polar day or polar night, or
/// when inputs are out of range / non-finite.
#[must_use]
pub fn sun_times(
    latitude_deg: f64,
    longitude_deg: f64,
    year: i32,
    month: u32,
    day: u32,
    utc_offset_hours: f64,
) -> Option<SunTimes> {
    if !(latitude_deg.is_finite()
        && longitude_deg.is_finite()
        && utc_offset_hours.is_finite()
        && (-90.0..=90.0).contains(&latitude_deg)
        && (-180.0..=180.0).contains(&longitude_deg))
    {
        return None;
    }
    let doy = f64::from(day_of_year(year, month.clamp(1, 12), day.clamp(1, 31)));
    let days_in_year = if (year % 4 == 0 && year % 100 != 0) || (year % 400 == 0) {
        366.0
    } else {
        365.0
    };
    let gamma = (2.0 * std::f64::consts::PI / days_in_year) * (doy - 1.0);

    let eqtime = 229.18
        * (0.000_075 + 0.001_868 * gamma.cos()
            - 0.032_077 * gamma.sin()
            - 0.014_615 * (2.0 * gamma).cos()
            - 0.040_849 * (2.0 * gamma).sin());
    let decl = 0.006_918 - 0.399_912 * gamma.cos() + 0.070_257 * gamma.sin()
        - 0.006_758 * (2.0 * gamma).cos()
        + 0.000_907 * (2.0 * gamma).sin()
        - 0.002_697 * (3.0 * gamma).cos()
        + 0.001_480 * (3.0 * gamma).sin();

    let lat_rad = latitude_deg.to_radians();
    let cos_ha = (ZENITH_RAD.cos() / (lat_rad.cos() * decl.cos())) - lat_rad.tan() * decl.tan();
    if !cos_ha.is_finite() || cos_ha.abs() > 1.0 {
        return None;
    }
    let ha_deg = cos_ha.acos().to_degrees();
    let sunrise_utc_min = 720.0 - 4.0 * (longitude_deg + ha_deg) - eqtime;
    let sunset_utc_min = 720.0 - 4.0 * (longitude_deg - ha_deg) - eqtime;

    Some(SunTimes {
        sunrise: (sunrise_utc_min / 60.0 + utc_offset_hours).rem_euclid(24.0),
        sunset: (sunset_utc_min / 60.0 + utc_offset_hours).rem_euclid(24.0),
    })
}

/// Computes local [`SunTimes`] for today at `location` given `unix_secs` and `utc_offset_secs`.
#[must_use]
pub fn sun_times_unix(
    location: SunLocation,
    unix_secs: i64,
    utc_offset_secs: i32,
) -> Option<SunTimes> {
    let (y, m, d) = civil_from_unix_secs(unix_secs, utc_offset_secs);
    sun_times(
        location.latitude,
        location.longitude,
        y,
        m,
        d,
        f64::from(utc_offset_secs) / 3600.0,
    )
}

/// Derives all 8 contiguous ambient [`DayPart`] brackets anchored around `sun.sunrise` and
/// `sun.sunset`, stretching `morning`, `midday`, and `afternoon` across the day's daylight span.
#[must_use]
pub fn day_parts_for_sun(sun: SunTimes) -> [DayPart; 8] {
    let sr = sun.sunrise.rem_euclid(24.0);
    let mut ss = sun.sunset.rem_euclid(24.0);
    if ss <= sr {
        ss += 24.0;
    }
    let day_len = (ss - sr).clamp(2.0, 20.0);

    let dawn_len = (day_len * 0.12).clamp(0.75, 1.5);
    let gold_len = (day_len * 0.16).clamp(0.75, 1.75);
    let dusk_len = 1.25;

    let dawn_from = (sr - dawn_len * 0.65).rem_euclid(24.0);
    let morning_from = sr + dawn_len * 0.35;
    let golden_from = (ss - gold_len).max(morning_from + 0.75);
    let span = (golden_from - morning_from).max(0.75);
    let third = span / 3.0;

    let midday_from = morning_from + third;
    let afternoon_from = morning_from + 2.0 * third;
    let dusk_from = ss.rem_euclid(24.0);
    let evening_from = (ss + dusk_len).rem_euclid(24.0);
    let evening_len = ((dawn_from - evening_from).rem_euclid(24.0) * 0.45).clamp(1.5, 3.5);
    let night_from = (evening_from + evening_len).rem_euclid(24.0);

    let w = |h: f64| h.rem_euclid(24.0);
    let mk = |i: usize, from: f64, until: f64| DayPart {
        name: DAY_PARTS[i].name,
        label: DAY_PARTS[i].label,
        hours: Hours {
            from: w(from),
            until: w(until),
        },
    };

    [
        mk(0, dawn_from, morning_from),     // dawn
        mk(1, morning_from, midday_from),   // morning
        mk(2, midday_from, afternoon_from), // midday
        mk(3, afternoon_from, golden_from), // afternoon
        mk(4, golden_from, dusk_from),      // golden
        mk(5, dusk_from, evening_from),     // dusk
        mk(6, evening_from, night_from),    // evening
        mk(7, night_from, dawn_from),       // night
    ]
}

/// Formats a decimal hour (`0.0..24.0`) as `HH:MM`.
#[must_use]
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub fn format_hour(hour: f64) -> String {
    let mins = if hour.is_finite() {
        (hour.rem_euclid(24.0) * 60.0).round() as u32 % 1440
    } else {
        0
    };
    format!("{:02}:{:02}", mins / 60, mins % 60)
}

/// Resolves the [`Hours`] for a [`DayPart`] slice given a piece's fixed `Hours`.
#[must_use]
pub fn resolve_hours(fixed: Hours, parts: Option<&[DayPart; 8]>) -> Hours {
    match (fixed.part(), parts) {
        (Some(p), Some(solar)) => DAY_PARTS
            .iter()
            .position(|d| d.name == p.name)
            .map_or(fixed, |idx| solar[idx].hours),
        _ => fixed,
    }
}

/// Checks whether a [`DayPart`] name helper exists cleanly.
#[must_use]
pub fn part_hours(parts: &[DayPart; 8], name: &str) -> Option<Hours> {
    day_part_at(parts, name).map(|p| p.hours)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn london_winter_and_summer_solstice_sunrise_and_sunset() {
        // Dec 21 in London (51.5074 N, -0.1278 E, UTC+0): sunrise ~08:05, sunset ~15:53.
        let win = sun_times(51.5074, -0.1278, 2026, 12, 21, 0.0).unwrap();
        assert!(
            (win.sunrise - 8.08).abs() < 0.15,
            "London winter sunrise was {}",
            format_hour(win.sunrise)
        );
        assert!(
            (win.sunset - 15.88).abs() < 0.15,
            "London winter sunset was {}",
            format_hour(win.sunset)
        );
        // At 16:30 in Dec London, solar schedule must already be in dusk/evening, NOT golden hour!
        let win_parts = day_parts_for_sun(win);
        assert!(part_hours(&win_parts, "dusk").unwrap().holds(16.5));
        assert!(!part_hours(&win_parts, "golden").unwrap().holds(16.5));

        // Jun 21 in London (BST UTC+1): sunrise ~04:43, sunset ~21:21.
        let sum = sun_times(51.5074, -0.1278, 2026, 6, 21, 1.0).unwrap();
        assert!(
            (sum.sunrise - 4.72).abs() < 0.15,
            "London summer sunrise was {}",
            format_hour(sum.sunrise)
        );
        assert!(
            (sum.sunset - 21.35).abs() < 0.15,
            "London summer sunset was {}",
            format_hour(sum.sunset)
        );
        assert!(sum.daylight_hours() > 16.0 && win.daylight_hours() < 8.0);
    }

    #[test]
    fn austin_winter_and_summer_solstice_at_lower_latitude() {
        // Dec 21 in Austin TX (30.2672 N, -97.7431 E, CST UTC-6): ~07:20 / ~17:34
        let win = sun_times(30.2672, -97.7431, 2026, 12, 21, -6.0).unwrap();
        assert!(
            (win.sunrise - 7.34).abs() < 0.2,
            "Austin winter sunrise was {}",
            format_hour(win.sunrise)
        );
        assert!(
            (win.sunset - 17.56).abs() < 0.2,
            "Austin winter sunset was {}",
            format_hour(win.sunset)
        );

        // Jun 21 in Austin TX (CDT UTC-5): ~06:29 / ~20:36
        let sum = sun_times(30.2672, -97.7431, 2026, 6, 21, -5.0).unwrap();
        assert!(
            (sum.sunrise - 6.49).abs() < 0.2,
            "Austin summer sunrise was {}",
            format_hour(sum.sunrise)
        );
        assert!(
            (sum.sunset - 20.60).abs() < 0.2,
            "Austin summer sunset was {}",
            format_hour(sum.sunset)
        );
    }

    #[test]
    fn solar_day_parts_tile_every_hour_without_gaps_or_overlap() {
        let win = sun_times(51.5074, -0.1278, 2026, 12, 21, 0.0).unwrap();
        let parts = day_parts_for_sun(win);
        for step in 0..96 {
            let h = f64::from(step) * 0.25 + 0.01;
            let matches: Vec<&str> = parts
                .iter()
                .filter(|p| p.hours.holds(h))
                .map(|p| p.name)
                .collect();
            assert_eq!(matches.len(), 1, "at hour {h}: {matches:?}");
        }
    }

    #[test]
    fn polar_latitude_returns_none_and_unix_civil_date_works() {
        // Tromso (69.65 N) in mid-December polar night has no sunrise.
        assert!(sun_times(69.65, 18.96, 2026, 12, 21, 1.0).is_none());
        // 2026-12-10T11:30:00Z
        let (y, m, d) = civil_from_unix_secs(1_796_902_200, 0);
        assert_eq!((y, m, d), (2026, 12, 10));
    }
}
