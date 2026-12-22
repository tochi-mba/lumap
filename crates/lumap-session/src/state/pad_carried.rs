//! Whether a controller standing in the room was picked up and carried off, from its gyro and
//! its accelerometer.
//!
//! Neither knows where it is, only how it turns and which way is down. A lamp is watched once
//! it has lain still where it was put. Then it was moved when it lies another way up, when it
//! turned fast for a moment, or when it kept turning as a thing in a hand does. What only
//! shakes it is not a move: somebody walking past, the bass on its shelf, a knock, its own
//! buzz. So both sensors are read through a short average, in which shaking to and fro cancels
//! out and turning one way does not.
//!
//! The thresholds are worked out, not measured on a shelf beside a loudspeaker.

use std::time::Instant;

/// How far a controller tips, in degrees, before it has been moved...
const TIPPED: f32 = 15.0;
/// ...and for how long it lies that way, in seconds: a jolt leans the reading over too.
const TIPPED_FOR: f32 = 0.5;
/// How fast it turns, in degrees a second, while it is swung about...
const SWUNG: f32 = 90.0;
/// ...for at least this many seconds, so a knock on the table is not a move.
const SWUNG_FOR: f32 = 0.3;
/// How fast something in a hand keeps turning, in degrees a second: past the 8 a gyro may be
/// off by before it was steadied...
const HELD: f32 = 25.0;
/// ...and for how many seconds, longer than a push that only turns it round a little.
const HELD_FOR: f32 = 1.0;
/// How slowly it turns, in degrees a second, while it lies somewhere (with the same 8 allowed).
const STILL: f32 = 10.0;
/// How long it lies still before it is taken to stand there, in seconds.
const STANDS_AFTER: f32 = 3.0;
/// The same for one that was pointed at its place and never seen carried there: a hand holds
/// nothing this still for this long.
const SURELY_STANDS_AFTER: f32 = 10.0;
/// The most a reading strays from the average on a shelf, in degrees a second and in g. A hand
/// trembles more.
const STEADY: (f32, f32) = (1.0, 0.02);
/// How long the averages look back, in seconds: of the turning, and of which way is down.
const LOOK_BACK: (f32, f32) = (0.25, 0.4);
/// The longest step between two readings that counts, in seconds: nobody knows what happened
/// in a longer gap.
const LONGEST_STEP: f32 = 0.1;

/// The watch over one controller.
#[derive(Debug, Clone, Default)]
pub struct Watch {
    /// When it was read last.
    last: Option<Instant>,
    /// Its turning, averaged.
    spin: [f32; 3],
    /// Which way is down, averaged.
    down: [f32; 3],
    /// How long it has lain still.
    still: f32,
    /// Which way was down once it stood.
    lie: Option<[f32; 3]>,
    /// It stands where it was put: from now on a move is a move.
    stands: bool,
    /// It was placed by pointing it, so it is in a hand until it has been carried and put down.
    in_hand: bool,
    /// How long it has been swung about, turning as in a hand, and lying another way up.
    swung: f32,
    held: f32,
    tipped: f32,
}

/// The length of `v`.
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

/// How far `a` is from `b`.
fn apart(a: [f32; 3], b: [f32; 3]) -> f32 {
    length(std::array::from_fn(|i| a[i] - b[i]))
}

/// `average` after `dt` seconds of `reading`, looking back over `back` seconds.
fn averaged(average: [f32; 3], reading: [f32; 3], dt: f32, back: f32) -> [f32; 3] {
    let share = dt / (back + dt);
    std::array::from_fn(|i| average[i] + (reading[i] - average[i]) * share)
}

/// `timer` after `dt` more seconds of what it counts, or of its opposite, which takes back as
/// much.
fn counted(timer: f32, on: bool, dt: f32) -> f32 {
    if on {
        timer + dt
    } else {
        (timer - dt).max(0.0)
    }
}

impl Watch {
    /// It is where it was put, from now on. `in_hand`: it was pointed at the place and is still
    /// to be carried there.
    pub fn placed(&mut self, in_hand: bool) {
        *self = Self {
            in_hand,
            ..Self::default()
        };
    }

    /// It was switched off and is back. Whoever woke it may have picked it up to press its
    /// button, so it is watched again once it lies still, and is then held against how it lay.
    pub fn back(&mut self) {
        *self = Self {
            lie: self.lie,
            in_hand: self.in_hand,
            ..Self::default()
        };
    }

    /// Nothing is known of the time until its next reading (it is shaking itself).
    pub fn skip(&mut self) {
        self.last = None;
    }

    /// It was placed by pointing it and has not been put down there yet.
    pub fn is_in_hand(&self) -> bool {
        self.in_hand
    }

    /// Takes a reading: `gyro` in degrees a second and `accel` in g. `true` when it was moved.
    pub fn feel(&mut self, gyro: [f32; 3], accel: [f32; 3], now: Instant) -> bool {
        if gyro.iter().chain(&accel).any(|v| !v.is_finite()) {
            return false;
        }
        let Some(last) = self.last.replace(now) else {
            self.spin = gyro;
            self.down = accel;
            return false;
        };
        let gap = now.saturating_duration_since(last).as_secs_f32();
        let dt = gap.min(LONGEST_STEP);
        self.spin = averaged(self.spin, gyro, dt, LOOK_BACK.0);
        self.down = averaged(self.down, accel, dt, LOOK_BACK.1);
        let turning = length(self.spin);
        self.swung = counted(self.swung, turning > SWUNG, dt);
        self.held = counted(self.held, turning > HELD, dt);
        let carried = self.swung >= SWUNG_FOR || self.held >= HELD_FOR;
        let lies = turning < STILL && (0.8..1.2).contains(&length(self.down));
        if !self.stands {
            // On its way to where it was pointed: that is no move.
            self.in_hand &= !carried;
            let steady =
                lies && apart(gyro, self.spin) < STEADY.0 && apart(accel, self.down) < STEADY.1;
            self.still = if steady { self.still + dt } else { 0.0 };
            let enough = if self.in_hand {
                SURELY_STANDS_AFTER
            } else {
                STANDS_AFTER
            };
            if self.still < enough {
                return false;
            }
            self.stands = true;
            self.in_hand = false;
            (self.swung, self.held, self.tipped) = (0.0, 0.0, 0.0);
            let lay = *self.lie.get_or_insert(self.down);
            return angle(lay, self.down) > TIPPED;
        }
        let other_way = self.lie.is_some_and(|lie| angle(lie, self.down) > TIPPED);
        self.tipped = counted(self.tipped, lies && other_way, dt);
        carried || self.tipped >= TIPPED_FOR
    }
}

#[cfg(test)]
#[path = "pad_carried_tests.rs"]
mod tests;
