//! Headless constants for lab concurrency guards.

use std::time::Duration;

/// Maximum duration a mutating lab request waits for an active person before returning `409`.
pub const BUSY_WAIT: Duration = Duration::from_secs(10);

/// Window after recent human input during which the presenter will not steal step/selection.
pub const NO_STEAL_WINDOW: Duration = Duration::from_secs(2);
