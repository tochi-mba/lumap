//! Which exposure and gain the camera is set to while a hand is followed: the search itself, fed
//! with what a few pictures showed. It knows nothing of cameras or time.
//!
//! The exposure starts where a quick hand smears by no more than a finger, and gets longer only
//! where the light does not allow that: when the gain it takes loses the hand in noise, or there
//! is no more gain. A webcam's exposures are powers of two of a second, and none of them is a
//! whole number of flickers of a lamp. [`flicker_left`] says what that costs.

use crate::hand_look::{HandLook, Look};
use lumap_sources::live_input::camera::Control;

/// How quickly a hand is taken to move until a quicker one is seen, in palms a second: a wave
/// or a swipe is about 3 m a second, and a palm about 10 cm.
const QUICK: f64 = 30.0;
/// How far a finger may smear, in palms: a little more than it is wide.
const SMEAR: f64 = 0.25;
/// The longest exposure that is started with (1/128 s) and the shortest there is a use for
/// (1/256 s), as powers of two of a second.
const FIRST: i32 = -7;
const SHORTEST: i32 = -8;
/// The longest that is worth holding the camera for: 1/32 s.
const LONGEST: i32 = -5;

/// The least brightness, of 255, a hand is still read well at: what lumap lifts a dark wall to
/// round one.
const DIMMEST: f64 = 51.0;
/// The most: beyond it the fingers run together.
const BRIGHTEST: f64 = 215.0;
/// From here a brightness is pure white.
const BURNT: f64 = 250.0;
/// A hand is made as bright as the camera made it by itself, within these.
const USUAL: (f64, f64) = (80.0, 150.0);
/// The share of that light that will do: one stop less.
const ENOUGH: f64 = 0.5;
/// How grainy a hand may be, as a share of its brightness, unless it was grainier before.
const GRAINY: f64 = 0.16;
/// How much less sure of the hand the tracker may be than it was.
const LESS_SURE: f64 = 0.25;
/// How far lamps may draw bands, as a share of the picture's brightness.
const BANDED: f64 = 0.06;
/// Below this share of a lamp's flicker nobody has to look for bands.
const FAINT: f64 = 0.3;
/// The share of the pictures a hand must be found in.
const KEPT: f64 = 0.6;
/// A picture that got darker by less than this, in stops, did not follow.
const FOLLOWED: f64 = 0.5;
/// A picture darker than this as a whole tells nothing of the light.
const TELLS: f64 = 16.0;
/// Settings that are looked at before the best one so far has to do.
const TRIES: usize = 7;

/// The light that makes a camera's level `luma`, 1 being pure white.
fn light(luma: f64) -> f64 {
    (luma / 255.0).max(0.0).powf(2.2)
}

/// The exposure at which a hand of `speed` palms a second smears by no more than a finger.
pub(super) fn needed(speed: f64) -> i32 {
    let time = SMEAR / speed.max(QUICK);
    (time.log2().floor() as i32).clamp(SHORTEST, FIRST)
}

/// How much of a lamp's flicker is left in a picture's rows at `exposure`, as bands: 0 when it
/// lasts a whole number of flickers, 1 when it is far shorter than one. `mains` is 1 for 50 Hz
/// and 2 for 60 Hz; when it is not known, the worse of the two counts.
///
/// 1/128 s leaves 26 % at 50 Hz and 7 % at 60 Hz, no more than 1/64 s does (20 % and 6 %), so
/// a longer exposure is no way out of bands. 1/256 s leaves some 70 %.
pub(super) fn flicker_left(exposure: i32, mains: Option<i32>) -> f64 {
    let at = |flickers: f64| {
        let turns = std::f64::consts::PI * flickers * 2f64.powi(exposure);
        (turns.sin() / turns).abs()
    };
    match mains {
        Some(1) => at(100.0),
        Some(2) => at(120.0),
        _ => at(100.0).max(at(120.0)),
    }
}

/// What a few pictures at one setting showed.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub(super) struct Shown {
    /// The hand, in the middle picture of those that show it. Its sharpness is the best of
    /// them, because a hand that moves is soft in the others.
    pub(super) hand: Option<HandLook>,
    /// The share of the pictures that show it.
    pub(super) kept: f64,
    pub(super) level: f64,
    pub(super) bands: f64,
}

fn middle(values: impl Iterator<Item = f64>) -> f64 {
    let mut values: Vec<f64> = values.collect();
    values.sort_by(f64::total_cmp);
    values.get(values.len() / 2).copied().unwrap_or(0.0)
}

impl Shown {
    pub(super) fn of(pictures: &[Look]) -> Self {
        let hands: Vec<HandLook> = pictures.iter().filter_map(|p| p.hand).collect();
        let hand = (!hands.is_empty()).then(|| HandLook {
            bright: middle(hands.iter().map(|h| h.bright)),
            grain: middle(hands.iter().map(|h| h.grain)),
            sure: middle(hands.iter().map(|h| h.sure)),
            sharp: hands.iter().map(|h| h.sharp).fold(0.0, f64::max),
            speed: hands.iter().map(|h| h.speed).fold(0.0, f64::max),
        });
        Self {
            hand,
            kept: hands.len() as f64 / pictures.len().max(1) as f64,
            level: middle(pictures.iter().map(|p| p.level)),
            bands: middle(pictures.iter().map(|p| p.bands)),
        }
    }

    /// The hand, when enough of the pictures show it.
    pub(super) fn found(&self) -> Option<HandLook> {
        self.hand.filter(|_| self.kept >= KEPT)
    }
}

/// What the camera is set to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Setting {
    pub(super) exposure: i32,
    /// `None` for a camera without a gain that can be set.
    pub(super) gain: Option<i32>,
}

/// Why the camera keeps its own exposure.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Nothing {
    /// A short exposure made no darker picture: its own is as short, or it does not follow.
    Same,
    /// Every shorter one is too dark or too grainy.
    Dark,
}

/// What comes next.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Next {
    Try(Setting),
    Keep,
    /// The picture is bright enough and the hand is not in it. It may have left.
    Lost,
    Nothing(Nothing),
}

/// What a search came to, to begin the next one with.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) struct Known {
    setting: Setting,
    longest: i32,
}

/// What an exposure that was looked for, or was not there, comes to.
fn next(setting: Option<Setting>) -> Next {
    setting.map_or(Next::Nothing(Nothing::Dark), Next::Try)
}

/// The search.
#[derive(Debug, Clone)]
pub(super) struct Walk {
    exposure: Control,
    gain: Option<Control>,
    mains: Option<i32>,
    /// The picture the camera made by itself, and the hand in it.
    own: (Shown, HandLook),
    /// The light a hand should have.
    goal: f64,
    at: i32,
    /// The longest exposure that is shorter than the camera's own, once that is known.
    longest: Option<i32>,
    gain_at: i32,
    /// The most gain that is used: less than the camera has once that much lost the hand.
    most: i32,
    /// The hand's light at each gain that was looked at, for an exposure of one second.
    seen: Vec<(i32, f64)>,
    tries: usize,
}

impl Walk {
    /// Starts from what the camera made by itself, with a hand in it that was seen to move at
    /// `speed`. The gain stays as it is at first.
    pub(super) fn new(
        (exposure, gain): (&Control, Option<&Control>),
        mains: Option<i32>,
        own: (Shown, HandLook),
        speed: f64,
    ) -> Self {
        Self {
            exposure: *exposure,
            gain: gain.copied(),
            mains,
            goal: light(own.1.bright.clamp(USUAL.0, USUAL.1)),
            own,
            at: exposure.nearest(needed(speed)),
            longest: None,
            gain_at: gain.map_or(0, |g| g.nearest(g.value)),
            most: gain.map_or(0, |g| g.max),
            seen: Vec::new(),
            tries: 0,
        }
    }

    /// Starts where an earlier search ended.
    pub(super) fn begin_with(mut self, known: Known) -> Self {
        self.at = known.setting.exposure;
        self.longest = Some(known.longest);
        self.gain_at = known.setting.gain.unwrap_or(self.gain_at);
        self
    }

    /// The setting to look at, or the one that was kept.
    pub(super) fn setting(&self) -> Setting {
        Setting {
            exposure: self.at,
            gain: self.gain.map(|_| self.gain_at),
        }
    }

    /// What to begin the next search with.
    pub(super) fn known(&self) -> Option<Known> {
        Some(Known {
            setting: self.setting(),
            longest: self.longest?,
        })
    }

    /// Takes in what the pictures at [`Walk::setting`] showed.
    pub(super) fn saw(&mut self, shown: &Shown) -> Next {
        self.tries += 1;
        let hand = shown.found();
        let is = self.light_of(shown);
        if self.longest.is_none() {
            // What a camera says of its exposure may be old while it chooses it by itself. How
            // much darker the picture got tells it for every camera, unless the hand was pure
            // white, which only says that it had light to spare.
            let own = self.own.1.bright;
            let stops = is
                .filter(|_| own < BURNT)
                .map_or(3.0, |is| (light(own) / is.max(1e-6)).log2());
            if stops < FOLLOWED {
                return Next::Nothing(Nothing::Same);
            }
            let longer = (stops.round() as i32 - 1).clamp(0, 8);
            let longest = (self.at + longer).min(LONGEST).min(self.exposure.max);
            self.longest = Some(longest.max(self.at));
        }
        if let Some(is) = is {
            self.seen.retain(|(gain, _)| *gain != self.gain_at);
            self.seen.push((self.gain_at, is / 2f64.powi(self.at)));
        }
        let dim = is.is_none_or(|is| is < self.goal * ENOUGH);
        if self.tries >= TRIES {
            return if hand.is_some_and(|h| h.bright >= DIMMEST && !self.noisy(&h)) {
                Next::Keep
            } else {
                Next::Nothing(Nothing::Dark)
            };
        }
        let Some(hand) = hand else {
            if !dim {
                return Next::Lost;
            }
            return match self.more_gain() {
                Some(more) => Next::Try(more),
                None => next(self.next_exposure()),
            };
        };
        if self.noisy(&hand) {
            return next(self.longer());
        }
        if self.banded(shown) {
            return next(self.next_exposure());
        }
        if hand.bright > BRIGHTEST {
            if let Some(less) = self.less_gain() {
                return Next::Try(less);
            }
        }
        if !dim {
            return Next::Keep;
        }
        match self.more_gain() {
            Some(more) => Next::Try(more),
            None if hand.bright >= DIMMEST => Next::Keep,
            None => next(self.next_exposure()),
        }
    }

    /// The next longer exposure because this setting lost the hand, or nearly: with no more
    /// gain than it has, now or later. `None` when that is no shorter than the camera's own.
    pub(super) fn longer(&mut self) -> Option<Setting> {
        self.most = self.gain_at;
        self.next_exposure()
    }

    /// The next longer exposure, with the gain that suits it.
    fn next_exposure(&mut self) -> Option<Setting> {
        let next = self.at.saturating_add(self.exposure.step.max(1));
        if next > self.longest.unwrap_or(self.at) {
            return None;
        }
        self.at = next;
        self.gain_at = self.gain_for_goal().unwrap_or(self.gain_at);
        Some(self.setting())
    }

    /// The light on the hand, or what it must be from the whole picture when the hand is not
    /// seen. `None` when neither can be told.
    fn light_of(&self, shown: &Shown) -> Option<f64> {
        let (own, hand) = &self.own;
        if let Some(seen) = shown.found() {
            return Some(light(seen.bright));
        }
        (own.level >= TELLS).then(|| light(hand.bright) * light(shown.level) / light(own.level))
    }

    /// Whether the gain has begun to cost the hand.
    fn noisy(&self, hand: &HandLook) -> bool {
        let own = &self.own.1;
        let grain = (GRAINY * hand.bright).max(own.grain * 1.5);
        hand.grain > grain || hand.sure < own.sure - LESS_SURE
    }

    /// Whether lamps, or a projector's colour wheel, draw bands at an exposure so short that a
    /// longer one has fewer.
    fn banded(&self, shown: &Shown) -> bool {
        flicker_left(self.at, self.mains) > FAINT
            && shown.bands > BANDED.max(self.own.0.bands * 1.5)
            && self.longest.is_some_and(|longest| self.at < longest)
    }

    /// The gain at which the hand has the light it should, from two that were looked at.
    fn gain_for_goal(&self) -> Option<i32> {
        let gain = self.gain?;
        let low = self.seen.iter().min_by_key(|(gain, _)| *gain)?;
        let high = self.seen.iter().max_by_key(|(gain, _)| *gain)?;
        let steep = (high.1 - low.1) / f64::from(high.0.saturating_sub(low.0).max(1));
        if steep <= 0.0 {
            return None;
        }
        let more = (self.goal / 2f64.powi(self.at) - low.1) / steep;
        let value = (f64::from(low.0) + more).clamp(f64::from(gain.min), f64::from(self.most));
        Some(gain.nearest(value as i32))
    }

    /// The gain to try next because the hand is too dim: by what two showed, or else half of
    /// what is left.
    fn more_gain(&mut self) -> Option<Setting> {
        let gain = self.gain?;
        let half = gain.nearest(i32::midpoint(self.gain_at, self.most));
        let best = self.gain_for_goal().filter(|g| *g > self.gain_at);
        let next = best.unwrap_or(half);
        if next <= self.gain_at {
            return None;
        }
        self.gain_at = next;
        Some(self.setting())
    }

    /// The same for a hand that is burnt.
    fn less_gain(&mut self) -> Option<Setting> {
        let gain = self.gain?;
        let half = gain.nearest(i32::midpoint(gain.min, self.gain_at));
        let best = self.gain_for_goal().filter(|g| *g < self.gain_at);
        let next = best.unwrap_or(half);
        if next >= self.gain_at {
            return None;
        }
        self.gain_at = next;
        Some(self.setting())
    }
}

#[cfg(test)]
#[path = "hand_shutter_search_tests.rs"]
mod tests;
