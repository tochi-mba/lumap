//! Room presence and the manual override.
//!
//! Presence ([`lumap_core::presence`]) is fed the camera's motion over the whole picture, from
//! the stream the camera hub already has open (never a second one). It decides what the room
//! switch's "Auto Between Shows" does as people come and go: full while somebody is there, a
//! greeting when someone walks in, a dim clock-only rest when it is quiet, dark when it stays
//! empty, and a [`RuleEvent::RoomEmpty`] for each whole minute nobody is seen. Without a camera
//! (none set up, or it will not open) it decides nothing: the room is run by hand. Pictures
//! that stop after presence has had some are a gap ([`gap`]): nobody arrives or leaves.
//!
//! The manual override is the guardrail a smart home has: when a person changes the room by
//! hand (On Now or Off on the room switch, the brightness, an Atmosphere, `/ambient/...` from
//! a controller) the automation stops fighting them. Presence no longer dims or darkens, rules
//! may not change the ambient scene, and the room clock never freezes: a bare brightness change
//! keeps the day moving, while a scene change pins the pieces chosen at that moment. It lasts
//! until the next part of the day (or for 2 hours, or until Resume Auto) or until the room has
//! been empty for the configured time, and persists across restarts.

use super::ambient_studio::RoomMode;
use super::Editor;
use lumap_core::companion::places::{resolve_pin, resolve_place, room_surfaces, Unclear};
use lumap_core::params::{ParamPatch, ParamValue};
use lumap_core::presence::{PresenceConfig, PresenceOutput, PresenceState};
use lumap_core::rules::{RuleAction, RuleEvent};
use lumap_sources::companion::{CompanionBubbleSource, CompanionFrameSource};
use lumap_sources::status::canvas::{Canvas, Ink};
use lumap_sources::{Frame, FrameSource};
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::{Arc, Mutex, PoisonError};

#[path = "presence_gap.rs"]
pub mod gap;

/// Duration of the companion's crisp pointing ray (seconds).
pub const POINTING_RAY_SECS: f64 = 2.0;

/// Thin 2 s pointing ray from the companion's hand to a target surface, piece, or pin.
#[derive(Debug, Clone, PartialEq)]
pub struct PointingRay {
    /// Normalised start `[x, y]` at the companion's hand on the projector.
    pub from: [f32; 2],
    /// Normalised end `[x, y]` at the target surface, piece, or pin on the projector.
    pub to: [f32; 2],
    /// Human label of the target being pointed at.
    pub target_label: String,
    /// Projector output id where the ray is drawn.
    pub projector: String,
    /// Session clock seconds when pointing started.
    pub started_at: f64,
    /// Session clock seconds when pointing expires (`started_at + 2.0`).
    pub expires_at: f64,
}

impl PointingRay {
    /// Normalised `[x, y, w, h]` projector bounding box covering both endpoints.
    #[must_use]
    pub fn bounding_rect(&self) -> [f32; 4] {
        let pad = 0.025_f32;
        let x0 = (self.from[0].min(self.to[0]) - pad).clamp(0.0, 0.94);
        let y0 = (self.from[1].min(self.to[1]) - pad).clamp(0.0, 0.96);
        let x1 = (self.from[0].max(self.to[0]) + pad).clamp(x0 + 0.06, 1.0);
        let y1 = (self.from[1].max(self.to[1]) + pad).clamp(y0 + 0.04, 1.0);
        [x0, y0, x1 - x0, y1 - y0]
    }
}

/// Wrapper around [`CompanionFrameSource`] that dims face light immediately when someone steps
/// in front of the companion and draws a hand glow while pointing.
pub(super) struct CompanionFaceOverlaySource {
    inner: CompanionFrameSource,
    face_light: Arc<AtomicU32>,
    pointing: Arc<Mutex<Option<PointingRay>>>,
}

impl CompanionFaceOverlaySource {
    pub(super) fn new(
        inner: CompanionFrameSource,
        face_light: Arc<AtomicU32>,
        pointing: Arc<Mutex<Option<PointingRay>>>,
    ) -> Self {
        Self {
            inner,
            face_light,
            pointing,
        }
    }
}

impl FrameSource for CompanionFaceOverlaySource {
    fn frame(&mut self, t: f64) -> Option<Arc<Frame>> {
        let base = self.inner.frame(t)?;
        let light = f32::from_bits(self.face_light.load(Ordering::Relaxed)).clamp(0.10, 1.0);
        let ray = self
            .pointing
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
            .filter(|r| t < r.expires_at);
        if light >= 0.99 && ray.is_none() {
            return Some(base);
        }
        let mut rgba = base.rgba.clone();
        if light < 0.99 {
            for px in rgba.chunks_exact_mut(4) {
                px[0] = (f32::from(px[0]) * light).round().clamp(0.0, 255.0) as u8;
                px[1] = (f32::from(px[1]) * light).round().clamp(0.0, 255.0) as u8;
                px[2] = (f32::from(px[2]) * light).round().clamp(0.0, 255.0) as u8;
            }
        }
        if let Some(ray) = ray {
            let side = if ray.to[0] >= ray.from[0] { 0.88 } else { 0.12 };
            let (hx, hy) = (
                (base.width as f32 * side) as i32,
                (base.height as f32 * 0.56) as i32,
            );
            for dy in -6..=6_i32 {
                for dx in -6..=6_i32 {
                    if dx * dx + dy * dy <= 36 {
                        let px = (hx + dx).clamp(0, base.width as i32 - 1) as u32;
                        let py = (hy + dy).clamp(0, base.height as i32 - 1) as u32;
                        let idx = (py as usize * base.width as usize + px as usize) * 4;
                        rgba[idx..idx + 4].copy_from_slice(&[160, 240, 255, 230]);
                    }
                }
            }
        }
        Some(Arc::new(Frame {
            width: base.width,
            height: base.height,
            rgba,
        }))
    }
    fn is_live(&self) -> bool {
        self.inner.is_live()
    }
    fn rests(&self) -> bool {
        self.inner.rests()
    }
}

/// Wrapper around [`CompanionBubbleSource`] that draws the crisp thin 2 s pointing ray when no
/// speech bubble occupies that surface.
pub(super) struct CompanionBubbleOverlaySource {
    inner: CompanionBubbleSource,
    pointing: Arc<Mutex<Option<PointingRay>>>,
}

impl CompanionBubbleOverlaySource {
    pub(super) fn new(
        inner: CompanionBubbleSource,
        pointing: Arc<Mutex<Option<PointingRay>>>,
    ) -> Self {
        Self { inner, pointing }
    }
}

impl FrameSource for CompanionBubbleOverlaySource {
    fn frame(&mut self, t: f64) -> Option<Arc<Frame>> {
        if let Some(frame) = self.inner.frame(t) {
            if frame.width > 1 && frame.height > 1 {
                return Some(frame);
            }
        }
        let ray = self
            .pointing
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
            .filter(|r| t < r.expires_at)?;
        let rect = ray.bounding_rect();
        let (w, h) = (480_u32, 270_u32);
        let mut canvas = Canvas::new(w, h);
        let to_px = |p: [f32; 2]| -> (f32, f32) {
            (
                ((p[0] - rect[0]) / rect[2].max(0.01) * w as f32).clamp(4.0, w as f32 - 4.0),
                ((p[1] - rect[1]) / rect[3].max(0.01) * h as f32).clamp(4.0, h as f32 - 4.0),
            )
        };
        let (a, b) = (to_px(ray.from), to_px(ray.to));
        let fade = ((ray.expires_at - t) / 0.35).clamp(0.0, 1.0) as f32;
        let ink = Ink::new([0.55, 0.94, 1.0], 0.90 * fade).glow(0.45, 7.0);
        canvas.line(a, b, 2.6, ink);
        canvas.disc(a.0, a.1, 4.5, ink);
        canvas.ring(b.0, b.1, 9.0, 2.2, ink);
        Some(Arc::new(canvas.into_frame(0.88)))
    }
    fn is_live(&self) -> bool {
        self.inner.is_live()
    }
    fn rests(&self) -> bool {
        self.inner.rests()
    }
}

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

pub use super::ambient_atmosphere::{TakeoverEnd, TakeoverKind, TakeoverView};

/// The room taken over by hand.
#[derive(Debug, Clone, PartialEq)]
pub struct Takeover {
    /// The app clock at the last change by hand; the empty-room expiry counts from here.
    pub since: f64,
    /// What was done, in words.
    pub why: String,
    /// What was changed (brightness, scene, or off).
    pub kind: TakeoverKind,
    /// Brightness before a hand touch when brightness was also adjusted on top of a Scene/Off override.
    pub previous_level: Option<f64>,
    /// How this override ends.
    pub end: TakeoverEnd,
    /// Name of the upcoming day part when `end == TakeoverEnd::UntilNextPart`.
    pub until_part: String,
    /// UTC Unix seconds when `UntilNextPart` or `ForTwoHours` expires.
    pub until_unix_secs: Option<f64>,
    /// UTC Unix seconds when the override started.
    pub started_unix_secs: f64,
}

/// Presence's standing and the manual override in the editor.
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
    /// Normalised camera coordinate `[x, y]` of the latest room motion when `seeing_someone` is true.
    pub motion_at: Option<[f64; 2]>,
    /// The manual override, while it holds.
    pub takeover: Option<Takeover>,
    /// The last whole minute of an empty spell sent to the rules.
    pub(crate) empty_minutes: u32,
    /// The state OSC feedback was last told.
    told: Option<PresenceState>,
    /// The drawn level changed since the show last looked (keeps the frames coming).
    moved: bool,
    /// The phone touches ([`Editor::phone_touches`]) already counted as a person sign.
    last_phone_touch: u64,
    /// Whether `ambient-override.toml` has been checked for this session.
    pub(super) hydrated: bool,
    /// Last seen `project.ambient.level` when no override held (helps detect controller brightness changes).
    pub(super) last_level: Option<f64>,
    /// A gap in the camera's pictures, which never counts as anybody arriving or leaving.
    gap: gap::PresenceGap,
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
        "presence"
            | "resume"
            | "override"
            | "sound"
            | "sound_level"
            | "active"
            | "check_position"
            | "quiet"
            | "friends"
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
    /// True while presence wants the camera's motion: switched on, with a scene to rest or a
    /// Last Light on the wall whose sunset an empty room brings forward.
    #[must_use]
    pub fn presence_wants_camera(&self) -> bool {
        let a = &self.project.ambient;
        a.presence.enabled && (!a.pieces.is_empty() || self.last_light_on_the_wall())
    }

    /// What presence does to the ambient scene now: nothing while the room is taken over by
    /// hand, or while presence is off or has no camera.
    #[must_use]
    pub fn presence_look(&self) -> PresenceOutput {
        if self.presence.takeover.is_some() || self.presence_camera_gone() {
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
    /// fresh picture, which leaves the room to be run by hand, or, once presence has had
    /// pictures, holds it through the gap ([`gap`]). Sends the empty-room minutes to the
    /// rules and ends an override once the room has been empty long enough.
    pub fn feed_presence(&mut self, now: f64, reading: Option<PresenceReading>) {
        self.hydrate_takeover();
        if self.presence.takeover.is_none() {
            self.presence.last_level = Some(self.project.ambient.level);
        }
        let cfg = self.project.ambient.presence.clone();
        let reading = reading.filter(|_| cfg.enabled);
        if self.hold_presence_through_gap(now, reading.is_some()) {
            return;
        }
        let other_signs = self.other_presence_signs();
        self.presence.seeing = reading.is_some();
        if reading.is_some_and(|r| r.is_cannot_see()) {
            self.presence.cannot_see = true;
            if !other_signs {
                self.presence.seeing_someone = false;
                self.presence.motion_at = None;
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
        self.presence.motion_at = if self.presence.seeing_someone {
            r.at.filter(|p| p[0].is_finite() && p[1].is_finite())
        } else {
            None
        };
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
        // What a person did on the phone: never a notification sent through it, nor a wish for
        // the Path Light, which is for a room that sleeps on.
        let newest = self.phone_touches();
        let phone = newest > self.presence.last_phone_touch;
        self.presence.last_phone_touch = newest;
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
        self.scene_asked_for_by_hand();
        self.take_over_from_why(why)
    }

    /// Ends the override without touching the switch, restoring any brightness held by hand.
    pub(super) fn release_takeover(&mut self) -> bool {
        let Some(taken) = self.presence.takeover.take() else {
            return false;
        };
        let prev_level = match &taken.kind {
            TakeoverKind::Brightness { previous_level } => Some(*previous_level),
            _ => taken.previous_level,
        };
        if let Some(lvl) = prev_level {
            self.project.ambient.level = lvl.clamp(0.0, 1.0);
            self.presence.last_level = Some(self.project.ambient.level);
            self.keep_room_ambient();
            if self.show_mode {
                self.keep_ambient_live();
            }
        }
        self.save_takeover();
        self.send_override_feedback(false);
        self.invalidate_frame_scenes();
        true
    }

    /// Resume Auto: the override ends and the room switch goes back to Auto Between Shows, so
    /// presence, the clock and the rules run the room again. Returns whether anything changed.
    pub fn resume_auto(&mut self) -> bool {
        self.hydrate_takeover();
        let had = self.presence.takeover.is_some();
        let switched = self.set_room_mode(RoomMode::Auto);
        let released = self.release_takeover() || had;
        if switched || released {
            self.status = "Automation resumed: the room runs by itself again.".into();
        }
        switched || released
    }

    /// The override's line for the room switch and phone remote, while it holds.
    #[must_use]
    pub fn takeover_line(&self) -> Option<String> {
        let v = self.takeover_view()?;
        Some(format!(
            "Manual override active -- {} ({})",
            v.yours, v.detail
        ))
    }

    pub(super) fn send_override_feedback(&self, on: bool) {
        self.send_feedback("/ambient/override", ParamValue::Bool(on));
    }

    fn send_feedback(&self, address: &str, value: ParamValue) {
        if let (Some(fb), Ok(address)) = (&self.feedback, address.parse()) {
            fb.send(&ParamPatch { address, value });
        }
    }

    /// Active pointing ray at `now_secs`, if not yet expired.
    #[must_use]
    pub fn active_pointing_ray(&self, now_secs: f64) -> Option<PointingRay> {
        self.companion
            .pointing_ray
            .lock()
            .unwrap_or_else(PoisonError::into_inner)
            .clone()
            .filter(|r| now_secs < r.expires_at)
    }

    /// Draws a crisp thin 2 s pointing ray from the companion's hand to `to` on `projector`.
    pub fn point_companion_to(
        &mut self,
        projector: &str,
        to: [f32; 2],
        label: impl Into<String>,
    ) -> PointingRay {
        let pos = self.companion.position;
        let sz = self.companion.screen_size;
        let hand_dx = if to[0] >= pos[0] {
            sz[0] * 0.42
        } else {
            -sz[0] * 0.42
        };
        let from = [
            (pos[0] + hand_dx).clamp(0.0, 1.0),
            (pos[1] + sz[1] * 0.08).clamp(0.0, 1.0),
        ];
        let to = [to[0].clamp(0.0, 1.0), to[1].clamp(0.0, 1.0)];
        let target_label = label.into();
        let now = self.companion.turn_clock;
        let ray = PointingRay {
            from,
            to,
            target_label: target_label.clone(),
            projector: projector.to_string(),
            started_at: now,
            expires_at: now + POINTING_RAY_SECS,
        };
        *self
            .companion
            .pointing_ray
            .lock()
            .unwrap_or_else(PoisonError::into_inner) = Some(ray.clone());
        self.companion
            .turn
            .doing(format!("Pointing at {target_label}"), Some(to));
        self.invalidate_frame_scenes();
        ray
    }

    /// Resolves a named pin, ambient piece, or surface and points at it for 2 seconds.
    pub fn point_companion_at(&mut self, phrase: &str) -> Result<PointingRay, Unclear> {
        let surfaces = room_surfaces(&self.project);
        if let Ok(pin) = resolve_pin(&surfaces, phrase) {
            return Ok(self.point_companion_to(&pin.projector, pin.output_at, pin.name));
        }
        let lower = phrase.trim().to_ascii_lowercase();
        for piece in &self.project.ambient.pieces {
            let shows = lumap_core::companion::ambient::piece_in_words(&self.project, piece);
            if lower.contains(&piece.id.to_ascii_lowercase())
                || (!shows.is_empty() && lower.contains(&shows.to_ascii_lowercase()))
            {
                if let Some(s) = self.project.surface(&piece.surface) {
                    let output = s.output.clone();
                    let uv = piece
                        .zone
                        .map_or(lumap_core::geom::Vec2::new(0.5, 0.5), |z| {
                            lumap_core::geom::Vec2::new(z.x + z.w * 0.5, z.y + z.h * 0.5)
                        });
                    let out = s.warp.uv_to_output(uv);
                    return Ok(self.point_companion_to(
                        &output,
                        [out.x as f32, out.y as f32],
                        piece.id.clone(),
                    ));
                }
            }
        }
        let sid = resolve_place(&surfaces, phrase)?;
        let surf = surfaces
            .iter()
            .find(|s| s.id == sid)
            .ok_or_else(|| Unclear::plain("That surface is gone."))?;
        Ok(self.point_companion_to(
            &surf.projector,
            [surf.center[0] as f32, surf.center[1] as f32],
            surf.id.clone(),
        ))
    }
}

#[cfg(test)]
#[path = "ambient_presence_tests.rs"]
mod tests;

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod extra_tests {
    use super::*;
    use lumap_core::command::{Actor, Command, CommandEnvelope};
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

    #[test]
    fn presence_settles_1s_enter_4s_leave_and_never_evicts_user_messages() {
        use lumap_core::companion::CompanionEventKind;
        use std::time::Instant;

        let mut e = Editor::new(demo_project(), None);
        e.companion_settings(|c| c.enabled = true);
        e.project.ambient.presence.enabled = true;
        e.project.ambient.presence.wake_secs = 0.0;
        let t0 = Instant::now();

        e.push_companion_event(CompanionEventKind::UserMessage, "Remember keys", None, None);

        e.feed_presence(
            0.0,
            Some(PresenceReading {
                motion: 0.4,
                at: Some([0.3, 0.5]),
            }),
        );
        e.tick_companion(t0, 0.0, None);
        assert!(!e.companion.person_settled);
        e.tick_companion(t0, 0.6, None);
        assert!(!e.companion.person_settled);
        e.feed_presence(
            0.7,
            Some(PresenceReading {
                motion: 0.0,
                at: None,
            }),
        );
        e.tick_companion(t0, 0.7, None);
        e.feed_presence(
            1.0,
            Some(PresenceReading {
                motion: 0.4,
                at: Some([0.3, 0.5]),
            }),
        );
        e.tick_companion(t0, 1.0, None);
        e.tick_companion(t0, 1.9, None);
        assert!(!e.companion.person_settled);
        e.tick_companion(t0, 2.0, None);
        assert!(e.companion.person_settled);
        assert_eq!(e.companion.presence_events.len(), 1);
        assert_eq!(
            e.companion.presence_events[0].kind,
            CompanionEventKind::PersonEntered
        );

        e.feed_presence(
            3.0,
            Some(PresenceReading {
                motion: 0.0,
                at: None,
            }),
        );
        e.tick_companion(t0, 3.0, None);
        e.tick_companion(t0, 6.5, None);
        assert!(e.companion.person_settled, "must wait 4 s to settle leave");
        e.tick_companion(t0, 7.0, None);
        assert!(!e.companion.person_settled);
        assert_eq!(e.companion.presence_events.len(), 2);
        assert_eq!(
            e.companion.presence_events[1].kind,
            CompanionEventKind::PersonLeft
        );

        for i in 0..80_u64 {
            e.push_companion_event(
                CompanionEventKind::PersonEntered,
                format!("enter {i}"),
                None,
                None,
            );
            e.push_companion_event(
                CompanionEventKind::PersonLeft,
                format!("leave {i}"),
                None,
                None,
            );
        }
        assert!(e
            .companion
            .events
            .iter()
            .any(|ev| ev.message == "Remember keys"));
    }

    #[test]
    fn beside_user_stays_beside_retired_toward_user_and_dims_face_in_front() {
        use lumap_core::companion::FollowCameraMode;
        use std::time::Instant;
        let mut e = Editor::new(demo_project(), None);
        e.companion_settings(|c| {
            c.enabled = true;
            c.follow_camera = FollowCameraMode::TowardUser;
        });
        e.project.ambient.presence.enabled = true;
        e.project.ambient.presence.wake_secs = 0.0;
        let t0 = Instant::now();

        e.companion.position = [0.5, 0.5];
        e.feed_presence(
            0.0,
            Some(PresenceReading {
                motion: 0.5,
                at: Some([0.5, 0.5]),
            }),
        );
        e.tick_companion(t0, 0.0, None);
        assert!(e.companion.face_dimmed);
        assert!(f32::from_bits(e.companion.face_light.load(Ordering::Relaxed)) < 0.5);
        assert!((e.companion.target[0] - 0.5).abs() >= 0.15);

        let ray = e.point_companion_to("left", [0.8, 0.2], "light switch");
        assert!(e.active_pointing_ray(0.5).is_some());
        assert!((ray.expires_at - 2.0).abs() < 1e-6);
        e.tick_companion(t0, 2.5, None);
        assert!(e.active_pointing_ray(2.5).is_none());
    }
}
