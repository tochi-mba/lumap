//! Camera zones and hand gestures mapped onto parameter addresses, the way MIDI controls are.
//!
//! A zone reports how much is moving or present in a region of the camera view, a gesture
//! reports how sure the hand tracker is; both arrive as a value in `0..=1`. *Camera learn*
//! records which address an event drives, with the same three modes as MIDI learn. The table
//! is part of the project, so an installation's triggers travel with the show. Pure; the
//! camera and the trackers live in `lumap-vision` and the app.

use crate::midimap::MidiMode;
use crate::params::{ParamAddress, ParamPatch, ParamValue};
use serde::{Deserialize, Serialize};

/// A hand gesture the tracker recognises.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Gesture {
    /// Thumb and index finger touching: the pen is down.
    Pinch,
    /// A flat hand facing the camera.
    OpenPalm,
    /// A closed hand.
    Fist,
    /// A quick move to the left.
    SwipeLeft,
    /// A quick move to the right.
    SwipeRight,
    /// Thumb up, other fingers closed.
    ThumbsUp,
    /// Index finger out, the others closed.
    Point,
}

impl Gesture {
    /// Every gesture, in menu order.
    pub const ALL: [Self; 7] = [
        Self::Pinch,
        Self::OpenPalm,
        Self::Fist,
        Self::SwipeLeft,
        Self::SwipeRight,
        Self::ThumbsUp,
        Self::Point,
    ];

    /// What the interface calls it.
    pub fn label(self) -> &'static str {
        match self {
            Self::Pinch => "Pinch",
            Self::OpenPalm => "Open hand",
            Self::Fist => "Fist",
            Self::SwipeLeft => "Swipe left",
            Self::SwipeRight => "Swipe right",
            Self::ThumbsUp => "Thumbs up",
            Self::Point => "Point",
        }
    }

    /// The same sign in a mirror: a swipe to the left is one to the right, and every other sign
    /// is itself. A camera that faces somebody sees their left on its right.
    #[must_use]
    pub const fn mirrored(self) -> Self {
        match self {
            Self::SwipeLeft => Self::SwipeRight,
            Self::SwipeRight => Self::SwipeLeft,
            other => other,
        }
    }
}

/// What a camera event comes from.
#[derive(Debug, Clone, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CamKey {
    /// Motion or presence in a zone of the camera view.
    Zone {
        /// The zone's id.
        zone: String,
    },
    /// A hand gesture.
    Gesture {
        /// Which one.
        gesture: Gesture,
    },
}

impl CamKey {
    /// "Zone door", "Gesture Open hand".
    pub fn label(&self) -> String {
        match self {
            Self::Zone { zone } => format!("Zone {zone}"),
            Self::Gesture { gesture } => format!("Gesture {}", gesture.label()),
        }
    }
}

/// A reading from the camera: how much of `key` there is, in `0..=1`.
#[derive(Debug, Clone, PartialEq)]
pub struct CamEvent {
    /// What it comes from.
    pub key: CamKey,
    /// Amount, `0..=1`; at `0.5` or more a button is pressed and a switch is on.
    pub value: f64,
}

/// One mapping.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct CamMapping {
    /// Event to listen for.
    pub key: CamKey,
    /// Parameter to drive.
    pub address: String,
    /// Interpretation, as for MIDI.
    #[serde(default)]
    pub mode: MidiMode,
    /// Fader range start.
    #[serde(default)]
    pub min: f64,
    /// Fader range end.
    #[serde(default = "one")]
    pub max: f64,
}

fn one() -> f64 {
    1.0
}

/// The project's camera table.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
pub struct CamMap {
    /// Mappings in order; every match for a key fires.
    #[serde(default)]
    pub mappings: Vec<CamMapping>,
}

impl CamMap {
    /// Adds or replaces the mapping for `key` and `address`.
    pub fn learn(&mut self, key: CamKey, address: &str, mode: MidiMode) {
        self.mappings
            .retain(|m| !(m.key == key && m.address == address));
        self.mappings.push(CamMapping {
            key,
            address: address.to_string(),
            mode,
            min: 0.0,
            max: 1.0,
        });
    }

    /// Removes mappings for an address.
    pub fn forget(&mut self, address: &str) {
        self.mappings.retain(|m| m.address != address);
    }

    /// Removes every mapping that listens to a zone (when the zone is deleted).
    pub fn forget_zone(&mut self, zone: &str) {
        self.mappings
            .retain(|m| !matches!(&m.key, CamKey::Zone { zone: z } if z == zone));
    }

    /// Patches for an event on its own, as *Test fire* sends it: a button fires when it is
    /// pressed. What changes from one camera report to the next is [`CamMap::patches`].
    pub fn translate(&self, event: &CamEvent) -> Vec<ParamPatch> {
        self.mappings
            .iter()
            .filter(|m| m.key == event.key)
            .filter(|m| m.effective_mode() != MidiMode::Button || event.value >= PRESS_AT)
            .filter_map(|m| m.patch(event.value))
            .collect()
    }

    /// The patches worth sending this frame, given the previous and current readings of every
    /// key and the keys `pressed` now (see [`Presses`]): a fader whenever its value moves by
    /// more than `1/256`, a switch when it flips, a button when it is pressed.
    pub fn patches(
        &self,
        previous: &[CamEvent],
        current: &[CamEvent],
        pressed: &[CamEvent],
    ) -> Vec<ParamPatch> {
        let was = |key: &CamKey| {
            previous
                .iter()
                .find(|e| &e.key == key)
                .map_or(0.0, |e| e.value)
        };
        current
            .iter()
            .flat_map(|e| self.mappings.iter().map(move |m| (e, m)))
            .filter(|(e, m)| m.key == e.key)
            .filter(|(e, m)| {
                let was = was(&e.key);
                match m.effective_mode() {
                    MidiMode::Fader => (e.value - was).abs() > 1.0 / 256.0,
                    MidiMode::Switch => (was >= PRESS_AT) != (e.value >= PRESS_AT),
                    MidiMode::Button => pressed.iter().any(|p| p.key == e.key),
                }
            })
            .filter_map(|(e, m)| m.patch(e.value))
            .collect()
    }
}

impl CamMapping {
    /// Mode used at runtime: a fader tied to `/show/blackout` in an older show file is treated as
    /// a switch without changing what the file holds.
    #[must_use]
    pub fn effective_mode(&self) -> MidiMode {
        if self.mode == MidiMode::Fader && crate::camlearn::is_blackout(&self.address) {
            MidiMode::Switch
        } else {
            self.mode
        }
    }

    /// What a reading of `value` sends; a button is taken to be pressed.
    fn patch(&self, value: f64) -> Option<ParamPatch> {
        if !value.is_finite() || !self.min.is_finite() || !self.max.is_finite() {
            return None;
        }
        let address = ParamAddress::parse(&self.address).ok()?;
        let value = value.clamp(0.0, 1.0);
        let value = match self.effective_mode() {
            MidiMode::Fader => ParamValue::Number(self.min + (self.max - self.min) * value),
            MidiMode::Button => ParamValue::Bool(true),
            MidiMode::Switch => ParamValue::Bool(value >= PRESS_AT),
        };
        Some(ParamPatch { address, value })
    }
}

/// A reading this high presses a zone or a gesture.
pub const PRESS_AT: f64 = 0.5;
/// It is let go only when the reading falls to this, so one that hovers round
/// [`PRESS_AT`] presses once.
pub const RELEASE_AT: f64 = 0.35;

/// Seconds a sign of the hand is held before it counts: a hand that only passes through a shape
/// on its way somewhere is over it sooner, and a person hardly notices it.
pub const SIGN_HOLD: f64 = 0.25;
/// The same for an open hand that was closed before: hands open by themselves while people talk,
/// but do not stay so.
pub const OPEN_HOLD: f64 = 0.5;
/// Seconds a sign that counts may go unseen before it ends, from the first picture without it.
/// One missed picture ends nothing, however few pictures a second the camera sends.
pub const SIGN_LETS_GO: f64 = 0.15;
/// The most one picture adds to the time something was [`Held`]: two pictures seconds apart
/// show nothing of what the hand did between them.
const HELD_STEP: f64 = 0.25;

/// How long something has been held, counted over the pictures that show it.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Held {
    time: f64,
    last: Option<f64>,
}

impl Held {
    /// Takes the reading of the picture taken at `picture` (seconds) and gives the seconds held
    /// so far. `on` is false once it is let go. A picture that did not show the hand (`seen`
    /// false) neither counts nor ends anything, and the same picture read twice counts once.
    pub fn tick(&mut self, on: bool, seen: bool, picture: f64) -> f64 {
        if !on {
            *self = Self::default();
            return 0.0;
        }
        if !picture.is_finite() {
            return self.time;
        }
        if let Some(last) = self.last.filter(|_| seen) {
            self.time += (picture - last).clamp(0.0, HELD_STEP);
        }
        self.last = Some(picture);
        self.time
    }
}

/// Which zones and gestures are pressed, told once a visit: buttons and automations go by it.
///
/// Movement is all a zone measures, so somebody who walks in and stands still fades from it,
/// and shows again when they leave. That is one visit: the caller says in which zones somebody
/// is `staying`, and a zone that is moved in again before they left is not pressed again.
#[derive(Debug, Clone, Default)]
pub struct Presses {
    /// Pressed now.
    down: Vec<CamKey>,
    /// Told already, for a visit that goes on.
    here: Vec<CamKey>,
}

impl Presses {
    /// Takes the readings of one camera report and gives the ones just pressed.
    pub fn tick(&mut self, events: &[CamEvent], staying: &[String]) -> Vec<CamEvent> {
        let known = |key: &CamKey| events.iter().any(|e| &e.key == key);
        self.down.retain(known);
        self.here.retain(known);
        let mut pressed = Vec::new();
        for e in events {
            let was = self.down.contains(&e.key);
            let now = e.value >= if was { RELEASE_AT } else { PRESS_AT };
            if now && !was {
                self.down.push(e.key.clone());
                if !self.here.contains(&e.key) {
                    self.here.push(e.key.clone());
                    pressed.push(e.clone());
                }
            } else if !now {
                self.down.retain(|k| k != &e.key);
                let stays =
                    matches!(&e.key, CamKey::Zone { zone } if staying.iter().any(|s| s == zone));
                if !stays {
                    self.here.retain(|k| k != &e.key);
                }
            }
        }
        pressed
    }

    /// The camera stopped: nothing is pressed any more, and who was there when it stopped is
    /// not told again when it comes back.
    pub fn let_go(&mut self) {
        self.down.clear();
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    fn zone(id: &str, value: f64) -> CamEvent {
        CamEvent {
            key: CamKey::Zone { zone: id.into() },
            value,
        }
    }

    #[test]
    fn faders_scale_buttons_press_and_switches_follow() {
        let mut map = CamMap::default();
        map.learn(
            CamKey::Zone {
                zone: "door".into(),
            },
            "/show/master",
            MidiMode::Fader,
        );
        map.learn(
            CamKey::Zone {
                zone: "door".into(),
            },
            "/cue/go",
            MidiMode::Button,
        );
        map.learn(
            CamKey::Gesture {
                gesture: Gesture::OpenPalm,
            },
            "/show/blackout",
            MidiMode::Switch,
        );
        let patches = map.translate(&zone("door", 0.25));
        assert_eq!(patches.len(), 1, "the button stays up below one half");
        assert_eq!(patches[0].value, ParamValue::Number(0.25));
        let patches = map.translate(&zone("door", 2.0));
        assert_eq!(patches[0].value, ParamValue::Number(1.0), "clamped");
        assert_eq!(patches[1].value, ParamValue::Bool(true));
        let palm = |v| CamEvent {
            key: CamKey::Gesture {
                gesture: Gesture::OpenPalm,
            },
            value: v,
        };
        assert_eq!(map.translate(&palm(0.9))[0].value, ParamValue::Bool(true));
        assert_eq!(map.translate(&palm(0.1))[0].value, ParamValue::Bool(false));
        assert!(map.translate(&zone("window", 1.0)).is_empty());
    }

    #[test]
    fn learning_replaces_forgetting_removes_and_bad_addresses_are_skipped() {
        let mut map = CamMap::default();
        let door = CamKey::Zone {
            zone: "door".into(),
        };
        map.learn(door.clone(), "/show/master", MidiMode::Fader);
        map.learn(door.clone(), "/show/master", MidiMode::Switch);
        assert_eq!(map.mappings.len(), 1);
        assert_eq!(map.mappings[0].mode, MidiMode::Switch);
        map.learn(door.clone(), "not an address", MidiMode::Fader);
        assert_eq!(map.translate(&zone("door", 1.0)).len(), 1);
        map.forget("/show/master");
        assert_eq!(map.mappings.len(), 1);
        map.forget_zone("door");
        assert!(map.mappings.is_empty());
        assert_eq!(door.label(), "Zone door");
        assert_eq!(
            CamKey::Gesture {
                gesture: Gesture::ThumbsUp
            }
            .label(),
            "Gesture Thumbs up"
        );
        for g in Gesture::ALL {
            assert!(!g.label().is_empty());
        }
    }

    #[test]
    fn edges_send_buttons_once_switches_on_flips_and_faders_on_change() {
        let mut map = CamMap::default();
        map.learn(
            CamKey::Zone { zone: "b".into() },
            "/cue/go",
            MidiMode::Button,
        );
        map.learn(
            CamKey::Zone { zone: "s".into() },
            "/show/blackout",
            MidiMode::Switch,
        );
        map.learn(
            CamKey::Zone { zone: "f".into() },
            "/show/master",
            MidiMode::Fader,
        );
        let before = [zone("b", 0.2), zone("s", 0.2), zone("f", 0.5)];
        let now = [
            zone("b", 0.8),
            zone("s", 0.3),
            zone("f", 0.5),
            zone("x", 1.0),
        ];
        let mut presses = Presses::default();
        presses.tick(&before, &[]);
        let mut sent = |previous: &[CamEvent], current: &[CamEvent]| -> Vec<String> {
            let pressed = presses.tick(current, &[]);
            map.patches(previous, current, &pressed)
                .iter()
                .map(|p| p.address.to_string())
                .collect()
        };
        assert_eq!(sent(&before, &now), vec!["/cue/go"]);
        let later = [zone("b", 0.9), zone("s", 0.7), zone("f", 0.6)];
        assert_eq!(
            sent(&now, &later),
            vec!["/show/blackout", "/show/master"],
            "held buttons do not repeat"
        );
        // A key never seen before counts as released.
        let first = [zone("b", 1.0)];
        let pressed = Presses::default().tick(&first, &[]);
        assert_eq!(map.patches(&[], &first, &pressed).len(), 1);
    }

    #[test]
    fn a_fader_on_the_same_zone_does_not_press_its_button_again() {
        let mut map = CamMap::default();
        let b = || CamKey::Zone { zone: "b".into() };
        map.learn(b(), "/show/master", MidiMode::Fader);
        map.learn(b(), "/cue/go", MidiMode::Button);
        let mut presses = Presses::default();
        let mut go = 0;
        let mut previous = vec![zone("b", 0.0)];
        for v in [0.3, 0.6, 0.7, 0.8, 0.9, 0.7, 0.2] {
            let now = vec![zone("b", v)];
            let pressed = presses.tick(&now, &[]);
            let sent = map.patches(&previous, &now, &pressed);
            go += sent
                .iter()
                .filter(|p| p.value == ParamValue::Bool(true))
                .count();
            previous = now;
        }
        assert_eq!(go, 1);
    }

    #[test]
    fn one_visit_presses_once_and_a_wobble_does_not_press_again() {
        let mut p = Presses::default();
        let mut told = |values: &[f64], staying: &[String]| -> usize {
            values
                .iter()
                .map(|v| p.tick(&[zone("door", *v)], staying).len())
                .sum()
        };
        let door = ["door".to_string()];
        assert_eq!(told(&[0.1, 0.55, 0.45, 0.52, 0.4, 0.6], &[]), 1, "a wobble");
        assert_eq!(told(&[0.2, 0.0, 0.8], &[]), 1, "they left; somebody else");
        // They stand still, then walk out: the same visit. The next one is new.
        assert_eq!(told(&[0.1, 0.0, 0.9, 0.8], &door), 0);
        assert_eq!(told(&[0.1, 0.0], &[]), 0);
        assert_eq!(told(&[0.9], &[]), 1);
    }

    #[test]
    fn time_held_counts_the_pictures_that_show_it() {
        let near = |a: f64, b: f64| (a - b).abs() < 1e-9;
        let mut held = Held::default();
        assert_eq!(held.tick(true, true, 10.0), 0.0, "one picture is no time");
        assert!(near(held.tick(true, true, 10.1), 0.1));
        assert!(near(held.tick(true, true, 10.1), 0.1), "the same picture");
        assert!(near(held.tick(true, false, 10.2), 0.1), "not seen in it");
        assert!(near(held.tick(true, true, 10.3), 0.2), "carries on after");
        assert!(
            near(held.tick(true, true, 15.3), 0.45),
            "a camera that froze"
        );
        assert!(near(held.tick(true, true, 1.0), 0.45), "a clock begun anew");
        assert_eq!(held.tick(false, true, 1.1), 0.0);
        assert_eq!(held.tick(true, true, 1.2), 0.0, "from the start again");
    }

    #[test]
    fn a_mirror_turns_only_the_swipes_round() {
        assert_eq!(Gesture::SwipeLeft.mirrored(), Gesture::SwipeRight);
        assert_eq!(Gesture::SwipeRight.mirrored(), Gesture::SwipeLeft);
        for g in Gesture::ALL {
            assert_eq!(g.mirrored().mirrored(), g);
        }
        assert_eq!(Gesture::Fist.mirrored(), Gesture::Fist);
    }

    #[test]
    fn a_camera_that_stops_presses_nothing_again_when_it_comes_back() {
        let mut p = Presses::default();
        assert_eq!(p.tick(&[zone("door", 0.9)], &[]).len(), 1);
        p.let_go();
        assert!(p.tick(&[zone("door", 0.9)], &[]).is_empty());
        // A zone that is gone from the report is forgotten.
        assert!(p.tick(&[], &[]).is_empty());
        assert_eq!(p.tick(&[zone("door", 0.9)], &[]).len(), 1);
    }

    #[test]
    fn non_finite_values_and_timestamps_never_poison_cammap_or_held() {
        let mut map = CamMap::default();
        map.learn(
            CamKey::Zone {
                zone: "door".into(),
            },
            "/show/master",
            MidiMode::Fader,
        );
        assert!(map.translate(&zone("door", f64::NAN)).is_empty());
        assert!(map.translate(&zone("door", f64::INFINITY)).is_empty());
        let mut held = Held::default();
        assert_eq!(held.tick(true, true, 1.0), 0.0);
        assert_eq!(held.tick(true, true, f64::NAN), 0.0);
        assert_eq!(held.tick(true, true, f64::INFINITY), 0.0);
        assert!((held.tick(true, true, 1.1) - 0.1).abs() < 1e-9);
    }
}
