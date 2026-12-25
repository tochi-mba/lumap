//! Which local day it is for the Claude day limit: the spending day turns over at the
//! computer's local midnight, from the time zone the system says
//! (`lumap_sources::live_input::localtime`), never at UTC midnight.

use std::time::{SystemTime, UNIX_EPOCH};

/// Seconds since 1970 now.
fn unix_now() -> i64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |d| i64::try_from(d.as_secs()).unwrap_or(i64::MAX))
}

/// The local day (days since 1970-01-01 in local time) at `unix_secs`, in a zone
/// `utc_offset_secs` east of UTC: the Claude spending day turns over at local midnight.
#[must_use]
pub fn local_day(unix_secs: i64, utc_offset_secs: i32) -> u64 {
    u64::try_from(
        unix_secs
            .saturating_add(i64::from(utc_offset_secs))
            .div_euclid(86_400),
    )
    .unwrap_or(0)
}

/// Today's local day, or `None` while the system has not said its time zone yet (the spending
/// day then stays as it was rather than jump to the UTC day).
#[must_use]
pub fn current_local_day() -> Option<u64> {
    let now = unix_now();
    lumap_sources::live_input::localtime::zone().map(|z| local_day(now, z.offset_at(now)))
}

/// Today's local day for a fresh start: the zone when known, else the offset `kept` from the
/// last time lumap ran, else UTC.
#[must_use]
pub fn current_epoch_day_or(kept: Option<i32>) -> u64 {
    current_local_day().unwrap_or_else(|| local_day(unix_now(), kept.unwrap_or(0)))
}

/// Today's local day (see [`current_epoch_day_or`]), used for the daily spend reset.
#[must_use]
pub fn current_epoch_day() -> u64 {
    current_epoch_day_or(None)
}

/// Says which local day it is, `None` while that is not known (injected in tests).
pub type DayClock = std::sync::Arc<dyn Fn() -> Option<u64> + Send + Sync>;

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "assistant_day_tests.rs"]
mod tests;
