//! Several controllers at once: who plays which part, which pad each kind of rumble goes to,
//! and the haptic clip being played.
//!
//! Each frame the app hands [`Editor::set_pads`] the hub's controller list. Every pad gets its
//! role (from the show's `controller_roles`, else the seat it took, [`super::pad_seats`]), its
//! name ([`super::pad_book`]) and its memory ([`super::pad_live`]), and:
//!
//! - **Player 1** is [`super::game::GameRuntime::gamepad_state`], the pad games and the
//!   controller card read; game rumble ([`Editor::trigger_rumble`]) goes to it.
//! - **The lamps** ([`super::lamps`]: every room-lamp pad, else Player 1) feed the room effects'
//!   trigger pulse, and room rumble goes to them. Each has its own light bar, its own place in
//!   the room and its own buzz.
//! - **The show remotes** ([`Editor::remote_pad`]: every show-remote pad, else Player 1) feed
//!   the controller rules.
//!
//! One controller on its own is Player 1, the lamp and the show remote at once, so a
//! single-controller rig behaves exactly as before.

use super::pad_book::PadBook;
use super::pad_live::{PadMemory, Teller};
use super::pad_seats::SeatKeeper;
use super::Editor;
use lumap_core::game::RumblePulse;
use lumap_core::haptics::{ControllerRole, HapticClip, RoleLookup, CLIP_PRESETS};
use lumap_sources::live_input::gamepad::{
    ControllerDevice, ControllerKey, GamepadButtons, GamepadState,
};
use std::collections::{BTreeMap, BTreeSet};
use std::time::{Duration, Instant};

/// One connected controller as the device cards show it.
#[derive(Debug, Clone, PartialEq)]
pub struct PadView {
    /// Stable id (`mac:...` or `slot:N`), the key of its role binding.
    pub id: String,
    /// What it is called everywhere: the name its owner gave it, else "Pad 2".
    pub label: String,
    /// How it reaches lumap (`DS4Windows UDP`, `Sony direct`).
    pub via: &'static str,
    /// Its role this frame.
    pub role: ControllerRole,
    /// True when the role was chosen for it (no binding: it took a free seat).
    pub auto: bool,
    /// Its state (sticks centred on their measured rest, before the deadzone).
    pub state: GamepadState,
    /// Where its rumble goes (see [`ControllerDevice::rumble_slot`]).
    pub rumble_slot: Option<u8>,
    /// Its light bar's link (see [`ControllerDevice::light`]).
    pub light: Option<u8>,
}

/// Which pad a rumble or clip goes to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PadTarget {
    /// Player 1 (game rumble).
    Player,
    /// Every lamp that may buzz (with no lamp chosen, Player 1).
    Room,
    /// One pad by id.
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
    /// What each controller has been doing, and the buzz waiting for it.
    pub live: PadMemory,
    /// The numbers and names of the controllers; copied from and saved to the settings file by
    /// the app.
    pub book: PadBook,
    /// Who sits where among the pads nobody chose a role for.
    seats: SeatKeeper,
    /// A light bar lumap can reach without knowing whose it is (see
    /// [`lumap_sources::live_input::gamepad::GamepadHub::spare_light`]).
    pub spare_light: Option<u8>,
    /// The pad asked to identify itself shows it on its light bar until then.
    pub identifying: Option<(String, Instant)>,
    /// Pads known only by the place Windows gave them that somebody has looked at since they
    /// came: the others with a part are in doubt ([`Editor::pad_in_doubt`]).
    pub(super) vouched: BTreeSet<String>,
    /// Pads known only by their place at first (`slot:0`) whose own address was read later, by
    /// that place.
    same_as: BTreeMap<String, String>,
    /// The lamp being put in its place by hand (see [`super::lamp_placing`]).
    pub placing: Option<super::lamp_placing::Placing>,
    /// The one that was put there last, for as long as its ring shows.
    pub(super) just_placed: Option<super::lamp_placing::JustPlaced>,
    /// Lamps that were here since the app started and went away.
    pub(super) away: BTreeSet<String>,
    /// The show has lamps, here or not.
    lamps_chosen: bool,
    /// What [`Self::spare_light`] was last told.
    pub(super) spare_told: Teller,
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
    /// Optional controller assigned to move the computer's OS pointer with a stick and two buttons.
    pub pointer_pad: PadPointerBridge,
}

/// Output of one frame of [`PadPointerBridge`] for synthetic OS pointer injection.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct PadPointerStep {
    /// Horizontal pointer delta in pixels.
    pub dx: i32,
    /// Vertical pointer delta in pixels (positive = down).
    pub dy: i32,
    /// Left button transition (`Some(true)` = press/drag, `Some(false)` = release).
    pub left_down: Option<bool>,
    /// True on rising edge of the secondary button (right click).
    pub right_click: bool,
}

/// Translates one chosen controller's left stick + two face buttons (`SOUTH` = left/drag,
/// `EAST` = right click) into OS pointer steps. Off at startup until explicitly assigned.
#[derive(Debug, Default, Clone, PartialEq, Eq)]
pub struct PadPointerBridge {
    /// Controller id currently assigned the pointer job (`None` = disabled).
    pub pad_id: Option<String>,
    prev_left: bool,
    prev_right: bool,
}

impl PadPointerBridge {
    /// Assigns or clears the controller moving the OS pointer, releasing any held button state.
    pub fn assign(&mut self, id: Option<&str>) -> Option<PadPointerStep> {
        let next = id
            .map(str::trim)
            .filter(|s| !s.is_empty())
            .map(ToString::to_string);
        let release = self.prev_left;
        self.pad_id = next;
        self.prev_left = false;
        self.prev_right = false;
        release.then_some(PadPointerStep {
            left_down: Some(false),
            ..PadPointerStep::default()
        })
    }

    /// Evaluates one frame of stick + two-button pointer control (`speed_px_per_sec` ~ 900.0).
    pub fn step(
        &mut self,
        state: Option<&GamepadState>,
        dt_secs: f64,
        speed_px_per_sec: f64,
    ) -> Option<PadPointerStep> {
        self.pad_id.as_ref()?;
        let Some(st) = state.filter(|s| s.connected) else {
            let release = self.prev_left;
            self.prev_left = false;
            self.prev_right = false;
            return release.then_some(PadPointerStep {
                left_down: Some(false),
                ..PadPointerStep::default()
            });
        };
        let dt = if dt_secs.is_finite() && dt_secs > 0.0 {
            dt_secs.min(0.1)
        } else {
            0.0
        };
        let deadzone = |v: f32| -> f64 {
            let f = f64::from(v);
            if !f.is_finite() || f.abs() < 0.15 {
                0.0
            } else {
                (f - 0.15 * f.signum()) / 0.85
            }
        };
        let dx = (deadzone(st.left_x) * speed_px_per_sec * dt).round() as i32;
        let dy = (-deadzone(st.left_y) * speed_px_per_sec * dt).round() as i32;
        let left_now = st.buttons.has(GamepadButtons::SOUTH);
        let right_now = st.buttons.has(GamepadButtons::EAST);
        let left_down = (left_now != self.prev_left).then_some(left_now);
        let right_click = right_now && !self.prev_right;
        self.prev_left = left_now;
        self.prev_right = right_now;
        (dx != 0 || dy != 0 || left_down.is_some() || right_click).then_some(PadPointerStep {
            dx,
            dy,
            left_down,
            right_click,
        })
    }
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

/// What several controllers are called in one go: `A, B and C`.
#[must_use]
pub fn listed(names: &[&str]) -> String {
    match names {
        [] => String::new(),
        [one] => (*one).to_string(),
        [first @ .., last] => format!("{} and {last}", first.join(", ")),
    }
}

impl PadRoster {
    /// The pad in a part, by index.
    fn pad(&self, index: Option<usize>) -> Option<&PadView> {
        index.and_then(|i| self.pads.get(i))
    }

    /// Where a target's rumble goes, for a target that is one pad (`None`: the hub's first
    /// pad). The lamps' is the first lamp's.
    #[must_use]
    pub fn rumble_slot(&self, target: &PadTarget) -> Option<u8> {
        match target {
            PadTarget::Player => self.pad(self.lookup.player1()),
            PadTarget::Room if self.lamps_chosen => self.lamps().next(),
            PadTarget::Room => self.pad(self.lookup.room),
            PadTarget::Id(id) => self.find(id),
        }
        .and_then(|p| p.rumble_slot)
    }

    /// The connected pad `id`.
    #[must_use]
    pub fn find(&self, id: &str) -> Option<&PadView> {
        self.pads.iter().find(|p| p.id == id)
    }

    /// True when the show has lamps, here or not: the room has pads of its own and Player 1 is
    /// not one of them, even while the lamps are all away.
    #[must_use]
    pub fn room_is_separate(&self) -> bool {
        self.lamps_chosen
    }

    /// The buzzes waiting for single pads, with where each goes. One for a pad that cannot
    /// rumble is dropped.
    pub fn take_buzzes(&mut self, now: Instant) -> Vec<(u8, RumblePulse)> {
        let mut out = Vec::new();
        for pad in &self.pads {
            let Some(live) = self.live.get_mut(&pad.id) else {
                continue;
            };
            if let (Some(pulse), Some(slot)) = (live.take_buzz(now), pad.rumble_slot) {
                out.push((slot, pulse));
            }
        }
        out
    }

    /// Takes over the controllers of the show that was open before. Which of them is which is
    /// asked again: this show may mean another one by the same place.
    pub(super) fn adopt(&mut self, old: &mut Self) {
        self.book = std::mem::take(&mut old.book);
        self.live = std::mem::take(&mut old.live);
        self.live.settle();
        self.seats = std::mem::take(&mut old.seats);
        self.spare_light = old.spare_light;
        self.spare_told = old.spare_told;
    }

    /// The seats kept for players whose controllers are not here, by id.
    #[must_use]
    pub fn kept_seats(&self) -> Vec<(String, u8)> {
        let here: Vec<&str> = self.pads.iter().map(|p| p.id.as_str()).collect();
        self.seats.kept(&here)
    }

    /// Nobody is waited for in the seat of the controller `id` any more.
    pub(super) fn release_seat(&mut self, id: &str) {
        self.seats.release(id);
    }

    /// The controller `id` changes places with whoever has the first seat, when nobody chose
    /// either of them for it. False when it stays where it is.
    pub(super) fn lead(&mut self, id: &str) -> bool {
        let first = self.pad(self.lookup.player1());
        first.is_none_or(|p| p.auto) && self.seats.lead(id)
    }

    /// No light bar is taken to show what it was last told: the links were opened again.
    pub fn forget_lights(&mut self) {
        self.live.forget_lights();
        self.spare_told = Teller::default();
    }

    /// The lamps here now, in the hub's order.
    pub fn lamps(&self) -> impl Iterator<Item = &PadView> {
        self.lookup.lamps.iter().filter_map(|i| self.pads.get(*i))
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
pub const IDENTIFY_MS: u32 = 1800;
/// How long its light bar blinks: as long as it buzzes.
const IDENTIFY_LIGHT: Duration = Duration::from_millis(IDENTIFY_MS as u64);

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
        let places = self.known_at_last(devices);
        let bindings = &self.project.game.controller_roles;
        let roster = &mut self.game.pads;
        let playing = self.game.arcade.is_some();
        let roles = roster.seats.assign(&id_refs, bindings, playing, now);
        let moved = roster.seats.take_moved();
        // One that is waited for, for its seat or its part, keeps its number too.
        let mut known = ids.clone();
        known.extend(roster.seats.kept(&id_refs).into_iter().map(|(id, _)| id));
        let met = bindings
            .iter()
            .filter(|b| roster.book.name(&b.id).is_some());
        known.extend(met.map(|b| b.id.clone()));
        roster.book.meet(&known);
        roster.lookup = RoleLookup::of(&roles);
        roster.lamps_chosen = self.project.game.has_lamps();
        roster.pads = devices
            .iter()
            .zip(&ids)
            .zip(&roles)
            .map(|((d, id), role)| PadView {
                auto: !bindings.iter().any(|b| b.id == *id),
                id: id.clone(),
                label: roster.book.name(id).unwrap_or_else(|| d.label()),
                via: d.state.source.label(),
                role: *role,
                state: d.state,
                rumble_slot: d.rumble_slot,
                light: d.light,
            })
            .collect();
        let wanted =
            |id: &str| known.iter().any(|k| k == id) || bindings.iter().any(|b| b.id == id);
        let (came, mut went) = roster.live.follow(&roster.pads, wanted, now);
        // That one did not go: it is here by its own name.
        went.retain(|id| !places.contains(id));
        let player = roster.pad(roster.lookup.player1()).map_or_else(
            || GamepadState {
                // No pad plays: still say whether the light link is open.
                hid_connected: devices.first().is_some_and(|d| d.state.hid_connected),
                ..GamepadState::default()
            },
            |p| p.state,
        );
        self.game.gamepad_state = player;
        self.note_pads_moving(&came, &went);
        for (id, seat) in moved {
            let role = ControllerRole::Player(seat).label();
            self.status = format!("{} is {role} now: the seat was free.", self.pad_name(&id));
        }
        self.watch_drift(now);
        self.watch_shake(now);
        self.step_placing(now);
        player
    }

    /// The controllers known only by the place Windows gave them until now, whose own address
    /// `devices` has: each keeps its seat, and, when somebody chose it in this session, its
    /// name and its part in the show. Returns the places' ids.
    fn known_at_last(&mut self, devices: &[ControllerDevice]) -> Vec<String> {
        let roster = &mut self.game.pads;
        let mut places = Vec::new();
        for d in devices {
            let (ControllerKey::Mac(_), Some(place @ 0..=3)) = (d.key, d.rumble_slot) else {
                continue;
            };
            let (id, place) = (d.id(), ControllerKey::Slot(place).id());
            if roster.live.get(&place).is_some_and(|l| l.here) {
                roster.seats.same(&place, &id);
                // A name or a part from another day was another controller's as likely as not.
                if roster.vouched.contains(&place) {
                    roster.book.same(&place, &id);
                    roster.same_as.insert(place.clone(), id.clone());
                }
                places.push(place.clone());
            }
            // Undo may bring the part back under the old name.
            let game = &mut self.project.game;
            if roster.same_as.get(&place) == Some(&id)
                && game.controller_roles.iter().any(|b| b.id == place)
                && devices.iter().all(|d| d.id() != place)
            {
                game.same_pad(&place, &id);
            }
        }
        places
    }

    /// Nobody reads the controllers for now: whatever was held on them is let go of, so nothing
    /// goes on being steered by the last push.
    pub fn let_go_of_pads(&mut self) {
        let at_rest = |s: GamepadState| GamepadState {
            buttons: GamepadButtons::default(),
            left_x: 0.0,
            left_y: 0.0,
            right_x: 0.0,
            right_y: 0.0,
            lt: 0,
            rt: 0,
            touch: None,
            ..s
        };
        self.game.gamepad_state = at_rest(self.game.gamepad_state);
        let roster = &mut self.game.pads;
        let _ = roster.pointer_pad.step(None, 0.0, 0.0);
        for pad in &mut roster.pads {
            pad.state = at_rest(pad.state);
            if let Some(live) = roster.live.get_mut(&pad.id) {
                live.let_go(pad.state);
            }
        }
    }

    /// What the controller `id` is called, here or not.
    #[must_use]
    pub fn pad_name(&self, id: &str) -> String {
        self.game.pads.book.name(id).unwrap_or_else(|| {
            // Chosen on another computer and never seen on this one.
            let number = self.project.game.lamp_number(id);
            number.map_or_else(|| "Controller".into(), |n| format!("Lamp {n}"))
        })
    }

    /// Gives the controller `id` a name (empty for none). Kept on this computer, with the
    /// controller. `false`, and why on the status line, when the name is taken.
    pub fn rename_pad(&mut self, id: &str, name: &str) -> bool {
        let was = self.pad_name(id);
        match self.game.pads.book.rename(id, name) {
            Ok(now) if now == was => true,
            Ok(now) => {
                if let Some(p) = self.game.pads.pads.iter_mut().find(|p| p.id == id) {
                    p.label.clone_from(&now);
                }
                self.game.pads.vouched.insert(id.to_string());
                self.status = format!("{was} is called {now} now.");
                true
            }
            Err(why) => {
                self.problem(why);
                false
            }
        }
    }

    /// The first pad feeding the room: the first lamp, else Player 1.
    #[must_use]
    pub fn room_pad(&self) -> GamepadState {
        let r = &self.game.pads;
        if r.room_is_separate() {
            r.lamps().next().map(|p| p.state).unwrap_or_default()
        } else {
            self.game.gamepad_state
        }
    }

    /// The pad feeding the controller rules: the show remote, else Player 1. With several show
    /// remotes, a button pressed on any of them is pressed.
    #[must_use]
    pub fn remote_pad(&self) -> GamepadState {
        let r = &self.game.pads;
        let Some((first, others)) = r.lookup.remotes.split_first() else {
            return self.game.gamepad_state;
        };
        if Some(*first) == r.lookup.player1() {
            return self.game.gamepad_state;
        }
        let state = |i: &usize| r.pads.get(*i).map(|p| p.state).unwrap_or_default();
        others
            .iter()
            .map(state)
            .fold(state(first), |all, one| GamepadState {
                buttons: GamepadButtons(all.buttons.0 | one.buttons.0),
                lt: all.lt.max(one.lt),
                rt: all.rt.max(one.rt),
                ..all
            })
    }

    /// Gives a controller a role, in one undoable edit kept with the show. Another pad in the
    /// same player seat gives it up and takes the next free one; any number can be lamps or
    /// show remotes. Refused, saying so, while a show runs.
    pub fn bind_pad_role(&mut self, id: &str, role: ControllerRole) -> bool {
        let pads = &self.game.pads;
        let room = pads.pad(pads.lookup.room).map(|p| p.id.clone());
        let seated = role
            .player()
            .and_then(|_| pads.pads.iter().find(|p| p.role == role && p.id != id))
            .map(|p| p.label.clone());
        let name = self.pad_name(id);
        if !self.game_settings(|g| g.set_pad_role(id, role, room.as_deref())) {
            if self.show_mode {
                self.problem(format!("{name} keeps its part while the show runs."));
            }
            return false;
        }
        self.game.pads.vouched.insert(id.to_string());
        self.status = match (role, seated) {
            (ControllerRole::RoomLamp, _) if self.project.game.place_of(id).is_some() => {
                format!("{name} is a lamp now, where it stood before.")
            }
            (ControllerRole::RoomLamp, _) if self.light_link(id).is_none() => {
                // No light a camera could look for.
                format!("{name} is a lamp now. Stand it in the room, then press Place it.")
            }
            (ControllerRole::RoomLamp, _) => {
                format!("{name} is a lamp now. Stand it in the room, then press Locate.")
            }
            (_, Some(other)) => {
                format!(
                    "{name} is {} now, and {other} takes the next free seat.",
                    role.label()
                )
            }
            _ => format!("{name} is {} now.", role.label()),
        };
        true
    }

    /// Gives a controller no part of its own: it takes the next free player seat. A lamp keeps
    /// its place, colour and buzz for when it is put back.
    pub fn play_with_pad(&mut self, id: &str) -> bool {
        let name = self.pad_name(id);
        let game = &self.project.game;
        let was_lamp = game.is_lamp(id) && game.place_of(id).is_some();
        if !self.game_settings(|g| g.controller_roles.retain(|b| b.id != id)) {
            if self.show_mode {
                self.problem(format!("{name} keeps its part while the show runs."));
            }
            return false;
        }
        self.game.pads.vouched.insert(id.to_string());
        self.status = if was_lamp {
            format!("{name} is to play with now. Its place as a lamp is kept.")
        } else {
            format!("{name} is to play with now.")
        };
        true
    }

    /// The rumble `pulse` scaled by the vibration percent and `saver` (the power saver's
    /// share), or `None` when vibration is off, blacked out, or scaled to nothing.
    fn scaled_rumble(&self, pulse: RumblePulse, saver: f32) -> Option<RumblePulse> {
        if self.project.blackout || !self.project.game.vibration || saver <= 0.01 {
            return None;
        }
        Some(pulse.scaled(self.rumble_percent(saver))).filter(|p| !p.is_stop())
    }

    /// The vibration percent after the power saver (`0..=100`).
    fn rumble_percent(&self, saver: f32) -> u8 {
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        let pct = (f32::from(self.project.game.vibration_percent) * saver)
            .round()
            .clamp(0.0, 100.0) as u8;
        pct
    }

    /// The power saver's share for what goes to `target`: each pad's own battery counts.
    fn saver_for(&self, target: &PadTarget) -> f32 {
        let pads = &self.game.pads;
        match target {
            PadTarget::Player => self.power.rumble_scale,
            PadTarget::Room if !pads.room_is_separate() => self.power.rumble_scale,
            PadTarget::Room => self.power.for_pad(&GamepadState::default()).1,
            PadTarget::Id(id) => pads
                .find(id)
                .map_or(1.0, |p| self.power.for_pad(&p.state).1),
        }
    }

    /// Queues a rumble for every lamp that may buzz. With no lamp chosen this is
    /// [`Editor::trigger_rumble`], as it always was.
    pub fn trigger_room_rumble(&mut self, pulse: RumblePulse) {
        if !self.game.pads.room_is_separate() {
            self.trigger_rumble(pulse);
            return;
        }
        for id in self.buzzing_lamps() {
            self.trigger_pad_rumble(&id, pulse);
        }
    }

    /// Queues a rumble for the pad `id` alone, scaled and gated like every rumble. `false` when
    /// it is not here, or nothing may buzz now.
    pub fn trigger_pad_rumble(&mut self, id: &str, pulse: RumblePulse) -> bool {
        let pulse = if pulse.is_stop() {
            RumblePulse::STOP
        } else {
            let saver = self.saver_for(&PadTarget::Id(id.to_string()));
            match self.scaled_rumble(pulse, saver) {
                Some(scaled) => scaled,
                None => return false,
            }
        };
        let Some(live) = self.game.pads.live.get_mut(id).filter(|l| l.here) else {
            return false;
        };
        live.buzz(pulse);
        if !pulse.is_stop() {
            self.game.active_rumble_motors = (pulse.left, pulse.right);
            let flash = Duration::from_millis(u64::from(pulse.duration_ms.max(80)));
            self.game.rumble_flash_until = Some(Instant::now() + flash);
        }
        true
    }

    /// Every lamp here that the show lets buzz, by id.
    fn buzzing_lamps(&self) -> Vec<String> {
        self.game
            .pads
            .lamps()
            .filter(|p| self.project.game.lamp(&p.id).is_none_or(|l| l.rumble))
            .map(|p| p.id.clone())
            .collect()
    }

    /// Where a target's rumble goes: one slot for a pad, one each for the lamps. Pads that
    /// cannot rumble are left out; `[None]` is the hub's first pad, while none is known.
    #[must_use]
    pub fn rumble_slots(&self, target: &PadTarget) -> Vec<Option<u8>> {
        let pads = &self.game.pads;
        if *target == PadTarget::Room && pads.room_is_separate() {
            return self
                .buzzing_lamps()
                .iter()
                .filter_map(|id| pads.find(id)?.rumble_slot)
                .map(Some)
                .collect();
        }
        let only = match target {
            PadTarget::Id(id) => pads.find(id),
            _ => pads.pad(pads.lookup.player1()),
        };
        match (only, target) {
            (Some(p), _) => p.rumble_slot.into_iter().map(Some).collect(),
            (None, PadTarget::Id(_)) => Vec::new(),
            // Nobody plays: a lamp on a shelf is not buzzed in a player's place.
            (None, _) if !pads.pads.is_empty() => Vec::new(),
            (None, _) => vec![None],
        }
    }

    /// Plays a haptic clip on `target`, scaled like every rumble. `false` (nothing plays)
    /// when vibration is off, blacked out, or the clip is empty.
    pub fn play_haptic_clip(&mut self, clip: HapticClip, target: PadTarget) -> bool {
        let saver = self.saver_for(&target);
        if clip.length_ms() == 0 || self.scaled_rumble(RumblePulse::MAX, saver).is_none() {
            return false;
        }
        let scale = f32::from(self.rumble_percent(saver)) / 100.0;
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

    /// Asks one controller to show which it is: it buzzes, and its light bar blinks white
    /// while every other goes dark. Allowed with vibration off, not in a blackout.
    pub fn identify_pad(&mut self, id: &str) -> bool {
        if self.project.blackout || self.game.pads.find(id).is_none() {
            return false;
        }
        let name = self.pad_name(id);
        let Some(how) = self.shows_itself_by(id) else {
            self.status = format!(
                "{name} can neither buzz nor blink. Press a button on it: its card lights up."
            );
            return false;
        };
        self.game.pads.pending_identify = Some(id.to_string());
        self.game.pads.identifying = Some((id.to_string(), Instant::now() + IDENTIFY_LIGHT));
        self.status = format!("{name} is {how} now.");
        true
    }

    /// What the controller `id` can do to show which one it is: buzz, blink or both.
    fn shows_itself_by(&self, id: &str) -> Option<&'static str> {
        let buzzes = self.game.pads.find(id)?.rumble_slot.is_some();
        match (buzzes, self.light_link(id).is_some()) {
            (true, true) => Some("buzzing and blinking"),
            (true, false) => Some("buzzing"),
            (false, true) => Some("blinking"),
            (false, false) => None,
        }
    }

    /// While the controller `id` shows which one it is: what it does, and for how much longer.
    #[must_use]
    pub fn identifying(&self, id: &str, now: Instant) -> Option<(&'static str, Duration)> {
        let (asked, until) = self.game.pads.identifying.as_ref()?;
        let left = until.checked_duration_since(now)?;
        let how = self.shows_itself_by(id).filter(|_| asked == id)?;
        (!left.is_zero()).then_some((how, left))
    }

    /// Gives controller `id` (or `None` to stop) the job of moving the computer's OS pointer.
    pub fn assign_pointer_pad(&mut self, id: Option<&str>) -> Option<PadPointerStep> {
        self.game.pads.pointer_pad.assign(id)
    }

    /// Steps the assigned pointer controller's stick and two buttons for this frame.
    pub fn step_pointer_pad(&mut self, dt_secs: f64) -> Option<PadPointerStep> {
        let id = self.game.pads.pointer_pad.pad_id.clone()?;
        let st = self.game.pads.find(&id).map(|p| p.state);
        self.game.pads.pointer_pad.step(st.as_ref(), dt_secs, 900.0)
    }
}

#[cfg(test)]
#[path = "pads_tests.rs"]
mod tests;

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod pointer_pad_tests {
    use super::*;
    use lumap_core::project::demo_project;
    use lumap_sources::live_input::gamepad::{ControllerKey, GamepadSource};

    #[test]
    fn assigned_controller_stick_and_two_buttons_drive_pointer_and_release_cleanly() {
        let mut e = Editor::new(demo_project(), None);
        let key = ControllerKey::Mac([0x44, 0, 0, 0, 0, 1]);
        let pad_id = key.id();
        let dev = ControllerDevice {
            key,
            slot: 0,
            rumble_slot: Some(0),
            light: None,
            state: GamepadState {
                connected: true,
                source: GamepadSource::Ds4Udp,
                left_x: 1.0,
                left_y: 0.575,
                buttons: GamepadButtons(GamepadButtons::SOUTH | GamepadButtons::EAST),
                ..GamepadState::default()
            },
        };
        e.set_pads(&[dev]);
        assert_eq!(e.step_pointer_pad(0.016), None, "off until assigned");

        e.assign_pointer_pad(Some(&pad_id));
        let step = e.step_pointer_pad(0.02).unwrap();
        assert!(step.dx > 0 && step.dy < 0);
        assert_eq!(step.left_down, Some(true));
        assert!(step.right_click);

        // Letting go releases held drag button cleanly.
        e.let_go_of_pads();
        let rel = e.assign_pointer_pad(None);
        assert_eq!(rel, None);
    }
}
