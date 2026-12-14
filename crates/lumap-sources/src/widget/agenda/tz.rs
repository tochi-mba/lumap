//! Named time zones in an iCalendar text: its `VTIMEZONE` blocks, and the offset from UTC a
//! zone has on a given date (that of the `STANDARD` or `DAYLIGHT` part in force then).

use super::super::kinds::days_from_civil;
use super::{civil_from_days, wall_time, weekday, DAY};
use std::collections::HashMap;

/// Where a time stands: on no zone's clock (the room's own), in UTC, or in a named zone.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) enum Zone {
    /// The room's own clock (a time with no `TZID`, or one the file does not describe).
    Floating,
    /// UTC (a time ending in `Z`).
    Utc,
    /// A zone by its `TZID`.
    Named(String),
}

/// One `STANDARD` or `DAYLIGHT` part of a zone.
#[derive(Debug, Clone, Default, PartialEq)]
struct Part {
    /// Its first onset, in wall minutes since the epoch.
    start: i64,
    /// Seconds east of UTC while it is in force (`TZOFFSETTO`).
    offset: Option<i32>,
    /// The month it comes back each year (1 to 12), when it does.
    month: Option<u32>,
    /// Which weekday of that month, `(ordinal, weekday)`: Monday 0, ordinal -1 the last, 0
    /// the first one on or after the first of `month_days`.
    by_day: Option<(i64, i64)>,
    /// The days of the month it may fall on (old rules: the Sunday on or after the 8th).
    month_days: Vec<u32>,
    /// The last day it comes back, days since the epoch.
    until: Option<i64>,
}

/// `+0100`, `-0500` or `+053000` as seconds east of UTC.
fn offset_secs(text: &str) -> Option<i32> {
    let t = text.trim();
    let sign = match t.get(..1)? {
        "+" => 1,
        "-" => -1,
        _ => return None,
    };
    let num = |r: std::ops::Range<usize>| t.get(r).and_then(|s| s.parse::<i32>().ok());
    let (h, m) = (num(1..3)?, num(3..5)?);
    let s = if t.len() >= 7 { num(5..7)? } else { 0 };
    (h < 24 && m < 60 && s < 60 && (t.len() == 5 || t.len() == 7))
        .then_some(sign * (h * 3600 + m * 60 + s))
}

/// `-1SU` as `(-1, 6)`, `2SU` as `(2, 6)`, `SU` as `(0, 6)`; an ordinal no month has (past
/// the fifth) is refused, so a huge one cannot overflow.
fn ordinal_day(text: &str) -> Option<(i64, i64)> {
    let t = text.trim();
    let split = t.len().checked_sub(2)?;
    let code = t.get(split..)?;
    let day = ["MO", "TU", "WE", "TH", "FR", "SA", "SU"]
        .iter()
        .position(|w| w.eq_ignore_ascii_case(code))? as i64;
    let n = match t.get(..split)? {
        "" => 0,
        n => n
            .trim_start_matches('+')
            .parse()
            .ok()
            .filter(|n: &i64| (-5..=5).contains(n))?,
    };
    Some((n, day))
}

impl Part {
    /// Reads a yearly `RRULE` of a zone part.
    fn read_rule(&mut self, value: &str) {
        for field in value.split(';') {
            let Some((k, v)) = field.split_once('=') else {
                continue;
            };
            match k.trim().to_ascii_uppercase().as_str() {
                "BYMONTH" => self.month = v.trim().parse().ok().filter(|m| (1..=12).contains(m)),
                "BYDAY" => self.by_day = v.split(',').next().and_then(ordinal_day),
                "BYMONTHDAY" => {
                    self.month_days = v.split(',').filter_map(|d| d.trim().parse().ok()).collect();
                }
                "UNTIL" => self.until = wall_time(v).map(|(t, ..)| t.div_euclid(DAY)),
                _ => {}
            }
        }
    }

    /// When it comes in `year`, in wall minutes: `None` when it does not that year.
    fn onset(&self, year: i64) -> Option<i64> {
        let month = self.month?;
        let first = days_from_civil(year, month, 1);
        let next = if month == 12 {
            days_from_civil(year + 1, 1, 1)
        } else {
            days_from_civil(year, month + 1, 1)
        };
        let on = |d: i64, w: i64| d + (w - weekday(d)).rem_euclid(7);
        let day = if self.month_days.is_empty() {
            match self.by_day {
                Some((n, w)) if n < 0 => {
                    let last = next - 1;
                    last - (weekday(last) - w).rem_euclid(7) - 7 * (-n - 1)
                }
                Some((n, w)) => on(first, w) + 7 * (n.max(1) - 1),
                None => {
                    let (_, _, d) = civil_from_days(self.start.div_euclid(DAY));
                    first + i64::from(d) - 1
                }
            }
        } else {
            let mut days: Vec<i64> = self
                .month_days
                .iter()
                .map(|d| first + i64::from(*d) - 1)
                .collect();
            days.sort_unstable();
            days.into_iter()
                .find(|d| self.by_day.is_none_or(|(_, w)| weekday(*d) == w))?
        };
        let at = day * DAY + self.start.rem_euclid(DAY);
        ((first..next).contains(&day) && at >= self.start && self.until.is_none_or(|u| day <= u))
            .then_some(at)
    }

    /// Its latest onset at or before wall minutes `t`.
    fn latest_onset(&self, t: i64) -> Option<i64> {
        let first = (self.start <= t).then_some(self.start);
        if self.month.is_none() {
            return first;
        }
        let (year, ..) = civil_from_days(t.div_euclid(DAY));
        [year, year - 1]
            .into_iter()
            .filter_map(|y| self.onset(y))
            .filter(|o| *o <= t)
            .max()
            .or(first)
    }
}

/// The zones an iCalendar text describes, and the room's own offset from UTC.
#[derive(Debug, Default)]
pub(super) struct Zones {
    parts: HashMap<String, Vec<Part>>,
    utc_offset: i32,
}

impl Zones {
    /// The `VTIMEZONE` blocks of unfolded iCalendar `lines`, for a room `utc_offset` seconds
    /// east of UTC.
    pub(super) fn read(lines: &[String], utc_offset: i32) -> Self {
        let mut zones = Self {
            parts: HashMap::new(),
            utc_offset,
        };
        let mut zone: Option<(String, Vec<Part>)> = None;
        let mut part: Option<Part> = None;
        for line in lines {
            let Some((head, value)) = line.split_once(':') else {
                continue;
            };
            let name = head
                .split(';')
                .next()
                .unwrap_or("")
                .trim()
                .to_ascii_uppercase();
            let what = value.trim().to_ascii_uppercase();
            match (name.as_str(), what.as_str()) {
                ("BEGIN", "VTIMEZONE") => zone = Some((String::new(), Vec::new())),
                ("END", "VTIMEZONE") => {
                    if let Some((id, parts)) = zone.take() {
                        if !id.is_empty() && !parts.is_empty() {
                            zones.parts.insert(id, parts);
                        }
                    }
                }
                ("BEGIN", "STANDARD" | "DAYLIGHT") if zone.is_some() => {
                    part = Some(Part::default());
                }
                ("END", "STANDARD" | "DAYLIGHT") => {
                    if let (Some(p), Some((_, parts))) = (part.take(), zone.as_mut()) {
                        if p.offset.is_some() {
                            parts.push(p);
                        }
                    }
                }
                _ => match (part.as_mut(), zone.as_mut(), name.as_str()) {
                    (Some(p), _, "DTSTART") => p.start = wall_time(value).map_or(0, |(t, ..)| t),
                    (Some(p), _, "TZOFFSETTO") => p.offset = offset_secs(value),
                    (Some(p), _, "RRULE") => p.read_rule(value),
                    (None, Some((id, _)), "TZID") => value.trim().clone_into(id),
                    _ => {}
                },
            }
        }
        zones
    }

    /// Seconds east of UTC zone `id` is at wall minutes `t`: the part that came in last before
    /// it, or the earliest part before any has. `None` when the file does not describe it.
    fn offset(&self, id: &str, t: i64) -> Option<i32> {
        let parts = self.parts.get(id)?;
        parts
            .iter()
            .filter_map(|p| Some((p.latest_onset(t)?, p.offset?)))
            .max_by_key(|(at, _)| *at)
            .map(|(_, off)| off)
            .or_else(|| parts.iter().min_by_key(|p| p.start).and_then(|p| p.offset))
    }

    /// Wall minutes `t` in `zone` as minutes on the room's own clock. A zone the file does not
    /// describe is taken as the room's.
    pub(super) fn local(&self, t: i64, zone: &Zone) -> i64 {
        let room = i64::from(self.utc_offset) / 60;
        match zone {
            Zone::Floating => t,
            Zone::Utc => t + room,
            Zone::Named(id) => self
                .offset(id, t)
                .map_or(t, |off| t - i64::from(off) / 60 + room),
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::super::unfold;
    use super::*;

    const NEW_YORK: &str = "BEGIN:VTIMEZONE\r\nTZID:America/New_York\r\n\
        BEGIN:DAYLIGHT\r\nTZOFFSETFROM:-0500\r\nTZOFFSETTO:-0400\r\n\
        DTSTART:19700308T020000\r\nRRULE:FREQ=YEARLY;BYMONTH=3;BYDAY=2SU\r\nEND:DAYLIGHT\r\n\
        BEGIN:STANDARD\r\nTZOFFSETFROM:-0400\r\nTZOFFSETTO:-0500\r\n\
        DTSTART:19701101T020000\r\nRRULE:FREQ=YEARLY;BYMONTH=11;BYDAY=1SU\r\nEND:STANDARD\r\n\
        END:VTIMEZONE\r\n";

    fn at(y: i64, m: u32, d: u32, h: i64) -> i64 {
        days_from_civil(y, m, d) * DAY + h * 60
    }

    #[test]
    fn a_zone_is_daylight_from_march_to_november_and_standard_otherwise() {
        let zones = Zones::read(&unfold(NEW_YORK), 0);
        let ny = |t| zones.offset("America/New_York", t);
        // 2026: daylight from Sunday 8 March, standard again from Sunday 1 November.
        assert_eq!(ny(at(2026, 3, 7, 12)), Some(-5 * 3600));
        assert_eq!(ny(at(2026, 3, 8, 12)), Some(-4 * 3600));
        assert_eq!(ny(at(2026, 6, 15, 9)), Some(-4 * 3600));
        assert_eq!(ny(at(2026, 10, 31, 12)), Some(-4 * 3600));
        assert_eq!(ny(at(2026, 11, 2, 9)), Some(-5 * 3600));
        assert_eq!(ny(at(2026, 12, 14, 9)), Some(-5 * 3600));
        assert_eq!(ny(at(2027, 1, 5, 9)), Some(-5 * 3600));
        // Before the zone's first onset its earliest part counts; an unknown zone is unknown.
        assert_eq!(ny(at(1960, 1, 1, 0)), Some(-4 * 3600));
        assert_eq!(zones.offset("Mars/Olympus", at(2026, 1, 1, 0)), None);
        // 09:00 in New York in December is 14:00 UTC, 15:00 an hour east.
        let ny_zone = Zone::Named("America/New_York".into());
        assert_eq!(
            zones.local(at(2026, 12, 14, 9), &ny_zone),
            at(2026, 12, 14, 14)
        );
        let east = Zones::read(&unfold(NEW_YORK), 3600);
        assert_eq!(
            east.local(at(2026, 12, 14, 9), &ny_zone),
            at(2026, 12, 14, 15)
        );
        assert_eq!(
            east.local(at(2026, 12, 14, 9), &Zone::Utc),
            at(2026, 12, 14, 10)
        );
        assert_eq!(
            east.local(at(2026, 12, 14, 9), &Zone::Floating),
            at(2026, 12, 14, 9)
        );
        let unknown = Zone::Named("Mars/Olympus".into());
        assert_eq!(
            east.local(at(2026, 12, 14, 9), &unknown),
            at(2026, 12, 14, 9)
        );
    }

    #[test]
    fn offsets_ordinals_and_old_rules_read() {
        assert_eq!(offset_secs("+0100"), Some(3600));
        assert_eq!(offset_secs("-0500"), Some(-18_000));
        assert_eq!(offset_secs("+053000"), Some(5 * 3600 + 30 * 60));
        assert_eq!(offset_secs("0100"), None);
        assert_eq!(offset_secs("+01"), None);
        assert_eq!(ordinal_day("-1SU"), Some((-1, 6)));
        assert_eq!(ordinal_day("+2MO"), Some((2, 0)));
        assert_eq!(ordinal_day("SA"), Some((0, 5)));
        assert_eq!(ordinal_day("X"), None);
        assert_eq!(ordinal_day("9223372036854775807SU"), None);
        assert_eq!(ordinal_day("-9223372036854775808SU"), None);
        // Europe: the last Sunday of March and of October.
        let mut summer = Part {
            start: at(1981, 3, 29, 1),
            offset: Some(3600),
            ..Part::default()
        };
        summer.read_rule("FREQ=YEARLY;BYMONTH=3;BYDAY=-1SU");
        assert_eq!(summer.onset(2026), Some(at(2026, 3, 29, 1)));
        // The old US rule: the first Sunday on or after the 8th of April, until 1986.
        let mut old = Part {
            start: at(1976, 4, 25, 2),
            offset: Some(-4 * 3600),
            ..Part::default()
        };
        old.read_rule(
            "FREQ=YEARLY;BYMONTH=4;BYMONTHDAY=8,9,10,11,12,13,14;BYDAY=SU;UNTIL=19860413T070000Z",
        );
        assert_eq!(old.onset(1985), Some(at(1985, 4, 14, 2)));
        assert_eq!(old.onset(1990), None, "past its UNTIL");
        assert_eq!(old.onset(1970), None, "before it began");
        // A part that comes once.
        let once = Part {
            start: at(2000, 1, 1, 0),
            offset: Some(0),
            ..Part::default()
        };
        assert_eq!(
            once.latest_onset(at(2026, 1, 1, 0)),
            Some(at(2000, 1, 1, 0))
        );
        assert_eq!(once.latest_onset(at(1999, 1, 1, 0)), None);
    }
}
