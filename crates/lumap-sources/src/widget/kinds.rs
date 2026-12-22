//! What each widget shows, worked out without drawing: where the timer is in its focus and
//! break, how long until a date, the moon's phase, today's quote, the to-do items and the
//! weather a user typed in.

/// Seconds one photo takes to fade into the next.
pub const FADE: f64 = 1.5;

/// Where a Pomodoro timer is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Pomodoro {
    /// In a focus block (else a break).
    pub focus: bool,
    /// Seconds left in this block.
    pub remaining: f64,
    /// The share of this block still to go, 1 at its start and 0 at its end.
    pub share: f32,
    /// Which focus block, counting from 1.
    pub round: u32,
}

/// Where a timer of `work` seconds of focus then `rest` seconds of break is after `run`
/// seconds. With no break it simply starts again.
#[must_use]
pub fn pomodoro(work: f64, rest: f64, run: f64) -> Pomodoro {
    let work = work.max(1.0);
    let rest = rest.max(0.0);
    let cycle = work + rest;
    let run = run.max(0.0);
    let round = (run / cycle).floor() as u32 + 1;
    let pos = run.rem_euclid(cycle);
    if pos < work {
        Pomodoro {
            focus: true,
            remaining: work - pos,
            share: ((work - pos) / work) as f32,
            round,
        }
    } else {
        Pomodoro {
            focus: false,
            remaining: cycle - pos,
            share: ((cycle - pos) / rest.max(1e-9)) as f32,
            round,
        }
    }
}

/// How far a date is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Countdown {
    /// Whole days.
    pub days: i64,
    /// Hours past the whole days.
    pub hours: i64,
    /// Minutes past the hours.
    pub minutes: i64,
    /// Seconds past the minutes.
    pub seconds: i64,
    /// The date has gone by (the parts then count since it).
    pub past: bool,
    /// The date is today, in local time.
    pub today: bool,
}

/// Days from 1970-01-01 to the date `(y, m, d)` in the proleptic Gregorian calendar.
#[must_use]
pub fn days_from_civil(y: i64, m: u32, d: u32) -> i64 {
    let y = if m <= 2 { y - 1 } else { y };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let mp = i64::from((m + 9) % 12);
    let doy = (153 * mp + 2) / 5 + i64::from(d) - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    era * 146_097 + doe - 719_468
}

fn days_in_month(y: i64, m: u32) -> u32 {
    match m {
        4 | 6 | 9 | 11 => 30,
        2 if (y % 4 == 0 && y % 100 != 0) || y % 400 == 0 => 29,
        2 => 28,
        _ => 31,
    }
}

/// Reads `YYYY-MM-DD`, optionally followed by a time `HH:MM`, as local seconds since the
/// epoch.
fn parse_target(text: &str) -> Option<i64> {
    let text = text.trim();
    let (date, clock) = match text.split_once([' ', 'T']) {
        Some((d, c)) => (d, Some(c.trim())),
        None => (text, None),
    };
    let mut parts = date.split('-');
    let y: i64 = parts.next()?.parse().ok()?;
    let m: u32 = parts.next()?.parse().ok()?;
    let d: u32 = parts.next()?.parse().ok()?;
    if parts.next().is_some() || !(1..=12).contains(&m) || d == 0 || d > days_in_month(y, m) {
        return None;
    }
    let secs = match clock {
        Some(c) if !c.is_empty() => {
            let (h, min) = c.split_once(':')?;
            let (h, min): (i64, i64) = (h.parse().ok()?, min.parse().ok()?);
            if !(0..24).contains(&h) || !(0..60).contains(&min) {
                return None;
            }
            h * 3600 + min * 60
        }
        _ => 0,
    };
    Some(days_from_civil(y, m, d) * 86_400 + secs)
}

/// How far `target` (`YYYY-MM-DD` or `YYYY-MM-DD HH:MM`, local time) is from `unix` in a time
/// zone `utc_offset` seconds east of UTC; `None` when it is not a date.
#[must_use]
pub fn countdown(target: &str, unix: i64, utc_offset: i32) -> Option<Countdown> {
    let local_target = parse_target(target)?;
    let local_now = unix + i64::from(utc_offset);
    let diff = local_target - local_now;
    let gap = diff.abs();
    Some(Countdown {
        days: gap / 86_400,
        hours: gap % 86_400 / 3600,
        minutes: gap % 3600 / 60,
        seconds: gap % 60,
        past: diff < 0,
        today: local_target.div_euclid(86_400) == local_now.div_euclid(86_400),
    })
}

/// The moon on a given night.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MoonPhase {
    /// Through the cycle: 0 new, 0.25 first quarter, 0.5 full, 0.75 last quarter.
    pub phase: f64,
    /// The share of the disc lit, 0 to 1.
    pub lit: f64,
    /// Its name.
    pub name: &'static str,
}

/// Days from one new moon to the next, on average.
const SYNODIC_DAYS: f64 = 29.530_588_853;
/// A new moon: 2000-01-06 18:14 UTC.
const NEW_MOON_UNIX: i64 = 947_182_440;

/// The moon's phase at `unix` from the mean lunar cycle (within about a day of the real one).
#[must_use]
pub fn moon_phase(unix: i64) -> MoonPhase {
    let days = (unix - NEW_MOON_UNIX) as f64 / 86_400.0;
    let phase = (days / SYNODIC_DAYS).rem_euclid(1.0);
    let lit = (1.0 - (std::f64::consts::TAU * phase).cos()) / 2.0;
    // A day either side of each of the four moments is that moment.
    let near = 1.0 / SYNODIC_DAYS;
    let name = if !(near..1.0 - near).contains(&phase) {
        "New moon"
    } else if phase < 0.25 - near {
        "Waxing crescent"
    } else if phase < 0.25 + near {
        "First quarter"
    } else if phase < 0.5 - near {
        "Waxing gibbous"
    } else if phase < 0.5 + near {
        "Full moon"
    } else if phase < 0.75 - near {
        "Waning gibbous"
    } else if phase < 0.75 + near {
        "Last quarter"
    } else {
        "Waning crescent"
    };
    MoonPhase { phase, lit, name }
}

/// Today's line of `text` (one quote per line), turning over at local midnight.
#[must_use]
pub fn quote_for_day(text: &str, unix: i64, utc_offset: i32) -> Option<String> {
    let lines: Vec<&str> = text
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .collect();
    if lines.is_empty() {
        return None;
    }
    let day = (unix + i64::from(utc_offset)).div_euclid(86_400);
    let i = day.rem_euclid(lines.len() as i64) as usize;
    Some(lines[i].to_string())
}

/// The items of a to-do text: one per line, `[x]` marking one done and `[ ]`, `-` or `*`
/// an open one. At most eight.
#[must_use]
pub fn todo_items(text: &str) -> Vec<(bool, String)> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty())
        .map(|line| {
            let done = line
                .strip_prefix("[x]")
                .or_else(|| line.strip_prefix("[X]"));
            let open = ["[ ]", "- ", "* "]
                .iter()
                .find_map(|mark| line.strip_prefix(mark));
            match (done, open) {
                (Some(rest), _) => (true, rest.trim().to_string()),
                (None, Some(rest)) => (false, rest.trim().to_string()),
                (None, None) => (false, line.to_string()),
            }
        })
        .filter(|(_, label)| !label.is_empty())
        .take(8)
        .collect()
}

/// The weather as typed: `14 C Clear sky` on the first line, hourly temperatures after it.
#[derive(Debug, Clone, PartialEq)]
pub struct Weather {
    /// The temperature with its unit, when the first line starts with one.
    pub temp: Option<String>,
    /// The rest of the first line.
    pub sky: String,
    /// The hourly temperatures (at most twelve).
    pub hourly: Vec<f32>,
}

/// A temperature token: a number, maybe signed or decimal, maybe ending in `C` or `F`.
fn temperature(token: &str) -> Option<(String, Option<char>)> {
    let unit = token
        .chars()
        .last()
        .filter(|c| matches!(c.to_ascii_uppercase(), 'C' | 'F'))
        .map(|c| c.to_ascii_uppercase());
    let number = if unit.is_some() {
        &token[..token.len() - 1]
    } else {
        token
    };
    number.parse::<f32>().ok().filter(|v| v.is_finite())?;
    Some((number.to_string(), unit))
}

/// Reads the weather a user typed (see [`Weather`]).
#[must_use]
pub fn weather(text: &str) -> Weather {
    let mut lines = text.lines().map(str::trim).filter(|l| !l.is_empty());
    let first = lines.next().unwrap_or_default();
    let tokens: Vec<&str> = first.split_whitespace().collect();
    let (temp, rest) = match tokens.first().and_then(|t| temperature(t)) {
        Some((number, Some(unit))) => (Some(format!("{number} {unit}")), &tokens[1..]),
        Some((number, None)) => match tokens.get(1).map(|t| t.to_ascii_uppercase()) {
            Some(u) if u == "C" || u == "F" => (Some(format!("{number} {u}")), &tokens[2..]),
            _ => (Some(number), &tokens[1..]),
        },
        // The mark for a temperature that is not known.
        None if tokens.first() == Some(&"--") => (Some("--".to_string()), &tokens[1..]),
        None => (None, &tokens[..]),
    };
    let hourly = lines
        .flat_map(|l| l.split_whitespace())
        .filter_map(|t| temperature(t).and_then(|(n, _)| n.parse::<f32>().ok()))
        .take(12)
        .collect();
    Weather {
        temp,
        sky: rest.join(" "),
        hourly,
    }
}
