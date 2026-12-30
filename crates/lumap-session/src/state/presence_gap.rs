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
use lumap_core::camera_gap_night::{
    CameraFeedState, ZoneFrameGate, CAMERA_GONE_SECS, ZONE_SETTLE_SECS,
};

/// Seconds without a picture after which the scene is drawn as if presence were off.
pub const GONE_SECS: f64 = CAMERA_GONE_SECS;
/// Seconds the first pictures after a gap are looked at but not read.
pub const SETTLE_SECS: f64 = ZONE_SETTLE_SECS;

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
                // No camera yet: presence decides nothing, as before.
                return false;
            }
            self.settle_until = None;
            let since = *self.since.get_or_insert(now);
            self.gone = now - since >= GONE_SECS;
            return true;
        }
        if self.since.take().is_some() {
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
        self.since.is_some() || self.settle_until.is_some()
    }

    /// True while no pictures come, before the first ones back settle.
    #[must_use]
    pub const fn away(&self) -> bool {
        self.since.is_some()
    }

    /// True once the pictures have been away long enough that the scene is run by hand.
    #[must_use]
    pub const fn gone(&self) -> bool {
        self.gone
    }

    /// Seconds elapsed since pictures stopped while in a gap, if currently in one.
    #[must_use]
    pub fn elapsed_secs(&self, now: f64) -> Option<f64> {
        let since = self.since?;
        if now.is_finite() && since.is_finite() {
            Some((now - since).max(0.0))
        } else {
            Some(0.0)
        }
    }

    /// Seconds remaining in the post-gap settle window, if settling.
    #[must_use]
    pub fn settle_remaining_secs(&self, now: f64) -> Option<f64> {
        let until = self.settle_until?;
        if now.is_finite() && until.is_finite() {
            Some((until - now).max(0.0))
        } else {
            Some(0.0)
        }
    }

    /// Current [`CameraFeedState`] at `now` for presence card wording and tooltips.
    #[must_use]
    pub fn feed_state(&self, now: f64, seeing: bool) -> CameraFeedState {
        if let Some(elapsed_secs) = self.elapsed_secs(now) {
            CameraFeedState::Gap { elapsed_secs }
        } else if let Some(remaining_secs) = self.settle_remaining_secs(now) {
            CameraFeedState::Settling { remaining_secs }
        } else if seeing || self.had_picture {
            CameraFeedState::Live
        } else {
            CameraFeedState::NoCamera
        }
    }
}

/// How long ago, for a person: whole minutes, then whole hours.
fn in_words(seconds: f64) -> String {
    let minutes = (seconds / 60.0).floor();
    if minutes >= 60.0 {
        format!("{:.0} h ago", (minutes / 60.0).floor())
    } else if minutes >= 1.0 {
        format!("{minutes:.0} min ago")
    } else {
        "less than a minute ago".to_string()
    }
}

impl Editor {
    /// True while a gap in the camera's pictures holds presence (not yet gone for good): the
    /// empty minutes stand where they were instead of starting again.
    #[must_use]
    pub fn presence_held_through_gap(&self) -> bool {
        self.presence.gap.unknown() && !self.presence.gap.gone()
    }

    /// True while camera pictures are missing or settling after reconnect (including long gaps).
    #[must_use]
    pub(crate) fn presence_gap_unknown(&self) -> bool {
        self.presence.gap.unknown()
    }

    /// True once the camera has been away so long that the scene is drawn as if presence
    /// were off.
    #[must_use]
    pub fn presence_camera_gone(&self) -> bool {
        self.presence.gap.gone()
    }

    /// Current [`CameraFeedState`] at `now` for presence card copy and hover tooltips.
    #[must_use]
    pub fn presence_feed_state(&self, now: f64) -> CameraFeedState {
        if self.presence.gap.away() || self.presence.gap.settle_remaining_secs(now).is_some() {
            return self.presence.gap.feed_state(now, self.presence.seeing);
        }
        if !self.project.ambient.presence.enabled && self.zone_gap_held_at(now) {
            return self.presence.zone_gap.feed_state(now);
        }
        self.presence.gap.feed_state(now, self.presence.seeing)
    }

    /// Feeds one camera-zone frame when presence is off, holding reconnect triggers through the
    /// settle window via [`lumap_core::camera_gap_night::ZoneGapGuard`].
    pub fn feed_zone_frame(
        &mut self,
        now: f64,
        zones_active: bool,
        has_frame: bool,
    ) -> ZoneFrameGate {
        self.presence.zone_gap_now = Some(now);
        self.presence.zone_gap.feed(now, zones_active, has_frame)
    }

    /// True while a zone-only camera feed is in a gap or settling after reconnect.
    #[must_use]
    pub fn zone_gap_held(&self) -> bool {
        let now = self
            .presence
            .zone_gap_now
            .unwrap_or_else(|| self.sources.time());
        self.zone_gap_held_at(now)
    }

    fn zone_gap_held_at(&self, now: f64) -> bool {
        self.presence.zone_gap.feed_state(now).is_held()
    }

    /// Advances any active post-gap return fade toward the live presence output level.
    pub(super) fn step_return_fade(&mut self, now: f64) {
        if !self.presence.return_fade.is_fading() {
            self.presence.return_fade_last = Some(now);
            return;
        }
        let dt =
            self.presence
                .return_fade_last
                .map_or(0.0, |prev| if now >= prev { now - prev } else { 0.0 });
        self.presence.return_fade_last = Some(now);
        let underlying = self.ambient.presence_output().shown_level();
        // If someone walked in and the underlying level rose above the fade, hand over smoothly.
        if underlying > self.presence.return_fade.level() + 1e-4 {
            self.presence
                .return_fade
                .start(underlying, underlying, 0.05);
            return;
        }
        let before = self.presence.return_fade.level();
        let after = self.presence.return_fade.step(dt);
        if (after - before).abs() > 1e-9 {
            self.presence.moved = true;
        }
    }

    /// What a held presence says at `now`: when somebody was last seen, and why the camera
    /// cannot tell. `None` while it can, and when there is no camera to wait for: "I cannot
    /// see" is never said as "empty".
    #[must_use]
    pub fn presence_held_line(&self, now: f64) -> Option<String> {
        let room = &self.presence;
        let why = if room.gap.away() {
            "The camera's picture has stopped."
        } else if room.cannot_see && room.paused {
            "The camera's picture is too dark to judge."
        } else {
            return None;
        };
        let seen = room.last_seen.map_or_else(
            || "Nobody seen yet.".to_string(),
            |at| format!("Last seen {}.", in_words(now - at)),
        );
        let then = if room.gap.gone() {
            " The scene is on as you set it until the camera is back."
        } else {
            " Holding the room as it was."
        };
        Some(format!("{seen} {why}{then}"))
    }

    /// Steps the gap rule for this frame; true when it held presence still (and `feed_presence`
    /// has nothing more to do).
    pub(super) fn hold_presence_through_gap(&mut self, now: f64, picture: bool) -> bool {
        let wanted = self.project.ambient.presence.enabled && self.presence_wants_camera();
        let was_gone = self.presence.gap.gone();
        let before = self.presence_look().shown_level();
        let held = self.presence.gap.hold(now, wanted, picture);
        if was_gone && !self.presence.gap.gone() {
            // Camera returned after a long gap: ramp smoothly from the held lit level down to
            // the underlying presence level instead of snapping dark in one frame.
            let target = self.ambient.presence_output().shown_level();
            let fade_secs = self.project.ambient.presence.fade_secs.max(1.0);
            if (target - before).abs() > 1e-4 {
                self.presence.return_fade.start(before, target, fade_secs);
                self.presence.return_fade_last = Some(now);
                self.presence.moved = true;
            }
        }
        if (self.presence_look().shown_level() - before).abs() > 0.0 {
            // Gone for good, or back: the scene is drawn differently.
            self.presence.moved = true;
        }
        if !held {
            return false;
        }
        self.step_return_fade(now);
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
