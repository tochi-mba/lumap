//! The Day agenda's events for one local day: typed `HH:MM-HH:MM Title` lines, or the events
//! of a local iCalendar (`.ics`) file, repeating ones included (daily, weekly on given days,
//! monthly and yearly; `INTERVAL`, `COUNT`, `UNTIL` and `EXDATE` are honoured). A time with a
//! `TZID` is moved from that zone by the `VTIMEZONE` block of the same file (the `STANDARD` or
//! `DAYLIGHT` part in force on its date); a zone the file does not describe is the room's own.

mod tz;

use super::kinds::days_from_civil;
use tz::{Zone, Zones};

/// Minutes in a day.
pub const DAY: i64 = 1440;
/// How long an event typed with only its start lasts, in minutes.
const TYPED_LENGTH: u32 = 30;
/// The most events one day shows.
const MOST: usize = 24;
/// The longest event a `DURATION` may give, in minutes (a year); a longer one is ignored.
const LONGEST: i64 = 366 * DAY;
/// The largest `INTERVAL` a repeat keeps; a larger one is cut to it (it then never comes round).
const MOST_INTERVAL: i64 = 1000;

/// One event on the day, in minutes from local midnight.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Event {
    /// When it starts (0 for one that began before the day).
    pub start: u32,
    /// When it ends (1440 for one that runs past the day).
    pub end: u32,
    /// What it is.
    pub title: String,
    /// It takes the whole day.
    pub all_day: bool,
}

/// `HH:MM` as minutes from midnight (`24:00` is the end of the day).
fn clock(text: &str) -> Option<u32> {
    let (h, m) = text.trim().split_once(':')?;
    let (h, m): (u32, u32) = (h.parse().ok()?, m.parse().ok()?);
    ((h < 24 && m < 60) || (h == 24 && m == 0)).then_some(h * 60 + m)
}

/// Events typed one per line: `09:00-10:30 Title`, or `09:00 Title` for half an hour.
#[must_use]
pub fn typed_events(text: &str) -> Vec<Event> {
    let mut out: Vec<Event> = text
        .lines()
        .filter_map(|line| {
            let line = line.trim();
            let (times, title) = line.split_once(char::is_whitespace).unwrap_or((line, ""));
            let (start, end) = if let Some((a, b)) = times.split_once('-') {
                (clock(a)?, clock(b)?)
            } else {
                let s = clock(times)?;
                (s, (s + TYPED_LENGTH).min(DAY as u32))
            };
            (end > start).then(|| Event {
                start,
                end,
                title: title.trim().to_string(),
                all_day: false,
            })
        })
        .collect();
    out.sort_by_key(|e| (e.start, e.end));
    out.truncate(MOST);
    out
}

/// An iCalendar date or date-time as local minutes since the epoch, and whether it was a date
/// alone. A time ending in `Z` is UTC and is moved by `utc_offset`; any other is taken as local.
fn ics_time(value: &str, utc_offset: i32) -> Option<(i64, bool)> {
    let (at, date, utc) = wall_time(value)?;
    Some((
        if utc {
            at + i64::from(utc_offset) / 60
        } else {
            at
        },
        date,
    ))
}

/// An iCalendar date or date-time as minutes since the epoch on its own clock, whether it was
/// a date alone, and whether it was UTC (ending in `Z`).
fn wall_time(value: &str) -> Option<(i64, bool, bool)> {
    let v = value.trim();
    let digits = |r: std::ops::Range<usize>| v.get(r).and_then(|s| s.parse::<u32>().ok());
    let (y, m, d) = (digits(0..4)?, digits(4..6)?, digits(6..8)?);
    if !(1..=12).contains(&m) || !(1..=31).contains(&d) {
        return None;
    }
    let day = days_from_civil(i64::from(y), m, d);
    if v.len() == 8 {
        return Some((day * DAY, true, false));
    }
    if v.as_bytes().get(8) != Some(&b'T') {
        return None;
    }
    let (h, min) = (digits(9..11)?, digits(11..13)?);
    if h > 23 || min > 59 {
        return None;
    }
    Some((day * DAY + i64::from(h * 60 + min), false, v.ends_with('Z')))
}

/// A date or date-time and the clock it is on.
#[derive(Debug, Clone, PartialEq)]
struct Stamp {
    /// Minutes since the epoch on its own clock.
    at: i64,
    /// A date alone.
    date: bool,
    /// The clock: a date alone is always the room's.
    zone: Zone,
}

/// The `TZID` parameter of a property's head (`DTSTART;TZID="Europe/London"`).
fn tzid(head: &str) -> Option<String> {
    head.split(';').skip(1).find_map(|param| {
        let (k, v) = param.split_once('=')?;
        k.trim()
            .eq_ignore_ascii_case("TZID")
            .then(|| v.trim().trim_matches('"').to_string())
    })
}

/// A property's date or date-time, on the clock its head and value name.
fn stamp(head: &str, value: &str) -> Option<Stamp> {
    let (at, date, utc) = wall_time(value)?;
    let zone = if utc {
        Zone::Utc
    } else if date {
        Zone::Floating
    } else {
        tzid(head).map_or(Zone::Floating, Zone::Named)
    };
    Some(Stamp { at, date, zone })
}

/// An iCalendar duration (`PT1H30M`, `P1D`) in minutes; `None` for a broken one or one longer
/// than a year, so a huge number in a hostile file is ignored rather than overflowing.
fn ics_duration(value: &str) -> Option<i64> {
    let v = value.trim().strip_prefix('P')?;
    let mut total = 0i64;
    let mut num = String::new();
    for c in v.chars() {
        match c {
            '0'..='9' => num.push(c),
            'T' => {}
            'W' | 'D' | 'H' | 'M' | 'S' => {
                let n: i64 = num.parse().ok()?;
                num.clear();
                let minutes = match c {
                    'W' => n.checked_mul(7 * DAY),
                    'D' => n.checked_mul(DAY),
                    'H' => n.checked_mul(60),
                    'M' => Some(n),
                    _ => Some(0),
                }?;
                total = total.checked_add(minutes)?;
            }
            _ => return None,
        }
    }
    (total <= LONGEST).then_some(total)
}

/// How an event repeats.
#[derive(Debug, Clone, Default, PartialEq)]
struct Repeat {
    freq: String,
    interval: i64,
    count: Option<i64>,
    until: Option<i64>,
    /// Weekdays, Monday 0.
    by_day: Vec<i64>,
}

fn parse_rrule(value: &str, utc_offset: i32) -> Repeat {
    let mut r = Repeat {
        interval: 1,
        ..Repeat::default()
    };
    for part in value.split(';') {
        let Some((k, v)) = part.split_once('=') else {
            continue;
        };
        match k.trim().to_ascii_uppercase().as_str() {
            "FREQ" => r.freq = v.trim().to_ascii_uppercase(),
            "INTERVAL" => {
                r.interval = v.trim().parse().unwrap_or(1).clamp(1, MOST_INTERVAL);
            }
            "COUNT" => r.count = v.trim().parse().ok(),
            "UNTIL" => r.until = ics_time(v, utc_offset).map(|(t, _)| t.div_euclid(DAY)),
            "BYDAY" => {
                r.by_day = v
                    .split(',')
                    .filter_map(|d| {
                        let d = d.trim();
                        let code = d.get(d.len().saturating_sub(2)..)?;
                        ["MO", "TU", "WE", "TH", "FR", "SA", "SU"]
                            .iter()
                            .position(|w| w.eq_ignore_ascii_case(code))
                            .map(|i| i as i64)
                    })
                    .collect();
            }
            _ => {}
        }
    }
    r
}

/// The weekday of a day since the epoch, Monday 0 (the epoch was a Thursday).
#[must_use]
pub fn weekday(day: i64) -> i64 {
    (day + 3).rem_euclid(7)
}

/// The year, month and day of a day since the epoch.
#[must_use]
pub fn civil_from_days(day: i64) -> (i64, u32, u32) {
    let z = day + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let d = (doy - (153 * mp + 2) / 5 + 1) as u32;
    let m = (if mp < 10 { mp + 3 } else { mp - 9 }) as u32;
    let y = yoe + era * 400 + i64::from(m <= 2);
    (y, m, d)
}

impl Repeat {
    /// Whether an event first starting on day `first` happens again on day `day`.
    fn falls_on(&self, first: i64, day: i64) -> bool {
        if day < first || self.until.is_some_and(|u| day > u) {
            return false;
        }
        let gap = day - first;
        let nth = match self.freq.as_str() {
            "DAILY" if gap % self.interval == 0 => gap / self.interval,
            "WEEKLY" => {
                let days = if self.by_day.is_empty() {
                    vec![weekday(first)]
                } else {
                    self.by_day.clone()
                };
                let week = (day - weekday(day) - (first - weekday(first))) / 7;
                if week % self.interval != 0 || !days.contains(&weekday(day)) {
                    return false;
                }
                week / self.interval * days.len() as i64
            }
            "MONTHLY" | "YEARLY" => {
                let (fy, fm, fd) = civil_from_days(first);
                let (y, m, d) = civil_from_days(day);
                let months = (y - fy) * 12 + i64::from(m) - i64::from(fm);
                let step = if self.freq == "YEARLY" { 12 } else { 1 } * self.interval;
                if d != fd || months % step != 0 || (self.freq == "YEARLY" && m != fm) {
                    return false;
                }
                months / step
            }
            _ => return false,
        };
        self.count.is_none_or(|c| nth < c)
    }
}

/// One `VEVENT`'s fields.
#[derive(Default)]
struct Raw {
    start: Option<Stamp>,
    end: Option<Stamp>,
    duration: Option<i64>,
    title: String,
    repeat: Option<Repeat>,
    /// The times (`EXDATE`) it does not happen after all.
    except: Vec<Stamp>,
}

impl Raw {
    /// Whether an `EXDATE` cancels the time that starts at `wall` minutes on the event's own
    /// clock (`local` on the room's): a date cancels that whole day, a date-time that moment.
    fn cancels(&self, wall: i64, local: i64, zones: &Zones) -> bool {
        self.except.iter().any(|x| {
            if x.date {
                x.at.div_euclid(DAY) == wall.div_euclid(DAY)
            } else {
                zones.local(x.at, &x.zone) == local
            }
        })
    }
}

/// The lines of an iCalendar text with folded lines joined.
fn unfold(text: &str) -> Vec<String> {
    let mut lines: Vec<String> = Vec::new();
    for line in text.lines() {
        match (line.strip_prefix([' ', '\t']), lines.last_mut()) {
            (Some(rest), Some(last)) => last.push_str(rest),
            _ => lines.push(line.trim_end().to_string()),
        }
    }
    lines
}

fn raw_events(lines: &[String], utc_offset: i32) -> Vec<Raw> {
    let mut out = Vec::new();
    let mut current: Option<Raw> = None;
    for line in lines {
        let Some((head, value)) = line.split_once(':') else {
            continue;
        };
        let name = head.split(';').next().unwrap_or("").to_ascii_uppercase();
        let vevent = value.trim().eq_ignore_ascii_case("VEVENT");
        if name == "BEGIN" && vevent {
            current = Some(Raw::default());
            continue;
        }
        if name == "END" && vevent {
            out.extend(current.take());
            continue;
        }
        let Some(r) = current.as_mut() else {
            continue;
        };
        match name.as_str() {
            "DTSTART" => r.start = stamp(head, value),
            "DTEND" => r.end = stamp(head, value),
            "EXDATE" => r
                .except
                .extend(value.split(',').filter_map(|v| stamp(head, v))),
            "DURATION" => r.duration = ics_duration(value),
            "SUMMARY" => {
                r.title = value
                    .replace("\\,", ",")
                    .replace("\\;", ";")
                    .replace("\\n", " ");
            }
            "RRULE" => r.repeat = Some(parse_rrule(value, utc_offset)),
            _ => {}
        }
    }
    out
}

/// The events of an iCalendar text that fall on local day `day` (days since the epoch), each
/// cut to the day, in a time zone `utc_offset` seconds east of UTC.
#[must_use]
pub fn ics_events(text: &str, day: i64, utc_offset: i32) -> Vec<Event> {
    let lines = unfold(text);
    let zones = Zones::read(&lines, utc_offset);
    let mut out: Vec<Event> = raw_events(&lines, utc_offset)
        .iter()
        .flat_map(|raw| on_day(raw, &zones, day))
        .collect();
    out.sort_by_key(|e| (!e.all_day, e.start, e.end));
    out.truncate(MOST);
    out
}

/// The times one event happens on local day `day`, each cut to the day.
fn on_day(raw: &Raw, zones: &Zones, day: i64) -> Vec<Event> {
    let Some(st) = &raw.start else {
        return Vec::new();
    };
    let (lo, hi) = (day * DAY, (day + 1) * DAY);
    let local = |t: i64| zones.local(t, &st.zone);
    let start = local(st.at);
    let least = if st.date { DAY } else { 0 };
    let length = raw
        .end
        .as_ref()
        .map(|e| zones.local(e.at, &e.zone) - start)
        .or(raw.duration)
        .unwrap_or(least)
        .max(least);
    let first = st.at.div_euclid(DAY);
    // A repeat is tried round this day: one that runs past midnight, or that its time zone
    // moves across midnight, still counts.
    let walls: Vec<i64> = match &raw.repeat {
        Some(rep) => (day - 2..=day + 1)
            .filter(|d| rep.falls_on(first, *d))
            .map(|d| d * DAY + st.at.rem_euclid(DAY))
            .collect(),
        None => vec![st.at],
    };
    walls
        .into_iter()
        .filter(|w| !raw.cancels(*w, local(*w), zones))
        .filter_map(|w| {
            let s = local(w);
            let e = s + length.max(TYPED_LENGTH.into());
            let point_in_day = length == 0 && (lo..hi).contains(&s);
            ((s < hi && e > lo) || point_in_day).then(|| Event {
                start: (s.max(lo) - lo) as u32,
                end: (e.min(hi) - lo) as u32,
                title: raw.title.trim().to_string(),
                all_day: st.date,
            })
        })
        .collect()
}

/// The events of an agenda text on local day `day`: an iCalendar text's events, or typed
/// lines (which are every day's).
#[must_use]
pub fn events_for_day(text: &str, day: i64, utc_offset: i32) -> Vec<Event> {
    if text.contains("BEGIN:VEVENT") || text.contains("BEGIN:VCALENDAR") {
        ics_events(text, day, utc_offset)
    } else {
        typed_events(text)
    }
}

/// The event happening at `now` (minutes from midnight) and the next to start after it.
#[must_use]
pub fn now_and_next(events: &[Event], now: u32) -> (Option<&Event>, Option<&Event>) {
    let current = events
        .iter()
        .find(|e| !e.all_day && e.start <= now && now < e.end);
    let next = events.iter().find(|e| !e.all_day && e.start > now);
    (current, next)
}

/// `HH:MM` of minutes from midnight.
#[must_use]
pub fn hhmm(minutes: u32) -> String {
    format!("{:02}:{:02}", minutes / 60 % 24, minutes % 60)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// Monday 14 December 2026.
    fn monday() -> i64 {
        days_from_civil(2026, 12, 14)
    }

    #[test]
    fn typed_lines_read_as_todays_events_in_order() {
        let e = typed_events("13:00-14:00 Lunch\n09:00-12:00 Studio\nnot an event\n18:30 Call\n");
        let titles: Vec<&str> = e.iter().map(|e| e.title.as_str()).collect();
        assert_eq!(titles, vec!["Studio", "Lunch", "Call"]);
        assert_eq!((e[0].start, e[0].end), (540, 720));
        assert_eq!(
            (e[2].start, e[2].end),
            (1110, 1140),
            "a start alone is half an hour"
        );
        assert!(typed_events("10:00-09:00 Backwards\n25:00 Late\n09:60 Odd").is_empty());
        assert_eq!(typed_events("23:00-24:00 Late")[0].end, 1440);
        let (now, next) = now_and_next(&e, 600);
        assert_eq!(now.unwrap().title, "Studio");
        assert_eq!(next.unwrap().title, "Lunch");
        assert_eq!(now_and_next(&e, 1200), (None, None));
        assert_eq!(hhmm(1110), "18:30");
    }

    const ICS: &str = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nDTSTART:20261214T090000\r\n\
        DTEND:20261214T103000\r\nSUMMARY:Stand-up\\, studio\r\nEND:VEVENT\r\n\
        BEGIN:VEVENT\r\nDTSTART:20261214T170000Z\r\nDURATION:PT1H\r\nSUMMARY:Call with\r\n  \
        Lagos\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nDTSTART;VALUE=DATE:20261214\r\n\
        SUMMARY:Holiday\r\nEND:VEVENT\r\nBEGIN:VEVENT\r\nDTSTART;TZID=Europe/London:\
        20261201T073000\r\nDTEND;TZID=Europe/London:20261201T080000\r\n\
        RRULE:FREQ=WEEKLY;BYDAY=MO,WE;COUNT=10\r\nSUMMARY:Run\r\nEND:VEVENT\r\n\
        BEGIN:VEVENT\r\nDTSTART:20261213T233000\r\nDTEND:20261214T013000\r\n\
        SUMMARY:Late show\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";

    #[test]
    fn an_ics_file_gives_the_days_events_cut_to_the_day() {
        let e = events_for_day(ICS, monday(), 3600);
        let titles: Vec<&str> = e.iter().map(|e| e.title.as_str()).collect();
        assert_eq!(
            titles,
            vec![
                "Holiday",
                "Late show",
                "Run",
                "Stand-up, studio",
                "Call with Lagos"
            ]
        );
        assert!(e[0].all_day && (e[0].start, e[0].end) == (0, 1440));
        assert_eq!((e[1].start, e[1].end), (0, 90), "cut at midnight");
        assert_eq!(
            (e[2].start, e[2].end),
            (450, 480),
            "the weekly run falls on Monday"
        );
        // 17:00 UTC is 18:00 an hour east.
        assert_eq!((e[4].start, e[4].end), (1080, 1140));
        // The run is Mondays and Wednesdays only, and stops after ten.
        let tuesday = events_for_day(ICS, monday() + 1, 0);
        assert!(tuesday.iter().all(|e| e.title != "Run"));
        let wednesday = events_for_day(ICS, monday() + 2, 0);
        assert!(wednesday.iter().any(|e| e.title == "Run"));
        assert!(events_for_day(ICS, monday() + 28, 0)
            .iter()
            .all(|e| e.title != "Run"));
        assert!(events_for_day(ICS, monday() - 30, 0).is_empty());
    }

    #[test]
    fn repeats_follow_their_rule() {
        let first = days_from_civil(2026, 1, 31);
        let daily = parse_rrule("FREQ=DAILY;INTERVAL=2;UNTIL=20260210T000000Z", 0);
        assert!(daily.falls_on(first, first + 2) && !daily.falls_on(first, first + 1));
        assert!(!daily.falls_on(first, first + 12), "past UNTIL");
        assert!(!daily.falls_on(first, first - 2));
        let monthly = parse_rrule("FREQ=MONTHLY", 0);
        assert!(monthly.falls_on(first, days_from_civil(2026, 3, 31)));
        assert!(!monthly.falls_on(first, days_from_civil(2026, 3, 30)));
        let yearly = parse_rrule("FREQ=YEARLY;COUNT=2", 0);
        assert!(yearly.falls_on(first, days_from_civil(2027, 1, 31)));
        assert!(
            !yearly.falls_on(first, days_from_civil(2028, 1, 31)),
            "two only"
        );
        assert!(!parse_rrule("FREQ=HOURLY", 0).falls_on(first, first));
        assert_eq!(civil_from_days(first), (2026, 1, 31));
        assert_eq!(civil_from_days(0), (1970, 1, 1));
        assert_eq!(weekday(monday()), 0);
        assert_eq!(ics_duration("P1DT2H"), Some(1440 + 120));
        assert_eq!(ics_duration("1H"), None);
        assert_eq!(ics_duration("P367D"), None, "longer than a year");
        assert_eq!(ics_duration("P99999999999999W"), None);
        assert_eq!(ics_duration("PT9223372036854775807H"), None);
        assert_eq!(
            parse_rrule("FREQ=YEARLY;INTERVAL=9223372036854775807", 0).interval,
            1000
        );
        assert_eq!(ics_time("20261314T000000", 0), None);
        assert_eq!(ics_time("20261214X0900", 0), None);
        assert_eq!(
            ics_time("20261214T090000Z", 3600),
            Some((monday() * DAY + 600, false))
        );
        assert_eq!(
            tzid("DTSTART;TZID=\"Europe/London\""),
            Some("Europe/London".into())
        );
        assert_eq!(tzid("DTSTART;VALUE=DATE"), None);
    }

    fn titles_on(text: &str, day: i64, utc_offset: i32) -> Vec<(String, u32, u32)> {
        ics_events(text, day, utc_offset)
            .into_iter()
            .map(|e| (e.title, e.start, e.end))
            .collect()
    }

    #[test]
    fn exdate_cancels_repeats_by_date_time_or_by_date() {
        let ics = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nDTSTART:20261207T090000\r\n\
            DTEND:20261207T093000\r\nRRULE:FREQ=DAILY\r\n\
            EXDATE:20261214T090000,20261216T090000\r\nEXDATE;VALUE=DATE:20261218\r\n\
            SUMMARY:Daily\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        let daily = |d: i64| titles_on(ics, monday() + d, 0);
        assert!(daily(0).is_empty(), "Monday was cancelled");
        assert_eq!(daily(1), vec![("Daily".to_string(), 540, 570)]);
        assert!(daily(2).is_empty(), "two cancelled on one line");
        assert_eq!(daily(3).len(), 1);
        assert!(daily(4).is_empty(), "a date cancels the whole day");
        assert_eq!(daily(5).len(), 1);
        // An EXDATE at another time of day cancels nothing; one on a single event cancels it.
        let other = ics.replace("20261214T090000,", "20261214T100000,");
        assert_eq!(titles_on(&other, monday(), 0).len(), 1);
        let single = "BEGIN:VEVENT\r\nDTSTART:20261214T090000\r\nSUMMARY:Once\r\n\
            EXDATE:20261214T090000\r\nEND:VEVENT\r\n";
        assert!(titles_on(single, monday(), 0).is_empty());
    }

    const NEW_YORK: &str = "BEGIN:VCALENDAR\r\nBEGIN:VTIMEZONE\r\nTZID:America/New_York\r\n\
        BEGIN:DAYLIGHT\r\nTZOFFSETFROM:-0500\r\nTZOFFSETTO:-0400\r\n\
        DTSTART:19700308T020000\r\nRRULE:FREQ=YEARLY;BYMONTH=3;BYDAY=2SU\r\nEND:DAYLIGHT\r\n\
        BEGIN:STANDARD\r\nTZOFFSETFROM:-0400\r\nTZOFFSETTO:-0500\r\n\
        DTSTART:19701101T020000\r\nRRULE:FREQ=YEARLY;BYMONTH=11;BYDAY=1SU\r\nEND:STANDARD\r\n\
        END:VTIMEZONE\r\n";

    #[test]
    fn a_tzid_time_moves_by_its_zones_offset_on_that_date() {
        let ics = format!(
            "{NEW_YORK}BEGIN:VEVENT\r\nDTSTART;TZID=America/New_York:20261214T090000\r\n\
             DTEND;TZID=America/New_York:20261214T100000\r\nSUMMARY:Winter call\r\n\
             END:VEVENT\r\nBEGIN:VEVENT\r\nDTSTART;TZID=\"America/New_York\":20260615T090000\r\n\
             DURATION:PT1H\r\nSUMMARY:Summer call\r\nEND:VEVENT\r\n\
             BEGIN:VEVENT\r\nDTSTART;TZID=Asia/Nowhere:20261214T090000\r\nDURATION:PT1H\r\n\
             SUMMARY:Unknown zone\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n"
        );
        // In a room on UTC: 09:00 in New York is 14:00 in December (EST) and 13:00 in June.
        let dec = titles_on(&ics, monday(), 0);
        assert!(
            dec.contains(&("Winter call".to_string(), 840, 900)),
            "{dec:?}"
        );
        // A zone the file does not describe is the room's own clock.
        assert!(
            dec.contains(&("Unknown zone".to_string(), 540, 600)),
            "{dec:?}"
        );
        let june = titles_on(&ics, days_from_civil(2026, 6, 15), 0);
        assert_eq!(june, vec![("Summer call".to_string(), 780, 840)]);
        // An hour east of UTC, the same call is an hour later.
        let east = titles_on(&ics, monday(), 3600);
        assert!(
            east.contains(&("Winter call".to_string(), 900, 960)),
            "{east:?}"
        );
    }

    #[test]
    fn a_weekly_repeat_keeps_its_zones_clock_across_the_change_of_hour() {
        // Mondays at 09:00 in New York: 13:00 UTC on 26 October (daylight), 14:00 UTC from
        // 2 November (standard; the clocks went back on Sunday 1 November 2026).
        let ics = format!(
            "{NEW_YORK}BEGIN:VEVENT\r\nDTSTART;TZID=America/New_York:20261026T090000\r\n\
             DURATION:PT30M\r\nRRULE:FREQ=WEEKLY\r\n\
             EXDATE;TZID=America/New_York:20261109T090000\r\nEXDATE:20261116T140000Z\r\n\
             SUMMARY:Sync\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n"
        );
        let day = |m: u32, d: u32| titles_on(&ics, days_from_civil(2026, m, d), 0);
        assert_eq!(day(10, 26), vec![("Sync".to_string(), 780, 810)]);
        assert_eq!(day(11, 2), vec![("Sync".to_string(), 840, 870)]);
        // Cancelled by its own zone's time, and by the same moment written in UTC.
        assert!(day(11, 9).is_empty());
        assert!(day(11, 16).is_empty());
        assert_eq!(day(11, 23).len(), 1);
        assert!(day(10, 27).is_empty(), "Mondays only");
    }

    #[test]
    fn huge_numbers_in_a_calendar_are_ignored_not_overflowed() {
        let ics = "BEGIN:VCALENDAR\r\nBEGIN:VEVENT\r\nDTSTART:20261214T090000\r\n\
                   DURATION:P99999999999999W\r\n\
                   RRULE:FREQ=YEARLY;INTERVAL=9223372036854775807\r\n\
                   SUMMARY:Hostile\r\nEND:VEVENT\r\nEND:VCALENDAR\r\n";
        // The broken length is dropped, so the event keeps the typed length on its first day.
        assert_eq!(
            titles_on(ics, monday(), 0),
            vec![("Hostile".to_string(), 540, 570)]
        );
        // The repeat never comes round again, and nothing panics on the way.
        assert!(titles_on(ics, days_from_civil(2027, 12, 14), 0).is_empty());
        assert!(titles_on(ics, i64::from(i32::MAX), 0).is_empty());
    }
}
