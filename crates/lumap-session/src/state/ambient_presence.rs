//! Room presence and the manual override.
//!
//! Presence ([`lumap_core::presence`]) is fed the camera's motion over the whole picture, from
//! the stream the camera hub already has open (never a second one). It decides what the room
//! switch's "Auto Between Shows" does as people come and go: full while somebody is there, a
//! greeting when someone walks in, a dim clock-only rest when it is quiet, dark when it stays
//! empty, and a [`RuleEvent::RoomEmpty`] for each whole minute nobody is seen. Without a camera
//! (none set up, it will not open, or its pictures stopped coming) it decides nothing: the
//! room is run by hand.
//!
//! The manual override is the guardrail a smart home has: when a person changes the room by
//! hand (On Now or Off on the room switch, the brightness, an Atmosphere, `/ambient/...` from
//! a controller) the automation stops fighting them. Presence no longer dims or darkens, rules
//! may not change the ambient scene, and a scene that follows the clock stays at the hour it
//! was taken over at. It lasts until Resume Auto (the room switch back on Auto Between Shows,
//! `/ambient/resume`) or until the room has been empty for the configured time.

use super::ambient_studio::RoomMode;
use super::Editor;
use lumap_core::params::{ParamPatch, ParamValue};
use lumap_core::presence::{PresenceConfig, PresenceOutput, PresenceState};
use lumap_core::rules::{RuleAction, RuleEvent};

/// What the camera says about the room this frame.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PresenceReading {
    /// How much moves over the whole picture, `0..=1`.
    pub motion: f64,
    /// Where it moves, normalised `0..=1`.
    pub at: Option<[f64; 2]>,
}

/// The room taken over by hand.
#[derive(Debug, Clone, PartialEq)]
pub struct Takeover {
    /// The app clock at the last change by hand; the empty-room expiry counts from here.
    pub since: f64,
    /// What was done, in words.
    pub why: String,
    /// The hour of the day a scene that follows the clock is held at.
    pub hour: Option<f64>,
}

/// Presence's and the override's standing in the editor (not saved: a restart runs the room
/// automatically again).
#[derive(Debug, Clone, Default)]
pub struct PresenceRoom {
    /// The camera sent a fresh reading this frame; `false`: presence is manual only.
    pub seeing: bool,
    /// The camera is busy with a scan or a check: everything stays as it was until it looks at
    /// the room again.
    pub paused: bool,
    /// The manual override, while it holds.
    pub takeover: Option<Takeover>,
    /// The last whole minute of an empty spell sent to the rules.
    empty_minutes: u32,
    /// The state OSC feedback was last told.
    told: Option<PresenceState>,
    /// The drawn level changed since the show last looked (keeps the frames coming).
    moved: bool,
}

/// The most empty minutes caught up in one frame (a long stall does not flood the rules).
const MAX_CATCH_UP_MINUTES: u32 = 1440;

/// Whether a change to `address` (an `/ambient/...` parameter or command) is the room changed
/// by hand: the scene, its brightness, on or off. Presence settings, the sound and the
/// override's own commands are not.
#[must_use]
pub fn takes_over(address: &str) -> bool {
    let Some(rest) = address.strip_prefix("/ambient/") else {
        return false;
    };
    let first = rest.split('/').next().unwrap_or_default();
    !matches!(
        first,
        "presence" | "resume" | "override" | "sound" | "sound_level" | "active" | "check_position"
    )
}

/// Whether a command changes the room by hand when a person sends it (and so is refused to a
/// rule while the room is taken over).
#[must_use]
pub fn command_takes_over(command: &lumap_core::command::Command) -> bool {
    use lumap_core::command::Command;
    match command {
        Command::SetAmbientEnabled { .. }
        | Command::ShowAmbient { .. }
        | Command::ToggleAmbient
        | Command::ApplyAtmosphere { .. } => true,
        Command::SetParam { address, .. } => takes_over(address),
        _ => false,
    }
}

impl Editor {
    /// True while presence wants the camera's motion: switched on, with a scene to rest.
    #[must_use]
    pub fn presence_wants_camera(&self) -> bool {
        let a = &self.project.ambient;
        a.presence.enabled && !a.pieces.is_empty()
    }

    /// What presence does to the ambient scene now: nothing while the room is taken over by
    /// hand, or while presence is off or has no camera.
    #[must_use]
    pub fn presence_look(&self) -> PresenceOutput {
        if self.presence.takeover.is_some() {
            PresenceOutput::default()
        } else {
            self.ambient.presence_output()
        }
    }

    /// The badge's word: Active, Greeting, Resting or Dark.
    #[must_use]
    pub fn presence_state(&self) -> PresenceState {
        self.ambient.presence_output().state
    }

    /// Moves presence to `now` with this frame's camera `reading`; `None` when there is no
    /// fresh picture, which leaves the room to be run by hand. Sends the empty-room minutes
    /// to the rules and ends an override once the room has been empty long enough.
    pub fn feed_presence(&mut self, now: f64, reading: Option<PresenceReading>) {
        let cfg = self.project.ambient.presence.clone();
        let reading = reading.filter(|_| cfg.enabled);
        self.presence.seeing = reading.is_some();
        self.presence.paused = false;
        let before = self.presence_look().shown_level();
        // No picture: ticked switched off, so the room is full and the quiet spell restarts.
        let used = PresenceConfig {
            enabled: reading.is_some(),
            ..cfg.clone()
        };
        let r = reading.unwrap_or_default();
        let out = self.ambient.tick_presence(now, r.motion, r.at, &used);
        if (self.presence_look().shown_level() - before).abs() > 0.0 {
            self.presence.moved = true;
        }
        if self.presence.told != Some(out.state) {
            self.presence.told = Some(out.state);
            self.send_feedback(
                "/ambient/presence/state",
                ParamValue::Text(out.state.name().into()),
            );
        }
        if reading.is_none() {
            self.presence.empty_minutes = 0;
            return;
        }
        let quiet = self.ambient.presence_quiet_for(now);
        self.room_empty_minutes(quiet, now);
        if let Some(t) = &self.presence.takeover {
            let empty_for = quiet.min(now - t.since);
            if cfg.override_expiry_secs > 0.0 && empty_for >= cfg.override_expiry_secs {
                self.resume_auto();
                self.status =
                    "Nobody in the room: manual override ended, automation resumed.".into();
            }
        }
    }

    /// The camera is there and busy with something else at `now` (a scan, a position check):
    /// presence, the empty minutes and an override's wait stand still. Only a camera that is
    /// gone starts them again ([`Self::feed_presence`] with nothing).
    pub fn pause_presence(&mut self, now: f64) {
        self.presence.paused = true;
        self.ambient.pause_presence(now);
    }

    /// True once since the last call when presence changed how bright the scene is drawn.
    pub fn presence_moved(&mut self) -> bool {
        std::mem::take(&mut self.presence.moved)
    }

    /// One [`RuleEvent::RoomEmpty`] for each whole minute of the empty spell not sent yet.
    fn room_empty_minutes(&mut self, quiet: f64, now: f64) {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let minutes = (quiet / 60.0).floor().clamp(0.0, f64::from(u32::MAX - 1)) as u32;
        if minutes < self.presence.empty_minutes {
            // Somebody came: a new spell starts.
            self.presence.empty_minutes = minutes;
        }
        self.presence.empty_minutes = self
            .presence
            .empty_minutes
            .max(minutes.saturating_sub(MAX_CATCH_UP_MINUTES));
        while self.presence.empty_minutes < minutes {
            self.presence.empty_minutes += 1;
            let minutes = self.presence.empty_minutes;
            // One minute at a time, so a rule fires at the crossing of its own minute.
            let from = minutes - 1;
            self.dispatch_rule_event(RuleEvent::RoomEmpty { minutes, from }, now);
        }
    }

    /// True when something automatic changes the ambient scene, so a change by hand has
    /// something to hold off: presence, pieces with hours, or a rule with an ambient action.
    #[must_use]
    pub fn automation_watches_ambient(&self) -> bool {
        let a = &self.project.ambient;
        a.presence.enabled
            || a.follows_the_clock()
            || self
                .project
                .rules
                .iter()
                .filter(|r| r.enabled)
                .flat_map(|r| &r.actions)
                .any(|action| match action {
                    RuleAction::Ambient { .. } | RuleAction::AmbientPreset { .. } => true,
                    RuleAction::Param { address, .. } => takes_over(address),
                    _ => false,
                })
    }

    /// The room was changed by hand (`why`, in words): the override starts, or its empty-room
    /// wait starts again. A rule's own changes are not a hand, and with no automation to hold
    /// off there is nothing to override. Returns whether it holds.
    pub fn take_over(&mut self, why: &str) -> bool {
        if self.rule_is_acting() || !self.automation_watches_ambient() {
            return false;
        }
        let now = self.sources.time();
        let fresh = self.presence.takeover.is_none();
        let hour = self.ambient_time;
        let t = self.presence.takeover.get_or_insert_with(|| Takeover {
            since: now,
            why: String::new(),
            hour,
        });
        t.since = now;
        t.why = why.to_string();
        if fresh {
            self.send_feedback("/ambient/override", ParamValue::Bool(true));
            self.invalidate_frame_scenes();
        }
        true
    }

    /// Ends the override without touching the switch. Returns whether there was one.
    pub(super) fn release_takeover(&mut self) -> bool {
        if self.presence.takeover.take().is_none() {
            return false;
        }
        self.send_feedback("/ambient/override", ParamValue::Bool(false));
        self.invalidate_frame_scenes();
        true
    }

    /// Resume Auto: the override ends and the room switch goes back to Auto Between Shows, so
    /// presence, the clock and the rules run the room again. Returns whether anything changed.
    pub fn resume_auto(&mut self) -> bool {
        let had = self.presence.takeover.is_some();
        // The switch on Auto releases the override itself.
        let switched = self.set_room_mode(RoomMode::Auto);
        let released = self.release_takeover() || had;
        if switched || released {
            self.status = "Automation resumed: the room runs by itself again.".into();
        }
        switched || released
    }

    /// The override's line for the room switch, while it holds.
    #[must_use]
    pub fn takeover_line(&self) -> Option<String> {
        let t = self.presence.takeover.as_ref()?;
        let expiry = self.project.ambient.presence.override_expiry_secs;
        let ends = if self.presence.seeing && expiry > 0.0 {
            format!(
                " It ends by itself after {:.0} min with nobody in the room.",
                (expiry / 60.0).ceil()
            )
        } else {
            String::new()
        };
        Some(format!(
            "Manual override active -- automation paused ({}).{ends}",
            t.why
        ))
    }

    fn send_feedback(&self, address: &str, value: ParamValue) {
        if let (Some(fb), Ok(address)) = (&self.feedback, address.parse()) {
            fb.send(&ParamPatch { address, value });
        }
    }
}

#[cfg(test)]
#[path = "ambient_presence_tests.rs"]
mod tests;
