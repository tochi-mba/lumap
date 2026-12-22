//! Where the faders and knobs of a controller stand, so that touching one never makes the wall
//! jump brighter.
//!
//! A fader sends its own place, not what the show has. So it moves nothing until it has reached
//! the value (or passed it), and has hold of it from then on, until something else moves the
//! value. One thing never waits: a fader pulled down below a level of light dims it at once.
//! A fader that has hold of a level of light raises it by no more than its own movement.

use super::{MidiEvent, MidiKey, MidiMap, MidiMapping, MidiMode};
use crate::params::{ParamAddress, ParamPatch, ParamValue};
use crate::project::Project;
use std::collections::HashMap;

/// How far down a fader must come, from the highest it stood since it last had hold, before it
/// is a hand pulling it and not a fader that trembles where it rests: one step either way is two.
const CLEAR_PULL: u8 = 3;

/// One control on one parameter.
type Spot = (MidiKey, String);

/// What a control last set.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Hold {
    /// The value it stood at itself.
    sent: f64,
    /// What the parameter was then: `None` until [`Touch::landed`] says so.
    kept: Option<f64>,
}

/// What lumap remembers of the controller between two messages. Nothing of it is in the show.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Touch {
    /// Where each control was last seen.
    places: HashMap<MidiKey, u8>,
    /// What each control last set: while neither has moved since, the control has hold.
    held: HashMap<Spot, Hold>,
    /// The brightest place of each control that waits below a level of light.
    tops: HashMap<Spot, u8>,
    /// It has been said once that a fader waits.
    said: bool,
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
    /// It cannot meet it: the level of light is above the fader's range, and only dimming takes hold.
    pub out_of_reach: bool,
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

    /// Whether `now` is above everything the fader can give.
    fn below(&self, now: f64) -> bool {
        self.within(now) < now - 1e-9
    }

    /// One step of the controller, in value.
    fn step(&self) -> f64 {
        (self.max - self.min).abs() / 127.0 + 1e-9
    }

    /// Whether the fader reaches `now` going from `was` to `at`. One step of a knob is near
    /// enough: no knob can stand closer.
    fn reaches(&self, was: Option<u8>, at: u8, now: f64) -> bool {
        let here = self.value_at(at);
        let before = was.map_or(here, |w| self.value_at(w));
        let near = self.step();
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
        self.tops.retain(|(key, _), _| *key != event.key);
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
        self.tops.clear();
    }

    /// Whether `event` still belongs to the learning of its control, and so sets nothing.
    pub fn ends_learning(&mut self, event: &MidiEvent) -> bool {
        if self.let_go != Some(event.key) {
            return false;
        }
        self.let_go = None;
        !event.pressed()
    }

    /// Whether this is the first time a fader waits since the controller was opened.
    pub fn waits_first_time(&mut self) -> bool {
        !std::mem::replace(&mut self.said, true)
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
        let mut out = Vec::new();
        for m in &map.mappings {
            let Some(mut patch) = m.patch(event) else {
                continue;
            };
            // A command such as a jump in the song has no value to meet.
            if let (true, Some(ParamValue::Number(now))) =
                (m.has_a_place(), current(&patch.address))
            {
                let light = Project::is_light_level(&patch.address);
                let spot = (event.key, patch.address.to_string());
                let Some(to) = self.follows(m, spot, was, event.value, now, light) else {
                    continue;
                };
                patch.value = ParamValue::Number(to);
            }
            out.push(patch);
        }
        out
    }

    /// Where the fader of `m`, gone from `was` to `at`, takes its value, which is `now`. `None`
    /// while it waits, and for the first message after the port is opened, which only says where the
    /// fader stands: some controllers send every place when they are plugged in.
    fn follows(
        &mut self,
        m: &MidiMapping,
        spot: Spot,
        was: Option<u8>,
        at: u8,
        now: f64,
        light: bool,
    ) -> Option<f64> {
        let was = was?;
        let (here, before) = (m.value_at(at), m.value_at(was));
        let held = self.has_hold(&spot, before, now);
        let pulled = light && self.is_pulled(m, &spot, was, at, now);
        // The top of a range below the value is no meeting: a fader that trembles there would dim
        // the light to it.
        let met = m.reaches(Some(was), at, now) && !(light && m.below(now));
        if !(held || pulled || met) {
            return None;
        }
        let mut to = here;
        if light && here > now {
            // Brighter by no more than the fader itself went up. It stands higher than its value
            // when its range starts above it: from there they go up and down together.
            let moved = here - before;
            if moved <= 0.0 && !held {
                return None;
            }
            if moved <= 0.0 || here - now > moved + m.step() {
                to = (now + moved).max(0.0);
            }
        }
        self.tops.remove(&spot);
        let kept = None;
        self.held.insert(spot, Hold { sent: here, kept });
        Some(to)
    }

    /// Whether the fader, below the level of light `now`, is clearly being pulled down. Up and
    /// down are the light's: on a range that is upside down that is the other way on the desk.
    fn is_pulled(&mut self, m: &MidiMapping, spot: &Spot, was: u8, at: u8, now: f64) -> bool {
        let here = m.value_at(at);
        let mut top = self.tops.get(spot).copied().unwrap_or(was);
        // Above its value it is not under a pull: what counts is measured from where it goes below.
        if here >= now || here > m.value_at(top) {
            top = at;
        }
        self.tops.insert(spot.clone(), top);
        here < now && here < m.value_at(top) && top.abs_diff(at) >= CLEAR_PULL
    }

    /// `address` is `now` after the control `key` set it: the control has hold of it.
    pub fn landed(&mut self, key: MidiKey, address: &ParamAddress, now: Option<&ParamValue>) {
        if let (Some(ParamValue::Number(now)), Some(hold)) =
            (now, self.held.get_mut(&(key, address.to_string())))
        {
            hold.kept = Some(*now);
        }
    }

    /// Whether a control that stands at the value `here` still has hold of `now`.
    fn has_hold(&self, spot: &Spot, here: f64, now: f64) -> bool {
        self.held.get(spot).is_some_and(|hold| {
            same(hold.sent, here) && hold.kept.is_some_and(|kept| same(kept, now))
        })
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
        let here = m.value_at(at);
        // Read first: what was typed may be spelled another way than the address it means.
        let address = ParamAddress::parse(&m.address).ok()?;
        let spot = (m.key, address.to_string());
        let light = Project::is_light_level(&address);
        let out_of_reach = light && m.below(*now);
        if self.has_hold(&spot, here, *now) || (m.reaches(None, at, *now) && !out_of_reach) {
            return None;
        }
        let below = *now > here && (out_of_reach || m.within(*now) > here);
        let top = self.tops.get(&spot).copied().unwrap_or(at);
        let darkest = if m.max > m.min { 0 } else { 127 };
        Some(Meet {
            // A range that runs backwards: up on the controller is down in value.
            up: below == (m.max > m.min),
            value: *now,
            // Not when it stands so near its end that it cannot be clearly pulled any more.
            or_dim: light && below && at != darkest && top.abs_diff(darkest) >= CLEAR_PULL,
            out_of_reach,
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
        /// A fader over `min..=max` that stands at `at`, on a value at `value`.
        fn ranged(address: &str, value: f64, min: f64, max: f64, at: u8) -> Self {
            let mut d = Self::new(address, value);
            assert!(d.map.set_range(0, min, max));
            assert_eq!(d.send(at), value, "the first message");
            d
        }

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
            out_of_reach: false,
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
        assert_eq!(d.send(39), 0.9);
        assert_eq!(d.send(38), 0.9, "two steps may be a tremble");
        assert_eq!(d.send(37), 37.0 / 127.0);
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
        assert_eq!(d.send(91), 0.9, "one step");
        assert_eq!(d.send(100), d.map.mappings[0].value_at(100), "darker not");
        // The value is above the range: its top end is where they meet.
        let mut d = Desk::new(OTHER, 0.9);
        d.map.set_range(0, 0.2, 0.8);
        assert_eq!(d.send(50), 0.9);
        assert!((d.send(127) - 0.8).abs() < 1e-9);
    }

    #[test]
    fn a_fader_that_trembles_where_it_rests_changes_nothing() {
        let mut d = Desk::new(LIGHT, 0.8);
        for at in [50, 51, 50, 49, 50, 51, 49] {
            assert_eq!(d.send(at), 0.8, "{at}");
        }
        assert_eq!(d.send(48), 48.0 / 127.0, "three steps are a hand");
        // Wherever it rests away from its value.
        for rest in (1..=98).chain(105..=126) {
            let mut d = Desk::new(LIGHT, 0.8);
            for up in [0, 1, 2, 0, 2, 1, 1, 0].into_iter().cycle().take(200) {
                assert_eq!(d.send(rest - 1 + up), 0.8, "at {rest}");
            }
        }
        // It stood above its value, which a cue then raised over it: its old height is no pull.
        let mut d = Desk::new(LIGHT, 0.2);
        d.send(120);
        d.send(60);
        d.value = 0.9;
        for at in [61, 60, 61] {
            assert_eq!(d.send(at), 0.9, "{at}");
        }
        assert_eq!(d.send(40), 40.0 / 127.0);
    }

    #[test]
    fn a_range_that_ends_below_the_light_dims_it_by_a_pull_only() {
        let mut d = Desk::ranged(LIGHT, 1.0, 0.2, 0.8, 100);
        for at in [127, 126, 127, 125, 127] {
            assert_eq!(d.send(at), 1.0, "a tremble at the top, {at}");
        }
        let meet = d.to_meet().unwrap();
        assert!(meet.out_of_reach && meet.or_dim);
        assert!((d.send(100) - d.map.mappings[0].value_at(100)).abs() < 1e-9);
        assert_eq!(d.to_meet(), None);
        assert!((d.send(127) - 0.8).abs() < 1e-9, "it has hold now");
    }

    #[test]
    fn at_the_very_end_the_words_promise_only_what_happens() {
        let mut d = Desk::new(LIGHT, 0.9);
        d.send(2);
        assert!(
            !d.to_meet().unwrap().or_dim,
            "two steps are all that is left"
        );
        assert_eq!(d.send(0), 0.9);
        d.send(3);
        assert!(d.to_meet().unwrap().or_dim);
        assert_eq!(d.send(0), 0.0);
    }

    #[test]
    fn the_first_message_of_a_controller_never_acts() {
        // Every place there is, sent when it is plugged in: 0 too, and one beside the value.
        for at in 0..=127 {
            assert_eq!(Desk::new(LIGHT, 0.8).send(at), 0.8, "{at}");
            assert_eq!(Desk::new(OTHER, 0.8).send(at), 0.8, "{at}");
        }
    }

    #[test]
    fn a_range_that_starts_above_the_value_raises_it_only_as_far_as_the_fader_moves() {
        let mut d = Desk::ranged(LIGHT, 0.0, 0.2, 0.8, 0);
        let step = 0.6 / 127.0;
        assert!((d.send(1) - step).abs() < 1e-9, "not 0.2");
        assert!((d.send(2) - 2.0 * step).abs() < 1e-9);
        assert_eq!(d.to_meet(), None, "it has hold");
        // A tremble goes back as far as it went up: it never climbs by itself.
        for _ in 0..20 {
            d.send(3);
            d.send(2);
        }
        assert!((d.value - 2.0 * step).abs() < 1e-9, "{}", d.value);
        assert!((d.send(127) - 0.6).abs() < 1e-9);
        // Step by step: one message to the bottom would stop at the range's own bottom, 0.2.
        for at in (0..127).rev() {
            d.send(at);
        }
        assert!(d.value.abs() < 1e-9, "and all of it goes again");
        // Coming down onto the bottom of such a range does not raise anything either.
        let mut d = Desk::ranged(LIGHT, 0.0, 0.2, 0.8, 40);
        assert_eq!(d.send(0), 0.0);
    }

    #[test]
    fn no_message_raises_the_light_by_more_than_the_fader_went_up() {
        for (min, max) in [(0.0, 1.0), (0.2, 0.8), (1.0, 0.0), (0.0, 2.0), (0.6, 0.1)] {
            for start in [0.0, 0.33, 0.5, 1.0] {
                let mut d = Desk::new(LIGHT, start);
                d.map.set_range(0, min, max);
                let step = (max - min).abs() / 127.0;
                let (mut at, mut was) = (64_u32, None);
                for i in 0..4000_u32 {
                    at = (at * 73 + 41 + i / 7) % 128;
                    let here = d.map.mappings[0].value_at(u8::try_from(at).unwrap());
                    let before = d.value;
                    let after = d.send(u8::try_from(at).unwrap()).clamp(0.0, 1.0);
                    d.value = after;
                    d.touch.landed(
                        KNOB,
                        &ParamAddress::parse(LIGHT).unwrap(),
                        Some(&ParamValue::Number(after)),
                    );
                    let up = was.map_or(0.0, |was| f64::max(here - was, 0.0));
                    assert!(after - before <= up + step + 1e-6, "{min}..{max} at {at}");
                    was = Some(here);
                    // Something else moves it now and then.
                    if i % 97 == 0 {
                        d.value = f64::from(i % 5) / 4.0;
                    }
                }
            }
        }
    }

    #[test]
    fn a_second_fader_or_a_new_range_takes_the_first_ones_hold_away() {
        let mut d = Desk::new(OTHER, 0.5);
        d.send(64);
        d.send(66);
        let left = d.value;
        // Another control moves it, this one goes elsewhere, and the value comes back.
        d.value = 0.1;
        assert_eq!(d.send(100), 0.1);
        d.value = left;
        assert_eq!(d.send(101), left, "it stands far from it");
        // Its range is turned round under it: loud and quiet are the other way now.
        let mut d = Desk::new(OTHER, 0.1);
        d.send(13);
        d.send(12);
        let left = d.value;
        d.map.set_range(0, 1.0, 0.0);
        assert_eq!(d.send(13), left);
    }

    #[test]
    fn it_is_said_once_that_a_fader_waits() {
        let mut t = Touch::default();
        assert!(t.waits_first_time());
        assert!(!t.waits_first_time());
        t.new_show();
        assert!(!t.waits_first_time());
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
            "/source/bell/peak",
            "/source/banner/image_peak",
            "/source/snow/intensity",
            "/source/clock/glow",
            "/lightbar/brightness",
            "/game/lamp/2/brightness",
        ] {
            assert!(light(yes), "{yes}");
        }
        for no in [
            OTHER,
            "/source/logo/color/r",
            "/ambient/presence/rest_level",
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
