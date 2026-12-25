//! The hour of the show, handed to every source the way [`crate::AudioPulse`] hands them the
//! music: seconds since midnight, the date, and today's sunrise and sunset. A look that knows
//! the hour ([`lumap_core::project::GeneratorKind::knows_the_hour`]) draws for it; told nothing
//! (a render, a preview, a golden test) it draws as it always did.
//!
//! It is the show's time, not only the computer's: the editor reads the clock once a frame
//! through its room clock, so a clock held still for tests (`LUMAP_CLOCK_TIME`) holds the hour
//! and its date (the March equinox, [`crate::timepiece::FIXED_DATE_UNIX`]), and an hour held
//! on the wall for a photograph is the hour every look draws for.

use crate::timepiece::DEFAULT_SUN;
use lumap_core::sun::{civil_from_unix_secs, sun_times_unix, SunLocation, SunTimes};

const DAY: f64 = 86_400.0;

/// What time it is in the show, for a look that draws for it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct ShowHour {
    /// Seconds since local midnight, `0..86400`.
    pub seconds: f64,
    /// The local date: year, month (1 to 12) and day (1 to 31).
    pub date: (i32, u32, u32),
    /// Today's sunrise and sunset at the show's place, in local hours; six and six where the
    /// sun does not rise or set today.
    pub sun: SunTimes,
}

impl ShowHour {
    /// The hour drawn when nothing says what time it is (a render, a preview, a golden test):
    /// ten in the morning of the March equinox, the sun up from six to six.
    pub const UNTOLD: Self = Self {
        seconds: 10.0 * 3600.0,
        date: (2026, 3, 20),
        sun: DEFAULT_SUN,
    };

    /// The hour at `utc` seconds since 1970, `offset` seconds east of UTC, at `place`.
    #[must_use]
    pub fn at(utc: f64, offset: i32, place: SunLocation) -> Self {
        let local = utc + f64::from(offset);
        let whole = utc.floor() as i64;
        Self {
            seconds: local.rem_euclid(DAY),
            date: civil_from_unix_secs(whole, offset),
            sun: sun_times_unix(place, whole, offset).unwrap_or(DEFAULT_SUN),
        }
    }

    /// The same day at another time: `seconds` since midnight (an hour held on the wall).
    #[must_use]
    pub fn with_seconds(self, seconds: f64) -> Self {
        Self {
            seconds: if seconds.is_finite() {
                seconds.rem_euclid(DAY)
            } else {
                self.seconds
            },
            ..self
        }
    }

    /// The hour of the day, `0..24`.
    #[must_use]
    pub fn hour(self) -> f64 {
        self.seconds / 3600.0
    }

    /// How far through the day's light it is: 0 at sunrise, 1 at sunset, `None` at night.
    #[must_use]
    pub fn daylight(self) -> Option<f64> {
        let span = self.sun.daylight_hours();
        if span <= 0.0 {
            return None;
        }
        let since = (self.hour() - self.sun.sunrise).rem_euclid(24.0);
        (since <= span).then(|| since / span)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use crate::timepiece::FIXED_DATE_UNIX;

    /// Greenwich, where the sun is up from about six to six at the equinox.
    const GREENWICH: SunLocation = SunLocation {
        latitude: 51.5,
        longitude: 0.0,
    };

    #[test]
    fn the_hour_has_the_seconds_the_date_and_the_sun() {
        let noon = ShowHour::at(FIXED_DATE_UNIX as f64, 0, GREENWICH);
        assert_eq!(noon.seconds, 12.0 * 3600.0);
        assert_eq!(noon.hour(), 12.0);
        assert_eq!(noon.date, (2026, 3, 20));
        assert!((5.5..6.5).contains(&noon.sun.sunrise), "{:?}", noon.sun);
        assert!((17.5..18.5).contains(&noon.sun.sunset), "{:?}", noon.sun);
        // An hour east is an hour later on the same day.
        let east = ShowHour::at(FIXED_DATE_UNIX as f64, 3600, GREENWICH);
        assert_eq!(east.hour(), 13.0);
        assert_eq!(east.date, (2026, 3, 20));
        // Just before midnight UTC, two hours east is the next day.
        let late = ShowHour::at(FIXED_DATE_UNIX as f64 + 11.5 * 3600.0, 7200, GREENWICH);
        assert_eq!(late.date, (2026, 3, 21));
        assert_eq!(late.hour(), 1.5);
    }

    #[test]
    fn where_the_sun_does_not_set_it_rises_at_six_and_sets_at_six() {
        let pole = SunLocation {
            latitude: 89.0,
            longitude: 0.0,
        };
        // Midsummer at the pole.
        let june = ShowHour::at(1_782_043_200.0, 0, pole);
        assert_eq!(june.sun, DEFAULT_SUN);
    }

    #[test]
    fn daylight_runs_from_sunrise_to_sunset_and_is_none_at_night() {
        let day = ShowHour {
            seconds: 0.0,
            date: (2026, 3, 20),
            sun: DEFAULT_SUN,
        };
        assert_eq!(day.with_seconds(6.0 * 3600.0).daylight(), Some(0.0));
        assert_eq!(day.with_seconds(12.0 * 3600.0).daylight(), Some(0.5));
        assert_eq!(day.with_seconds(18.0 * 3600.0).daylight(), Some(1.0));
        assert_eq!(day.with_seconds(23.0 * 3600.0).daylight(), None);
        assert_eq!(day.with_seconds(3.0 * 3600.0).daylight(), None);
        // A held hour past midnight comes round; one that is not a number keeps the clock's.
        assert_eq!(day.with_seconds(DAY + 60.0).seconds, 60.0);
        assert_eq!(
            day.with_seconds(7.0 * 3600.0)
                .with_seconds(f64::NAN)
                .seconds,
            7.0 * 3600.0
        );
        // A sun that sets after midnight (the far north in summer) still counts the night out.
        let north = ShowHour {
            sun: SunTimes {
                sunrise: 3.0,
                sunset: 1.0,
            },
            ..day
        };
        assert_eq!(
            north.with_seconds(0.5 * 3600.0).daylight(),
            Some(21.5 / 22.0)
        );
        assert_eq!(north.with_seconds(2.0 * 3600.0).daylight(), None);
        // A day with no light at all has no daylight.
        let none = ShowHour {
            sun: SunTimes {
                sunrise: 9.0,
                sunset: 9.0,
            },
            ..day
        };
        assert_eq!(none.with_seconds(9.0 * 3600.0).daylight(), None);
    }
}
