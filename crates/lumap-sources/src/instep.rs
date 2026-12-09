//! Keeping a film in step with its clock.
//!
//! A film's decoder normally runs ahead of the playhead and waits. On a busy computer it can
//! fall behind instead, and a film that only ever plays the next picture then runs slow for
//! the rest of the show: the music goes on and the pictures arrive later and later. [`InStep`]
//! watches how far behind the picture is and whether the gap is closing, and says when the
//! film should jump to where its clock is instead: a short hold, then in step again.

/// A picture this far behind (seconds) is seen against the music.
pub const LATE: f64 = 0.5;
/// How long a late film is watched before it is judged, in seconds of its clock.
pub const WATCH: f64 = 1.0;
/// A jump is worth it when catching up by itself would take this much longer than jumping.
pub const MARGIN: f64 = 1.0;
/// What a jump is taken to cost (seconds) before one has been timed.
pub const FIRST_LEAD: f64 = 1.0;
/// The most a jump is planned to cost, however long the last decoder took to start.
pub const MOST_LEAD: f64 = 8.0;

/// Watches one film.
#[derive(Debug, Clone, PartialEq)]
pub struct InStep {
    /// When it was first seen late, and how late it was then.
    since: Option<(f64, f64)>,
    /// Seconds from starting a decoder to its first picture, as last timed.
    lead: f64,
    /// Jumps made so far.
    jumps: u32,
}

impl Default for InStep {
    fn default() -> Self {
        Self {
            since: None,
            lead: FIRST_LEAD,
            jumps: 0,
        }
    }
}

impl InStep {
    /// How long the next decoder is expected to take to its first picture.
    pub fn lead(&self) -> f64 {
        self.lead
    }

    /// How many times the film has jumped.
    pub fn jumps(&self) -> u32 {
        self.jumps
    }

    /// A decoder took `seconds` from its start to its first picture.
    pub fn started_in(&mut self, seconds: f64) {
        if seconds.is_finite() {
            self.lead = seconds.clamp(0.1, MOST_LEAD);
        }
        self.since = None;
    }

    /// Stops watching a lateness: the film was away, and judges afresh from its next picture.
    pub fn forget(&mut self) {
        self.since = None;
    }

    /// The film is `behind` seconds late at clock time `t`, with a decoder that is delivering
    /// pictures. Returns how far ahead of the playhead to restart it (seconds) when it should
    /// jump: it has been late for [`WATCH`] seconds and, at the rate the gap is closing,
    /// catching up would take longer than a jump does.
    pub fn judge(&mut self, t: f64, behind: f64) -> Option<f64> {
        if behind <= LATE {
            self.since = None;
            return None;
        }
        let Some((from, was)) = self.since else {
            self.since = Some((t, behind));
            return None;
        };
        let watched = t - from;
        if watched < 0.0 {
            // The clock went back (a new show): start watching again.
            self.since = Some((t, behind));
            return None;
        }
        if watched < WATCH {
            return None;
        }
        let closing = (was - behind) / watched;
        let alone = if closing > 0.0 {
            behind / closing
        } else {
            f64::INFINITY
        };
        if alone > self.lead + MARGIN {
            self.since = None;
            self.jumps += 1;
            Some(self.lead)
        } else {
            self.since = Some((t, behind));
            None
        }
    }
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;

    #[test]
    fn a_film_in_step_is_left_alone() {
        let mut s = InStep::default();
        for i in 0..600 {
            let t = f64::from(i) / 60.0;
            assert_eq!(s.judge(t, 0.03), None);
            assert_eq!(s.judge(t, LATE), None);
        }
        assert_eq!(s.jumps(), 0);
    }

    #[test]
    fn a_film_that_stays_behind_jumps_after_a_second() {
        let mut s = InStep::default();
        // Half speed: the gap grows by half a second a second.
        let late = |t: f64| 1.0 + t * 0.5;
        assert_eq!(s.judge(10.0, late(0.0)), None);
        assert_eq!(
            s.judge(10.5, late(0.5)),
            None,
            "not judged before the watch"
        );
        assert_eq!(s.judge(11.0, late(1.0)), Some(FIRST_LEAD));
        assert_eq!(s.jumps(), 1);
        // The watch starts over after a jump.
        assert_eq!(s.judge(11.1, 3.0), None);
        assert_eq!(s.judge(11.5, 3.0), None);
        assert_eq!(s.judge(12.2, 3.0), Some(FIRST_LEAD));
    }

    #[test]
    fn a_film_that_is_catching_up_fast_is_left_to_it() {
        let mut s = InStep::default();
        // Seven seconds for the first picture, then three times the speed: two seconds of
        // gap close every second, and a jump would cost seven again.
        s.started_in(7.0);
        assert_eq!(s.lead(), 7.0);
        let mut behind = 7.0;
        let mut t = 7.0;
        while behind > 0.0 {
            assert_eq!(s.judge(t, behind), None, "at {t}");
            t += 0.25;
            behind -= 0.5;
        }
        assert_eq!(s.judge(t, 0.0), None);
        assert_eq!(s.jumps(), 0);
    }

    #[test]
    fn a_slow_crawl_back_is_not_waited_for() {
        let mut s = InStep::default();
        s.started_in(0.4);
        // Five seconds behind, closing a tenth of a second a second: fifty seconds alone.
        assert_eq!(s.judge(0.0, 5.0), None);
        assert_eq!(s.judge(1.0, 4.9), Some(0.4));
    }

    #[test]
    fn getting_back_in_step_forgets_the_lateness() {
        let mut s = InStep::default();
        assert_eq!(s.judge(0.0, 2.0), None);
        assert_eq!(s.judge(0.9, 0.1), None);
        // Late again: a fresh second of watching, not the old one.
        assert_eq!(s.judge(1.0, 2.0), None);
        assert_eq!(s.judge(1.5, 2.0), None);
        assert_eq!(s.judge(2.0, 2.0), Some(FIRST_LEAD));
    }

    #[test]
    fn the_lead_is_bounded_and_a_clock_that_goes_back_starts_over() {
        let mut s = InStep::default();
        s.started_in(100.0);
        assert_eq!(s.lead(), MOST_LEAD);
        s.started_in(0.0);
        assert_eq!(s.lead(), 0.1);
        s.started_in(f64::NAN);
        assert_eq!(s.lead(), 0.1);
        assert_eq!(s.judge(50.0, 3.0), None);
        assert_eq!(s.judge(2.0, 3.0), None, "an earlier time is a new watch");
        assert_eq!(s.judge(2.5, 3.0), None);
        assert_eq!(s.judge(3.0, 3.0), Some(0.1));
    }
}
