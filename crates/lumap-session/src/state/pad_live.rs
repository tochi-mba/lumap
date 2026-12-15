//! What each controller has been doing, from one frame to the next: whether somebody is
//! pressing it, whether it was moved since it was located, whether its battery was low when it
//! went, what its light bar was last told, and the buzz waiting for it.
//!
//! Every controller has its own, kept under its id while it is here and for as long as the
//! show has a part for it, so a lamp whose battery dies is missed by name and carries on when
//! it is back.

use super::pads::PadView;
use lumap_core::game::RumblePulse;
use lumap_sources::live_input::gamepad::GamepadState;
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

/// A light bar's colour and its blink (`0, 0` is steady).
pub type Light = ([u8; 3], u8, u8);

/// How long a card stays lit after the last press.
pub const PRESSED_FOR: Duration = Duration::from_millis(1200);
/// A button held down this long is something leaning on it, not a hand.
const LEANING: Duration = Duration::from_secs(6);
/// How far a stick or a trigger moves before it counts as being used.
const USED: f32 = 0.45;
/// How far a controller tips, in degrees, before it has been moved.
const TIPPED: f32 = 15.0;
/// How fast it turns, in degrees a second, while it is carried...
const CARRIED: f32 = 90.0;
/// ...for at least this long, so a knock on the table is not a move.
const CARRIED_FOR: Duration = Duration::from_millis(300);
/// How still it must be for its lie to be read, in degrees a second.
const STILL: f32 = 10.0;
/// The least time between two reports to one light bar (Bluetooth has room for about this).
const LIGHT_EVERY: Duration = Duration::from_millis(50);

/// What a light bar was last told, through which link, and when.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Teller(Option<(u8, Light, Instant)>);

impl Teller {
    /// Whether the light bar on `link` is to be told `light` at `now`. A change waits its turn
    /// unless it is `urgent` (the lights go out for a scan); the same colour is not told twice.
    pub fn tell(&mut self, link: u8, light: Light, urgent: bool, now: Instant) -> bool {
        let due = match self.0 {
            Some((to, shown, at)) if to == link => {
                shown != light && (urgent || now.saturating_duration_since(at) >= LIGHT_EVERY)
            }
            _ => true,
        };
        if due {
            self.0 = Some((link, light, now));
        }
        due
    }

    /// What it was last told.
    #[must_use]
    pub fn told(&self) -> Option<Light> {
        self.0.map(|(_, light, _)| light)
    }
}

/// One controller's memory.
#[derive(Debug, Clone)]
pub struct PadLive {
    /// When it was last here.
    pub seen: Instant,
    /// Whether it is here now.
    pub here: bool,
    /// Its battery was low when it was last seen.
    pub low: bool,
    /// Its last reading.
    pub last: GamepadState,
    /// Somebody last pressed something on it.
    pub pressed: Option<Instant>,
    /// It was moved since it was located.
    pub moved: bool,
    /// A buzz waiting to be sent to it.
    pub rumble: Option<RumblePulse>,
    /// What its light bar is to show; `None` before it was worked out.
    pub light: Option<Light>,
    /// Why it could not be located when that was last tried.
    pub trouble: Option<String>,
    /// What its light bar was last told.
    pub teller: Teller,
    /// Since when what is held down on it has not changed.
    same_since: Instant,
    /// Which way was down when it last lay still.
    lie: Option<[f32; 3]>,
    /// Since when it has been turning.
    turning: Option<Instant>,
    /// Its own buzz shakes it until then.
    buzzing: Option<Instant>,
}

fn length(v: [f32; 3]) -> f32 {
    v.iter().map(|c| c * c).sum::<f32>().sqrt()
}

/// The angle between two directions, in degrees; 0 when either is none.
fn angle(a: [f32; 3], b: [f32; 3]) -> f32 {
    let size = length(a) * length(b);
    if size < 1e-3 || !size.is_finite() {
        return 0.0;
    }
    let dot: f32 = a.iter().zip(&b).map(|(x, y)| x * y).sum();
    (dot / size).clamp(-1.0, 1.0).acos().to_degrees()
}

/// What is held down or pushed on a controller, coarsely: equal readings are the same hold.
fn hold(s: &GamepadState) -> (u16, [bool; 6]) {
    let far = |v: f32| v.abs() > USED;
    let pulled = |v: u8| f32::from(v) / 255.0 > USED;
    (
        s.buttons.0,
        [
            far(s.left_x),
            far(s.left_y),
            far(s.right_x),
            far(s.right_y),
            pulled(s.lt),
            pulled(s.rt),
        ],
    )
}

impl PadLive {
    fn new(state: &GamepadState, now: Instant) -> Self {
        Self {
            seen: now,
            here: true,
            low: state.is_low_battery(),
            last: *state,
            pressed: None,
            moved: false,
            rumble: None,
            light: None,
            trouble: None,
            teller: Teller::default(),
            same_since: now,
            lie: None,
            turning: None,
            buzzing: None,
        }
    }

    /// Takes this frame's reading.
    fn feel(&mut self, state: &GamepadState, now: Instant) {
        if !self.here {
            // Back again: its light bar knows nothing of what it was told before.
            self.teller = Teller::default();
            self.here = true;
        }
        self.seen = now;
        self.low = state.is_low_battery();
        let held = hold(state);
        if held != hold(&self.last) {
            self.same_since = now;
        }
        let used = held != (0, [false; 6]);
        if used && now.saturating_duration_since(self.same_since) < LEANING {
            self.pressed = Some(now);
        }
        self.last = *state;
        self.feel_motion(state, now);
    }

    /// Notices a controller that was tipped over or carried off.
    fn feel_motion(&mut self, state: &GamepadState, now: Instant) {
        let still_buzzing = self.buzzing.is_some_and(|until| now < until);
        if !state.motion || still_buzzing {
            return;
        }
        let turning = length(state.gyro);
        if turning > CARRIED {
            let since = *self.turning.get_or_insert(now);
            self.moved |= now.saturating_duration_since(since) >= CARRIED_FOR;
            return;
        }
        self.turning = None;
        let weight = length(state.accel);
        if turning < STILL && (0.8..1.2).contains(&weight) {
            match self.lie {
                Some(lie) => self.moved |= angle(lie, state.accel) > TIPPED,
                None => self.lie = Some(state.accel),
            }
        }
    }

    /// Nothing is held on it any more, as far as anybody can tell: `state` is it at rest.
    pub fn let_go(&mut self, state: GamepadState) {
        self.last = state;
        self.pressed = None;
    }

    /// How far its harder-pulled trigger is pulled, `0..=1`; nothing for one that something
    /// leans on.
    #[must_use]
    pub fn trigger(&self, now: Instant) -> f32 {
        if !self.here || now.saturating_duration_since(self.same_since) >= LEANING {
            return 0.0;
        }
        f32::from(self.last.lt.max(self.last.rt)) / 255.0
    }

    /// It stands where the show says it does, from now on.
    pub fn settle(&mut self) {
        self.moved = false;
        self.trouble = None;
        self.lie = None;
        self.turning = None;
    }

    /// Somebody is pressing something on it.
    #[must_use]
    pub fn is_pressed(&self, now: Instant) -> bool {
        self.pressed
            .is_some_and(|at| self.here && now.saturating_duration_since(at) < PRESSED_FOR)
    }

    /// Adds `pulse` to the buzz waiting for it.
    pub fn buzz(&mut self, pulse: RumblePulse) {
        self.rumble = Some(match self.rumble {
            Some(prev) if !prev.is_stop() && !pulse.is_stop() => prev.merge(pulse),
            _ => pulse,
        });
    }

    /// The buzz waiting for it, to send now.
    pub fn take_buzz(&mut self, now: Instant) -> Option<RumblePulse> {
        let pulse = self.rumble.take()?;
        self.shaken(now, pulse.duration_ms);
        Some(pulse)
    }

    /// It is about to shake itself for `ms`.
    pub fn shaken(&mut self, now: Instant, ms: u32) {
        let until = now + Duration::from_millis(u64::from(ms) + 500);
        self.buzzing = Some(self.buzzing.map_or(until, |b| b.max(until)));
    }
}

/// Every controller's memory, by id.
#[derive(Debug, Clone, Default)]
pub struct PadMemory(BTreeMap<String, PadLive>);

impl PadMemory {
    /// Takes this frame's controllers. Those gone are kept while `wanted` (the show has a part
    /// for them) and forgotten otherwise. Returns the ids of those that came and those that
    /// went since the last frame.
    pub fn follow(
        &mut self,
        pads: &[PadView],
        wanted: impl Fn(&str) -> bool,
        now: Instant,
    ) -> (Vec<String>, Vec<String>) {
        let (mut came, mut went) = (Vec::new(), Vec::new());
        for (id, live) in &mut self.0 {
            if live.here && pads.iter().all(|p| p.id != *id) {
                live.here = false;
                live.pressed = None;
                live.rumble = None;
                went.push(id.clone());
            }
        }
        for p in pads {
            match self.0.get_mut(&p.id) {
                Some(live) => {
                    if !live.here {
                        came.push(p.id.clone());
                    }
                    live.feel(&p.state, now);
                }
                None => {
                    came.push(p.id.clone());
                    let mut live = PadLive::new(&p.state, now);
                    live.feel(&p.state, now);
                    self.0.insert(p.id.clone(), live);
                }
            }
        }
        self.0.retain(|id, live| live.here || wanted(id));
        (came, went)
    }

    /// The memory of the controller `id`.
    #[must_use]
    pub fn get(&self, id: &str) -> Option<&PadLive> {
        self.0.get(id)
    }

    /// [`Self::get`] to change.
    pub fn get_mut(&mut self, id: &str) -> Option<&mut PadLive> {
        self.0.get_mut(id)
    }

    /// Every controller here now.
    pub fn here(&self) -> impl Iterator<Item = (&String, &PadLive)> {
        self.0.iter().filter(|(_, l)| l.here)
    }

    /// Every one stands where the show says it does, as far as anybody can tell (another show
    /// was opened).
    pub fn settle(&mut self) {
        for live in self.0.values_mut() {
            live.settle();
        }
    }

    /// Drops every buzz waiting.
    pub fn hush(&mut self) {
        for live in self.0.values_mut() {
            live.rumble = None;
        }
    }

    /// No light bar is taken to show what it was last told (the link to them was opened
    /// again).
    pub fn forget_lights(&mut self) {
        for live in self.0.values_mut() {
            live.teller = Teller::default();
        }
    }
}

#[cfg(test)]
#[path = "pad_live_tests.rs"]
mod tests;
