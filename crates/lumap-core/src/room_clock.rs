//! The room's clock: the one place that knows what time it is in the room.
//!
//! In goes UTC and what the system says of the time zone ([`Zone`]: how far local time is from
//! UTC now, and when that next changes). Out come the local day and hour and every local minute
//! that has passed since the last look ([`Reading`]), so a timed rule is neither lost nor run
//! twice:
//!
//! - until the zone is known nothing is said, and everyone waits: a wrong hour would set off
//!   rules that then run again at the right one;
//! - a minute the spring change skips is given once, right after the jump;
//! - a minute the autumn change repeats is given the first time only;
//! - minutes slept through are all given, up to a day of them, each with how late it is, so
//!   whoever listens decides what is still worth doing;
//! - a computer carried to another zone, a clock set back by hand or a guess put right starts
//!   afresh: nothing has passed, the time was only written down wrong.

/// Seconds in a day.
const DAY: i64 = 86_400;
/// Minutes in a day: the longest gap that is listed minute by minute.
const DAY_MINUTES: i64 = 1440;
/// Summer time moves a clock by an hour (two at the very most). A zone that answers with more
/// than this many seconds of difference is another zone.
const FURTHEST_CHANGE: i64 = 2 * 3600;

/// The next time the clocks change.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Change {
    /// When, in seconds since 1970, UTC.
    pub at: i64,
    /// Seconds local time is east of UTC from then on.
    pub offset: i32,
}

/// What is known of the room's time zone.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Zone {
    /// Seconds local time is east of UTC, until `next`.
    pub offset: i32,
    /// The next change of the clocks, when the system said it.
    pub next: Option<Change>,
    /// The system did not say: this is the last one it said before.
    pub guessed: bool,
}

impl Zone {
    /// A zone whose clocks never change.
    #[must_use]
    pub const fn fixed(offset: i32) -> Self {
        Self {
            offset,
            next: None,
            guessed: false,
        }
    }

    /// Seconds local time is east of UTC at `utc` (seconds since 1970).
    #[must_use]
    pub fn offset_at(&self, utc: i64) -> i32 {
        match self.next {
            Some(change) if utc >= change.at => change.offset,
            _ => self.offset,
        }
    }

    /// The local hour of the day, 0 to 24, at `utc`.
    #[must_use]
    pub fn hour_at(&self, utc: f64) -> f64 {
        let local = utc + f64::from(self.offset_at(whole(utc)));
        local.rem_euclid(DAY as f64) / 3600.0
    }
}

/// A local minute that has passed since the last look.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Passed {
    /// The local day, counted from 1970-01-01.
    pub day: i64,
    /// The minute of that day, `0..1440`.
    pub minute: u32,
    /// How many minutes ago it was: 0 for the minute it is now.
    pub late: u32,
}

/// What the clock says this moment.
#[derive(Debug, Clone, PartialEq)]
pub struct Reading {
    /// The local hour of the day, 0 to 24.
    pub hour: f64,
    /// The first reading, or the first after the time turned out to be another one: nothing has
    /// passed, and whatever compares with "before" starts here.
    pub fresh: bool,
    /// The local minutes that have passed since the last reading, oldest first.
    pub passed: Vec<Passed>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
struct Seen {
    /// The UTC minute of the last reading.
    utc: i64,
    /// The latest local minute given out, counted from 1970-01-01 local.
    given: i64,
    /// The offset the last reading used.
    offset: i32,
    guessed: bool,
}

/// Remembers which minutes it has given out. See the module.
#[derive(Debug, Clone, Default)]
pub struct RoomClock {
    seen: Option<Seen>,
}

impl RoomClock {
    /// Looks at the clock at `utc` (seconds since 1970). `None` while the zone is not known.
    pub fn tick(&mut self, utc: f64, zone: Option<Zone>) -> Option<Reading> {
        let zone = zone.filter(|_| utc.is_finite())?;
        let now = whole(utc).div_euclid(60);
        let local = |minute: i64| {
            let at = minute * 60;
            (at + i64::from(zone.offset_at(at))).div_euclid(60)
        };
        let here = local(now);
        let mut given = here;
        let mut passed = Vec::new();
        let last = self.seen.filter(|s| s.follows(&zone, here));
        if let Some(last) = last {
            given = last.given;
            let mut from = last.utc;
            if now - from > DAY_MINUTES {
                from = now - DAY_MINUTES;
                given = given.max(local(from));
            }
            for minute in from + 1..=now {
                let at = local(minute);
                while given < at {
                    given += 1;
                    passed.push(Passed {
                        day: given.div_euclid(DAY_MINUTES),
                        minute: u32::try_from(given.rem_euclid(DAY_MINUTES)).unwrap_or(0),
                        late: u32::try_from(now - minute).unwrap_or(u32::MAX),
                    });
                }
            }
        }
        self.seen = Some(Seen {
            utc: now,
            given,
            offset: zone.offset_at(now * 60),
            guessed: zone.guessed,
        });
        Some(Reading {
            hour: zone.hour_at(utc),
            fresh: last.is_none(),
            passed,
        })
    }
}

impl Seen {
    /// True when the time `here` in `zone` carries on from this reading: the same clock, or the
    /// same clock moved by summer time.
    fn follows(&self, zone: &Zone, here: i64) -> bool {
        let moved = i64::from(zone.offset_at(self.utc * 60) - self.offset).abs();
        let guess_was_wrong = self.guessed != zone.guessed && moved > 0;
        let set_back = here + FURTHEST_CHANGE / 60 < self.given;
        !guess_was_wrong && moved <= FURTHEST_CHANGE && !set_back
    }
}

/// The whole seconds of a time.
#[allow(clippy::cast_possible_truncation)]
fn whole(utc: f64) -> i64 {
    utc.floor() as i64
}

#[cfg(test)]
#[allow(clippy::float_cmp, clippy::unwrap_used)]
mod tests {
    use super::*;

    /// Midnight UTC at the start of 2026-12-18, a Friday.
    const FRIDAY: i64 = 20_805 * DAY;
    /// 2027-03-28 01:00 UTC: London goes from 01:00 to 02:00.
    const SPRING: i64 = 1_806_195_600;

    fn at(day: i64, hour: f64) -> f64 {
        day as f64 + hour * 3600.0
    }

    /// The minutes a clock gives out over `from..=to` (UTC), looked at every `every` seconds.
    fn minutes(clock: &mut RoomClock, zone: Zone, from: f64, to: f64, every: f64) -> Vec<Passed> {
        let mut all = Vec::new();
        let mut t = from;
        while t <= to {
            all.extend(clock.tick(t, Some(zone)).unwrap().passed);
            t += every;
        }
        all
    }

    fn times(of: &[Passed], hour: u32, minute: u32) -> usize {
        of.iter().filter(|p| p.minute == hour * 60 + minute).count()
    }

    #[test]
    fn each_minute_is_given_once_however_often_it_is_looked_at() {
        let mut c = RoomClock::default();
        let first = c.tick(at(FRIDAY, 20.5), Some(Zone::fixed(3600))).unwrap();
        assert!(
            first.fresh && first.passed.is_empty(),
            "only where it starts"
        );
        assert_eq!(first.hour, 21.5);
        let again = c.tick(at(FRIDAY, 20.5) + 59.0, Some(Zone::fixed(3600)));
        let again = again.unwrap();
        assert!(!again.fresh && again.passed.is_empty(), "the same minute");
        let next = c.tick(at(FRIDAY, 20.5) + 60.0, Some(Zone::fixed(3600)));
        assert_eq!(
            next.unwrap().passed,
            [Passed {
                day: 20_805,
                minute: 21 * 60 + 31,
                late: 0,
            }]
        );
        // Over midnight the day goes with it.
        let over = minutes(
            &mut c,
            Zone::fixed(3600),
            at(FRIDAY, 22.9),
            at(FRIDAY, 23.1),
            1.0,
        );
        let midnight = over.iter().find(|p| p.minute == 0).unwrap();
        assert_eq!(midnight.day, 20_806);
        assert_eq!(times(&over, 0, 0), 1);
    }

    #[test]
    fn until_the_zone_is_known_it_says_nothing_and_a_late_answer_sets_nothing_off() {
        // Somebody five hours behind UTC starts lumap at 14:00: 19:00 UTC, after dark there.
        let mut c = RoomClock::default();
        let start = at(FRIDAY, 19.0);
        for i in 0..30 {
            assert_eq!(c.tick(start + f64::from(i), None), None, "everyone waits");
        }
        let r = c.tick(start + 30.0, Some(Zone::fixed(-5 * 3600))).unwrap();
        assert!(r.fresh && r.passed.is_empty());
        assert!((r.hour - 14.0).abs() < 0.01, "{}", r.hour);
        assert_eq!(c.tick(f64::NAN, Some(Zone::fixed(0))), None);

        // The system was slow and the last known offset stood in for it: putting the guess
        // right is not time passing, forwards or back, by five hours or by one.
        for right in [-5 * 3600, 5 * 3600, 3600, -3600] {
            let mut c = RoomClock::default();
            let guess = Zone {
                guessed: true,
                ..Zone::fixed(0)
            };
            assert!(c.tick(start, Some(guess)).unwrap().fresh);
            let r = c.tick(start + 5.0, Some(Zone::fixed(right))).unwrap();
            assert!(r.fresh && r.passed.is_empty(), "{right}");
        }
        // A guess that was right carries on.
        let mut c = RoomClock::default();
        let guess = Zone {
            guessed: true,
            ..Zone::fixed(3600)
        };
        c.tick(start, Some(guess));
        let r = c.tick(start + 60.0, Some(Zone::fixed(3600))).unwrap();
        assert!(!r.fresh && r.passed.len() == 1);
    }

    #[test]
    fn the_minutes_spring_skips_are_given_once_right_after_the_jump() {
        // 01:30 is never on the clock that night: 00:59 is followed by 02:00.
        let london = Zone {
            offset: 0,
            next: Some(Change {
                at: SPRING,
                offset: 3600,
            }),
            guessed: false,
        };
        let mut c = RoomClock::default();
        let night = minutes(
            &mut c,
            london,
            (SPRING - 7200) as f64,
            (SPRING + 7200) as f64,
            10.0,
        );
        assert_eq!(times(&night, 1, 30), 1);
        let skipped = night.iter().find(|p| p.minute == 90).unwrap();
        assert_eq!(skipped.late, 0, "it is due at the jump");
        assert_eq!(times(&night, 2, 30), 1);
        assert_eq!(times(&night, 0, 30), 1);
        // The same when the system had not said the change was coming.
        let mut c = RoomClock::default();
        let mut all = minutes(
            &mut c,
            Zone::fixed(0),
            (SPRING - 600) as f64,
            (SPRING + 30) as f64,
            10.0,
        );
        all.extend(minutes(
            &mut c,
            Zone::fixed(3600),
            (SPRING + 40) as f64,
            (SPRING + 7200) as f64,
            10.0,
        ));
        assert_eq!(times(&all, 1, 30), 1);
        assert_eq!(times(&all, 2, 30), 1);
    }

    #[test]
    fn the_hour_autumn_repeats_is_given_the_first_time_only() {
        // 02:59 summer time is followed by 02:00, as in Berlin.
        let change = FRIDAY + 3600;
        let berlin = Zone {
            offset: 7200,
            next: Some(Change {
                at: change,
                offset: 3600,
            }),
            guessed: false,
        };
        let mut c = RoomClock::default();
        let night = minutes(
            &mut c,
            berlin,
            (change - 7200) as f64,
            (change + 3 * 3600) as f64,
            10.0,
        );
        for (hour, minute) in [(1, 30), (2, 0), (2, 30), (2, 59), (3, 0), (4, 0)] {
            assert_eq!(times(&night, hour, minute), 1, "{hour}:{minute:02}");
        }
        assert!((berlin.hour_at((change - 60) as f64) - 2.983).abs() < 0.01);
        assert!((berlin.hour_at(change as f64) - 2.0).abs() < 1e-9);
    }

    #[test]
    fn a_sleep_is_listed_with_how_late_each_minute_is() {
        let zone = Zone::fixed(0);
        let mut c = RoomClock::default();
        c.tick(at(FRIDAY, 20.0), Some(zone));
        let r = c.tick(at(FRIDAY, 21.0) + 300.0, Some(zone)).unwrap();
        assert!(!r.fresh);
        assert_eq!(r.passed.len(), 65);
        let nine = r.passed.iter().find(|p| p.minute == 21 * 60).unwrap();
        assert_eq!(nine.late, 5);
        assert_eq!(r.passed.last().unwrap().late, 0);
        // A week away: a day of it, each time of day once, ending now.
        let r = c.tick(at(FRIDAY + 7 * DAY, 9.0), Some(zone)).unwrap();
        assert_eq!(r.passed.len(), 1440);
        assert_eq!(times(&r.passed, 21, 0), 1);
        assert_eq!(r.passed.last().unwrap().minute, 9 * 60);
    }

    #[test]
    fn another_zone_or_a_clock_set_back_starts_afresh() {
        let mut c = RoomClock::default();
        c.tick(at(FRIDAY, 12.0), Some(Zone::fixed(0)));
        // Off the plane, nine hours on.
        let r = c
            .tick(at(FRIDAY, 12.5), Some(Zone::fixed(9 * 3600)))
            .unwrap();
        assert!(r.fresh && r.passed.is_empty());
        assert_eq!(r.hour, 21.5);
        // A wrong date put right, years back: it does not wait for the future to come round.
        let r = c
            .tick(at(FRIDAY - 900 * DAY, 12.0), Some(Zone::fixed(9 * 3600)))
            .unwrap();
        assert!(r.fresh);
        // A second or two back, as the computer corrects itself, is nothing.
        let mut c = RoomClock::default();
        c.tick(at(FRIDAY, 12.0), Some(Zone::fixed(0)));
        let back = at(FRIDAY, 12.0) - 2.0;
        assert!(c
            .tick(back, Some(Zone::fixed(0)))
            .unwrap()
            .passed
            .is_empty());
        let on = minutes(&mut c, Zone::fixed(0), back, back + 70.0, 1.0);
        assert_eq!(times(&on, 12, 0), 0, "12:00 was where it started");
        assert_eq!(times(&on, 12, 1), 1);
    }
}
