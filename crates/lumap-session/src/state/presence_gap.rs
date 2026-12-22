//! A gap in the camera's pictures: a phone webcam that lags or freezes, a network camera that
//! reconnects. Nobody arrives or leaves because the pictures stopped. While they are away the
//! room is unknown, neither empty nor full: presence, its empty minutes and the rules' quiet
//! room stand still, as for a camera busy with a scan. The first pictures back only settle (a
//! camera finding its exposure, a motion picture starting again shows motion nobody made) and
//! are not read. After that the room is read as before, so somebody who came in while the
//! camera was away still wakes it, once they have been seen for the usual time.
//!
//! A room is never left dark by a camera that has gone for good: after [`GONE_SECS`] without a
//! picture the scene is drawn as if presence were off (the room is run by hand), while presence
//! itself still holds what it last knew, so the rules hear nothing.

use super::Editor;

/// Seconds without a picture after which the scene is drawn as if presence were off.
pub const GONE_SECS: f64 = 30.0;
/// Seconds the first pictures after a gap are looked at but not read.
pub const SETTLE_SECS: f64 = 3.0;

/// Where presence stands with a gap in the camera's pictures.
#[derive(Debug, Clone, Default)]
pub struct PresenceGap {
    /// A picture has been read since presence last wanted the camera: from here on pictures
    /// that stop are a gap, not a room with no camera at all.
    had_picture: bool,
    /// When the pictures stopped, while they are away.
    since: Option<f64>,
    /// Until when the pictures that came back only settle.
    settle_until: Option<f64>,
    /// The pictures have been away for [`GONE_SECS`] or more.
    gone: bool,
    /// lumap started in the night: until the first picture the room is as unknown as in a gap,
    /// and stays dark ([`Editor::start_presence_dark`]).
    waits: bool,
}

impl PresenceGap {
    /// Takes the time, whether presence wants the camera, and whether a picture came this
    /// frame. True when presence must hold still now (a gap, or pictures settling after one).
    pub fn hold(&mut self, now: f64, wanted: bool, picture: bool) -> bool {
        if !wanted || !now.is_finite() {
            *self = Self::default();
            return false;
        }
        if !picture {
            if !self.had_picture {
                // No camera yet: presence decides nothing, unless the room started dark.
                return self.waits;
            }
            self.settle_until = None;
            let since = *self.since.get_or_insert(now);
            self.gone = now - since >= GONE_SECS;
            return true;
        }
        let waited = std::mem::take(&mut self.waits);
        if self.since.take().is_some() || waited {
            self.settle_until = Some(now + SETTLE_SECS);
        }
        self.gone = false;
        self.had_picture = true;
        if self.settle_until.is_some_and(|until| now < until) {
            return true;
        }
        self.settle_until = None;
        false
    }

    /// True while the pictures are away or settling: what presence knows is held.
    #[must_use]
    pub const fn unknown(&self) -> bool {
        self.since.is_some() || self.settle_until.is_some() || self.waits
    }

    /// True once the pictures have been away long enough that the scene is run by hand.
    #[must_use]
    pub const fn gone(&self) -> bool {
        self.gone
    }
}

impl Editor {
    /// lumap came back by itself in the night's hours, or before it knows the hour: presence
    /// starts `Dark` and stays so until the camera sees somebody by the usual rules. By day it
    /// starts as always. True when it starts dark. (A test build knows no hour until it holds a
    /// clock, so its tests are the same at night.)
    pub(in crate::state) fn start_presence_dark(&mut self) -> bool {
        let no_clock = crate::folders::TEST_SANDBOX && self.fixed_clock_secs.is_none();
        let night = &self.project.night_mode;
        let by_day = self.known_hour().is_some_and(|h| !night.in_night_hours(h));
        if !self.project.ambient.presence.enabled || no_clock || by_day {
            return false;
        }
        self.ambient.restart_presence(true);
        self.presence.gap.waits = true;
        self.presence.started_dark_at = Some(self.wall_utc_secs());
        true
    }

    /// The dark start is over (it is day after all, or the room was lit): presence starts as
    /// always, with a room that is not empty.
    pub(in crate::state) fn start_presence_by_day(&mut self) {
        self.ambient.restart_presence(false);
        self.presence.gap.waits = false;
        self.presence.started_dark_at = None;
    }

    /// True while a room that started dark has seen nobody and nobody has lit it.
    pub(in crate::state) fn room_started_dark(&self) -> bool {
        self.presence.gap.waits || self.ambient.presence_starts_dark()
    }

    /// True when the room was taken over only since it started dark, and is dark still: a program
    /// may have asked for that, so it lights nothing until a person is here. One that stood from
    /// before the start lights the room as it did.
    pub(in crate::state) fn takeover_waits_for_a_person(&self) -> bool {
        let taken = self.presence.takeover.as_ref();
        self.room_started_dark()
            && taken
                .zip(self.presence.started_dark_at)
                .is_some_and(|(taken, at)| taken.started_unix_secs >= at)
    }

    /// True while a room that started dark still waits for the camera's first picture.
    pub(in crate::state) fn presence_waits_for_camera(&self) -> bool {
        self.presence.gap.waits
    }

    /// True while a gap in the camera's pictures holds presence (not yet gone for good): the
    /// empty minutes stand where they were instead of starting again.
    #[must_use]
    pub fn presence_held_through_gap(&self) -> bool {
        self.presence.gap.unknown() && !self.presence.gap.gone()
    }

    /// True once the camera has been away so long that the scene is drawn as if presence
    /// were off.
    #[must_use]
    pub fn presence_camera_gone(&self) -> bool {
        self.presence.gap.gone()
    }

    /// Steps the gap rule for this frame; true when it held presence still (and `feed_presence`
    /// has nothing more to do).
    pub(super) fn hold_presence_through_gap(&mut self, now: f64, picture: bool) -> bool {
        let wanted = self.project.ambient.presence.enabled && self.presence_wants_camera();
        let before = self.presence_look().shown_level();
        let held = self.presence.gap.hold(now, wanted, picture);
        if (self.presence_look().shown_level() - before).abs() > 0.0 {
            // Gone for good, or back: the scene is drawn differently.
            self.presence.moved = true;
        }
        if !held {
            return false;
        }
        self.presence.seeing = picture;
        self.presence.seeing_someone = false;
        self.presence.motion_at = None;
        self.pause_presence(now);
        true
    }
}

#[cfg(test)]
#[path = "presence_gap_tests.rs"]
mod tests;
