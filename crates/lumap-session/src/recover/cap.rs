//! How often lumap may start itself again: at most [`MOST_RESTARTS`] times in
//! [`RESTART_WINDOW`] seconds, counted from the times the earlier restarts wrote into the
//! arguments (`--resumed-at`, `--resumed-before`).

use super::{last, BEFORE};
use std::ffi::OsString;

/// The most times lumap starts itself again within [`RESTART_WINDOW`].
pub const MOST_RESTARTS: usize = 3;
/// Seconds over which [`MOST_RESTARTS`] are counted: half an hour.
pub const RESTART_WINDOW: u64 = 30 * 60;

/// What is written to the log when lumap will not start itself again: how often it already
/// did, and why one more time would not help.
#[must_use]
pub fn not_again_sentence(why: &str) -> String {
    format!(
        "lumap is not starting itself again: {why}, and it has already started itself again \
         {MOST_RESTARTS} times in the last {} minutes, so starting again is not curing it. \
         Start lumap yourself; if this keeps happening, update the graphics driver or try \
         another graphics card.",
        RESTART_WINDOW / 60
    )
}

/// When these arguments say lumap restarted itself: the last time and the ones before it.
pub fn restarts(args: &[OsString]) -> Vec<u64> {
    let joined = format!("{BEFORE}=");
    let mut times: Vec<u64> = args
        .iter()
        .enumerate()
        .filter_map(|(i, a)| {
            let a = a.to_str()?;
            a.strip_prefix(joined.as_str())
                .or_else(|| (a == BEFORE).then(|| args.get(i + 1)?.to_str()).flatten())
        })
        .flat_map(|list| list.split(',').filter_map(|t| t.trim().parse().ok()))
        .collect();
    times.extend(last(args));
    times.sort_unstable();
    times.dedup();
    times
}

/// The restarts among `times` within [`RESTART_WINDOW`] before `now`.
pub(super) fn recent(times: &[u64], now: u64) -> Vec<u64> {
    times
        .iter()
        .copied()
        .filter(|&t| t <= now && now - t < RESTART_WINDOW)
        .collect()
}

/// True when lumap has already restarted itself [`MOST_RESTARTS`] times within
/// [`RESTART_WINDOW`] before `now`, by the times in `args`: it does not again.
pub fn too_many(args: &[OsString], now: u64) -> bool {
    recent(&restarts(args), now).len() >= MOST_RESTARTS
}

#[cfg(test)]
mod tests {
    use super::super::{args, may, Resume, AT};
    use super::*;

    fn os(args: &[&str]) -> Vec<OsString> {
        args.iter().map(OsString::from).collect()
    }

    #[test]
    fn three_restarts_in_half_an_hour_and_lumap_stops_starting_itself() {
        let quiet = Resume::default();
        // A panic two minutes after each start: every restart is past the one-a-minute rule.
        let mut now = 10_000;
        let mut running = os(&["show.toml"]);
        let mut restarted = 0;
        while !too_many(&running, now) {
            assert!(may(last(&running), now), "one a minute still holds");
            running = args(&running, &quiet, now);
            restarted += 1;
            now += 120;
            assert!(restarted <= MOST_RESTARTS, "{running:?}");
        }
        assert_eq!(restarted, MOST_RESTARTS);
        assert_eq!(restarts(&running), vec![10_000, 10_120, 10_240]);
        // Half an hour after the first, one more is allowed again.
        assert!(!too_many(&running, 10_000 + RESTART_WINDOW));
        // Restarts older than the window are dropped from the arguments.
        let later = args(&running, &quiet, 10_000 + RESTART_WINDOW);
        assert_eq!(
            restarts(&later),
            vec![10_120, 10_240, 10_000 + RESTART_WINDOW]
        );
        // Written as two words by hand, it is read the same.
        assert_eq!(restarts(&os(&[BEFORE, "5,6", AT, "7"])), vec![5, 6, 7]);
        let said = not_again_sentence("the graphics card stopped answering");
        assert!(
            said.starts_with("lumap is not starting itself again"),
            "{said}"
        );
        assert!(said.contains("3 times in the last 30 minutes"), "{said}");
    }
}
