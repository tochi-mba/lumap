//! The one limit on what a projector may show: no more than three flashes in any one second,
//! and no large area at full white.
//!
//! It looks at the finished picture, so it holds whatever made it: a film, a look, a game, a
//! rule's flash, or several of them on top of each other. It answers with one number, how much
//! of its brightness the picture may have. It only ever takes light away, so it can never undo
//! Blackout, the night or the dimming on people.
//!
//! What a flash is, is the rule of `project/flashing.rs`: a place going from dark to light and
//! back by a tenth of full light, its darker side under four fifths. Every flash starts with a
//! rise, and taking light away can always stop a rise (never a fall), so rises are what is
//! counted: the fourth in a second is not let through.

use crate::project::PHOTOSAFE_FLASHES_PER_SECOND;

/// Places across and down the picture: each is judged by its mean light.
const PLACES: usize = 8;
/// Points looked at across and down each place.
const POINTS: usize = 4;
/// How many points across and down the picture a [`Look`] is read from.
pub const LOOK_SIDE: u32 = (PLACES * POINTS) as u32;
const ALL: usize = PLACES * PLACES;

/// Flashes let through in a second.
const FLASHES: usize = PHOTOSAFE_FLASHES_PER_SECOND as usize;
/// How much a place's light has to change to be half of a flash, and how light its darker side
/// has to be for it not to count. Both are WCAG 2.2's "general flash" (a pair of opposing changes
/// of 10 % of the relative luminance or more, the darker one under 0.80).
const STEP: f64 = 0.1;
const DARK: f64 = 0.8;
/// What a held picture may still change by: a fifth under [`STEP`], for what a look of 32 by 32
/// points misses. Lumap's own margin.
const HELD_STEP: f64 = 0.08;
/// The share of the lit picture that has to flash for it to count: the quarter
/// `project/flashing.rs` holds the looks by (WCAG's is a quarter of the middle of what is seen).
const SHARE: usize = 4;
/// The fewest places that count, so that one small light does not dim a whole wall: 11 % of the
/// picture, WCAG's smallest flashing block (341 by 256 pixels of 1024 by 768).
const FEWEST: usize = 7;
/// A place with this much light in the last second is part of the lit picture. Lumap's own: a
/// tenth of what a flash is.
const LIT: f64 = 0.01;
/// A fourth rise this long after the first, in seconds, is let through: its flash is over only
/// when the light falls again, one picture later at the soonest (17 ms at 60 a second), and
/// pictures are not shown to the millisecond. Without this, a look at exactly three a second,
/// the most a look is drawn at, would be held whenever a picture came a little early.
const SECOND: f64 = 0.97;
/// The longest time one picture is taken to stand for, in seconds.
const LONGEST: f64 = 0.1;
/// How much of its brightness a held picture gets back in a second, once it is calm: slow enough
/// to be a fade. Lumap's own.
const BACK_PER_SECOND: f64 = 0.5;

/// The most light the whole picture may give on average, of 1 for a wall all white: a white wall
/// comes down to about 80 % on the brightness scale. No guidance gives a number; this is lumap's
/// own, to be judged on a real wall.
pub const WHITE_CAP: f64 = 0.6;

/// A small copy of the finished picture: what the limit is judged by.
#[derive(Debug, Clone, PartialEq)]
pub struct Look {
    points: Vec<[f64; 3]>,
    /// How many of them there are across and down a place.
    side: usize,
}

impl Look {
    /// The look of a picture of [`LOOK_SIDE`] by [`LOOK_SIDE`] points, its colour at column `x`
    /// and row `y` given by `rgb`, as it is sent to the projector.
    #[must_use]
    pub fn new(rgb: impl Fn(u32, u32) -> [u8; 3]) -> Self {
        let points = (0..LOOK_SIDE)
            .flat_map(|y| (0..LOOK_SIDE).map(move |x| (x, y)))
            .map(|(x, y)| rgb(x, y).map(|c| f64::from(c) / 255.0))
            .collect();
        Self {
            points,
            side: POINTS,
        }
    }

    /// How much light each place gives with the picture's brightness multiplied by `gain`.
    #[must_use]
    fn light(&self, gain: f64) -> [f64; ALL] {
        let mut places = [0.0; ALL];
        for (i, p) in self.points.iter().enumerate() {
            let (x, y) = (i % (PLACES * self.side), i / (PLACES * self.side));
            let [r, g, b] = p.map(|c| to_light(c * gain));
            places[y / self.side * PLACES + x / self.side] +=
                (0.2126 * r + 0.7152 * g + 0.0722 * b) / (self.side * self.side) as f64;
        }
        places
    }
}

/// The light of an sRGB-encoded channel.
fn to_light(c: f64) -> f64 {
    if c <= 0.040_45 {
        c / 12.92
    } else {
        ((c + 0.055) / 1.055).powf(2.4)
    }
}

/// How one place's light has gone up and down.
#[derive(Debug, Clone, Copy)]
struct Place {
    /// The darkest since it last fell, and the lightest since it last rose.
    low: f64,
    high: f64,
    /// Whether its last turn was a rise.
    up: bool,
    /// When its last [`FLASHES`] rises were, the oldest first.
    rises: [f64; FLASHES],
    /// When it last rose once too often.
    over: f64,
}

impl Place {
    /// Dark, as the wall is before the first picture.
    const NEW: Self = Self {
        low: 0.0,
        high: 0.0,
        up: false,
        rises: [f64::NEG_INFINITY; FLASHES],
        over: f64::NEG_INFINITY,
    };

    /// Whether light `v` would be a rise, of `step` or more.
    fn rises_to(&self, v: f64, step: f64) -> bool {
        !self.up && v - self.low >= step && self.low < DARK
    }

    /// Whether one more rise at `now` would make a fourth flash in a second.
    fn spent(&self, now: f64) -> bool {
        now - self.rises[0] < SECOND
    }

    /// Takes in light `v`, shown at `now`.
    fn show(&mut self, now: f64, v: f64) {
        if self.rises_to(v, STEP) {
            if self.spent(now) {
                self.over = now;
            }
            self.rises.rotate_left(1);
            self.rises[FLASHES - 1] = now;
            (self.up, self.high) = (true, v);
        } else if self.up && self.high - v >= STEP && v < DARK {
            (self.up, self.low) = (false, v);
        }
        (self.low, self.high) = (self.low.min(v), self.high.max(v));
    }
}

/// Every place of one picture.
#[derive(Debug, Clone)]
struct Places([Place; ALL]);

impl Places {
    /// Whether showing `light` makes a place rise once too often, with at least `fewest` places
    /// doing so within a second.
    fn too_fast(&self, now: f64, light: &[f64; ALL], step: f64, fewest: usize) -> bool {
        let (mut fresh, mut all) = (false, 0);
        for (p, &v) in self.0.iter().zip(light) {
            let rises = p.rises_to(v, step) && p.spent(now);
            fresh |= rises;
            all += usize::from(rises || now - p.over < 1.0);
        }
        fresh && all >= fewest
    }

    fn show(&mut self, now: f64, light: &[f64; ALL]) {
        for (p, &v) in self.0.iter_mut().zip(light) {
            p.show(now, v);
        }
    }
}

/// Holds the picture of one projector to three flashes a second and to [`WHITE_CAP`]. It has to
/// be asked about every picture that is shown.
#[derive(Debug, Clone)]
pub struct FlashLimiter {
    /// The picture as it was asked for, and as it was shown.
    asked: Places,
    shown: Places,
    /// When each place last had light in it.
    lit: [f64; ALL],
    gain: f64,
    /// When the last picture was shown.
    at: f64,
    /// Until when the picture asked for counts as too fast.
    fast_until: f64,
}

impl Default for FlashLimiter {
    fn default() -> Self {
        Self {
            asked: Places([Place::NEW; ALL]),
            shown: Places([Place::NEW; ALL]),
            lit: [f64::NEG_INFINITY; ALL],
            gain: 1.0,
            at: f64::NEG_INFINITY,
            fast_until: f64::NEG_INFINITY,
        }
    }
}

impl FlashLimiter {
    /// How much of its brightness the picture `look` may have, `0.0..=1.0`, shown at `now`: in
    /// seconds, on a clock that never stops or goes back. `white_cap` also holds large areas of
    /// white.
    pub fn hold(&mut self, now: f64, look: &Look, white_cap: bool) -> f64 {
        let dt = (now - self.at).clamp(0.0, LONGEST);
        self.at = now;
        let asked = look.light(1.0);
        for (at, &v) in self.lit.iter_mut().zip(&asked) {
            if v >= LIT {
                *at = now;
            }
        }
        let lit = self.lit.iter().filter(|at| now - **at < 1.0).count();
        let fewest = lit.div_ceil(SHARE).max(FEWEST);

        if self.asked.too_fast(now, &asked, STEP, fewest) {
            self.fast_until = now + 1.0;
        }
        self.asked.show(now, &asked);

        // While what is asked for still flashes too fast, the picture stays held: brightness
        // that crept back would itself come and go.
        let mut gain = if self.flashes_too_fast() {
            self.gain
        } else {
            (self.gain + dt * BACK_PER_SECOND).min(1.0)
        };
        // Most pictures are not held, and are not read twice.
        let at = |gain: f64| if gain >= 1.0 { asked } else { look.light(gain) };
        let mean = |light: [f64; ALL]| light.iter().sum::<f64>() / ALL as f64;
        if white_cap && mean(asked) > WHITE_CAP && mean(at(gain)) > WHITE_CAP {
            gain = most(gain, |g| mean(look.light(g)) <= WHITE_CAP);
        }
        if self.shown.too_fast(now, &at(gain), STEP, fewest) {
            self.fast_until = now + 1.0;
            gain = most(gain, |g| {
                !self.shown.too_fast(now, &look.light(g), HELD_STEP, fewest)
            });
        }
        self.shown.show(now, &at(gain));
        self.gain = gain;
        gain
    }

    /// Whether the last picture was asked for in the middle of flashing too fast.
    #[must_use]
    pub fn flashes_too_fast(&self) -> bool {
        self.at < self.fast_until
    }
}

/// The most brightness under `gain` that is `fine`, found by halving. None at all always is.
fn most(gain: f64, fine: impl Fn(f64) -> bool) -> f64 {
    let (mut low, mut high) = (0.0, gain);
    // Ten halvings: closer than one step of an 8-bit colour.
    for _ in 0..10 {
        let mid = f64::midpoint(low, high);
        if fine(mid) {
            low = mid;
        } else {
            high = mid;
        }
    }
    low
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
#[path = "flash_limit_tests.rs"]
mod tests;
