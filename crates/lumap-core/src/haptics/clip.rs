//! Haptic clips: a rumble shaped over time, one curve for each motor.
//!
//! A [`RumblePulse`] is one strength for one length, optionally chopped into a fixed 55 % on
//! square wave. A [`HapticClip`] is keyframes for the heavy (left) and light (right) motor,
//! each reached by a step, a straight ramp or a smooth ease, gated by a pulse rate with its
//! own duty cycle. [`HapticClip::eval`] gives both motor strengths at a time into the clip;
//! the editor streams that to the controller a frame at a time.

// Times are milliseconds under `MAX_RUMBLE_MS` and sample counts are small: exact in `f32`.
#![allow(clippy::cast_precision_loss)]

use super::{RumblePulse, MAX_RATE_HZ, MAX_RUMBLE_MS};
use serde::{Deserialize, Serialize};

/// The duty cycle a modulated [`RumblePulse`] has always had: on for 55 % of each period.
pub const PULSE_DUTY: f32 = 0.55;

/// How a keyframe is reached from the one before it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Ease {
    /// Hold the previous strength, then jump at the key.
    Step,
    /// A straight ramp.
    #[default]
    Linear,
    /// A smooth S-curve (smoothstep).
    Smooth,
}

/// One keyframe: both motors' strength at `at_ms`.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct HapticKey {
    /// Time into the clip in milliseconds.
    pub at_ms: u32,
    /// Heavy (left, low-frequency) motor, `0.0..=1.0`.
    pub left: f32,
    /// Light (right, high-frequency) motor, `0.0..=1.0`.
    pub right: f32,
    /// How this key is reached from the previous one.
    #[serde(default)]
    pub ease: Ease,
}

impl HapticKey {
    /// A key at `at_ms` (strengths clamped to `0..=1`, non-finite ones to `0`).
    #[must_use]
    pub fn new(at_ms: u32, left: f32, right: f32, ease: Ease) -> Self {
        Self {
            at_ms,
            left: unit(left),
            right: unit(right),
            ease,
        }
    }
}

/// A rumble shaped over time: keyframes for both motors and a pulse gate.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct HapticClip {
    /// Keyframes in time order (see [`HapticClip::new`]).
    pub keys: Vec<HapticKey>,
    /// Pulse rate in Hz (`0` = no gate, the curves alone).
    #[serde(default)]
    pub rate_hz: f32,
    /// Share of each pulse period the motors are on (`0.05..=1.0`).
    #[serde(default = "full_duty")]
    pub duty: f32,
}

fn full_duty() -> f32 {
    1.0
}

fn unit(v: f32) -> f32 {
    if v.is_finite() {
        v.clamp(0.0, 1.0)
    } else {
        0.0
    }
}

/// The named clips the studio offers, in menu order.
pub const CLIP_PRESETS: [&str; 7] = [
    "Tap",
    "Heartbeat",
    "Ramp up",
    "Fade out",
    "Engine",
    "Sweep left to right",
    "Thunder",
];

impl HapticClip {
    /// A clip from `keys` (sorted by time, cut at [`MAX_RUMBLE_MS`]), `rate_hz` (clamped to
    /// `0..=MAX_RATE_HZ`) and `duty` (clamped to `0.05..=1`).
    #[must_use]
    pub fn new(mut keys: Vec<HapticKey>, rate_hz: f32, duty: f32) -> Self {
        keys.retain(|k| k.at_ms <= MAX_RUMBLE_MS);
        keys.sort_by_key(|k| k.at_ms);
        let rate_hz = if rate_hz.is_finite() {
            rate_hz.clamp(0.0, MAX_RATE_HZ)
        } else {
            0.0
        };
        let duty = if duty.is_finite() {
            duty.clamp(0.05, 1.0)
        } else {
            1.0
        };
        Self {
            keys,
            rate_hz,
            duty,
        }
    }

    /// The clip a [`RumblePulse`] always played: both motors held for its length, chopped at
    /// its rate with the [`PULSE_DUTY`] square wave.
    #[must_use]
    pub fn from_pulse(p: RumblePulse) -> Self {
        Self::new(
            vec![
                HapticKey::new(0, p.left, p.right, Ease::Step),
                HapticKey::new(p.duration_ms, p.left, p.right, Ease::Step),
            ],
            p.rate_hz,
            PULSE_DUTY,
        )
    }

    /// A named clip from [`CLIP_PRESETS`] (any case), or `None`.
    #[must_use]
    pub fn preset(name: &str) -> Option<Self> {
        use Ease::{Linear, Smooth, Step};
        let k = HapticKey::new;
        let clip = match name.trim().to_ascii_lowercase().as_str() {
            "tap" => Self::from_pulse(RumblePulse::TAP),
            "heartbeat" => Self::new(
                vec![
                    k(0, 1.0, 0.6, Step),
                    k(120, 0.0, 0.0, Linear),
                    k(250, 0.8, 0.5, Step),
                    k(380, 0.0, 0.0, Linear),
                    k(900, 0.0, 0.0, Step),
                ],
                0.0,
                1.0,
            ),
            "ramp up" | "ramp" => Self::new(
                vec![k(0, 0.0, 0.0, Step), k(1200, 1.0, 1.0, Linear)],
                0.0,
                1.0,
            ),
            "fade out" | "fade" => Self::new(
                vec![k(0, 1.0, 1.0, Step), k(900, 0.0, 0.0, Smooth)],
                0.0,
                1.0,
            ),
            "engine" => Self::new(
                vec![k(0, 0.6, 0.2, Step), k(1500, 0.9, 0.5, Linear)],
                12.0,
                0.5,
            ),
            "sweep left to right" | "sweep" => Self::new(
                vec![k(0, 1.0, 0.0, Step), k(800, 0.0, 1.0, Linear)],
                0.0,
                1.0,
            ),
            "thunder" => Self::new(
                vec![
                    k(0, 1.0, 1.0, Step),
                    k(80, 0.3, 0.1, Linear),
                    k(220, 0.9, 0.7, Step),
                    k(900, 0.0, 0.0, Smooth),
                ],
                0.0,
                1.0,
            ),
            _ => return None,
        };
        Some(clip)
    }

    /// Length in milliseconds: the last key's time.
    #[must_use]
    pub fn length_ms(&self) -> u32 {
        self.keys.last().map_or(0, |k| k.at_ms)
    }

    /// Both motors' curve at `t_ms`, before the pulse gate. Before the first key it holds the
    /// first key; after the last key the clip has ended and both are `0`.
    #[must_use]
    pub fn envelope(&self, t_ms: f32) -> (f32, f32) {
        let Some(first) = self.keys.first() else {
            return (0.0, 0.0);
        };
        if !t_ms.is_finite() || t_ms > self.length_ms() as f32 {
            return (0.0, 0.0);
        }
        if t_ms <= first.at_ms as f32 {
            return (first.left, first.right);
        }
        for pair in self.keys.windows(2) {
            let (a, b) = (pair[0], pair[1]);
            let (ta, tb) = (a.at_ms as f32, b.at_ms as f32);
            if t_ms > tb {
                continue;
            }
            if t_ms >= tb {
                return (b.left, b.right);
            }
            let span = (tb - ta).max(1.0);
            let x = ((t_ms - ta) / span).clamp(0.0, 1.0);
            let w = match b.ease {
                Ease::Step => 0.0,
                Ease::Linear => x,
                Ease::Smooth => x * x * (3.0 - 2.0 * x),
            };
            return (
                a.left + (b.left - a.left) * w,
                a.right + (b.right - a.right) * w,
            );
        }
        // Only reached with one key at exactly `t_ms`.
        (first.left, first.right)
    }

    /// True while the pulse gate is open at `t_ms`.
    #[must_use]
    pub fn gate(&self, t_ms: f32) -> bool {
        if self.rate_hz <= 0.0 || self.duty >= 1.0 {
            return true;
        }
        let phase = (t_ms.max(0.0) * self.rate_hz / 1000.0).fract();
        phase < self.duty
    }

    /// Both motors' strength at `t_ms`: the curves, gated by the pulse.
    #[must_use]
    pub fn eval(&self, t_ms: f32) -> (f32, f32) {
        if self.gate(t_ms) {
            self.envelope(t_ms)
        } else {
            (0.0, 0.0)
        }
    }

    /// `n` evenly spaced samples of [`HapticClip::eval`] across the clip, for drawing it.
    #[must_use]
    pub fn samples(&self, n: usize) -> Vec<(f32, f32)> {
        let len = self.length_ms() as f32;
        let steps = n.max(2) - 1;
        (0..=steps)
            .map(|i| self.eval(len * i as f32 / steps as f32))
            .collect()
    }
}

/// The most keyframes a clip edited in the studio may hold.
pub const MAX_KEYS: usize = 32;

/// Editing a clip's keyframes (the clip studio): add, move, change and delete one key. Each
/// keeps the keys in time order and inside `0..=MAX_RUMBLE_MS`, and returns where the key it
/// touched sits now.
impl HapticClip {
    /// Adds a key at `at_ms` with the strengths the clip has there now (so the shape does
    /// not change until it is moved), reached by a straight ramp. A key already at that time
    /// is returned instead. `None` when the clip is full ([`MAX_KEYS`]).
    pub fn insert_key(&mut self, at_ms: u32) -> Option<usize> {
        let at_ms = at_ms.min(MAX_RUMBLE_MS);
        if let Some(i) = self.keys.iter().position(|k| k.at_ms == at_ms) {
            return Some(i);
        }
        if self.keys.len() >= MAX_KEYS {
            return None;
        }
        let (left, right) = if self.keys.is_empty() || at_ms > self.length_ms() {
            self.keys.last().map_or((0.0, 0.0), |k| (k.left, k.right))
        } else {
            self.envelope(at_ms as f32)
        };
        self.keys
            .push(HapticKey::new(at_ms, left, right, Ease::Linear));
        self.keys.sort_by_key(|k| k.at_ms);
        self.keys.iter().position(|k| k.at_ms == at_ms)
    }

    /// Adds a key halfway between key `after` and the next one, or 200 ms past the last key
    /// (`None` when there is no key yet: a key at 0). See [`Self::insert_key`].
    pub fn add_key_after(&mut self, after: Option<usize>) -> Option<usize> {
        let at = match (after, self.keys.last()) {
            (_, None) => 0,
            (Some(i), Some(last)) if i + 1 < self.keys.len() => {
                let (a, b) = (self.keys[i].at_ms, self.keys[i + 1].at_ms);
                if b - a < 2 {
                    last.at_ms.saturating_add(200)
                } else {
                    a + (b - a) / 2
                }
            }
            (_, Some(last)) => last.at_ms.saturating_add(200),
        };
        self.insert_key(at)
    }

    /// Moves key `i` to `at_ms` with strengths `left` and `right` (clamped), keeping its ease.
    /// Another key already at that time is not overrun: the move stops one millisecond short.
    /// `None` when there is no key `i`.
    pub fn set_key(&mut self, i: usize, at_ms: u32, left: f32, right: f32) -> Option<usize> {
        let ease = self.keys.get(i)?.ease;
        let mut at = at_ms.min(MAX_RUMBLE_MS);
        let taken = |t: u32, keys: &[HapticKey]| {
            keys.iter().enumerate().any(|(j, k)| j != i && k.at_ms == t)
        };
        let old = self.keys[i].at_ms;
        while taken(at, &self.keys) {
            at = if at > old { at - 1 } else { at + 1 };
        }
        self.keys[i] = HapticKey::new(at, left, right, ease);
        self.keys.sort_by_key(|k| k.at_ms);
        self.keys.iter().position(|k| k.at_ms == at)
    }

    /// Sets how key `i` is reached. `false` when there is no key `i`.
    pub fn set_key_ease(&mut self, i: usize, ease: Ease) -> bool {
        self.keys.get_mut(i).is_some_and(|k| {
            k.ease = ease;
            true
        })
    }

    /// Deletes key `i`. `false` when there is no key `i`.
    pub fn remove_key(&mut self, i: usize) -> bool {
        if i < self.keys.len() {
            self.keys.remove(i);
            true
        } else {
            false
        }
    }
}

impl Default for HapticClip {
    fn default() -> Self {
        Self::preset(CLIP_PRESETS[1]).unwrap_or_else(|| Self::from_pulse(RumblePulse::TAP))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn near(a: (f32, f32), b: (f32, f32)) -> bool {
        (a.0 - b.0).abs() < 1e-3 && (a.1 - b.1).abs() < 1e-3
    }

    #[test]
    fn ramps_steps_and_eases_reach_each_key() {
        let clip = HapticClip::new(
            vec![
                HapticKey::new(0, 0.0, 1.0, Ease::Step),
                HapticKey::new(100, 1.0, 0.0, Ease::Linear),
                HapticKey::new(200, 0.0, 0.0, Ease::Step),
                HapticKey::new(300, 1.0, 1.0, Ease::Smooth),
            ],
            0.0,
            1.0,
        );
        assert_eq!(clip.length_ms(), 300);
        assert!(near(clip.eval(0.0), (0.0, 1.0)));
        assert!(near(clip.eval(50.0), (0.5, 0.5)));
        assert!(near(clip.eval(100.0), (1.0, 0.0)));
        // A step holds the previous strength until its key.
        assert!(near(clip.eval(150.0), (1.0, 0.0)));
        assert!(near(clip.eval(200.0), (0.0, 0.0)));
        // Smoothstep: a quarter of the way is 0.15625 of the change, halfway is half.
        assert!(near(clip.eval(225.0), (0.15625, 0.15625)));
        assert!(near(clip.eval(250.0), (0.5, 0.5)));
        assert!(near(clip.eval(300.0), (1.0, 1.0)));
        // After the end and before the start.
        assert!(near(clip.eval(301.0), (0.0, 0.0)));
        assert!(near(clip.eval(-5.0), (0.0, 1.0)));
        assert!(near(clip.eval(f32::NAN), (0.0, 0.0)));
    }

    #[test]
    fn the_pulse_gate_follows_its_rate_and_duty() {
        let clip = HapticClip::new(
            vec![
                HapticKey::new(0, 1.0, 1.0, Ease::Step),
                HapticKey::new(1000, 1.0, 1.0, Ease::Step),
            ],
            10.0,
            0.25,
        );
        // 10 Hz: a 100 ms period, on for the first 25 ms.
        assert!(near(clip.eval(10.0), (1.0, 1.0)));
        assert!(near(clip.eval(30.0), (0.0, 0.0)));
        assert!(near(clip.eval(110.0), (1.0, 1.0)));
        assert!(near(clip.eval(160.0), (0.0, 0.0)));
        let samples = clip.samples(11);
        assert_eq!(samples.len(), 11);
        assert!(samples.iter().any(|s| s.0 > 0.5));
    }

    #[test]
    fn a_pulse_becomes_the_clip_it_always_played() {
        let clip = HapticClip::from_pulse(RumblePulse::PORTAL);
        assert_eq!(clip.length_ms(), 320);
        assert!((clip.rate_hz - 14.0).abs() < 1e-4);
        assert!((clip.duty - PULSE_DUTY).abs() < 1e-4);
        assert!(near(clip.eval(1.0), (0.85, 1.0)));
        // 14 Hz is a 71.4 ms period, off from 39.3 ms to 71.4 ms.
        assert!(near(clip.eval(50.0), (0.0, 0.0)));
        let solid = HapticClip::from_pulse(RumblePulse::BRICK);
        assert!(solid.gate(123.0));
        assert!(near(solid.eval(179.0), (0.9, 1.0)));
    }

    #[test]
    fn every_preset_has_a_shape_and_new_cleans_its_input() {
        for name in CLIP_PRESETS {
            let clip = HapticClip::preset(name).unwrap_or_default();
            assert!(clip.length_ms() > 0, "{name}");
            assert!(
                clip.samples(32).iter().any(|s| s.0 > 0.0 || s.1 > 0.0),
                "{name}"
            );
        }
        assert!(HapticClip::preset("nope").is_none());
        assert!(HapticClip::default().length_ms() > 0);
        let clip = HapticClip::new(
            vec![
                HapticKey::new(200, f32::NAN, 2.0, Ease::Linear),
                HapticKey::new(9000, 1.0, 1.0, Ease::Linear),
                HapticKey::new(0, -1.0, 0.5, Ease::Step),
            ],
            f32::INFINITY,
            f32::NAN,
        );
        assert_eq!(clip.keys.len(), 2);
        assert_eq!(clip.keys[0].at_ms, 0);
        assert!(near((clip.keys[1].left, clip.keys[1].right), (0.0, 1.0)));
        assert!(clip.rate_hz.abs() < 1e-6);
        assert!((clip.duty - 1.0).abs() < 1e-6);
        let empty = HapticClip::new(Vec::new(), 99.0, 0.0);
        assert!((empty.rate_hz - MAX_RATE_HZ).abs() < 1e-4);
        assert!((empty.duty - 0.05).abs() < 1e-6);
        assert!(near(empty.eval(0.0), (0.0, 0.0)));
        let single = HapticClip::new(vec![HapticKey::new(0, 0.4, 0.2, Ease::Step)], 0.0, 1.0);
        assert!(near(single.envelope(0.0), (0.4, 0.2)));
    }
    #[test]
    fn keys_are_added_moved_eased_and_deleted_in_time_order() {
        let mut clip = HapticClip::new(
            vec![
                HapticKey::new(0, 0.0, 0.0, Ease::Step),
                HapticKey::new(400, 1.0, 0.5, Ease::Linear),
            ],
            0.0,
            1.0,
        );
        // A new key takes the strength the clip has there: the shape does not change.
        assert_eq!(clip.insert_key(100), Some(1));
        assert!(near((clip.keys[1].left, clip.keys[1].right), (0.25, 0.125)));
        assert_eq!(clip.insert_key(100), Some(1), "one key per time");
        // Past the end it holds the last key's strength.
        assert_eq!(clip.insert_key(600), Some(3));
        assert!(near((clip.keys[3].left, clip.keys[3].right), (1.0, 0.5)));
        assert_eq!(clip.length_ms(), 600);
        // Halfway between a key and the next, or 200 ms on from the last.
        assert_eq!(clip.add_key_after(Some(0)), Some(1));
        assert_eq!(clip.keys[1].at_ms, 50);
        assert_eq!(clip.add_key_after(None), Some(5));
        assert_eq!(clip.keys[5].at_ms, 800);
        assert_eq!(clip.keys.len(), 6);

        // Dragging a key past another re-sorts the keys and says where it went.
        let at = clip.set_key(1, 500, 0.9, 2.0);
        assert_eq!(at, Some(3));
        assert_eq!(clip.keys[3].at_ms, 500);
        assert!(near((clip.keys[3].left, clip.keys[3].right), (0.9, 1.0)));
        assert!(clip.keys.windows(2).all(|w| w[0].at_ms < w[1].at_ms));
        // Onto another key's time it stops a millisecond short.
        let at = clip.set_key(3, 600, 0.1, 0.1).unwrap_or(99);
        assert_eq!(clip.keys[at].at_ms, 599);
        let at = clip.set_key(at, 100, 0.2, 0.2).unwrap_or(99);
        assert_eq!(clip.keys[at].at_ms, 101);
        assert_eq!(clip.set_key(99, 0, 0.0, 0.0), None);
        assert_eq!(
            clip.set_key(0, 9999, 0.0, 0.0).map(|i| clip.keys[i].at_ms),
            Some(MAX_RUMBLE_MS)
        );

        assert!(clip.set_key_ease(0, Ease::Smooth));
        assert!(!clip.set_key_ease(99, Ease::Smooth));
        let n = clip.keys.len();
        assert!(clip.remove_key(0));
        assert!(!clip.remove_key(99));
        assert_eq!(clip.keys.len(), n - 1);
    }

    #[test]
    fn an_empty_clip_starts_at_zero_and_a_full_one_takes_no_more() {
        let mut empty = HapticClip::new(Vec::new(), 0.0, 1.0);
        assert_eq!(empty.add_key_after(None), Some(0));
        assert_eq!(empty.keys[0].at_ms, 0);
        assert!(near((empty.keys[0].left, empty.keys[0].right), (0.0, 0.0)));
        let n = u32::try_from(MAX_KEYS).unwrap_or(32);
        let mut full = HapticClip::new(
            (0..n)
                .map(|i| HapticKey::new(i * 10, 0.5, 0.5, Ease::Linear))
                .collect(),
            0.0,
            1.0,
        );
        assert_eq!(full.insert_key(5), None);
        assert_eq!(
            full.insert_key(10),
            Some(1),
            "an existing key is still found"
        );
        // Keys a millisecond apart: the next one goes on past the end.
        let mut tight = HapticClip::new(
            vec![
                HapticKey::new(0, 0.0, 0.0, Ease::Step),
                HapticKey::new(1, 1.0, 1.0, Ease::Step),
            ],
            0.0,
            1.0,
        );
        assert_eq!(tight.add_key_after(Some(0)), Some(2));
        assert_eq!(tight.keys[2].at_ms, 201);
    }
}
