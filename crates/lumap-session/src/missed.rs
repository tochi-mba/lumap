//! The ledger of missed pictures.
//!
//! A projector shows a new picture at every refresh of its display. Each time lumap draws one,
//! the time since the one before says how many refreshes went by without a new picture:
//! `missed = round(gap / refresh) - 1`. The ledger keeps that for every projector: the last
//! minute, the whole show and the longest gap. It is an estimate from lumap's side of the
//! graphics card; `PresentMon` on the rig is the measure to check it against.

use std::collections::VecDeque;
use std::time::{Duration, Instant};

/// The refresh rate counted with when the display does not say its own: 60 Hz, in millihertz.
pub const DEFAULT_REFRESH_MHZ: u32 = 60_000;
/// How far back "the last minute" reaches.
pub const MINUTE: Duration = Duration::from_mins(1);

/// How long one refresh of a display at `millihertz` lasts.
#[must_use]
pub fn refresh_of(millihertz: Option<u32>) -> Duration {
    let mhz = millihertz.filter(|m| *m > 0).unwrap_or(DEFAULT_REFRESH_MHZ);
    Duration::from_secs_f64(1000.0 / f64::from(mhz))
}

/// How many refreshes got no new picture when two pictures are `gap` apart.
#[must_use]
pub fn missed(gap: Duration, refresh: Duration) -> u32 {
    if refresh.is_zero() {
        return 0;
    }
    let refreshes = (gap.as_secs_f64() / refresh.as_secs_f64()).round();
    if refreshes <= 1.0 {
        0
    } else {
        (refreshes - 1.0).min(f64::from(u32::MAX)) as u32
    }
}

/// What one projector missed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Count {
    /// The projector.
    pub projector: String,
    /// Pictures missed in the last minute.
    pub minute: u32,
    /// Pictures missed since the show began.
    pub show: u64,
    /// The longest time between two pictures since the show began.
    pub longest: Duration,
}

#[derive(Debug, Default)]
struct Projector {
    id: String,
    last: Option<Instant>,
    /// When pictures were missed, and how many, within the last minute.
    recent: VecDeque<(Instant, u32)>,
    show: u64,
    longest: Duration,
}

impl Projector {
    fn forget_old(&mut self, now: Instant) {
        while self
            .recent
            .front()
            .is_some_and(|(at, _)| now.saturating_duration_since(*at) > MINUTE)
        {
            self.recent.pop_front();
        }
    }

    fn minute(&self, now: Instant) -> u32 {
        self.recent
            .iter()
            .filter(|(at, _)| now.saturating_duration_since(*at) <= MINUTE)
            .map(|(_, n)| *n)
            .sum()
    }
}

/// Every projector's missed pictures.
#[derive(Debug, Default)]
pub struct Ledger {
    projectors: Vec<Projector>,
}

impl Ledger {
    /// A projector was drawn at `now` on a display that refreshes every `refresh`. Returns how
    /// many pictures it missed since the one before. While `counting` is false (no show is
    /// on: an editor at rest draws only when something moves) nothing is counted and the next
    /// picture starts afresh.
    pub fn drawn(
        &mut self,
        projector: &str,
        now: Instant,
        refresh: Duration,
        counting: bool,
    ) -> u32 {
        let index = self
            .projectors
            .iter()
            .position(|p| p.id == projector)
            .unwrap_or_else(|| {
                self.projectors.push(Projector {
                    id: projector.to_string(),
                    ..Projector::default()
                });
                self.projectors.len() - 1
            });
        let p = &mut self.projectors[index];
        if !counting {
            p.last = None;
            return 0;
        }
        let Some(last) = p.last.replace(now) else {
            return 0;
        };
        let gap = now.saturating_duration_since(last);
        p.longest = p.longest.max(gap);
        let n = missed(gap, refresh);
        if n > 0 {
            p.show += u64::from(n);
            p.recent.push_back((now, n));
        }
        p.forget_old(now);
        n
    }

    /// Forgets the projectors that are not in `open`.
    pub fn keep_only(&mut self, open: impl Fn(&str) -> bool) {
        self.projectors.retain(|p| open(&p.id));
    }

    /// A show begins: the whole-show counts start over.
    pub fn start_show(&mut self) {
        for p in &mut self.projectors {
            *p = Projector {
                id: std::mem::take(&mut p.id),
                ..Projector::default()
            };
        }
    }

    /// Pictures missed in the minute before `now`, all projectors together.
    #[must_use]
    pub fn last_minute(&self, now: Instant) -> u32 {
        self.projectors.iter().map(|p| p.minute(now)).sum()
    }

    /// Pictures missed since the show began, all projectors together.
    #[must_use]
    pub fn whole_show(&self) -> u64 {
        self.projectors.iter().map(|p| p.show).sum()
    }

    /// The longest time between two pictures of any projector since the show began.
    #[must_use]
    pub fn longest_gap(&self) -> Duration {
        self.projectors
            .iter()
            .map(|p| p.longest)
            .max()
            .unwrap_or_default()
    }

    /// The counts of each projector at `now`.
    #[must_use]
    pub fn counts(&self, now: Instant) -> Vec<Count> {
        self.projectors
            .iter()
            .map(|p| Count {
                projector: p.id.clone(),
                minute: p.minute(now),
                show: p.show,
                longest: p.longest,
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const MS: fn(u64) -> Duration = Duration::from_millis;

    #[test]
    fn gaps_of_16_17_50_and_16_ms_read_2_missed() {
        let refresh = refresh_of(None);
        assert!((refresh.as_secs_f64() - 1.0 / 60.0).abs() < 1e-9);
        let mut ledger = Ledger::default();
        let mut at = Instant::now();
        assert_eq!(
            ledger.drawn("left", at, refresh, true),
            0,
            "the first picture"
        );
        let mut read = Vec::new();
        for gap in [16, 17, 50, 16] {
            at += MS(gap);
            read.push(ledger.drawn("left", at, refresh, true));
        }
        assert_eq!(read, [0, 0, 2, 0]);
        assert_eq!(ledger.last_minute(at), 2);
        assert_eq!(ledger.whole_show(), 2);
        assert_eq!(ledger.longest_gap(), MS(50));
    }

    #[test]
    fn the_rule_rounds_to_whole_refreshes_and_uses_the_display_s_own_rate() {
        let sixty = refresh_of(Some(60_000));
        assert_eq!(missed(MS(0), sixty), 0);
        assert_eq!(missed(MS(24), sixty), 0, "nearer one refresh than two");
        assert_eq!(missed(MS(26), sixty), 1);
        assert_eq!(missed(MS(33), sixty), 1);
        assert_eq!(missed(MS(1000), sixty), 59);
        // The same 17 ms is a missed picture on a 120 Hz display.
        let fast = refresh_of(Some(120_000));
        assert_eq!(missed(MS(17), fast), 1);
        assert_eq!(missed(MS(8), fast), 0);
        assert_eq!(refresh_of(Some(0)), refresh_of(None));
        assert_eq!(missed(MS(50), Duration::ZERO), 0);
    }

    #[test]
    fn the_last_minute_forgets_the_whole_show_does_not_and_projectors_are_apart() {
        let refresh = refresh_of(None);
        let mut ledger = Ledger::default();
        let start = Instant::now();
        ledger.drawn("left", start, refresh, true);
        ledger.drawn("right", start, refresh, true);
        ledger.drawn("left", start + MS(100), refresh, true);
        ledger.drawn("right", start + MS(16), refresh, true);
        assert_eq!(ledger.last_minute(start + MS(100)), 5);
        let counts = ledger.counts(start + MS(100));
        assert_eq!(counts.len(), 2);
        assert_eq!(
            (counts[0].projector.as_str(), counts[0].minute),
            ("left", 5)
        );
        assert_eq!((counts[1].minute, counts[1].show), (0, 0));
        // Two minutes on, drawing every 16 ms all the while would be the same as this.
        let later = start + Duration::from_mins(2);
        assert_eq!(ledger.last_minute(later), 0);
        assert_eq!(ledger.whole_show(), 5);
        assert_eq!(ledger.longest_gap(), MS(100));
        // An editor at rest is not a show that misses pictures.
        ledger.drawn("left", later, refresh, false);
        assert_eq!(ledger.drawn("left", later + MS(900), refresh, true), 0);
        assert_eq!(ledger.drawn("left", later + MS(916), refresh, true), 0);
        assert_eq!(ledger.whole_show(), 5);
        // A new show starts from nothing; a closed projector is forgotten.
        ledger.start_show();
        assert_eq!(ledger.whole_show(), 0);
        assert_eq!(ledger.longest_gap(), Duration::ZERO);
        ledger.keep_only(|id| id == "right");
        assert_eq!(ledger.counts(later).len(), 1);
        assert_eq!(Ledger::default().longest_gap(), Duration::ZERO);
    }
}
