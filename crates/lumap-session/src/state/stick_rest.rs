//! Where each controller's sticks rest, and the drift it is noticed by.
//!
//! [`Editor::set_pads`] hands every frame's controllers through [`Editor::centre_devices`]
//! first: each pad with a measured rest (kept per machine in the settings file, by pad id) has
//! it taken off its sticks ([`rest::centre_state`]) before anything reads them, so the game,
//! the rules, the device cards and the controller card all see the same centred sticks, and
//! the one deadzone is applied after. "Centre sticks" ([`Editor::centre_sticks`]) samples
//! Player 1 hands-off for a second, and each device card's "Centre Pad N" ([`Editor::centre_pad`])
//! any one pad while the others play on; "Forget centre of Pad N"
//! ([`Editor::forget_stick_rest`]) drops a bad rest. [`Editor::watch_drift`] notices a rest
//! nobody measured.

use super::Editor;
use lumap_sources::live_input::gamepad::rest::{self, Centring, DriftWatch, RestSampler};
use lumap_sources::live_input::gamepad::{ControllerDevice, GamepadState};
use std::collections::BTreeMap;
use std::time::Instant;

/// The stick rests, the centring under way and the drift watch.
#[derive(Debug, Default)]
pub struct StickCare {
    /// Each pad's measured rest (`[lx, ly, rx, ry]`) by pad id; copied from and saved to the
    /// settings file by the app.
    pub rests: BTreeMap<String, [f32; 4]>,
    /// This frame's raw (uncentred) reading of each pad, by id.
    pub raw: Vec<(String, GamepadState)>,
    /// The pad being centred and its sampler.
    pub centring: Option<(String, RestSampler)>,
    /// The pad the drift watch is on.
    watched: Option<String>,
    /// The drift watch on Player 1's centred sticks.
    watch: DriftWatch,
    /// Player 1's drift this frame (`[lx, ly, rx, ry]`: the value each drifting axis rests at).
    pub drift: [Option<f32>; 4],
    /// The last centring's outcome, for the controller card.
    pub note: Option<String>,
}

impl StickCare {
    /// Player 1's raw reading this frame, if the pad `id` is here.
    #[must_use]
    pub fn raw_of(&self, id: &str) -> Option<GamepadState> {
        self.raw.iter().find(|(i, _)| i == id).map(|(_, s)| *s)
    }
}

impl Editor {
    /// The id of the pad playing Player 1 this frame.
    #[must_use]
    pub fn player_pad_id(&self) -> Option<String> {
        let r = &self.game.pads;
        r.lookup
            .player1()
            .and_then(|i| r.pads.get(i))
            .map(|p| p.id.clone())
    }

    /// Player 1's reading before its rest was taken off (the controller card shows it small).
    #[must_use]
    pub fn player_raw_pad(&self) -> GamepadState {
        self.player_pad_id()
            .and_then(|id| self.game.sticks.raw_of(&id))
            .unwrap_or(self.game.gamepad_state)
    }

    /// True while "Centre sticks" is sampling.
    #[must_use]
    pub fn centring_sticks(&self) -> bool {
        self.game.sticks.centring.is_some()
    }

    /// Starts measuring where Player 1's sticks rest (hands off for about a second). `false`
    /// when no controller plays.
    pub fn centre_sticks(&mut self) -> bool {
        self.centre_sticks_at(None, Instant::now())
    }

    /// Starts measuring where pad `id`'s sticks rest (the button on its device card). `false`
    /// when that pad is not here.
    pub fn centre_pad(&mut self, id: &str) -> bool {
        self.centre_sticks_at(Some(id), Instant::now())
    }

    /// Starts measuring where a pad's sticks rest at `now`: pad `pad` by id, or Player 1 with
    /// `None`. The other pads play on while it samples. `false` when that pad is not here.
    pub fn centre_sticks_at(&mut self, pad: Option<&str>, now: Instant) -> bool {
        let id = match pad {
            Some(id) => self
                .game
                .sticks
                .raw_of(id)
                .filter(|s| s.connected)
                .map(|_| id.to_string()),
            None => self
                .player_pad_id()
                .filter(|_| self.game.gamepad_state.connected),
        };
        let Some(id) = id else {
            self.game.sticks.note = Some("No controller to centre.".into());
            return false;
        };
        self.game.sticks.centring = Some((id, RestSampler::new(now)));
        self.game.sticks.note = Some("Centring: hands off the controller.".into());
        true
    }

    /// The pad being centred now, by id.
    #[must_use]
    pub fn centring_pad(&self) -> Option<&str> {
        self.game
            .sticks
            .centring
            .as_ref()
            .map(|(id, _)| id.as_str())
    }

    /// Pad `id`'s measured rest (`[lx, ly, rx, ry]`), if it has one.
    #[must_use]
    pub fn stick_rest_of(&self, id: &str) -> Option<[f32; 4]> {
        self.game.sticks.rests.get(id).copied()
    }

    /// Forgets pad `id`'s measured rest (a bad centre, or another pad that took over its
    /// `XInput` slot): its sticks are read raw again. The app saves the settings file when the
    /// rests change. `false` when it had none.
    pub fn forget_stick_rest(&mut self, id: &str, label: &str) -> bool {
        let care = &mut self.game.sticks;
        if care.rests.remove(id).is_none() {
            return false;
        }
        care.note = Some(format!("Forgot the centre of {label}."));
        // A rest nobody measured is watched for again from the start.
        care.watch = DriftWatch::default();
        care.drift = [None; 4];
        true
    }

    /// Takes this frame's devices: remembers their raw readings, feeds a centring under way,
    /// and returns them with each pad's measured rest taken off its sticks.
    pub fn centre_devices(
        &mut self,
        devices: &[ControllerDevice],
        now: Instant,
    ) -> Vec<ControllerDevice> {
        let care = &mut self.game.sticks;
        care.raw = devices.iter().map(|d| (d.id(), d.state)).collect();
        if let Some((id, sampler)) = care.centring.as_mut() {
            let raw = care.raw.iter().find(|(i, _)| i == id).map(|(_, s)| s);
            match sampler.feed(now, raw) {
                Centring::Sampling => {}
                Centring::Done(rest) => {
                    let id = id.clone();
                    care.note = Some(format!(
                        "Sticks centred (rested at LX {:+.2} LY {:+.2} RX {:+.2} RY {:+.2}).",
                        rest[0], rest[1], rest[2], rest[3]
                    ));
                    care.rests.insert(id, rest);
                    care.centring = None;
                    care.watch = DriftWatch::default();
                    care.drift = [None; 4];
                }
                Centring::Refused(why) => {
                    care.note = Some(why.to_string());
                    care.centring = None;
                }
            }
        }
        devices
            .iter()
            .map(|d| match care.rests.get(&d.id()) {
                Some(r) => ControllerDevice {
                    state: rest::centre_state(d.state, *r),
                    ..*d
                },
                None => *d,
            })
            .collect()
    }

    /// Watches Player 1's centred sticks for a rest off the middle (see
    /// [`rest::DriftWatch`]); the controller card shows [`Self::stick_drift_line`].
    pub fn watch_drift(&mut self, now: Instant) {
        let id = self.player_pad_id();
        let pad = self.game.gamepad_state;
        let care = &mut self.game.sticks;
        if care.watched != id {
            care.watched = id;
            care.watch = DriftWatch::default();
        }
        care.drift = if care.centring.is_some() {
            [None; 4]
        } else {
            care.watch.feed(now, &pad)
        };
    }

    /// The controller card's drift line (`Left stick drifts (rests at +0.15)`), if any.
    #[must_use]
    pub fn stick_drift_line(&self) -> Option<String> {
        rest::drift_line(self.game.sticks.drift)
    }
}

#[cfg(test)]
#[path = "stick_rest_tests.rs"]
mod tests;
