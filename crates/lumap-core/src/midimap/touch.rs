//! Where the faders and knobs of a controller stand, so that touching one never makes the wall
//! jump brighter.
//!
//! A fader sends its own place, not what the show has. So it moves nothing until it has reached
//! the value (or passed it), and has hold of it from then on, until something else moves the
//! value. One thing never waits: a fader pulled down below a level of light dims it at once.

use super::{MidiEvent, MidiKey, MidiMap, MidiMapping, MidiMode};
use crate::params::{ParamAddress, ParamPatch, ParamValue};
use crate::project::Project;
use std::collections::HashMap;

/// What lumap remembers of the controller between two messages. Nothing of it is in the show.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Touch {
    /// Where each control was last seen.
    places: HashMap<MidiKey, u8>,
    /// The value a control left its parameter at: while it is still that, the control has hold.
    held: HashMap<(MidiKey, String), f64>,
    /// The switch just learned by pressing it: letting go of it sets nothing.
    let_go: Option<MidiKey>,
}

/// What a fader that does not have hold of its value has to do to get it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Meet {
    /// Up, or down.
    pub up: bool,
    /// The value it has to meet.
    pub value: f64,
    /// Moving it the other way dims the light at once, without meeting anything.
    pub or_dim: bool,
}

/// Whether two values of a parameter are the same.
fn same(a: f64, b: f64) -> bool {
    (a - b).abs() < 1e-9
}

impl MidiMapping {
    /// Whether it is a fader or a knob that takes hold of its value. The strength of a pad's
    /// press is not a place.
    fn has_a_place(&self) -> bool {
        self.mode == MidiMode::Fader && !matches!(self.key, MidiKey::Note { .. })
    }

    /// `now`, or the end of the range nearest to it.
    fn within(&self, now: f64) -> f64 {
        now.max(self.min.min(self.max)).min(self.min.max(self.max))
    }

    /// Whether the fader reaches `now` going from `was` to `at`. One step of a knob is near
    /// enough: no knob can stand closer.
    fn reaches(&self, was: Option<u8>, at: u8, now: f64) -> bool {
        let here = self.value_at(at);
        let before = was.map_or(here, |w| self.value_at(w));
        let near = (self.max - self.min).abs() / 127.0 + 1e-9;
        let now = self.within(now);
        now >= here.min(before) - near && now <= here.max(before) + near
    }

    /// Whether going from `was` to `at` pulls the fader down below `now`, in value: on a range
    /// that is upside down that is up on the desk. The first touch says no direction.
    fn dims(&self, was: Option<u8>, at: u8, now: f64) -> bool {
        let here = self.value_at(at);
        here < now && was.is_some_and(|was| here < self.value_at(was))
    }
}

impl Touch {
    /// A control was just learned from `event`, for `address`. The value stays as it is.
    pub fn learned(&mut self, event: &MidiEvent, address: &str, mode: MidiMode) {
        self.stop_learning();
        self.places.insert(event.key, event.value);
        self.held.retain(|(key, _), _| *key != event.key);
        // Letting go of a blackout pad is always obeyed.
        if mode == MidiMode::Switch && event.pressed() && address != "/show/blackout" {
            self.let_go = Some(event.key);
        }
    }

    /// Forgets that anything was just learned: each message does what it is mapped to.
    pub fn stop_learning(&mut self) {
        self.let_go = None;
    }

    /// Another show is open: the controls stand where they stood, and have hold of nothing.
    pub fn new_show(&mut self) {
        self.stop_learning();
        self.held.clear();
    }

    /// Whether `event` still belongs to the learning of its control, and so sets nothing.
    pub fn ends_learning(&mut self, event: &MidiEvent) -> bool {
        if self.let_go != Some(event.key) {
            return false;
        }
        self.let_go = None;
        !event.pressed()
    }

    /// What `event` sets now, where `current` says what a parameter is. A fader that has not
    /// reached its value sets nothing, unless it is being pulled down below a level of light.
    /// Tell [`Self::landed`] what was set.
    pub fn patches(
        &mut self,
        map: &MidiMap,
        event: &MidiEvent,
        current: impl Fn(&ParamAddress) -> Option<ParamValue>,
    ) -> Vec<ParamPatch> {
        let was = self.places.insert(event.key, event.value);
        map.mappings
            .iter()
            .filter_map(|m| {
                let patch = m.patch(event)?;
                if !m.has_a_place() {
                    return Some(patch);
                }
                // A command such as a jump in the song has no value to meet.
                let Some(ParamValue::Number(now)) = current(&patch.address) else {
                    return Some(patch);
                };
                let follows = self.has_hold(m, now)
                    || m.reaches(was, event.value, now)
                    || (Project::is_light_level(&patch.address) && m.dims(was, event.value, now));
                follows.then_some(patch)
            })
            .collect()
    }

    /// `address` is `now` after the control `key` set it: the control has hold of it.
    pub fn landed(&mut self, key: MidiKey, address: &ParamAddress, now: Option<&ParamValue>) {
        if let Some(ParamValue::Number(now)) = now {
            self.held.insert((key, address.to_string()), *now);
        }
    }

    fn has_hold(&self, m: &MidiMapping, now: f64) -> bool {
        // Read first: what was typed may be spelled another way than the address it means.
        ParamAddress::parse(&m.address)
            .ok()
            .and_then(|address| self.held.get(&(m.key, address.to_string())))
            .is_some_and(|held| same(*held, now))
    }

    /// What the fader of `m` has to do before it moves its value, which is `now`. `None` when
    /// it has hold, waits for nothing, or has not been touched yet.
    #[must_use]
    pub fn to_meet(&self, m: &MidiMapping, now: Option<&ParamValue>) -> Option<Meet> {
        let Some(ParamValue::Number(now)) = now else {
            return None;
        };
        if !m.has_a_place() {
            return None;
        }
        let at = *self.places.get(&m.key)?;
        if self.has_hold(m, *now) || m.reaches(None, at, *now) {
            return None;
        }
        let here = m.value_at(at);
        let below = m.within(*now) > here;
        let light = ParamAddress::parse(&m.address).is_ok_and(|a| Project::is_light_level(&a));
        Some(Meet {
            // A range that runs backwards: up on the controller is down in value.
            up: below == (m.max > m.min),
            value: *now,
            // Not when it stands at the end already and cannot go lower.
            or_dim: light && below && here > m.min.min(m.max) + 1e-9,
        })
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    const KNOB: MidiKey = MidiKey::Cc {
        channel: 0,
        controller: 7,
    };
    const LIGHT: &str = "/show/master";
    const OTHER: &str = "/music/volume";

    /// A controller on one value, and a show that is only that value.
    struct Desk {
        map: MidiMap,
        touch: Touch,
        value: f64,
    }

    impl Desk {
        fn new(address: &str, value: f64) -> Self {
            let mut map = MidiMap::default();
            map.learn(KNOB, address, MidiMode::Fader);
            Self {
                map,
                touch: Touch::default(),
                value,
            }
        }

        /// Sends `at`, as the editor does, and gives the value after it.
        fn send(&mut self, at: u8) -> f64 {
            let value = self.value;
            let patches = self
                .touch
                .patches(&self.map, &cc(at), |_| Some(ParamValue::Number(value)));
            for p in patches {
                self.value = p.value.as_f64().unwrap();
                self.touch.landed(KNOB, &p.address, Some(&p.value));
            }
            self.value
        }

        fn to_meet(&self) -> Option<Meet> {
            let now = ParamValue::Number(self.value);
            self.touch.to_meet(&self.map.mappings[0], Some(&now))
        }
    }

    fn cc(value: u8) -> MidiEvent {
        MidiEvent { key: KNOB, value }
    }

    #[test]
    fn a_fader_below_the_value_raises_nothing_until_it_gets_there() {
        let mut d = Desk::new(LIGHT, 0.6);
        assert_eq!(d.to_meet(), None, "not touched yet");
        assert_eq!(d.send(10), 0.6);
        let up = Meet {
            up: true,
            value: 0.6,
            or_dim: true,
        };
        assert_eq!(d.to_meet(), Some(up));
        assert_eq!(d.send(40), 0.6);
        // 0.6 is between 74 and 90: it is passed, and the fader has it.
        assert_eq!(d.send(74), 0.6);
        assert_eq!(d.send(90), 90.0 / 127.0);
        assert_eq!(d.to_meet(), None);
        assert_eq!(d.send(20), 20.0 / 127.0, "held, it goes down too");
    }

    #[test]
    fn pulled_down_below_a_level_of_light_it_dims_at_once_and_has_hold() {
        let mut d = Desk::new(LIGHT, 0.9);
        assert_eq!(d.send(40), 0.9, "the first touch says no direction");
        assert_eq!(d.send(39), 39.0 / 127.0);
        assert_eq!(d.to_meet(), None);
        assert_eq!(d.send(41), 41.0 / 127.0, "from there it goes up as well");
        // At its very end it cannot be pulled further, and the words do not say so.
        let mut d = Desk::new(LIGHT, 0.9);
        d.send(0);
        assert!(!d.to_meet().unwrap().or_dim);
    }

    #[test]
    fn what_is_not_light_is_met_from_both_sides() {
        let mut d = Desk::new(OTHER, 0.9);
        assert_eq!(d.send(40), 0.9);
        assert_eq!(d.send(20), 0.9);
        assert!(!d.to_meet().unwrap().or_dim);
        assert_eq!(d.send(127), 1.0);
    }

    #[test]
    fn a_fader_above_the_value_comes_down_to_it_and_lets_go_when_something_else_moves_it() {
        let mut d = Desk::new(LIGHT, 0.2);
        assert_eq!(d.send(120), 0.2);
        let down = d.to_meet().unwrap();
        assert!(!down.up && !down.or_dim);
        assert_eq!(d.send(100), 0.2);
        assert_eq!(d.send(10), 10.0 / 127.0);
        // The phone moves it: the fader has to meet it again to raise it.
        d.value = 0.9;
        assert!(d.to_meet().unwrap().up);
        assert_eq!(d.send(11), 0.9);
        assert_eq!(d.send(127), 1.0);
    }

    #[test]
    fn a_range_upside_down_or_short_of_the_value_can_still_be_met() {
        let mut d = Desk::new(LIGHT, 0.9);
        d.map.set_range(0, 1.0, 0.0);
        assert_eq!(d.send(100), 0.9);
        let meet = d.to_meet().unwrap();
        assert!(!meet.up && meet.or_dim, "down on the desk is up in value");
        assert_eq!(d.send(90), 0.9, "brighter waits");
        assert_eq!(d.send(100), d.map.mappings[0].value_at(100), "darker not");
        // The value is above the range: its top end is where they meet.
        let mut d = Desk::new(OTHER, 0.9);
        d.map.set_range(0, 0.2, 0.8);
        assert_eq!(d.send(50), 0.9);
        assert!((d.send(127) - 0.8).abs() < 1e-9);
    }

    #[test]
    fn a_value_the_show_rounds_stays_in_hand() {
        let mut d = Desk::new(OTHER, 0.0);
        d.map.set_range(0, 0.0, 3.0);
        for at in (0..=64).chain([60]) {
            let set = d.send(at);
            // The show keeps whole numbers only, and `landed` is told what it kept.
            d.value = set.round();
            let kept = ParamValue::Number(d.value);
            let address = ParamAddress::parse(OTHER).unwrap();
            d.touch.landed(KNOB, &address, Some(&kept));
        }
        // At 64 the fader says 1.5 and the show keeps 2; a little down, 1.4, is 1 again.
        assert_eq!(d.value, 1.0);
    }

    #[test]
    fn a_command_with_no_value_is_sent() {
        let mut d = Desk::new(LIGHT, 0.6);
        assert_eq!(d.touch.patches(&d.map, &cc(3), |_| None).len(), 1);
    }

    #[test]
    fn levels_of_light_are_what_the_picture_is_multiplied_by() {
        let light = |a: &str| Project::is_light_level(&ParamAddress::parse(a).unwrap());
        for yes in [
            LIGHT,
            "/surface/logo/opacity",
            "/surface/logo/level",
            "/output/left/brightness",
            "/output/left/gain/r",
            "/ambient/level",
            "/ambient/piece/sky/opacity",
            "/ambient/piece/sky/layer/stars/opacity",
        ] {
            assert!(light(yes), "{yes}");
        }
        for no in [
            OTHER,
            "/output/left/gamma",
            "/output/left/contrast",
            "/output/left/blend/left/width",
            "/surface/logo/crop/x",
            "/source/logo/speed",
            "/ambient/sound_level",
        ] {
            assert!(!light(no), "{no}");
        }
    }

    #[test]
    fn letting_go_of_a_switch_that_was_just_learned_sets_nothing_but_blackout_is_obeyed() {
        let mut t = Touch::default();
        t.learned(&cc(127), "/surface/logo/visible", MidiMode::Switch);
        assert!(t.ends_learning(&cc(0)));
        assert!(!t.ends_learning(&cc(127)));
        assert!(!t.ends_learning(&cc(0)), "only once");
        t.learned(&cc(127), "/show/blackout", MidiMode::Switch);
        assert!(!t.ends_learning(&cc(0)));
    }
}
