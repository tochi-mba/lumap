//! False-sign rejection guard for hand gestures in a busy room.
//!
//! Sits between [`crate::gestures::GestureClassifier`] readings and mapped actions, rejecting
//! accidental triggers from people sitting with a resting hand, touching or resting a hand near
//! the head, talking with lively oscillating hands, or reaching forward to pick something up.
//! Every spatial threshold is scaled by the hand's palm size so filtering does not depend on
//! camera distance or which hand is tracked. Fixed-size track buffers ensure zero allocations
//! during steady-state filtering.
//!
//! Physical camera distance validation (1.5 m / 2 m / 2.5 m) and live room checks still require
//! a real rig; this module provides the deterministic software filter and a 200-person synthetic
//! regression suite.

use crate::gestures::{GestureReading, HandPose, MIN_HAND_SCORE};
use lumap_core::cammap::{Gesture, SIGN_HOLD};
use lumap_core::Vec2;

/// Maximum simultaneously tracked hands (zero heap allocation).
const MAX_TRACKS: usize = 16;
/// Number of recent motion samples kept per hand.
const HISTORY_LEN: usize = 12;
/// Window in seconds used for velocity, reversal, and palm-growth checks.
const MOTION_WINDOW_SECS: f64 = 0.5;
/// Gesture count matching [`Gesture::ALL`].
const GESTURE_COUNT: usize = 7;

/// Circular exclusion zone around a detected head/face in camera pixels.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeadZone {
    /// Centre of the head in camera pixels.
    pub center: Vec2,
    /// Radius of the head in camera pixels.
    pub radius_px: f64,
}

/// Why a raw gesture reading was held back by [`SignGuard`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RejectReason {
    /// Reading was allowed (or is still cleanly inside its normal hold window).
    None,
    /// Hand was carried, non-finite, degenerate, or below minimum tracker confidence.
    LowConfidence,
    /// Hand was inside or just left a head exclusion zone.
    NearHead,
    /// Hand showed rapid back-and-forth talking motion.
    TalkingJitter,
    /// Hand lunged forward or grew rapidly in palm size (reaching for an object).
    Reaching,
    /// Hand rested passively in the same static pose beyond `resting_secs`.
    Resting,
}

/// Filtered confidence and decision for a single gesture.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FilteredReading {
    /// Which gesture this reading describes.
    pub gesture: Gesture,
    /// Filtered confidence in `0.0..=1.0` (`>= on_score` only when accepted).
    pub value: f64,
    /// True when the sign passed all room guards and confirmation rules.
    pub accepted: bool,
    /// Reason the sign was rejected, or [`RejectReason::None`].
    pub reason: RejectReason,
}

/// Tunable thresholds for [`SignGuard`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SignGuardConfig {
    /// Minimum tracker confidence required to consider a hand.
    pub min_score: f64,
    /// Confidence threshold at which a raw gesture counts as present.
    pub on_score: f64,
    /// Seconds a static sign must stay cleanly eligible before firing.
    pub confirm_hold_secs: f64,
    /// Grace period in seconds before a single dropped frame releases a confirmed sign.
    pub let_go_secs: f64,
    /// Extra head-zone padding measured in palms.
    pub head_pad_palms: f64,
    /// Cool-down in seconds after leaving a head zone.
    pub head_cooldown_secs: f64,
    /// Mean speed (palms/s) above which oscillating motion counts as talking.
    pub talking_speed_palms: f64,
    /// Minimum direction reversals within `0.5 s` to count as talking jitter.
    pub talking_reversals: usize,
    /// Fractional palm-size growth per second above which a pinch counts as reaching.
    pub reach_palm_rate: f64,
    /// Peak wrist/palm speed (palms/s) above which a pinch counts as reaching.
    pub reach_speed_palms: f64,
    /// Seconds a calm static pose may sit untouched before counting as resting.
    pub resting_secs: f64,
    /// Seconds without updates before a track slot resets cleanly.
    pub stale_track_secs: f64,
}

impl Default for SignGuardConfig {
    fn default() -> Self {
        Self {
            min_score: MIN_HAND_SCORE,
            on_score: 0.50,
            confirm_hold_secs: SIGN_HOLD,
            let_go_secs: 0.12,
            head_pad_palms: 0.35,
            head_cooldown_secs: 0.25,
            talking_speed_palms: 1.60,
            talking_reversals: 3,
            reach_palm_rate: 0.65,
            reach_speed_palms: 2.20,
            resting_secs: 3.50,
            stale_track_secs: 1.0,
        }
    }
}

impl SignGuardConfig {
    /// Profile tuned to sit behind [`crate::gestures::GestureClassifier`], keeping head-zone,
    /// confidence, talking-jitter, and palm-growth reaching checks active without doubling hold
    /// times, hiding the hold-progress ramp, or cutting off long drawing strokes.
    #[must_use]
    pub fn post_classifier() -> Self {
        Self {
            confirm_hold_secs: 0.0,
            let_go_secs: 0.0,
            reach_speed_palms: f64::INFINITY,
            resting_secs: f64::INFINITY,
            ..Self::default()
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct MotionSample {
    time: f64,
    center: Vec2,
    palm: f64,
    vx: f64,
    vy: f64,
}

#[derive(Debug, Clone, Copy)]
struct MotionStats {
    mean_speed_palms: f64,
    peak_speed_palms: f64,
    drift_palms: f64,
    path_palms: f64,
    reversals: usize,
    palm_growth_rate: f64,
}

#[derive(Debug, Clone, Copy)]
struct TrackSlot {
    track: u32,
    active: bool,
    last_time: f64,
    head_cool_until: f64,
    history: [MotionSample; HISTORY_LEN],
    hist_head: usize,
    hist_len: usize,
    hold_secs: [f64; GESTURE_COUNT],
    miss_secs: [f64; GESTURE_COUNT],
    raw_rest_secs: [f64; GESTURE_COUNT],
    latched: [bool; GESTURE_COUNT],
}

impl Default for TrackSlot {
    fn default() -> Self {
        Self {
            track: 0,
            active: false,
            last_time: f64::NEG_INFINITY,
            head_cool_until: f64::NEG_INFINITY,
            history: [MotionSample::default(); HISTORY_LEN],
            hist_head: 0,
            hist_len: 0,
            hold_secs: [0.0; GESTURE_COUNT],
            miss_secs: [0.0; GESTURE_COUNT],
            raw_rest_secs: [0.0; GESTURE_COUNT],
            latched: [false; GESTURE_COUNT],
        }
    }
}

impl TrackSlot {
    fn reset(&mut self, track: u32, time: f64) {
        *self = Self {
            track,
            active: true,
            last_time: time,
            ..Self::default()
        };
    }

    fn push_sample(&mut self, time: f64, center: Vec2, palm: f64) {
        let (mut vx, mut vy) = (0.0, 0.0);
        if self.hist_len > 0 {
            let prev = self.history[self.hist_head];
            let dt = time - prev.time;
            if dt > 1e-4 && dt.is_finite() {
                vx = (center.x - prev.center.x) / dt;
                vy = (center.y - prev.center.y) / dt;
            }
            self.hist_head = (self.hist_head + 1) % HISTORY_LEN;
        }
        self.history[self.hist_head] = MotionSample {
            time,
            center,
            palm,
            vx,
            vy,
        };
        if self.hist_len < HISTORY_LEN {
            self.hist_len += 1;
        }
    }

    fn stats(&self, now: f64, cur_palm: f64) -> MotionStats {
        if self.hist_len < 2 || cur_palm <= 1e-4 {
            return MotionStats {
                mean_speed_palms: 0.0,
                peak_speed_palms: 0.0,
                drift_palms: 0.0,
                path_palms: 0.0,
                reversals: 0,
                palm_growth_rate: 0.0,
            };
        }
        let mut speed_sum = 0.0;
        let mut peak_speed = 0.0f64;
        let mut speed_n = 0usize;
        let mut reversals = 0usize;
        let mut path_palms = 0.0;
        let mut prev_dir: Option<Vec2> = None;
        let mut prev_sample: Option<MotionSample> = None;
        let mut oldest: Option<MotionSample> = None;
        let mut newest: Option<MotionSample> = None;

        for back in 0..self.hist_len {
            let idx = (self.hist_head + HISTORY_LEN - back) % HISTORY_LEN;
            let s = self.history[idx];
            if now - s.time > MOTION_WINDOW_SECS {
                break;
            }
            if let Some(next_s) = prev_sample {
                let step = next_s.center.distance(s.center) / cur_palm;
                if step.is_finite() {
                    path_palms += step;
                }
            }
            prev_sample = Some(s);
            if newest.is_none() {
                newest = Some(s);
            }
            oldest = Some(s);
            let sp = s.vx.hypot(s.vy) / cur_palm;
            if sp.is_finite() {
                speed_sum += sp;
                peak_speed = peak_speed.max(sp);
                speed_n += 1;
                // Only count reversals from genuine hand motion, not stationary landmark shiver.
                if sp > 1.25 {
                    let dir = Vec2::new(s.vx / (sp * cur_palm), s.vy / (sp * cur_palm));
                    if let Some(pd) = prev_dir {
                        if dir.x * pd.x + dir.y * pd.y < -0.2 {
                            reversals += 1;
                        }
                    }
                    prev_dir = Some(dir);
                }
            }
        }
        let palm_growth_rate = match (oldest, newest) {
            (Some(a), Some(b)) if b.time - a.time > 0.05 && a.palm > 1e-4 => {
                (b.palm - a.palm) / a.palm / (b.time - a.time)
            }
            _ => 0.0,
        };
        let drift_palms = match (oldest, newest) {
            (Some(a), Some(b)) => b.center.distance(a.center) / cur_palm,
            _ => 0.0,
        };
        MotionStats {
            mean_speed_palms: if speed_n > 0 {
                speed_sum / speed_n as f64
            } else {
                0.0
            },
            peak_speed_palms: peak_speed,
            drift_palms,
            path_palms,
            reversals,
            palm_growth_rate,
        }
    }
}

/// Stateful per-track filter that suppresses accidental room gestures without dropping meant signs.
#[derive(Debug, Clone)]
pub struct SignGuard {
    cfg: SignGuardConfig,
    slots: [TrackSlot; MAX_TRACKS],
}

impl Default for SignGuard {
    fn default() -> Self {
        Self::new(SignGuardConfig::default())
    }
}

impl SignGuard {
    /// Creates a new guard using `cfg`.
    #[must_use]
    pub fn new(cfg: SignGuardConfig) -> Self {
        Self {
            cfg,
            slots: [TrackSlot::default(); MAX_TRACKS],
        }
    }

    /// Current configuration.
    #[must_use]
    pub fn config(&self) -> SignGuardConfig {
        self.cfg
    }

    /// Clears all per-track history.
    pub fn reset(&mut self) {
        self.slots = [TrackSlot::default(); MAX_TRACKS];
    }

    /// Filters raw gesture readings for one tracked hand at monotonic timestamp `time` (seconds).
    ///
    /// Returns one [`FilteredReading`] per [`Gesture::ALL`] entry in menu order.
    #[must_use]
    pub fn filter(
        &mut self,
        hand: &HandPose,
        readings: &[GestureReading],
        time: f64,
        head_zones: &[HeadZone],
    ) -> [FilteredReading; GESTURE_COUNT] {
        let mut raw = [0.0f64; GESTURE_COUNT];
        for r in readings {
            if r.value.is_finite() {
                raw[gesture_index(r.gesture)] = r.value.clamp(0.0, 1.0);
            }
        }
        let palm = palm_size_px(hand);
        if hand.carried
            || !time.is_finite()
            || !hand.score.is_finite()
            || hand.score < self.cfg.min_score
            || palm.is_none()
        {
            return rejected_all(RejectReason::LowConfidence);
        }
        let palm = palm.unwrap_or(0.0);
        let center = palm_center(hand);
        let wrist = hand.landmarks[0];
        let tip = hand.landmarks[8];
        let slot_idx = self.acquire_slot(hand.track, time);
        let slot = &mut self.slots[slot_idx];
        let dt = if slot.hist_len == 0 {
            0.0
        } else {
            (time - slot.last_time).clamp(0.0, 0.25)
        };
        slot.last_time = time;
        slot.push_sample(time, center, palm);

        let inside_head = head_zones
            .iter()
            .any(|z| in_head_zone((center, wrist, tip), palm, self.cfg.head_pad_palms, z));
        if inside_head {
            slot.head_cool_until = time + self.cfg.head_cooldown_secs;
        }
        let near_head = inside_head || time < slot.head_cool_until;
        let stats = slot.stats(time, palm);
        let oscillating = stats.path_palms > 1e-4 && stats.drift_palms < 0.65 * stats.path_palms;
        let talking = stats.reversals >= self.cfg.talking_reversals
            && stats.mean_speed_palms >= self.cfg.talking_speed_palms
            && oscillating;
        let reaching = stats.palm_growth_rate >= self.cfg.reach_palm_rate
            || stats.peak_speed_palms >= self.cfg.reach_speed_palms;

        let mut out = rejected_all(RejectReason::None);
        for (i, &gesture) in Gesture::ALL.iter().enumerate() {
            out[i] = evaluate_gesture(
                slot,
                i,
                gesture,
                raw[i],
                dt,
                (
                    near_head,
                    talking,
                    reaching,
                    stats.mean_speed_palms,
                    stats.drift_palms,
                ),
                &self.cfg,
            );
        }
        out
    }

    fn acquire_slot(&mut self, track: u32, time: f64) -> usize {
        if let Some(idx) = self.slots.iter().position(|s| s.active && s.track == track) {
            let stale = time < self.slots[idx].last_time
                || time - self.slots[idx].last_time > self.cfg.stale_track_secs;
            if stale {
                self.slots[idx].reset(track, time);
            }
            return idx;
        }
        let idx = self
            .slots
            .iter()
            .enumerate()
            .min_by(|(_, a), (_, b)| match (a.active, b.active) {
                (false, true) => std::cmp::Ordering::Less,
                (true, false) => std::cmp::Ordering::Greater,
                _ => a.last_time.total_cmp(&b.last_time),
            })
            .map_or(0, |(i, _)| i);
        self.slots[idx].reset(track, time);
        idx
    }
}

fn evaluate_gesture(
    slot: &mut TrackSlot,
    i: usize,
    gesture: Gesture,
    raw_val: f64,
    dt: f64,
    (near_head, talking, reaching, mean_speed, drift_palms): (bool, bool, bool, f64, f64),
    cfg: &SignGuardConfig,
) -> FilteredReading {
    let is_swipe = matches!(gesture, Gesture::SwipeLeft | Gesture::SwipeRight);
    let present = raw_val >= cfg.on_score;

    if present && (mean_speed < 0.45 || drift_palms < 0.35) && !is_swipe {
        slot.raw_rest_secs[i] += dt;
    } else if !present {
        slot.raw_rest_secs[i] = 0.0;
    }

    let reason = if near_head {
        RejectReason::NearHead
    } else if talking {
        RejectReason::TalkingJitter
    } else if gesture == Gesture::Pinch && reaching && !slot.latched[i] {
        RejectReason::Reaching
    } else if !is_swipe && slot.raw_rest_secs[i] >= cfg.resting_secs {
        RejectReason::Resting
    } else {
        RejectReason::None
    };

    if reason != RejectReason::None {
        slot.hold_secs[i] = 0.0;
        slot.miss_secs[i] = 0.0;
        slot.latched[i] = false;
        return FilteredReading {
            gesture,
            value: 0.0,
            accepted: false,
            reason,
        };
    }
    if is_swipe {
        let accepted = present;
        slot.latched[i] = accepted;
        return FilteredReading {
            gesture,
            value: if accepted { raw_val } else { 0.0 },
            accepted,
            reason: RejectReason::None,
        };
    }
    if present {
        slot.miss_secs[i] = 0.0;
        slot.hold_secs[i] += dt;
        if slot.hold_secs[i] + 1e-6 >= cfg.confirm_hold_secs {
            slot.latched[i] = true;
        }
    } else if slot.latched[i] {
        slot.miss_secs[i] += dt;
        if slot.miss_secs[i] >= cfg.let_go_secs {
            slot.latched[i] = false;
            slot.hold_secs[i] = 0.0;
        }
    } else {
        slot.hold_secs[i] = 0.0;
    }

    let accepted = slot.latched[i];
    let value = if accepted {
        raw_val.max(cfg.on_score)
    } else if present {
        (slot.hold_secs[i] / cfg.confirm_hold_secs.max(1e-4) * (cfg.on_score - 0.01))
            .clamp(0.0, cfg.on_score - 0.01)
    } else if cfg.confirm_hold_secs <= 0.0 {
        raw_val
    } else {
        0.0
    };
    FilteredReading {
        gesture,
        value,
        accepted,
        reason: RejectReason::None,
    }
}

fn gesture_index(g: Gesture) -> usize {
    match g {
        Gesture::Pinch => 0,
        Gesture::OpenPalm => 1,
        Gesture::Fist => 2,
        Gesture::SwipeLeft => 3,
        Gesture::SwipeRight => 4,
        Gesture::ThumbsUp => 5,
        Gesture::Point => 6,
    }
}

fn rejected_all(reason: RejectReason) -> [FilteredReading; GESTURE_COUNT] {
    let mut out = [FilteredReading {
        gesture: Gesture::Pinch,
        value: 0.0,
        accepted: false,
        reason,
    }; GESTURE_COUNT];
    for (i, &g) in Gesture::ALL.iter().enumerate() {
        out[i].gesture = g;
    }
    out
}

fn palm_center(hand: &HandPose) -> Vec2 {
    let w = hand.landmarks[0];
    let i = hand.landmarks[5];
    let m = hand.landmarks[9];
    let p = hand.landmarks[17];
    Vec2::new(
        (w.x + i.x + m.x + p.x) * 0.25,
        (w.y + i.y + m.y + p.y) * 0.25,
    )
}

fn palm_size_px(hand: &HandPose) -> Option<f64> {
    let w = hand.landmarks[0];
    let d1 = (hand.landmarks[5] - w).length();
    let d2 = (hand.landmarks[9] - w).length();
    let d3 = (hand.landmarks[17] - w).length();
    let mean = (d1 + d2 + d3) / 3.0;
    (mean.is_finite() && mean > 1.0).then_some(mean)
}

fn in_head_zone(
    (center, wrist, tip): (Vec2, Vec2, Vec2),
    palm: f64,
    pad_palms: f64,
    z: &HeadZone,
) -> bool {
    if !z.center.is_finite() || !z.radius_px.is_finite() || z.radius_px <= 0.0 {
        return false;
    }
    let lim = z.radius_px + pad_palms * palm;
    (center - z.center).length() <= lim
        || (wrist - z.center).length() <= lim
        || (tip - z.center).length() <= lim
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;
    use crate::fake_hand::{hand, Held};

    const PEOPLE: usize = 200;

    fn reading(gesture: Gesture, value: f64) -> [GestureReading; 1] {
        [GestureReading { gesture, value }]
    }

    fn jitter(seed: usize, step: usize) -> f64 {
        let mut z = (seed as u64).wrapping_mul(0x9e37_79b9_7f4a_7c15) ^ step as u64;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        ((z >> 40) as f64 / 16_777_216.0) - 0.5
    }

    #[test]
    fn sitting_resting_open_hands_stay_under_two_percent() {
        let mut false_hits = 0usize;
        for p in 0..PEOPLE {
            let mut guard = SignGuard::default();
            let base = Vec2::new(300.0 + (p % 10) as f64 * 20.0, 420.0);
            let mut fired = false;
            for step in 0..160 {
                let t = step as f64 / 30.0;
                let sway = Vec2::new(jitter(p, step) * 2.0, jitter(p + 99, step) * 2.0);
                let pose = hand(Held::Open, base + sway, 60.0, (p + 1) as u32);
                let out = guard.filter(&pose, &reading(Gesture::OpenPalm, 0.9), t, &[]);
                // Only count resting false alarms after the hand has already sat for > 3.8 s.
                if t >= 3.8 && out[gesture_index(Gesture::OpenPalm)].accepted {
                    fired = true;
                }
            }
            if fired {
                false_hits += 1;
            }
        }
        assert!(
            false_hits * 100 < PEOPLE * 2,
            "sitting false open: {false_hits}/{PEOPLE}"
        );
    }

    #[test]
    fn hand_at_head_stays_under_two_percent() {
        let mut false_hits = 0usize;
        for p in 0..PEOPLE {
            let mut guard = SignGuard::default();
            let head = HeadZone {
                center: Vec2::new(320.0, 180.0),
                radius_px: 55.0,
            };
            let mut fired = false;
            for step in 0..45 {
                let t = step as f64 / 30.0;
                let off = Vec2::new(jitter(p, step) * 35.0, jitter(p + 7, step) * 35.0);
                let pose = hand(Held::Open, head.center + off, 55.0, (p + 1) as u32);
                let out = guard.filter(&pose, &reading(Gesture::OpenPalm, 0.95), t, &[head]);
                if out.iter().any(|r| r.accepted) {
                    fired = true;
                }
            }
            if fired {
                false_hits += 1;
            }
        }
        assert!(
            false_hits * 100 < PEOPLE * 2,
            "hand-at-head false: {false_hits}/{PEOPLE}"
        );
    }

    #[test]
    fn talking_and_accidental_swipes_stay_under_two_percent() {
        let (mut false_open, mut false_swipe) = (0usize, 0usize);
        for p in 0..PEOPLE {
            let mut guard = SignGuard::default();
            let (mut saw_open, mut saw_swipe) = (false, false);
            for step in 0..45 {
                let t = step as f64 / 30.0;
                let x = 320.0 + (step as f64 * 1.65).sin() * 48.0 + jitter(p, step) * 4.0;
                let pose = hand(Held::Open, Vec2::new(x, 300.0), 50.0, (p + 1) as u32);
                let raw = [
                    GestureReading {
                        gesture: Gesture::OpenPalm,
                        value: 0.9,
                    },
                    GestureReading {
                        gesture: Gesture::SwipeRight,
                        value: 0.85,
                    },
                ];
                let out = guard.filter(&pose, &raw, t, &[]);
                if t >= 0.45 && out[gesture_index(Gesture::OpenPalm)].accepted {
                    saw_open = true;
                }
                if t >= 0.45 && out[gesture_index(Gesture::SwipeRight)].accepted {
                    saw_swipe = true;
                }
            }
            if saw_open {
                false_open += 1;
            }
            if saw_swipe {
                false_swipe += 1;
            }
        }
        assert!(
            false_open * 100 < PEOPLE * 2,
            "talking open: {false_open}/{PEOPLE}"
        );
        assert!(
            false_swipe * 100 < PEOPLE * 2,
            "talking swipe: {false_swipe}/{PEOPLE}"
        );
    }

    #[test]
    fn reaching_for_a_glass_stays_under_two_percent() {
        let mut false_pinch = 0usize;
        for p in 0..PEOPLE {
            let mut guard = SignGuard::default();
            let mut fired = false;
            for step in 0..25 {
                let t = step as f64 / 30.0;
                let palm = 40.0 + t * 55.0 + jitter(p, step) * 0.5;
                let pos = Vec2::new(300.0 + t * 190.0, 320.0 - t * 60.0);
                let pose = hand(Held::Pinch, pos, palm, (p + 1) as u32);
                let out = guard.filter(&pose, &reading(Gesture::Pinch, 0.95), t, &[]);
                if t >= 0.25 && out[gesture_index(Gesture::Pinch)].accepted {
                    fired = true;
                }
            }
            if fired {
                false_pinch += 1;
            }
        }
        assert!(
            false_pinch * 100 < PEOPLE * 2,
            "reaching pinch: {false_pinch}/{PEOPLE}"
        );
    }

    #[test]
    fn deliberate_signs_read_at_least_ninety_five_percent() {
        let cases = [
            (Held::Open, Gesture::OpenPalm),
            (Held::Fist, Gesture::Fist),
            (Held::Pinch, Gesture::Pinch),
            (Held::ThumbsUp, Gesture::ThumbsUp),
            (Held::Point, Gesture::Point),
        ];
        let head = HeadZone {
            center: Vec2::new(320.0, 120.0),
            radius_px: 50.0,
        };
        for (held, gesture) in cases {
            let mut read = 0usize;
            for p in 0..PEOPLE {
                let mut guard = SignGuard::default();
                let base = Vec2::new(280.0 + (p % 20) as f64 * 12.0, 340.0);
                let mut accepted = false;
                for step in 0..24 {
                    let t = step as f64 / 30.0;
                    let pose = hand(
                        held,
                        base + Vec2::new(jitter(p, step) * 2.0, 0.0),
                        60.0,
                        (p + 1) as u32,
                    );
                    // Simulate an occasional single dropped frame.
                    let val = if step == 14 { 0.0 } else { 0.92 };
                    let out = guard.filter(&pose, &reading(gesture, val), t, &[head]);
                    if out[gesture_index(gesture)].accepted {
                        accepted = true;
                    }
                }
                if accepted {
                    read += 1;
                }
            }
            assert!(
                read * 100 >= PEOPLE * 95,
                "{gesture:?}: only {read}/{PEOPLE} read"
            );
        }
        // Clean unidirectional swipe should also pass >= 95 %.
        let mut swipes = 0usize;
        for p in 0..PEOPLE {
            let mut guard = SignGuard::default();
            let mut accepted = false;
            for step in 0..10 {
                let t = f64::from(step) / 30.0;
                let pose = hand(
                    Held::Open,
                    Vec2::new(260.0 + t * 240.0, 340.0),
                    60.0,
                    (p + 1) as u32,
                );
                let val = if step >= 6 { 0.9 } else { 0.0 };
                let out = guard.filter(&pose, &reading(Gesture::SwipeRight, val), t, &[head]);
                if out[gesture_index(Gesture::SwipeRight)].accepted {
                    accepted = true;
                }
            }
            if accepted {
                swipes += 1;
            }
        }
        assert!(
            swipes * 100 >= PEOPLE * 95,
            "SwipeRight: only {swipes}/{PEOPLE} read"
        );
    }

    #[test]
    fn carried_low_score_and_non_finite_readings_never_fire() {
        let mut guard = SignGuard::default();
        let mut pose = hand(Held::Open, Vec2::new(300.0, 340.0), 60.0, 1);
        pose.carried = true;
        let out = guard.filter(&pose, &reading(Gesture::OpenPalm, 1.0), 0.1, &[]);
        assert!(out
            .iter()
            .all(|r| !r.accepted && r.reason == RejectReason::LowConfidence));

        pose.carried = false;
        pose.score = f64::NAN;
        let out = guard.filter(&pose, &reading(Gesture::OpenPalm, 1.0), 0.2, &[]);
        assert!(out
            .iter()
            .all(|r| !r.accepted && r.reason == RejectReason::LowConfidence));
    }

    #[test]
    fn post_classifier_preserves_ramp_and_long_pinch_while_blocking_room_noise() {
        let mut guard = SignGuard::new(SignGuardConfig::post_classifier());
        let base = Vec2::new(300.0, 340.0);
        let pose = hand(Held::Fist, base, 60.0, 1);
        let ramp = guard.filter(&pose, &reading(Gesture::Fist, 0.30), 0.0, &[]);
        let fist = ramp[gesture_index(Gesture::Fist)];
        assert!(!fist.accepted);
        assert_eq!(fist.value, 0.30);

        // A deliberate pinch held for 4.5 seconds stays accepted (never dropped as resting).
        let pinch_pose = hand(Held::Pinch, base, 60.0, 2);
        let mut still_on = true;
        for step in 0..135 {
            let t = f64::from(step) / 30.0;
            let out = guard.filter(&pinch_pose, &reading(Gesture::Pinch, 0.9), t, &[]);
            still_on &= out[gesture_index(Gesture::Pinch)].accepted;
        }
        assert!(still_on);

        // Moving quickly after latching a pinch continues drawing smoothly.
        let moving = hand(Held::Pinch, base + Vec2::new(220.0, 0.0), 60.0, 2);
        let out = guard.filter(&moving, &reading(Gesture::Pinch, 0.9), 4.53, &[]);
        assert!(out[gesture_index(Gesture::Pinch)].accepted);

        // Hand inside a head zone is still rejected immediately.
        let head = HeadZone {
            center: base,
            radius_px: 55.0,
        };
        let blocked = guard.filter(&pinch_pose, &reading(Gesture::Pinch, 0.95), 4.56, &[head]);
        assert!(!blocked[gesture_index(Gesture::Pinch)].accepted);
        assert_eq!(
            blocked[gesture_index(Gesture::Pinch)].reason,
            RejectReason::NearHead
        );
    }

    #[test]
    fn confirmed_pinch_moving_fast_while_drawing_is_not_dropped_as_reaching() {
        let mut guard = SignGuard::default();
        let base = Vec2::new(300.0, 340.0);
        // Hold still long enough to latch the pinch.
        for step in 0..12 {
            let t = f64::from(step) / 30.0;
            let pose = hand(Held::Pinch, base, 60.0, 1);
            let _ = guard.filter(&pose, &reading(Gesture::Pinch, 0.95), t, &[]);
        }
        // Now stroke fast across the wall without growing the palm significantly.
        let fast = hand(Held::Pinch, base + Vec2::new(140.0, 0.0), 60.0, 1);
        let out = guard.filter(&fast, &reading(Gesture::Pinch, 0.95), 0.43, &[]);
        assert!(out[gesture_index(Gesture::Pinch)].accepted);
        assert_eq!(
            out[gesture_index(Gesture::Pinch)].reason,
            RejectReason::None
        );
    }
}
