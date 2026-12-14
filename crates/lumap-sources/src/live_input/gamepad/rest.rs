//! Where a stick rests: a worn stick (a `DualShock` 4 left stick resting at Y `+0.15`) never
//! comes back to the middle, and sits on the edge of the deadzone. Its rest is measured once
//! (hands off, about a second: [`RestSampler`]), kept per pad, and taken off every reading
//! before the deadzone ([`centre_state`]), rescaled so full travel still reaches `1.0` both
//! ways. A rest nobody measured yet is noticed by itself ([`DriftWatch`]).

use super::GamepadState;
use std::time::{Duration, Instant};

/// The largest rest lumap takes off an axis: a stick resting further out is broken, not worn.
pub const MAX_REST: f32 = 0.5;
/// An axis further out than this while centring is a stick being pushed, not resting.
pub const PUSHED: f32 = 0.35;
/// A trigger pressed further than this (of 255) while centring counts as a held button.
pub const TRIGGER_HELD: u8 = 64;
/// How long the rest is sampled.
pub const SAMPLE_FOR: Duration = Duration::from_secs(1);
/// The fewest readings a rest is measured from.
pub const MIN_SAMPLES: u32 = 5;
/// How far an axis may wander and still count as holding one value.
pub const DRIFT_TOLERANCE: f32 = 0.02;
/// How long an axis must hold one value, nothing pressed, to count as drifting.
pub const DRIFT_HOLD: Duration = Duration::from_secs(5);
/// An axis nearer the middle than this is not drifting.
pub const DRIFT_MIN: f32 = 0.05;

/// The four stick axes of a reading, in the order rests are kept: `[lx, ly, rx, ry]`.
#[must_use]
pub fn axes(s: &GamepadState) -> [f32; 4] {
    [s.left_x, s.left_y, s.right_x, s.right_y]
}

/// One axis with its rest taken off: `rest` reads `0.0`, and the travel left on each side is
/// stretched so `-1.0` and `1.0` still read `-1.0` and `1.0`. The rest is clamped to
/// [`MAX_REST`]; anything not finite reads as `0.0`.
#[must_use]
pub fn centre_axis(raw: f32, rest: f32) -> f32 {
    if !raw.is_finite() {
        return 0.0;
    }
    let raw = raw.clamp(-1.0, 1.0);
    let rest = if rest.is_finite() {
        rest.clamp(-MAX_REST, MAX_REST)
    } else {
        0.0
    };
    let d = raw - rest;
    let span = if d >= 0.0 { 1.0 - rest } else { 1.0 + rest };
    (d / span).clamp(-1.0, 1.0)
}

/// A reading with each stick axis centred on its rest (`[lx, ly, rx, ry]`); the rest of the
/// reading is untouched.
#[must_use]
pub fn centre_state(s: GamepadState, rest: [f32; 4]) -> GamepadState {
    GamepadState {
        left_x: centre_axis(s.left_x, rest[0]),
        left_y: centre_axis(s.left_y, rest[1]),
        right_x: centre_axis(s.right_x, rest[2]),
        right_y: centre_axis(s.right_y, rest[3]),
        ..s
    }
}

/// True when anything on the pad is held: a button, or a trigger past [`TRIGGER_HELD`].
#[must_use]
pub fn anything_held(s: &GamepadState) -> bool {
    s.buttons.0 != 0 || s.lt > TRIGGER_HELD || s.rt > TRIGGER_HELD
}

/// What a centring step came to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Centring {
    /// Still sampling.
    Sampling,
    /// The rest, measured: `[lx, ly, rx, ry]`.
    Done([f32; 4]),
    /// Nothing stored, and why (a sentence for the controller card).
    Refused(&'static str),
}

/// Measures where a pad's sticks rest: the mean of each raw axis over [`SAMPLE_FOR`] of
/// hands-off readings. Refuses when a stick is pushed past [`PUSHED`], something is held, or
/// the pad goes away.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RestSampler {
    started: Instant,
    sum: [f64; 4],
    count: u32,
}

impl RestSampler {
    /// Starts sampling at `now`.
    #[must_use]
    pub fn new(now: Instant) -> Self {
        Self {
            started: now,
            sum: [0.0; 4],
            count: 0,
        }
    }

    /// Takes one raw reading (`None`: the pad is not there this frame).
    pub fn feed(&mut self, now: Instant, raw: Option<&GamepadState>) -> Centring {
        let Some(raw) = raw.filter(|s| s.connected) else {
            return Centring::Refused("The controller went away while centring.");
        };
        if anything_held(raw) {
            return Centring::Refused(
                "A button was held while centring: let go of the controller and try again.",
            );
        }
        let a = axes(raw);
        if a.iter().any(|v| !v.is_finite() || v.abs() > PUSHED) {
            return Centring::Refused(
                "A stick was pushed while centring: let go of the controller and try again.",
            );
        }
        for (s, v) in self.sum.iter_mut().zip(a) {
            *s += f64::from(v);
        }
        self.count += 1;
        if now.saturating_duration_since(self.started) >= SAMPLE_FOR && self.count >= MIN_SAMPLES {
            let n = f64::from(self.count);
            #[allow(clippy::cast_possible_truncation)]
            let mean = self
                .sum
                .map(|s| ((s / n) as f32).clamp(-MAX_REST, MAX_REST));
            Centring::Done(mean)
        } else {
            Centring::Sampling
        }
    }
}

/// One axis's watch: the value it holds and since when.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Hold {
    anchor: f32,
    since: Option<Instant>,
}

/// Notices a stick that rests off the middle by itself: an axis holding one value (within
/// [`DRIFT_TOLERANCE`]) further out than [`DRIFT_MIN`] for [`DRIFT_HOLD`], nothing pressed.
/// Fed centred readings, so a rest already measured does not count.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct DriftWatch {
    holds: [Hold; 4],
}

impl DriftWatch {
    /// Takes one reading; returns, per axis (`[lx, ly, rx, ry]`), the value it rests at when
    /// it drifts.
    pub fn feed(&mut self, now: Instant, s: &GamepadState) -> [Option<f32>; 4] {
        if !s.connected || anything_held(s) {
            *self = Self::default();
            return [None; 4];
        }
        let mut out = [None; 4];
        for ((hold, v), o) in self.holds.iter_mut().zip(axes(s)).zip(out.iter_mut()) {
            if !v.is_finite() || v.abs() < DRIFT_MIN {
                *hold = Hold::default();
                continue;
            }
            match hold.since {
                Some(since) if (v - hold.anchor).abs() <= DRIFT_TOLERANCE => {
                    if now.saturating_duration_since(since) >= DRIFT_HOLD {
                        *o = Some(hold.anchor);
                    }
                }
                _ => {
                    *hold = Hold {
                        anchor: v,
                        since: Some(now),
                    };
                }
            }
        }
        out
    }
}

/// The controller card's line for a drift (`[lx, ly, rx, ry]`), the furthest-out axis named:
/// `Left stick drifts (rests at +0.15)`.
#[must_use]
pub fn drift_line(drift: [Option<f32>; 4]) -> Option<String> {
    let (i, v) = drift
        .iter()
        .enumerate()
        .filter_map(|(i, d)| d.map(|v| (i, v)))
        .max_by(|a, b| a.1.abs().total_cmp(&b.1.abs()))?;
    let stick = if i < 2 { "Left" } else { "Right" };
    Some(format!("{stick} stick drifts (rests at {v:+.2})"))
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;
    use crate::live_input::gamepad::GamepadButtons;

    fn pad(lx: f32, ly: f32) -> GamepadState {
        GamepadState {
            connected: true,
            left_x: lx,
            left_y: ly,
            ..GamepadState::default()
        }
    }

    fn near(a: f32, b: f32) -> bool {
        (a - b).abs() < 1e-5
    }

    #[test]
    fn the_rest_reads_zero_and_full_travel_still_reaches_one() {
        for rest in [0.15_f32, -0.15, 0.3, 0.0] {
            assert!(near(centre_axis(rest, rest), 0.0), "rest {rest}");
            assert!(near(centre_axis(1.0, rest), 1.0), "rest {rest}");
            assert!(near(centre_axis(-1.0, rest), -1.0), "rest {rest}");
        }
        // Halfway between the rest and full travel reads a half, on each side.
        assert!(near(centre_axis(0.575, 0.15), 0.5));
        assert!(near(centre_axis(-0.425, 0.15), -0.5));
        // Nothing moves without a rest; out-of-range and broken values are held in bounds.
        assert!(near(centre_axis(0.4, 0.0), 0.4));
        assert!(near(centre_axis(2.0, 0.15), 1.0));
        assert!(near(centre_axis(f32::NAN, 0.15), 0.0));
        assert!(near(centre_axis(0.3, f32::NAN), 0.3));
        // A rest past MAX_REST is clamped to it.
        assert!(near(centre_axis(0.5, 0.9), 0.0));
    }

    #[test]
    fn centre_state_moves_the_sticks_only() {
        let mut s = pad(0.0, 0.15);
        s.right_x = -0.1;
        s.lt = 9;
        let c = centre_state(s, [0.0, 0.15, -0.1, 0.0]);
        assert!(near(c.left_y, 0.0) && near(c.right_x, 0.0) && near(c.left_x, 0.0));
        assert_eq!(c.lt, 9);
        assert!(c.connected);
        assert_eq!(axes(&s), [0.0, 0.15, -0.1, 0.0]);
    }

    #[test]
    fn a_second_hands_off_measures_the_mean_rest() {
        let t0 = Instant::now();
        let mut s = RestSampler::new(t0);
        let mut last = Centring::Sampling;
        for i in 0..12u32 {
            let ly = if i % 2 == 0 { 0.14 } else { 0.16 };
            last = s.feed(
                t0 + Duration::from_millis(u64::from(i) * 100),
                Some(&pad(0.0, ly)),
            );
            if i < 10 {
                assert_eq!(last, Centring::Sampling, "reading {i}");
            }
            if matches!(last, Centring::Done(_)) {
                break;
            }
        }
        let Centring::Done(rest) = last else {
            panic!("not done: {last:?}");
        };
        assert!(near(rest[0], 0.0));
        assert!((rest[1] - 0.15).abs() < 0.002, "{rest:?}");
        // Time alone is not enough: too few readings keep sampling.
        let mut few = RestSampler::new(t0);
        assert_eq!(
            few.feed(t0 + Duration::from_secs(3), Some(&pad(0.0, 0.1))),
            Centring::Sampling
        );
    }

    #[test]
    fn centring_refuses_a_pushed_stick_a_held_button_or_a_missing_pad() {
        let t0 = Instant::now();
        let pushed = RestSampler::new(t0).feed(t0, Some(&pad(0.0, 0.6)));
        assert!(matches!(pushed, Centring::Refused(m) if m.contains("stick was pushed")));
        let mut held = pad(0.0, 0.0);
        held.buttons = GamepadButtons(GamepadButtons::SOUTH);
        let r = RestSampler::new(t0).feed(t0, Some(&held));
        assert!(matches!(r, Centring::Refused(m) if m.contains("button was held")));
        let mut trigger = pad(0.0, 0.0);
        trigger.rt = 200;
        let r = RestSampler::new(t0).feed(t0, Some(&trigger));
        assert!(matches!(r, Centring::Refused(_)));
        let gone = RestSampler::new(t0).feed(t0, None);
        assert!(matches!(gone, Centring::Refused(m) if m.contains("went away")));
        let off = RestSampler::new(t0).feed(t0, Some(&GamepadState::default()));
        assert!(matches!(off, Centring::Refused(_)));
    }

    #[test]
    fn an_axis_holding_one_value_for_five_seconds_drifts() {
        let t0 = Instant::now();
        let mut w = DriftWatch::default();
        let at = |ms: u64| t0 + Duration::from_millis(ms);
        assert_eq!(w.feed(at(0), &pad(0.0, 0.15)), [None; 4]);
        assert_eq!(w.feed(at(2500), &pad(0.0, 0.16)), [None; 4]);
        assert_eq!(w.feed(at(4900), &pad(0.0, 0.14)), [None; 4]);
        let d = w.feed(at(5000), &pad(0.0, 0.15));
        assert_eq!(d[0], None);
        assert!(d[1].is_some_and(|v| near(v, 0.15)), "{d:?}");
        assert_eq!(
            drift_line(d).as_deref(),
            Some("Left stick drifts (rests at +0.15)")
        );
        // Moving it starts the watch again.
        assert_eq!(w.feed(at(5100), &pad(0.0, 0.5)), [None; 4]);
        assert_eq!(w.feed(at(9000), &pad(0.0, 0.5)), [None; 4]);
    }

    #[test]
    fn a_centred_stick_or_a_held_button_never_drifts() {
        let t0 = Instant::now();
        let at = |s: u64| t0 + Duration::from_secs(s);
        let mut w = DriftWatch::default();
        for s in 0..10 {
            assert_eq!(w.feed(at(s), &pad(0.01, -0.02)), [None; 4]);
        }
        let mut held = pad(0.0, 0.2);
        held.buttons = GamepadButtons(GamepadButtons::L1);
        let mut w = DriftWatch::default();
        for s in 0..10 {
            assert_eq!(w.feed(at(s), &held), [None; 4]);
        }
        // A pad that goes away forgets what it was watching.
        let mut w = DriftWatch::default();
        w.feed(at(0), &pad(0.0, 0.2));
        w.feed(at(1), &GamepadState::default());
        assert_eq!(w.feed(at(6), &pad(0.0, 0.2)), [None; 4]);
    }

    #[test]
    fn the_drift_line_names_the_furthest_axis() {
        assert_eq!(drift_line([None; 4]), None);
        assert_eq!(
            drift_line([Some(0.08), None, None, Some(-0.2)]).as_deref(),
            Some("Right stick drifts (rests at -0.20)")
        );
    }
}
