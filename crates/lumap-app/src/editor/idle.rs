//! What the updater is told about the moment.
//!
//! The updater does nothing during a show or with a projector window open. A room that is
//! always on is always live with its window open, so it would never hear of an update. While
//! the ambient scene has been on the wall, untouched, for [`QUIET`], nobody is performing: the
//! updater may look for an update and fetch it then. Installing still always asks.

use super::LumapApp;
use crate::update::flow::Moment;
use std::time::Instant;

/// How long the ambient scene has to have been on, untouched, before the updater may work.
pub const QUIET: f64 = 600.0;

impl LumapApp {
    /// True while the room only idles: the ambient scene on and untouched for [`QUIET`], and
    /// nothing being recorded.
    pub(super) fn room_idles(&self) -> bool {
        !self.record.active() && self.editor.ambient_untouched_for() >= QUIET
    }

    /// The moment as the updater should see it.
    pub(super) fn update_moment(&self, now: Instant) -> Moment {
        let idle = self.room_idles();
        self.updater.moment(
            self.on_air() && !idle,
            !self.editor.open_outputs.is_empty() && !idle,
            now,
        )
    }
}
