//! Several controllers at once: who plays which part, which pad each kind of rumble goes to,
//! and the haptic clip being played.
//!
//! Each frame the app hands [`Editor::set_pads`] the hub's controller list. Every pad gets its
//! role ([`lumap_core::haptics::assign_roles`], from the show's `controller_roles`) and:
//!
//! - **Player 1** is [`super::game::GameRuntime::gamepad_state`], the pad games and the
//!   controller card read; game rumble ([`Editor::trigger_rumble`]) goes to it.
//! - **The room pad** ([`Editor::room_pad`]: the room-lamp pad, else Player 1) feeds the room
//!   effects' trigger pulse, and room rumble ([`Editor::trigger_room_rumble`], a Tesla arc's
//!   strike) goes to it. The light bar, the controller's location and the Light Bridge belong
//!   to the room pad too: a Sony pad read straight over HID lights its own bar; for any other
//!   room pad the hub lights the first Sony pad it holds.
//! - **The show remote** ([`Editor::remote_pad`]: the show-remote pad, else Player 1) feeds the
//!   controller rules.
//!
//! One controller on its own is Player 1, the room pad and the show remote at once, so a
//! single-controller rig behaves exactly as before.

use super::Editor;
use lumap_core::game::RumblePulse;
use lumap_core::haptics::{
    assign_roles, bind_role, ControllerRole, HapticClip, RoleLookup, CLIP_PRESETS,
};
use lumap_sources::live_input::gamepad::{ControllerDevice, GamepadState};
use std::time::{Duration, Instant};

/// One connected controller as the device cards show it.
#[derive(Debug, Clone, PartialEq)]
pub struct PadView {
    /// Stable id (`mac:...` or `slot:N`), the key of its role binding.
    pub id: String,
    /// Short name (`Pad 1 (DS4Windows UDP)`).
    pub label: String,
    /// Its role this frame.
    pub role: ControllerRole,
    /// True when the role was chosen for it (no binding: it took a free seat).
    pub auto: bool,
    /// Its state (sticks centred on their measured rest, before the deadzone).
    pub state: GamepadState,
    /// The `XInput` slot its rumble goes to.
    pub rumble_slot: Option<u8>,
}

/// Which pad a rumble or clip goes to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PadTarget {
    /// Player 1 (game rumble).
    Player,
    /// The room pad.
    Room,
    /// One pad by id (Identify).
    Id(String),
}

/// A haptic clip being played.
#[derive(Debug, Clone, PartialEq)]
pub struct ClipPlay {
    /// The clip.
    pub clip: HapticClip,
    /// When it started.
    pub started: Instant,
    /// Strength scale (`0..=1`: the vibration percent and the power saver).
    pub scale: f32,
    /// Where it plays.
    pub target: PadTarget,
}

/// The controllers this frame, their parts, and what is queued for them.
#[derive(Debug, Default)]
pub struct PadRoster {
    /// Every connected controller, in the hub's order.
    pub pads: Vec<PadView>,
    /// Who plays which part (indices into `pads`).
    pub lookup: RoleLookup,
    /// Hints about the setup from the hub (`DS4Windows` settings), for the controller card.
    pub hints: Vec<&'static str>,
    /// A room rumble waiting to go to the room pad (when that is not Player 1).
    pub pending_room_rumble: Option<RumblePulse>,
    /// A pad asked to identify itself (buzz), by id, waiting to be sent.
    pub pending_identify: Option<String>,
    /// The clip being played.
    pub clip: Option<ClipPlay>,
    /// When the clip's level was last sent and what it was (the app streams it).
    pub clip_sent: Option<(Instant, f32, f32)>,
    /// The clip studio's clip, and which preset it came from.
    pub studio: StudioClip,
    /// The shake watch on the show remote's accelerometer (see [`super::pad_motion`]).
    pub motion: super::pad_motion::PadMotion,
}

/// The clip being shaped in the studio.
#[derive(Debug, Clone, PartialEq)]
pub struct StudioClip {
    /// Index into [`CLIP_PRESETS`].
    pub preset: usize,
    /// The clip, with the studio's rate and duty applied.
    pub clip: HapticClip,
}

impl Default for StudioClip {
    fn default() -> Self {
        Self {
            preset: 1,
            clip: HapticClip::preset(CLIP_PRESETS[1]).unwrap_or_default(),
        }
    }
}

impl PadRoster {
    /// The pad in a part, by index.
    fn pad(&self, index: Option<usize>) -> Option<&PadView> {
        index.and_then(|i| self.pads.get(i))
    }

    /// The `XInput` slot a target's rumble goes to (`None`: the hub's first pad).
    #[must_use]
    pub fn rumble_slot(&self, target: &PadTarget) -> Option<u8> {
        match target {
            PadTarget::Player => self.pad(self.lookup.player1()),
            PadTarget::Room => self.pad(self.lookup.room),
            PadTarget::Id(id) => self.pads.iter().find(|p| &p.id == id),
        }
        .and_then(|p| p.rumble_slot)
    }

    /// True when the room pad is another pad than Player 1 (two separate rumbles).
    #[must_use]
    pub fn room_is_separate(&self) -> bool {
        self.lookup.room.is_some() && self.lookup.room != self.lookup.player1()
    }

    /// The clip's motor strengths at `now`, already scaled; `None` once it has ended (and
    /// then the clip is cleared).
    pub fn clip_motors(&mut self, now: Instant) -> Option<(f32, f32)> {
        let play = self.clip.as_ref()?;
        let t = now.saturating_duration_since(play.started);
        #[allow(clippy::cast_precision_loss)]
        let ms = t.as_millis() as f32;
        if ms > play.clip.length_ms() as f32 {
            self.clip = None;
            return None;
        }
        let (l, r) = play.clip.eval(ms);
        Some((l * play.scale, r * play.scale))
    }
}

/// How long a pad's Identify buzz lasts.
pub const IDENTIFY_MS: u32 = 400;

impl Editor {
    /// Takes the hub's controllers for this frame: gives each its role, makes Player 1 the
    /// [`super::game::GameRuntime::gamepad_state`], and returns it.
    pub fn set_pads(&mut self, devices: &[ControllerDevice]) -> GamepadState {
        self.set_pads_at(devices, Instant::now())
    }

    /// [`Self::set_pads`] at `now`: each pad's measured rest is taken off its sticks first
    /// ([`Editor::centre_devices`]), and Player 1 is watched for drift.
    pub fn set_pads_at(&mut self, devices: &[ControllerDevice], now: Instant) -> GamepadState {
        let centred = self.centre_devices(devices, now);
        let devices = centred.as_slice();
        let ids: Vec<String> = devices.iter().map(ControllerDevice::id).collect();
        let id_refs: Vec<&str> = ids.iter().map(String::as_str).collect();
        let bindings = &self.project.game.controller_roles;
        let roles = assign_roles(&id_refs, bindings);
        let pads: Vec<PadView> = devices
            .iter()
            .zip(ids)
            .zip(&roles)
            .map(|((d, id), role)| PadView {
                auto: !bindings.iter().any(|b| b.id == id),
                id,
                label: d.label(),
                role: *role,
                state: d.state,
                rumble_slot: d.rumble_slot,
            })
            .collect();
        let roster = &mut self.game.pads;
        roster.lookup = RoleLookup::of(&roles);
        roster.pads = pads;
        let player = roster.pad(roster.lookup.player1()).map_or_else(
            || GamepadState {
                // No pad plays: still say whether the light link is open.
                hid_connected: devices.first().is_some_and(|d| d.state.hid_connected),
                ..GamepadState::default()
            },
            |p| p.state,
        );
        self.game.gamepad_state = player;
        self.watch_drift(now);
        self.watch_shake(now);
        player
    }

    /// The pad feeding the room: the room-lamp pad, else Player 1.
    #[must_use]
    pub fn room_pad(&self) -> GamepadState {
        let r = &self.game.pads;
        if r.room_is_separate() {
            r.pad(r.lookup.room).map(|p| p.state).unwrap_or_default()
        } else {
            self.game.gamepad_state
        }
    }

    /// The pad feeding the controller rules: the show-remote pad, else Player 1.
    #[must_use]
    pub fn remote_pad(&self) -> GamepadState {
        let r = &self.game.pads;
        match r.lookup.remote {
            Some(i) if r.lookup.remote != r.lookup.player1() => {
                r.pads.get(i).map(|p| p.state).unwrap_or_default()
            }
            _ => self.game.gamepad_state,
        }
    }

    /// Binds a controller to a role, in one undoable edit kept with the show. Another pad
    /// holding that seat or part gives it up (see [`lumap_core::haptics::bind_role`]).
    pub fn bind_pad_role(&mut self, id: &str, role: ControllerRole) -> bool {
        let changed = self.game_settings(|g| bind_role(&mut g.controller_roles, id, role));
        if changed {
            self.status = format!("Controller {id} is now {}", role.label());
        }
        changed
    }

    /// The rumble `pulse` scaled by the vibration percent and the power saver, or `None` when
    /// vibration is off, blacked out, or scaled to nothing.
    fn scaled_rumble(&self, pulse: RumblePulse) -> Option<RumblePulse> {
        if self.project.blackout || !self.project.game.vibration || self.power.rumble_scale <= 0.01
        {
            return None;
        }
        Some(pulse.scaled(self.rumble_percent())).filter(|p| !p.is_stop())
    }

    /// The vibration percent after the power saver (`0..=100`).
    fn rumble_percent(&self) -> u8 {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let pct = (f32::from(self.project.game.vibration_percent) * self.power.rumble_scale)
            .round()
            .clamp(0.0, 100.0) as u8;
        pct
    }

    /// Queues a rumble for the room pad (a Tesla arc striking the controller). With no
    /// separate room pad this is [`Editor::trigger_rumble`], as it always was.
    pub fn trigger_room_rumble(&mut self, pulse: RumblePulse) {
        if !self.game.pads.room_is_separate() {
            self.trigger_rumble(pulse);
            return;
        }
        if pulse.is_stop() {
            self.game.pads.pending_room_rumble = Some(RumblePulse::STOP);
            return;
        }
        let Some(scaled) = self.scaled_rumble(pulse) else {
            return;
        };
        let pads = &mut self.game.pads;
        pads.pending_room_rumble = Some(match pads.pending_room_rumble {
            Some(prev) if !prev.is_stop() => prev.merge(scaled),
            _ => scaled,
        });
        self.game.active_rumble_motors = (scaled.left, scaled.right);
        let flash = Duration::from_millis(u64::from(scaled.duration_ms.max(80)));
        self.game.rumble_flash_until = Some(Instant::now() + flash);
    }

    /// Plays a haptic clip on `target`, scaled like every rumble. `false` (nothing plays)
    /// when vibration is off, blacked out, or the clip is empty.
    pub fn play_haptic_clip(&mut self, clip: HapticClip, target: PadTarget) -> bool {
        if clip.length_ms() == 0 || self.scaled_rumble(RumblePulse::MAX).is_none() {
            return false;
        }
        let scale = f32::from(self.rumble_percent()) / 100.0;
        let len = clip.length_ms();
        self.game.pads.clip = Some(ClipPlay {
            clip,
            started: Instant::now(),
            scale,
            target,
        });
        self.game.active_rumble_motors = (scale, scale);
        self.game.rumble_flash_until =
            Some(Instant::now() + Duration::from_millis(u64::from(len.max(80))));
        true
    }

    /// Stops the clip being played (the app sends the stop to its pad).
    pub fn stop_haptic_clip(&mut self) {
        if self.game.pads.clip.take().is_some() {
            self.game.pending_rumble = Some(RumblePulse::STOP);
            self.game.rumble_flash_until = None;
            self.game.active_rumble_motors = (0.0, 0.0);
        }
    }

    /// Asks one controller to buzz so it can be told apart from the others (and flashes the
    /// room pad's light bar). Allowed with vibration off,
    /// not in a blackout.
    pub fn identify_pad(&mut self, id: &str) -> bool {
        if self.project.blackout || !self.game.pads.pads.iter().any(|p| p.id == id) {
            return false;
        }
        self.game.pads.pending_identify = Some(id.to_string());
        self.rules.notice_lightbar = Some((
            [255, 255, 255],
            true,
            Instant::now() + Duration::from_millis(1500),
        ));
        true
    }
}

#[cfg(test)]
#[path = "pads_tests.rs"]
mod tests;
