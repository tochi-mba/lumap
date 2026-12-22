//! Where the faders and knobs of a controller stand, so that touching one makes nothing jump.
//!
//! A fader sends its own place, not what the show has. So it moves nothing until it has reached
//! the value (or passed it), and has hold of it from then on, until something else moves the
//! value. A knob that turns without end sends only "one up" or "one down", and moves the value
//! from where it is. lumap tells the two apart by the first few messages after one was learned.

use super::{Follow, MidiEvent, MidiKey, MidiMap, MidiMapping, MidiMode};
use crate::params::{ParamAddress, ParamPatch, ParamValue};
use std::collections::HashMap;

/// How many clicks take an endless knob from one end of its range to the other.
const CLICKS: f64 = 100.0;
/// How many times in a row the same small step says that a knob is endless. A fader never sends
/// the same place twice while it moves.
const SAME_STEPS: u8 = 3;
/// How many messages lumap waits for that; after them it takes the control for a fader.
const LEARN_MESSAGES: u8 = 12;

/// What lumap remembers of the controller between two messages. Nothing of it is in the show.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Touch {
    /// Where each control was last seen.
    places: HashMap<MidiKey, u16>,
    /// The value a control left its parameter at: while it is still that, the control has hold.
    held: HashMap<(MidiKey, String), f64>,
    /// The fader or knob just learned, while its first messages say which it is.
    trying: Option<Trying>,
    /// The switch just learned by pressing it: letting go of it sets nothing.
    let_go: Option<MidiKey>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
struct Trying {
    key: MidiKey,
    last: u16,
    same: u8,
    heard: u8,
}

/// What a message is, for a control that was just learned.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Learned {
    /// An ordinary message: do what it is mapped to.
    Ordinary,
    /// Part of the learning: it moves nothing.
    Swallowed,
    /// Part of the learning, and now it is clear that the knob is endless.
    Endless,
}

/// What a fader that does not have hold of its value has to do to get it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Meet {
    /// Up, or down.
    pub up: bool,
    /// The value it has to meet.
    pub value: f64,
}

/// How far one message of an endless knob turns it: around 0 (1 up, 127 down) or around 64
/// (65 up, 63 down), more when it is turned fast.
fn clicks(value: u16) -> i32 {
    let value = i32::from(value);
    match value {
        0 | 64 => 0,
        1..=39 => value,
        40..=88 => value - 64,
        _ => value - 128,
    }
}

/// Whether an endless knob turned slowly could have sent `value`.
fn small_step(value: u16) -> bool {
    (1..=7).contains(&clicks(value).abs())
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
    fn reaches(&self, was: Option<u16>, at: u16, now: f64) -> bool {
        let here = self.value_at(at);
        let before = was.map_or(here, |w| self.value_at(w));
        let near = (self.max - self.min).abs() / 127.0 + 1e-9;
        let now = self.within(now);
        now >= here.min(before) - near && now <= here.max(before) + near
    }
}

impl Touch {
    /// A control was just learned from `event`, for `address`. The value stays as it is.
    pub fn learned(&mut self, event: &MidiEvent, address: &str, mode: MidiMode) {
        self.stop_learning();
        self.places.insert(event.key, event.value);
        self.held.retain(|(key, _), _| *key != event.key);
        let knob = matches!(event.key, MidiKey::Cc { .. });
        if mode == MidiMode::Fader && knob && small_step(event.value) {
            self.trying = Some(Trying {
                key: event.key,
                last: event.value,
                same: 1,
                heard: 1,
            });
        }
        // Letting go of a blackout pad is always obeyed.
        if mode == MidiMode::Switch && event.pressed() && address != "/show/blackout" {
            self.let_go = Some(event.key);
        }
    }

    /// Forgets that anything was just learned: each message does what it is mapped to.
    pub fn stop_learning(&mut self) {
        self.trying = None;
        self.let_go = None;
    }

    /// Another show is open: the controls stand where they stood, and have hold of nothing.
    pub fn new_show(&mut self) {
        self.stop_learning();
        self.held.clear();
    }

    /// Whether `event` still belongs to the learning of its control.
    pub fn after_learning(&mut self, event: &MidiEvent) -> Learned {
        if self.let_go == Some(event.key) {
            self.let_go = None;
            if !event.pressed() {
                return Learned::Swallowed;
            }
        }
        let Some(mut trying) = self.trying.filter(|t| t.key == event.key) else {
            return Learned::Ordinary;
        };
        trying.same = if trying.last == event.value {
            trying.same + 1
        } else {
            1
        };
        trying.last = event.value;
        trying.heard += 1;
        self.trying = None;
        if trying.same >= SAME_STEPS {
            return Learned::Endless;
        }
        if !small_step(event.value) || trying.heard >= LEARN_MESSAGES {
            // A fader, and its place is still where it was learned: it reaches whatever it
            // passed since.
            return Learned::Ordinary;
        }
        self.trying = Some(trying);
        Learned::Swallowed
    }

    /// What `event` sets now, where `current` says what a parameter is. A fader that has not
    /// reached its value sets nothing. Tell [`Self::landed`] what was set.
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
                if !m.has_a_place() || m.follow == Follow::Jump {
                    return Some(patch);
                }
                // A command such as a jump in the song has no value to meet.
                let now = match current(&patch.address) {
                    Some(ParamValue::Number(now)) => Some(now),
                    _ => None,
                };
                if m.follow == Follow::Turn {
                    let step = (m.max - m.min) / CLICKS * f64::from(clicks(event.value));
                    let next = m.within(now? + step);
                    return Some(ParamPatch {
                        address: patch.address,
                        value: ParamValue::Number(next),
                    });
                }
                now.is_none_or(|now| self.has_hold(m, now) || m.reaches(was, event.value, now))
                    .then_some(patch)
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
        if !m.has_a_place() || m.follow != Follow::Meet {
            return None;
        }
        let at = *self.places.get(&m.key)?;
        if self.has_hold(m, *now) || m.reaches(None, at, *now) {
            return None;
        }
        let above = m.within(*now) > m.value_at(at);
        Some(Meet {
            // A range that runs backwards: up on the controller is down in value.
            up: above == (m.max > m.min),
            value: *now,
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

    /// A controller on Master, and a show that is only that value.
    struct Desk {
        map: MidiMap,
        touch: Touch,
        master: f64,
    }

    impl Desk {
        fn new(key: MidiKey, follow: Follow, master: f64) -> Self {
            let mut map = MidiMap::default();
            map.learn(key, "/show/master", MidiMode::Fader);
            map.set_follow(0, follow);
            Self {
                map,
                touch: Touch::default(),
                master,
            }
        }

        /// Sends `value`, as the editor does, and gives Master after it.
        fn send(&mut self, value: u16) -> f64 {
            let key = self.map.mappings[0].key;
            let master = self.master;
            let patches = self
                .touch
                .patches(&self.map, &MidiEvent { key, value }, |_| {
                    Some(ParamValue::Number(master))
                });
            for p in patches {
                self.master = p.value.as_f64().unwrap();
                self.touch.landed(key, &p.address, Some(&p.value));
            }
            self.master
        }

        fn to_meet(&self) -> Option<Meet> {
            let now = ParamValue::Number(self.master);
            self.touch.to_meet(&self.map.mappings[0], Some(&now))
        }
    }

    #[test]
    fn a_fader_below_the_value_moves_nothing_until_it_gets_there() {
        let mut d = Desk::new(KNOB, Follow::Meet, 0.6);
        assert_eq!(d.to_meet(), None, "not touched yet");
        assert_eq!(d.send(10), 0.6);
        let up = Meet {
            up: true,
            value: 0.6,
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
    fn a_fader_above_the_value_comes_down_to_it_and_lets_go_when_something_else_moves_it() {
        let mut d = Desk::new(KNOB, Follow::Meet, 0.2);
        assert_eq!(d.send(120), 0.2);
        assert!(!d.to_meet().unwrap().up);
        assert_eq!(d.send(100), 0.2);
        assert_eq!(d.send(10), 10.0 / 127.0);
        // The phone moves it: the fader has to meet it again.
        d.master = 0.9;
        assert!(d.to_meet().unwrap().up);
        assert_eq!(d.send(11), 0.9);
        assert_eq!(d.send(127), 1.0);
    }

    #[test]
    fn a_range_upside_down_or_short_of_the_value_can_still_be_met() {
        let mut d = Desk::new(KNOB, Follow::Meet, 0.9);
        d.map.set_range(0, 1.0, 0.0);
        assert_eq!(d.send(100), 0.9);
        assert!(!d.to_meet().unwrap().up, "down on the desk is up in value");
        // The value is above the range: its top end is where they meet.
        d.map.set_range(0, 0.2, 0.8);
        assert_eq!(d.send(50), 0.9);
        assert!((d.send(127) - 0.8).abs() < 1e-9);
    }

    #[test]
    fn a_value_the_show_rounds_stays_in_hand() {
        let mut d = Desk::new(KNOB, Follow::Meet, 0.0);
        d.map.set_range(0, 0.0, 3.0);
        for at in (0..=64).chain([60]) {
            let set = d.send(at);
            // The show keeps whole numbers only, and `landed` is told what it kept.
            d.master = set.round();
            let kept = ParamValue::Number(d.master);
            let address = ParamAddress::parse("/show/master").unwrap();
            d.touch.landed(KNOB, &address, Some(&kept));
        }
        // At 64 the fader says 1.5 and the show keeps 2; a little down, 1.4, is 1 again.
        assert_eq!(d.master, 1.0);
    }

    #[test]
    fn jump_goes_there_at_once_and_a_command_with_no_value_is_sent() {
        let mut d = Desk::new(KNOB, Follow::Jump, 0.6);
        assert_eq!(d.send(127), 1.0);
        d.map.set_follow(0, Follow::Meet);
        let event = MidiEvent {
            key: KNOB,
            value: 3,
        };
        assert_eq!(d.touch.patches(&d.map, &event, |_| None).len(), 1);
    }

    #[test]
    fn a_fader_that_sends_pitch_bend_is_met_too() {
        let mut d = Desk::new(MidiKey::Bend { channel: 0 }, Follow::Meet, 0.5);
        assert_eq!(d.send(16_383), 0.5);
        assert_eq!(d.send(9000), 0.5);
        assert_eq!(d.send(8000), 8000.0 / 16_383.0);
    }

    #[test]
    fn an_endless_knob_moves_the_value_from_where_it_is() {
        // Both ways that knobs say it.
        for (up, down) in [(1, 127), (65, 63)] {
            let mut d = Desk::new(KNOB, Follow::Turn, 0.5);
            assert!((d.send(up) - 0.51).abs() < 1e-9, "{up}");
            assert!((d.send(up) - 0.52).abs() < 1e-9, "{up}");
            assert!((d.send(down) - 0.51).abs() < 1e-9, "{down}");
            assert_eq!(d.to_meet(), None);
            d.master = 1.0;
            assert_eq!(d.send(up), 1.0, "the end of its range");
        }
        let mut fast = Desk::new(KNOB, Follow::Turn, 0.5);
        assert!((fast.send(5) - 0.55).abs() < 1e-9);
        assert!((fast.send(64) - 0.55).abs() < 1e-9, "no turn at all");
    }

    fn cc(value: u16) -> MidiEvent {
        MidiEvent { key: KNOB, value }
    }

    #[test]
    fn learning_tells_an_endless_knob_from_a_fader() {
        for step in [1, 127, 65, 63] {
            let mut t = Touch::default();
            t.learned(&cc(step), "/show/master", MidiMode::Fader);
            assert_eq!(t.after_learning(&cc(step)), Learned::Swallowed, "{step}");
            assert_eq!(t.after_learning(&cc(step)), Learned::Endless, "{step}");
            assert_eq!(t.after_learning(&cc(step)), Learned::Ordinary, "{step}");
        }
        // A fader learned at the bottom goes on through different places.
        let mut t = Touch::default();
        t.learned(&cc(1), "/show/master", MidiMode::Fader);
        for at in 2..=7 {
            assert_eq!(t.after_learning(&cc(at)), Learned::Swallowed, "{at}");
        }
        assert_eq!(t.after_learning(&cc(8)), Learned::Ordinary);
        // One that trembles there is taken for a fader in the end.
        t.learned(&cc(1), "/show/master", MidiMode::Fader);
        let ordinary = (0..20_u16)
            .position(|i| t.after_learning(&cc(2 - i % 2)) == Learned::Ordinary)
            .unwrap();
        assert_eq!(ordinary, 10);
        // One learned anywhere else is a fader at once.
        t.learned(&cc(100), "/show/master", MidiMode::Fader);
        assert_eq!(t.after_learning(&cc(100)), Learned::Ordinary);
        // Another control is not held up meanwhile.
        t.learned(&cc(1), "/show/master", MidiMode::Fader);
        let other = MidiEvent {
            key: MidiKey::Bend { channel: 0 },
            value: 1,
        };
        assert_eq!(t.after_learning(&other), Learned::Ordinary);
    }

    #[test]
    fn letting_go_of_a_switch_that_was_just_learned_sets_nothing_but_blackout_is_obeyed() {
        let mut t = Touch::default();
        t.learned(&cc(127), "/surface/logo/visible", MidiMode::Switch);
        assert_eq!(t.after_learning(&cc(0)), Learned::Swallowed);
        assert_eq!(t.after_learning(&cc(127)), Learned::Ordinary);
        assert_eq!(t.after_learning(&cc(0)), Learned::Ordinary, "only once");
        t.learned(&cc(127), "/show/blackout", MidiMode::Switch);
        assert_eq!(t.after_learning(&cc(0)), Learned::Ordinary);
    }
}
