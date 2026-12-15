//! Headless constants for lab concurrency guards.

use std::time::Duration;

/// Maximum duration a mutating lab request waits for an active person before returning `409`.
pub const BUSY_WAIT: Duration = Duration::from_secs(10);

/// Window after recent human input during which the presenter will not steal step/selection.
pub const NO_STEAL_WINDOW: Duration = Duration::from_secs(2);

/// How long after their last key or move a person whose caret is in a field still counts as
/// typing: the caret stays where it was long after they have gone.
pub const TYPING_WINDOW: Duration = Duration::from_secs(10);

/// How long without a key, a click or a move until nobody is at the editor: what they left open
/// or half done then holds nothing up any more, so the lab can always be reached again.
pub const AWAY: Duration = Duration::from_mins(2);

/// How long a scan the lab started waits when the camera sees nothing of the projector. It holds
/// the wall and the camera meanwhile, so with nobody to answer it stops by itself.
pub const ADVICE_WAIT: Duration = Duration::from_mins(2);
