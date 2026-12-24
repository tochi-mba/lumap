//! When something that stopped is tried again: after 2 seconds, then 4, then every 8.

/// The waits, in seconds; the last one repeats.
const WAITS: [f64; 3] = [2.0, 4.0, 8.0];

/// Counts the tries at one thing, on whichever clock its owner uses.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(crate) struct Retry {
    tries: u32,
    /// When to try next, and the time that was reckoned from.
    due: Option<(f64, f64)>,
}

impl Retry {
    /// It failed at `now`: the next try is set. Returns how many times it has failed.
    pub(crate) fn failed(&mut self, now: f64) -> u32 {
        let wait = WAITS[(self.tries as usize).min(WAITS.len() - 1)];
        self.tries = self.tries.saturating_add(1);
        self.due = Some((now + wait, now));
        self.tries
    }

    /// True when a try is set and its time has come. A clock that went back (a new show) is
    /// not waited out.
    pub(crate) fn is_due(&self, now: f64) -> bool {
        self.due.is_some_and(|(at, from)| now >= at || now < from)
    }

    /// A try has started: none is set until it fails.
    pub(crate) fn started(&mut self) {
        self.due = None;
    }

    /// How many times it has failed since it last worked.
    pub(crate) fn tries(&self) -> u32 {
        self.tries
    }

    /// It works again.
    pub(crate) fn worked(&mut self) {
        *self = Self::default();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn it_waits_two_seconds_then_four_then_eight_each_time() {
        let mut r = Retry::default();
        assert!(!r.is_due(1e9), "nothing failed, nothing to try");
        let mut now = 100.0;
        for wait in [2.0, 4.0, 8.0, 8.0, 8.0] {
            r.failed(now);
            assert!(!r.is_due(now) && !r.is_due(now + wait - 0.01));
            assert!(r.is_due(now + wait));
            now += wait;
            r.started();
            assert!(!r.is_due(now + 100.0), "one try at a time");
        }
        assert_eq!(r.tries(), 5);
        r.worked();
        r.failed(now);
        assert!(r.is_due(now + 2.0), "from the start again once it worked");
        assert!(
            r.is_due(now - 50.0),
            "a clock that went back is not waited out"
        );
    }
}
