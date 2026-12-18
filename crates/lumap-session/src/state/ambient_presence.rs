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
use lumap_core::command::Actor;
use lumap_core::params::{ParamPatch, ParamValue};
use lumap_core::presence::{PresenceConfig, PresenceOutput, PresenceState};
use lumap_core::rules::{RuleAction, RuleEvent};

/// What the camera says about the room this frame.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct PresenceReading {
    /// How much moves over the whole picture, `0..=1` (negative marks *cannot see*).
    pub motion: f64,
    /// Where it moves, normalised `0..=1`.
    pub at: Option<[f64; 2]>,
}

impl PresenceReading {
    /// Marks a picture that was too dark to judge, which holds the last presence state.
    #[must_use]
    pub const fn cannot_see() -> Self {
        Self {
            motion: -1.0,
            at: None,
        }
    }

    /// True when the camera picture was too dark to judge.
    #[must_use]
    pub fn is_cannot_see(&self) -> bool {
        self.motion < 0.0
    }
}

/// Three-step sensitivity preset for room presence.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PresenceSensitivity {
    /// Ignores smaller movements (`motion_threshold = 0.12`).
    LessSensitive,
    /// Default sensitivity (`motion_threshold = 0.06`).
    Normal,
    /// Wakes on smaller movements (`motion_threshold = 0.03`).
    MoreSensitive,
}

impl PresenceSensitivity {
    /// Plain-English label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::LessSensitive => "Less sensitive",
            Self::Normal => "Normal",
            Self::MoreSensitive => "More sensitive",
        }
    }
}

/// Faint floor glow offered in `Dark` so the camera can still see whoever walks in.
pub const DARK_FLOOR_GLOW: f64 = 0.06;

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
#[allow(clippy::struct_excessive_bools)]
pub struct PresenceRoom {
    /// The camera sent a fresh reading this frame; `false`: presence is manual only.
    pub seeing: bool,
    /// The camera is busy with a scan or a check: everything stays as it was until it looks at
    /// the room again.
    pub paused: bool,
    /// True when the camera picture was too dark to judge (*cannot see*).
    pub cannot_see: bool,
    /// Live "I see someone" indicator: true when motion or another sign sees someone now.
    pub seeing_someone: bool,
    /// The manual override, while it holds.
    pub takeover: Option<Takeover>,
    /// The last whole minute of an empty spell sent to the rules.
    empty_minutes: u32,
    /// The state OSC feedback was last told.
    told: Option<PresenceState>,
    /// The drawn level changed since the show last looked (keeps the frames coming).
    moved: bool,
    /// Last accepted phone-remote bus sequence counted as a person sign.
    last_remote_seq: u64,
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
        let other_signs = self.other_presence_signs();
        let reading = reading.filter(|_| cfg.enabled);
        self.presence.seeing = reading.is_some();
        if reading.is_some_and(|r| r.is_cannot_see()) {
            self.presence.cannot_see = true;
            if !other_signs {
                self.presence.seeing_someone = false;
                self.pause_presence(now);
                return;
            }
        } else {
            self.presence.cannot_see = false;
        }
        self.presence.paused = false;
        let before = self.presence_look().shown_level();
        // No picture: ticked switched off, so the room is full and the quiet spell restarts.
        let used = PresenceConfig {
            enabled: reading.is_some(),
            ..cfg.clone()
        };
        let mut r = reading.unwrap_or_default();
        if r.is_cannot_see() {
            r = PresenceReading::default();
        }
        if other_signs && reading.is_some() {
            r.motion = r.motion.max(cfg.motion_threshold.max(0.25));
        }
        let active_thresh = if matches!(
            self.presence_state(),
            PresenceState::Resting | PresenceState::Dark
        ) {
            cfg.motion_threshold
        } else {
            cfg.stay_threshold.min(cfg.motion_threshold)
        };
        self.presence.seeing_someone =
            reading.is_some() && (other_signs || r.motion >= active_thresh);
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

    /// True when non-camera signs (hands, active game controller, or recent phone-remote input)
    /// show somebody is in the room.
    fn other_presence_signs(&mut self) -> bool {
        let hands = !self.hand_cursor.is_empty();
        let pad_active = |pad: &lumap_sources::live_input::gamepad::GamepadState| {
            pad.connected
                && (pad.buttons.0 != 0
                    || pad.left_x.hypot(pad.left_y) > 0.3
                    || pad.right_x.hypot(pad.right_y) > 0.3
                    || pad.lt > 50
                    || pad.rt > 50
                    || pad.touch.is_some())
        };
        let controller = pad_active(&self.game.gamepad_state)
            || self.game.pads.pads.iter().any(|p| pad_active(&p.state));
        let newest_remote = self
            .bus
            .audit
            .iter()
            .rev()
            .find(|a| a.accepted && a.actor == Actor::PhoneRemote)
            .map(|a| a.seq);
        let phone = newest_remote.is_some_and(|seq| seq > self.presence.last_remote_seq);
        if let Some(seq) = newest_remote {
            self.presence.last_remote_seq = self.presence.last_remote_seq.max(seq);
        }
        hands || controller || phone
    }

    /// Faint floor glow offered while the room is `Dark` so the camera can see whoever enters.
    #[must_use]
    pub fn dark_floor_glow(&self) -> f64 {
        let a = &self.project.ambient;
        if a.presence.enabled
            && self.presence.seeing
            && self.presence.takeover.is_none()
            && self.presence_state() == PresenceState::Dark
        {
            DARK_FLOOR_GLOW
        } else {
            0.0
        }
    }

    /// Maps the current presence thresholds to a coarse sensitivity preset.
    #[must_use]
    pub fn presence_sensitivity(&self) -> PresenceSensitivity {
        let t = self.project.ambient.presence.motion_threshold;
        if t >= 0.09 {
            PresenceSensitivity::LessSensitive
        } else if t <= 0.04 {
            PresenceSensitivity::MoreSensitive
        } else {
            PresenceSensitivity::Normal
        }
    }

    /// Applies one of the three presence sensitivity presets.
    pub fn set_presence_sensitivity(&mut self, s: PresenceSensitivity) {
        let (motion, stay) = match s {
            PresenceSensitivity::LessSensitive => (0.12, 0.06),
            PresenceSensitivity::Normal => (0.06, 0.03),
            PresenceSensitivity::MoreSensitive => (0.03, 0.015),
        };
        self.ambient_settings(|a| {
            a.presence.motion_threshold = motion;
            a.presence.stay_threshold = stay;
        });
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

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod extra_tests {
    use super::*;
    use lumap_core::command::{Command, CommandEnvelope};
    use lumap_core::geom::Vec2;
    use lumap_core::project::{demo_project, Piece};
    use std::sync::Arc;

    #[test]
    fn cannot_see_holds_last_state_and_other_signs_count_as_someone() {
        let mut p = demo_project();
        let surf = p.surfaces[0].id.clone();
        let src = p.sources[0].id.clone();
        p.ambient.pieces.push(Piece::new("art", &surf, &src));
        p.ambient.enabled = true;
        p.ambient.presence = PresenceConfig {
            enabled: true,
            rest_after_secs: 10.0,
            dark_after_secs: 25.0,
            wake_secs: 0.0,
            ..PresenceConfig::default()
        };
        let mut e = Editor::new(p, None);

        e.feed_presence(
            0.0,
            Some(PresenceReading {
                motion: 0.3,
                at: None,
            }),
        );
        assert!(e.presence.seeing_someone);
        e.feed_presence(12.0, Some(PresenceReading::default()));
        assert_eq!(e.presence_state(), PresenceState::Resting);
        assert!(!e.presence.seeing_someone);

        // Picture too dark to judge: holds Resting indefinitely rather than going Dark.
        e.feed_presence(40.0, Some(PresenceReading::cannot_see()));
        assert!(e.presence.cannot_see);
        assert_eq!(e.presence_state(), PresenceState::Resting);

        // Normal picture again -> reaches Dark, offering faint floor glow.
        e.feed_presence(70.0, Some(PresenceReading::default()));
        assert_eq!(e.presence_state(), PresenceState::Dark);
        assert!((e.dark_floor_glow() - DARK_FLOOR_GLOW).abs() < 1e-9);

        // Hands count as somebody too, waking the room.
        e.hand_cursor
            .insert("left".into(), (Vec2::new(0.5, 0.5), false));
        e.feed_presence(71.0, Some(PresenceReading::default()));
        assert!(e.presence.seeing_someone);
        assert_eq!(e.presence_state(), PresenceState::Greeting);
        assert_eq!(e.dark_floor_glow(), 0.0);
        e.hand_cursor.clear();

        // Phone remote action also counts as somebody there.
        let _ = e.dispatch(
            CommandEnvelope::new(Actor::PhoneRemote, Command::ToggleAmbient),
            72.0,
        );
        e.feed_presence(72.5, Some(PresenceReading::default()));
        assert!(e.presence.seeing_someone);

        // Controller button press also counts.
        e.game.gamepad_state.connected = true;
        e.game.gamepad_state.buttons.0 = 1;
        e.feed_presence(73.0, Some(PresenceReading::default()));
        assert!(e.presence.seeing_someone);
    }

    #[test]
    fn moving_look_over_expect_reaches_dark_without_false_wakes() {
        use lumap_vision::correspondence::Correspondence;
        use lumap_vision::expect::{Expect, ScanView, SHOWN_H, SHOWN_W};
        use lumap_vision::motion::MotionDetector;
        use lumap_vision::Gray;

        let mut p = demo_project();
        let surf = p.surfaces[0].id.clone();
        let src = p.sources[0].id.clone();
        p.ambient.pieces.push(Piece::new("art", &surf, &src));
        p.ambient.enabled = true;
        p.ambient.presence = PresenceConfig {
            enabled: true,
            rest_after_secs: 180.0,
            dark_after_secs: 900.0,
            wake_secs: 0.4,
            ..PresenceConfig::default()
        };
        let mut e = Editor::new(p, None);

        let mut proj = Vec::with_capacity((SHOWN_W * SHOWN_H) as usize);
        for y in 0..SHOWN_H {
            for x in 0..SHOWN_W {
                proj.push([x as f32 + 0.5, y as f32 + 0.5]);
            }
        }
        let scan = ScanView {
            corr: Arc::new(Correspondence {
                cam_w: SHOWN_W,
                cam_h: SHOWN_H,
                proj_w: SHOWN_W,
                proj_h: SHOWN_H,
                proj,
                confidence: vec![255; (SHOWN_W * SHOWN_H) as usize],
                band: Vec::new(),
            }),
            white: Arc::new(Gray::from_fn(SHOWN_W, SHOWN_H, |_, _| 210)),
            black: Arc::new(Gray::from_fn(SHOWN_W, SHOWN_H, |_, _| 25)),
        };
        let mut exp = Expect::new();
        exp.set_scan("left", scan.clone(), Some(1.5));
        let mut det = MotionDetector::new(SHOWN_W, SHOWN_H);

        let look = |t: f64| {
            Gray::from_fn(SHOWN_W, SHOWN_H, |x, _| {
                let cx = ((t * 0.5).sin() * 0.5 + 0.5) * f64::from(SHOWN_W);
                let d = (f64::from(x) - cx).abs();
                (35.0 + (1.0 - (d / 25.0).min(1.0)) * 200.0) as u8
            })
        };

        // Simulate 16 minutes at 2 Hz (every 0.5 s) with a moving look 1.5 s late and nobody there.
        for step in 0..=1920 {
            let t = f64::from(step) * 0.5;
            exp.push_shown("left", &look(t), t);
            let s_cam = look((t - 1.5).max(0.0));
            let cam = Gray::from_fn(SHOWN_W, SHOWN_H, |x, y| {
                let b = f64::from(scan.black.get(x, y));
                let w = f64::from(scan.white.get(x, y));
                let s = f64::from(s_cam.get(x, y)) / 255.0;
                (b + (w - b) * s).clamp(0.0, 255.0) as u8
            });
            let range = exp.observe(&cam, t);
            det.update_expected(&cam, range.as_ref(), t);
            let (energy, centre) = det.presence();
            e.feed_presence(
                t,
                Some(PresenceReading {
                    motion: energy,
                    at: centre.map(|c| [c.x, c.y]),
                }),
            );
        }
        assert_eq!(e.presence_state(), PresenceState::Dark);
    }
}
