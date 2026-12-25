//! Teaching the camera which zone or sign of the hand should do something.
//!
//! What a camera hears first is seldom what was meant: a film in a zone moves by itself, and a
//! hand on its way to a sign passes through others. So somebody says whether they teach a sign or
//! a zone, gets a moment to stand ready, and does it three times. Nothing is tied to anything
//! until they say that what was seen is what they meant. Pure; the app shows it on the Camera
//! card and feeds it what [`crate::cammap::Presses`] tells.

use crate::cammap::{CamEvent, CamKey, Held};
use crate::midimap::MidiMode;
use crate::params::ParamAddress;

/// How often it is done before lumap asks whether that was it.
pub const TIMES: u32 = 3;
/// Seconds of the camera's pictures before anything counts: time to let go of the mouse and stand
/// where the camera sees you.
pub const GET_READY: f64 = 3.0;

/// What somebody teaches.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Taught {
    /// A sign of the hand; what moves in a zone meanwhile is not heard.
    Sign,
    /// Coming into a zone; what hands do meanwhile is not heard.
    Zone,
}

impl Taught {
    fn covers(self, key: &CamKey) -> bool {
        match key {
            CamKey::Gesture { .. } => self == Self::Sign,
            CamKey::Zone { .. } => self == Self::Zone,
        }
    }
}

/// Where the teaching is.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum LearnStep<'a> {
    /// Nobody said yet whether it is a sign or a zone.
    Choose,
    /// Nothing counts for so many seconds more.
    GetReady(f64),
    /// It is being done, and was seen so many times.
    Doing(u32),
    /// This was seen [`TIMES`] times: is that it?
    Ask(&'a CamKey),
}

/// A parameter that waits for the zone or the sign that shall drive it.
#[derive(Debug, Clone, PartialEq)]
pub struct CamLearn {
    /// The parameter to drive.
    pub address: String,
    /// How it is driven.
    pub mode: MidiMode,
    what: Option<Taught>,
    ready: Held,
    waited: f64,
    /// What was seen, and how often, in the order it was first seen.
    seen: Vec<(CamKey, u32)>,
}

impl CamLearn {
    /// Waits for what shall drive `address`. In a show with no `zones` that can only be a sign.
    #[must_use]
    pub fn new(address: &str, mode: MidiMode, zones: bool) -> Self {
        Self {
            address: address.to_string(),
            mode,
            what: (!zones).then_some(Taught::Sign),
            ready: Held::default(),
            waited: 0.0,
            seen: Vec::new(),
        }
    }

    /// Says what is taught, and starts from the beginning.
    pub fn teach(&mut self, what: Taught) {
        self.what = Some(what);
        self.again();
    }

    /// Forgets what was seen: it is done three times anew.
    pub fn again(&mut self) {
        self.ready = Held::default();
        self.waited = 0.0;
        self.seen.clear();
    }

    /// Takes what was just pressed in the picture taken at `picture` (seconds). True when that
    /// was the last time it takes, and lumap asks now.
    pub fn hear(&mut self, pressed: &[CamEvent], picture: f64) -> bool {
        let Some(what) = self.what else {
            return false;
        };
        if self.asks().is_some() {
            return false;
        }
        self.waited = self.ready.tick(true, true, picture);
        if self.waited < GET_READY {
            return false;
        }
        for event in pressed.iter().filter(|e| what.covers(&e.key)) {
            if let Some((_, times)) = self.seen.iter_mut().find(|(key, _)| *key == event.key) {
                *times += 1;
            } else {
                self.seen.push((event.key.clone(), 1));
            }
        }
        self.asks().is_some()
    }

    /// Where it is.
    #[must_use]
    pub fn step(&self) -> LearnStep<'_> {
        if self.what.is_none() {
            LearnStep::Choose
        } else if let Some(key) = self.asks() {
            LearnStep::Ask(key)
        } else if self.waited < GET_READY {
            LearnStep::GetReady(GET_READY - self.waited)
        } else {
            LearnStep::Doing(self.seen.iter().map(|(_, times)| *times).max().unwrap_or(0))
        }
    }

    /// What else was seen while it was done, the most often seen first.
    #[must_use]
    pub fn others(&self) -> Vec<&CamKey> {
        let asked = self.asks();
        let mut others: Vec<&(CamKey, u32)> = self
            .seen
            .iter()
            .filter(|(key, _)| Some(key) != asked)
            .collect();
        others.sort_by_key(|(_, times)| std::cmp::Reverse(*times));
        others.into_iter().map(|(key, _)| key).collect()
    }

    fn asks(&self) -> Option<&CamKey> {
        self.seen
            .iter()
            .find(|(_, times)| *times >= TIMES)
            .map(|(key, _)| key)
    }
}

/// Whether `address` can start a recording. Only a person starts one, with a key or a button on
/// the computer or on the owner's phone: no sign and no zone is taught to.
#[must_use]
pub fn starts_a_recording(address: &str) -> bool {
    ParamAddress::parse(address).is_ok_and(|a| {
        a.seg(0) == Some("record") && matches!(a.seg(1), Some("start" | "toggle" | "active"))
    })
}

/// Whether `address` is the show's Blackout switch (`/show/blackout`).
#[must_use]
pub fn is_blackout(address: &str) -> bool {
    ParamAddress::parse(address).is_ok_and(|a| {
        a.seg(0) == Some("show") && a.seg(1) == Some("blackout") && a.seg(2).is_none()
    })
}

/// Whether `address` is the live hands switch (`/camera/hands`).
#[must_use]
pub fn is_camera_hands(address: &str) -> bool {
    ParamAddress::parse(address).is_ok_and(|a| {
        a.seg(0) == Some("camera") && a.seg(1) == Some("hands") && a.seg(2).is_none()
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::cammap::Gesture;

    fn sign(gesture: Gesture) -> CamEvent {
        CamEvent {
            key: CamKey::Gesture { gesture },
            value: 1.0,
        }
    }

    fn zone(id: &str) -> CamEvent {
        CamEvent {
            key: CamKey::Zone { zone: id.into() },
            value: 1.0,
        }
    }

    /// Four pictures a second with nothing in them, from `from` until it counts.
    fn get_ready(learn: &mut CamLearn, from: f64) -> f64 {
        for i in 0..=12 {
            assert!(!learn.hear(&[], from + f64::from(i) * 0.25));
        }
        assert_eq!(learn.step(), LearnStep::Doing(0));
        from + 3.0
    }

    #[test]
    fn a_zone_that_moves_by_itself_is_never_learned_as_a_sign() {
        let mut learn = CamLearn::new("/cue/go", MidiMode::Button, true);
        assert_eq!(learn.step(), LearnStep::Choose);
        assert!(!learn.hear(&[zone("film")], 0.0), "nobody chose yet");
        learn.teach(Taught::Sign);
        let mut t = get_ready(&mut learn, 1.0);
        for _ in 0..20 {
            t += 0.25;
            assert!(!learn.hear(&[zone("film")], t));
        }
        assert_eq!(learn.step(), LearnStep::Doing(0));
        for times in 1..=TIMES {
            t += 0.25;
            let asks = learn.hear(&[zone("film"), sign(Gesture::OpenPalm)], t);
            assert_eq!(asks, times == TIMES);
        }
        assert_eq!(learn.step(), LearnStep::Ask(&sign(Gesture::OpenPalm).key));
        assert!(learn.others().is_empty());

        // The other way round, the hands of somebody who walks into a zone are not heard.
        learn.teach(Taught::Zone);
        let t = get_ready(&mut learn, 20.0);
        for i in 1..=3 {
            learn.hear(&[sign(Gesture::Fist), zone("sofa")], t + f64::from(i));
        }
        assert_eq!(learn.step(), LearnStep::Ask(&zone("sofa").key));
    }

    #[test]
    fn nothing_counts_while_somebody_gets_ready() {
        let mut learn = CamLearn::new("/cue/go", MidiMode::Button, false);
        assert_eq!(learn.step(), LearnStep::GetReady(GET_READY));
        for i in 0..12 {
            assert!(!learn.hear(&[sign(Gesture::Fist)], f64::from(i) * 0.25));
        }
        assert_eq!(learn.step(), LearnStep::GetReady(0.25));
        // The same picture told again is no more time.
        assert!(!learn.hear(&[sign(Gesture::Fist)], 2.75));
        assert_eq!(learn.step(), LearnStep::GetReady(0.25));
        learn.hear(&[], 3.0);
        assert_eq!(learn.step(), LearnStep::Doing(0));
    }

    #[test]
    fn it_asks_after_three_times_and_offers_what_else_it_saw() {
        let mut learn = CamLearn::new("/cue/go", MidiMode::Button, false);
        let t = get_ready(&mut learn, 0.0);
        let seen = [
            Gesture::Point,
            Gesture::OpenPalm,
            Gesture::Fist,
            Gesture::OpenPalm,
            Gesture::Fist,
        ];
        for (i, gesture) in (1_i32..).zip(seen) {
            assert!(!learn.hear(&[sign(gesture)], t + f64::from(i)));
        }
        assert_eq!(learn.step(), LearnStep::Doing(2));
        assert!(learn.hear(&[sign(Gesture::OpenPalm)], t + 6.0));
        let (fist, point) = (sign(Gesture::Fist).key, sign(Gesture::Point).key);
        assert_eq!(learn.others(), vec![&fist, &point]);

        // It waits for the answer: what a hand does on its way to the mouse changes nothing.
        assert!(!learn.hear(&[sign(Gesture::Fist)], t + 7.0));
        assert_eq!(learn.step(), LearnStep::Ask(&sign(Gesture::OpenPalm).key));

        learn.again();
        assert_eq!(learn.step(), LearnStep::GetReady(GET_READY));
        assert!(learn.others().is_empty());
    }

    #[test]
    fn only_what_can_start_a_recording_is_kept_from_the_camera() {
        for address in ["/record/start", "/record/toggle", "/record/active"] {
            assert!(starts_a_recording(address), "{address}");
        }
        for address in ["/record/stop", "/cue/go", "record", ""] {
            assert!(!starts_a_recording(address), "{address}");
        }
    }
}
