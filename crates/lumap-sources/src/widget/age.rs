//! How old something on the wall is, in words: `14:20`, `yesterday 14:20`, `Monday 14:20`,
//! `3 June 14:20`. What is old says so, so nobody reads yesterday's weather as today's.

use super::agenda::civil_from_days;
use lumap_core::rules::watch::weekday_name;

const DAY: i64 = 86_400;

const MONTHS: [&str; 12] = [
    "January",
    "February",
    "March",
    "April",
    "May",
    "June",
    "July",
    "August",
    "September",
    "October",
    "November",
    "December",
];

/// A moment, and how far the room's clock was from UTC then. The offset is kept with it, so a
/// time from before the clocks changed is still the one the clock on the wall showed.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LocalTime {
    /// Seconds since 1970 in UTC.
    pub unix: i64,
    /// Seconds east of UTC.
    pub offset: i32,
}

impl LocalTime {
    fn local(self) -> i64 {
        self.unix + i64::from(self.offset)
    }

    /// The local day, counted from 1970.
    fn day(self) -> i64 {
        self.local().div_euclid(DAY)
    }

    /// Seconds between the two, whichever came first: a clock that was set back leaves
    /// moments from the time before it.
    #[must_use]
    pub const fn apart(self, other: Self) -> i64 {
        self.unix.abs_diff(other.unix) as i64
    }
}

/// When `then` was, seen from `now`.
#[must_use]
pub fn when(then: LocalTime, now: LocalTime) -> String {
    let second = then.local().rem_euclid(DAY);
    let time = format!("{:02}:{:02}", second / 3600, second / 60 % 60);
    match now.day() - then.day() {
        0 => time,
        1 => format!("yesterday {time}"),
        2..=6 => format!("{} {time}", weekday_name(then.day())),
        _ => {
            let (_, month, day) = civil_from_days(then.day());
            let month = MONTHS
                .get((month as usize).saturating_sub(1))
                .copied()
                .unwrap_or_default();
            format!("{day} {month} {time}")
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Wednesday 9 June 2027, 14:20 in UTC.
    const THEN: i64 = 1_812_550_800;

    fn at(unix: i64, offset: i32) -> LocalTime {
        LocalTime { unix, offset }
    }

    #[test]
    fn a_time_is_said_as_people_say_it() {
        let then = at(THEN, 0);
        assert_eq!(when(then, at(THEN + 3600, 0)), "14:20");
        assert_eq!(when(then, at(THEN + 10 * 3600, 0)), "yesterday 14:20");
        assert_eq!(when(then, at(THEN + 3 * DAY, 0)), "Wednesday 14:20");
        assert_eq!(when(then, at(THEN + 7 * DAY, 0)), "9 June 14:20");
        // The clock was set back: the day is named, never "in the future".
        assert_eq!(when(then, at(THEN - 3 * DAY, 0)), "9 June 14:20");
    }

    #[test]
    fn a_change_of_the_clocks_does_not_move_what_was() {
        // Forecast at 14:20 summer time; the clocks go back that night.
        let then = at(THEN, 3600);
        assert_eq!(when(then, at(THEN + DAY, 0)), "yesterday 15:20");
        assert_eq!(when(then, at(THEN + 600, 3600)), "15:20");
        assert_eq!(at(THEN, 0).apart(at(THEN - 90, 3600)), 90);
        assert_eq!(at(THEN - 90, 3600).apart(at(THEN, 0)), 90);
    }
}
