//! The Habit grid's arithmetic: check-in dates to day numbers, the streak, and the twelve
//! weeks of dots (a column a week, Monday at the top, today in the last column).

use super::agenda::{civil_from_days, weekday};
use super::kinds::days_from_civil;
use super::WidgetTime;

/// Weeks the grid shows.
pub const WEEKS: usize = 12;

/// `YYYY-MM-DD` as a day since the epoch.
#[must_use]
pub fn day_number(date: &str) -> Option<i64> {
    if !lumap_core::project::is_date(date.trim()) {
        return None;
    }
    let mut parts = date.trim().split('-');
    let y: i64 = parts.next()?.parse().ok()?;
    let m: u32 = parts.next()?.parse().ok()?;
    let d: u32 = parts.next()?.parse().ok()?;
    Some(days_from_civil(y, m, d))
}

/// The local day `time` falls on.
#[must_use]
pub fn local_day(time: &WidgetTime) -> i64 {
    (time.unix + i64::from(time.utc_offset)).div_euclid(86_400)
}

/// A day since the epoch as `YYYY-MM-DD`.
#[must_use]
pub fn date_of(day: i64) -> String {
    let (y, m, d) = civil_from_days(day);
    format!("{y:04}-{m:02}-{d:02}")
}

/// Today's date where the show is, as a check-in is written.
#[must_use]
pub fn today(time: &WidgetTime) -> String {
    date_of(local_day(time))
}

/// How the habit is going.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct Streaks {
    /// Days in a row up to today, or up to yesterday while today is still open.
    pub current: u32,
    /// The longest run ever kept.
    pub best: u32,
    /// Every check-in.
    pub total: u32,
    /// Whether today is checked in.
    pub today: bool,
}

/// The check-in days of `dates` (unknown text left out), sorted, each once.
#[must_use]
pub fn days(dates: &[String]) -> Vec<i64> {
    let mut d: Vec<i64> = dates.iter().filter_map(|s| day_number(s)).collect();
    d.sort_unstable();
    d.dedup();
    d
}

/// The streaks of sorted unique `days` as of day `today`.
#[must_use]
pub fn streaks(days: &[i64], today: i64) -> Streaks {
    let mut best = 0u32;
    let mut run = 0u32;
    let mut prev: Option<i64> = None;
    for &d in days.iter().filter(|d| **d <= today) {
        run = if prev == Some(d - 1) { run + 1 } else { 1 };
        best = best.max(run);
        prev = Some(d);
    }
    let checked = |d: i64| days.binary_search(&d).is_ok();
    let today_done = checked(today);
    let mut current = 0u32;
    let mut d = if today_done { today } else { today - 1 };
    while checked(d) {
        current += 1;
        d -= 1;
    }
    Streaks {
        current,
        best,
        total: days.len() as u32,
        today: today_done,
    }
}

/// One dot of the grid.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Dot {
    /// Checked in.
    Done,
    /// Not checked in.
    Missed,
    /// Today, not checked in yet.
    Open,
    /// Still to come this week.
    Future,
}

/// The grid: [`WEEKS`] columns, oldest first, of seven days, Monday first; today is in the
/// last column.
#[must_use]
pub fn grid(days: &[i64], today: i64) -> Vec<[Dot; 7]> {
    let monday = today - weekday(today);
    let first = monday - 7 * (WEEKS as i64 - 1);
    (0..WEEKS as i64)
        .map(|w| {
            std::array::from_fn(|i| {
                let d = first + w * 7 + i as i64;
                if days.binary_search(&d).is_ok() {
                    Dot::Done
                } else if d == today {
                    Dot::Open
                } else if d > today {
                    Dot::Future
                } else {
                    Dot::Missed
                }
            })
        })
        .collect()
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn dates_and_days_go_both_ways() {
        let d = day_number("2026-12-14").unwrap();
        assert_eq!(date_of(d), "2026-12-14");
        assert_eq!(day_number("2026-02-30"), None);
        // 9 June 2026, 21:00 UTC; three hours east it is already the 10th.
        let mut t = WidgetTime::sample();
        assert_eq!(today(&t), "2026-06-09");
        t.utc_offset = 3 * 3600;
        assert_eq!(today(&t), "2026-06-10");
        let list: Vec<String> = ["2026-12-14", "nope", "2026-12-12", "2026-12-14"]
            .iter()
            .map(|s| (*s).to_string())
            .collect();
        assert_eq!(days(&list), vec![d - 2, d]);
    }

    #[test]
    fn a_streak_counts_back_from_today_or_yesterday() {
        let today = day_number("2026-12-14").unwrap();
        let run =
            |offsets: &[i64]| -> Vec<i64> { offsets.iter().map(|o| today - o).rev().collect() };
        let s = streaks(&run(&[0, 1, 2, 4, 5, 6, 7]), today);
        assert_eq!((s.current, s.best, s.total, s.today), (3, 4, 7, true));
        // Today still open: yesterday's run still counts.
        let s = streaks(&run(&[1, 2]), today);
        assert_eq!((s.current, s.today), (2, false));
        // Two days missed: the run is over.
        let s = streaks(&run(&[2, 3]), today);
        assert_eq!((s.current, s.best), (0, 2));
        assert_eq!(streaks(&[], today), Streaks::default());
        // A check-in dated in the future does not lengthen the best run.
        let s = streaks(&[today + 1, today + 2], today);
        assert_eq!((s.current, s.best), (0, 0));
    }

    #[test]
    fn the_grid_ends_with_this_week_and_marks_today() {
        // Wednesday 16 December 2026.
        let today = day_number("2026-12-16").unwrap();
        // Sorted, as `days` hands them over.
        let g = grid(&[today - 7 * 11 - 2, today - 1], today);
        assert_eq!(g.len(), WEEKS);
        let last = g[WEEKS - 1];
        assert_eq!(last[1], Dot::Done, "Tuesday");
        assert_eq!(last[2], Dot::Open, "today");
        assert_eq!(last[3], Dot::Future);
        assert_eq!(last[0], Dot::Missed);
        // Eleven weeks and two days back is the Monday of the first column.
        assert_eq!(g[0][0], Dot::Done);
        assert_eq!(g[0][1], Dot::Missed);
    }
}
