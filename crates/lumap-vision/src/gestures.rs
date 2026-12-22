//! Hand gestures from the 21 landmarks of a tracked hand: the pinch that puts the pen down, an
//! open hand, a fist, a point, a thumbs-up and quick sideways swipes. Pure and model-free: the
//! landmarks come from the hand tracker (the `hands` module, feature `hands`) or from anything
//! else that uses `MediaPipe`'s landmark order, which is how the tests drive it.
//!
//! Every reading is a confidence in `0..=1` for lumap's camera map, where `0.5` and up counts as
//! pressed. Poses and the pinch switch with hysteresis, so a hand resting near a threshold does
//! not chatter; swipes are one-reading pulses, left and right as the picture has them. A pose
//! counts once it was held for [`SIGN_HOLD`], and it and the pinch end only after
//! [`SIGN_LETS_GO`] without them: a hand on its way through a shape makes no sign, and one missed
//! picture ends none. The pinch is on at once, because a line has to start where the fingers
//! close; who needs it meant (a mapped sign, a grabbed corner) waits for it. While the pen is
//! down (pinching) every other gesture reads zero, so a fast stroke never swipes the show along
//! and a hand closing mid-stroke never clears the paint. Distances are measured in palm sizes, so none of this
//! depends on how far the hand is from the camera.

use lumap_core::cammap::{Gesture, SIGN_HOLD, SIGN_LETS_GO};
use lumap_core::Vec2;

const WRIST: usize = 0;
const THUMB_MCP: usize = 2;
const THUMB_IP: usize = 3;
const THUMB_TIP: usize = 4;
const INDEX_MCP: usize = 5;
const INDEX_TIP: usize = 8;
const PINKY_MCP: usize = 17;
/// Knuckle (MCP), PIP, DIP and tip of the index, middle, ring and little fingers.
const FINGERS: [[usize; 4]; 4] = [
    [5, 6, 7, 8],
    [9, 10, 11, 12],
    [13, 14, 15, 16],
    [17, 18, 19, 20],
];

/// Thumb and index tips closer than this many palm sizes put the pen down...
const PINCH_CLOSE: f64 = 0.25;
/// ...and only farther apart than this do they lift it again.
const PINCH_OPEN: f64 = 0.40;
/// A pose switches on when its score reaches this...
const POSE_ON: f64 = 0.65;
/// ...and off when it falls to this.
const POSE_OFF: f64 = 0.35;
/// What a pose that is not held long enough yet reads at most: under the half that counts.
const NOT_YET: f64 = 0.49;
/// Seconds of wrist positions a swipe is judged over.
const SWIPE_WINDOW: f64 = 0.3;
/// A swipe travels at least this many palm sizes sideways...
const SWIPE_DISTANCE: f64 = 1.0;
/// ...at this many palm sizes per second or faster...
const SWIPE_SPEED: f64 = 4.0;
/// ...mostly sideways (horizontal travel at least this many times the vertical)...
const SWIPE_STRAIGHTNESS: f64 = 2.0;
/// ...and spread over several frames: no single step may cover more than this share of it, so
/// a tracker jumping between two hands is not a swipe.
const SWIPE_MAX_STEP: f64 = 0.6;
/// Seconds after a swipe before another can fire, so the hand coming back is not one.
const SWIPE_COOLDOWN: f64 = 0.5;
/// Wrist positions kept: more than [`SWIPE_WINDOW`] holds at 60 frames a second.
const TRAIL: usize = 32;

/// One tracked hand.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HandPose {
    /// The 21 landmarks in camera pixels, in `MediaPipe`'s order: 0 wrist; 1 to 4 the thumb (CMC,
    /// MCP, IP, tip); 5 to 8 the index finger (knuckle, PIP, DIP, tip); 9 to 12 the middle
    /// finger, 13 to 16 the ring finger and 17 to 20 the little finger, in the same order.
    pub landmarks: [Vec2; 21],
    /// Which hand, as the landmark model reports it: `0` left to `1` right. The model assumes
    /// a mirrored, selfie-style image, so for a camera that is not mirrored the two swap.
    pub handedness: f64,
    /// How sure the tracker is that this is a hand, `0..=1`.
    pub score: f64,
    /// Which followed hand this is: the same number from picture to picture, never given to
    /// another hand while lumap runs. `0` for a hand that nobody follows.
    pub track: u32,
    /// The newest picture does not show this hand, and it is only carried on for a moment: the
    /// landmarks are where it was last seen. Nothing new may be read from it.
    pub carried: bool,
}

/// How strongly one gesture is present.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GestureReading {
    /// The gesture.
    pub gesture: Gesture,
    /// Confidence `0..=1`; `0.5` and up means the gesture is on.
    pub value: f64,
}

/// Where the pen is: half way between the thumb and index fingertips, in camera pixels.
pub fn pinch_point(hand: &HandPose) -> Vec2 {
    hand.landmarks[THUMB_TIP].lerp(hand.landmarks[INDEX_TIP], 0.5)
}

/// How large the hand is in the picture: from the wrist to the knuckles, in pixels. `None` for
/// points that make no hand.
#[must_use]
pub fn palm_size(hand: &HandPose) -> Option<f64> {
    Shape::measure(hand).map(|s| s.palm)
}

/// Whether thumb and finger are still together in this very picture. The pinch's reading goes on
/// for a moment after they part, and a line is not drawn on for that long. Points that make no
/// hand say nothing against it.
#[must_use]
pub fn still_pinching(hand: &HandPose) -> bool {
    Shape::measure(hand).is_none_or(|s| s.pinch > 0.0)
}

/// Turns a stream of hand poses into gesture readings, one call per camera frame.
#[derive(Debug, Clone, Default)]
pub struct GestureClassifier {
    pinch: Sign,
    open_palm: Sign,
    fist: Sign,
    thumbs_up: Sign,
    point: Sign,
    trail: Trail,
    /// Time before which no new swipe fires.
    quiet_until: f64,
    /// Whose signs these are.
    track: u32,
    /// When the hand was first missed, until it is seen again.
    gone: Option<f64>,
}

impl GestureClassifier {
    /// A classifier that has seen no hand yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Readings for the hand seen at time `t` (seconds, increasing), one per gesture in
    /// [`Gesture::ALL`] order. Without a hand (or with a degenerate one) everything stays as it
    /// was for [`SIGN_LETS_GO`] and then reads zero; the next hand starts afresh. A hand that is
    /// carried on over pictures that missed it changes nothing.
    pub fn update(&mut self, hand: Option<&HandPose>, t: f64) -> Vec<GestureReading> {
        if let Some(other) = hand.filter(|h| h.track != self.track) {
            self.forget();
            self.track = other.track;
        }
        let readings = if hand.is_some_and(|h| h.carried) {
            // When the tracker gives it up, it has been waited for long enough already.
            self.gone.get_or_insert(t);
            self.as_it_was()
        } else if let Some(shape) = hand.and_then(Shape::measure) {
            self.gone = None;
            self.classify(&shape, t)
        } else {
            let gone = *self.gone.get_or_insert(t);
            if t - gone >= SIGN_LETS_GO {
                self.forget();
            }
            self.as_it_was()
        };
        Gesture::ALL
            .iter()
            .zip(readings)
            .map(|(&gesture, value)| GestureReading { gesture, value })
            .collect()
    }

    /// Values in [`Gesture::ALL`] order.
    fn classify(&mut self, shape: &Shape, t: f64) -> [f64; 7] {
        self.pinch.update(shape.pinch, (1.0, 0.0), 0.0, t);
        let pen_down = self.pinch.latch.on;
        if self.pinch.on && !pen_down {
            // The fingers have only just parted, or one picture misread them: nothing else
            // starts yet, and nothing that was held ends.
            self.trail.clear();
            return self.as_it_was();
        }
        let curled = shape.fingers.iter().fold(1.0_f64, |m, e| m.min(1.0 - e));
        let pose = |sign: &mut Sign, raw: f64| {
            let raw = if pen_down { 0.0 } else { raw };
            sign.update(raw, (POSE_ON, POSE_OFF), SIGN_HOLD, t);
        };
        pose(
            &mut self.open_palm,
            shape.fingers.iter().fold(1.0_f64, |m, &e| m.min(e)),
        );
        pose(&mut self.fist, curled.min(1.0 - shape.thumb));
        pose(
            &mut self.thumbs_up,
            curled.min(shape.thumb).min(shape.thumb_up),
        );
        let [index, middle, ring, little] = shape.fingers;
        pose(
            &mut self.point,
            index.min(1.0 - middle).min(1.0 - ring).min(1.0 - little),
        );
        let (left, right) = if pen_down {
            self.trail.clear();
            (0.0, 0.0)
        } else {
            self.swipe(shape, t)
        };
        let mut readings = self.as_it_was();
        (readings[3], readings[4]) = (left, right);
        readings
    }

    /// What every sign reads now, in [`Gesture::ALL`] order; a swipe is over as soon as it is
    /// told.
    fn as_it_was(&self) -> [f64; 7] {
        [
            self.pinch.value,
            self.open_palm.value,
            self.fist.value,
            0.0,
            0.0,
            self.thumbs_up.value,
            self.point.value,
        ]
    }

    /// `(left, right)` pulses from the wrist's recent travel.
    fn swipe(&mut self, shape: &Shape, t: f64) -> (f64, f64) {
        self.trail.push(t, shape.wrist);
        if t < self.quiet_until {
            return (0.0, 0.0);
        }
        let Some(travel) = self.trail.travel(t - SWIPE_WINDOW) else {
            return (0.0, 0.0);
        };
        let palm = shape.palm;
        let sideways = travel.delta.x.abs();
        let swiped = sideways >= SWIPE_DISTANCE * palm
            && sideways >= SWIPE_SPEED * palm * travel.span
            && sideways >= SWIPE_STRAIGHTNESS * travel.delta.y.abs()
            && travel.longest_step <= SWIPE_MAX_STEP * sideways;
        if !swiped {
            return (0.0, 0.0);
        }
        self.trail.clear();
        self.quiet_until = t + SWIPE_COOLDOWN;
        if travel.delta.x < 0.0 {
            (1.0, 0.0)
        } else {
            (0.0, 1.0)
        }
    }

    /// The hand is gone: every gesture switches off and the wrist trail starts again.
    fn forget(&mut self) {
        for sign in [
            &mut self.pinch,
            &mut self.open_palm,
            &mut self.fist,
            &mut self.thumbs_up,
            &mut self.point,
        ] {
            *sign = Sign::default();
        }
        self.trail.clear();
    }
}

/// One sign: it counts once its shape was held long enough, and goes on counting for
/// [`SIGN_LETS_GO`] after the first picture without it.
#[derive(Debug, Clone, Copy, Default)]
struct Sign {
    latch: Latch,
    /// When its shape was first seen, while it is seen.
    since: Option<f64>,
    /// When it was first missed, while it still counts.
    missed: Option<f64>,
    on: bool,
    value: f64,
}

impl Sign {
    /// Takes the raw score of the picture at time `t`. `(on_at, off_at)` are the latch's two
    /// thresholds and `hold` the seconds before it counts.
    fn update(&mut self, raw: f64, (on_at, off_at): (f64, f64), hold: f64, t: f64) {
        let read = self.latch.update(raw, on_at, off_at);
        if self.latch.on {
            self.missed = None;
            let since = *self.since.get_or_insert(t);
            self.on = self.on || t - since >= hold;
            self.value = if self.on { read } else { read.min(NOT_YET) };
            return;
        }
        self.since = None;
        if self.on {
            let missed = *self.missed.get_or_insert(t);
            if t - missed < SIGN_LETS_GO {
                return;
            }
        }
        (self.on, self.missed, self.value) = (false, None, read);
    }
}

/// An on/off state with hysteresis over a raw score in `0..=1`.
#[derive(Debug, Clone, Copy, Default)]
struct Latch {
    on: bool,
}

impl Latch {
    /// Switches on at `raw >= on_at` and off at `raw <= off_at`, and reports the score so that it
    /// is at least `0.5` exactly while on: `off_at..=1` maps onto `0.5..=1` while on and
    /// `0..on_at` onto `0..0.5` while off.
    fn update(&mut self, raw: f64, on_at: f64, off_at: f64) -> f64 {
        if self.on {
            self.on = raw > off_at;
        } else {
            self.on = raw >= on_at;
        }
        if self.on {
            0.5 + 0.5 * ((raw - off_at) / (1.0 - off_at)).clamp(0.0, 1.0)
        } else {
            0.5 * (raw / on_at).clamp(0.0, 1.0)
        }
    }
}

/// What the classifier needs to know about one hand, scale-free.
#[derive(Debug, Clone, Copy)]
struct Shape {
    /// Mean wrist-to-knuckle distance in pixels: the unit everything else is measured in.
    palm: f64,
    wrist: Vec2,
    /// How far out each of the index, middle, ring and little fingers reaches: `0` curled into
    /// the palm, `1` straight out.
    fingers: [f64; 4],
    /// `0` thumb tucked across the palm, `1` thumb out.
    thumb: f64,
    /// `1` when the thumb points up the image, `0` when it points sideways or down.
    thumb_up: f64,
    /// `1` when the thumb and index tips touch (with the index reaching out of the palm, which a
    /// fist's does not), falling to `0` once they are [`PINCH_OPEN`] apart.
    pinch: f64,
}

impl Shape {
    fn measure(hand: &HandPose) -> Option<Self> {
        let lm = &hand.landmarks;
        if !lm.iter().all(|p| p.is_finite()) {
            return None;
        }
        let wrist = lm[WRIST];
        let palm = FINGERS
            .iter()
            .map(|f| lm[f[0]].distance(wrist))
            .sum::<f64>()
            / 4.0;
        if palm < 1e-6 {
            return None;
        }
        let fingers = FINGERS.map(|[knuckle, _, _, tip]| {
            let along = lm[knuckle] - wrist;
            let reach = (lm[tip] - lm[knuckle]).dot(along) / along.length().max(1e-9) / palm;
            smoothstep(0.2, 0.5, reach)
        });
        // An extended thumb points away from the little finger; a tucked one crosses towards it.
        let thumb_out =
            (lm[THUMB_TIP].distance(lm[PINKY_MCP]) - lm[THUMB_IP].distance(lm[PINKY_MCP])) / palm;
        let thumb = lm[THUMB_TIP] - lm[THUMB_MCP];
        let thumb_up = -thumb.y / thumb.length().max(1e-9);
        let gap = lm[THUMB_TIP].distance(lm[INDEX_TIP]) / palm;
        let closeness = ((PINCH_OPEN - gap) / (PINCH_OPEN - PINCH_CLOSE)).clamp(0.0, 1.0);
        let index_out = lm[INDEX_TIP].distance(wrist) / lm[INDEX_MCP].distance(wrist).max(1e-9);
        Some(Self {
            palm,
            wrist,
            fingers,
            thumb: smoothstep(-0.05, 0.1, thumb_out),
            thumb_up: smoothstep(0.35, 0.75, thumb_up),
            pinch: closeness * smoothstep(0.9, 1.1, index_out),
        })
    }
}

/// `0` below `edge0`, `1` above `edge1`, a smooth S between.
fn smoothstep(edge0: f64, edge1: f64, x: f64) -> f64 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Recent wrist positions, oldest first, in a fixed ring (no allocation per frame).
#[derive(Debug, Clone, Copy)]
struct Trail {
    samples: [(f64, Vec2); TRAIL],
    start: usize,
    len: usize,
}

impl Default for Trail {
    fn default() -> Self {
        Self {
            samples: [(0.0, Vec2::ZERO); TRAIL],
            start: 0,
            len: 0,
        }
    }
}

/// Net movement over the recent trail.
#[derive(Debug, Clone, Copy)]
struct Travel {
    delta: Vec2,
    /// Seconds between the first and last sample.
    span: f64,
    /// Length of the longest single step.
    longest_step: f64,
}

impl Trail {
    fn get(&self, i: usize) -> (f64, Vec2) {
        self.samples[(self.start + i) % TRAIL]
    }

    fn clear(&mut self) {
        self.len = 0;
    }

    /// Adds a sample; a clock that runs backwards starts the trail again and a repeated time
    /// is ignored.
    fn push(&mut self, t: f64, p: Vec2) {
        if self.len > 0 {
            let (last, _) = self.get(self.len - 1);
            if t < last {
                self.clear();
            } else if t <= last {
                return;
            }
        }
        if self.len == TRAIL {
            self.start = (self.start + 1) % TRAIL;
            self.len -= 1;
        }
        self.samples[(self.start + self.len) % TRAIL] = (t, p);
        self.len += 1;
    }

    /// Drops samples older than `since`, then measures the rest; `None` with fewer than three.
    fn travel(&mut self, since: f64) -> Option<Travel> {
        while self.len > 0 && self.get(0).0 < since {
            self.start = (self.start + 1) % TRAIL;
            self.len -= 1;
        }
        if self.len < 3 {
            return None;
        }
        let (t0, first) = self.get(0);
        let (t1, last) = self.get(self.len - 1);
        let longest_step = (1..self.len)
            .map(|i| self.get(i).1.distance(self.get(i - 1).1))
            .fold(0.0, f64::max);
        Some(Travel {
            delta: last - first,
            span: t1 - t0,
            longest_step,
        })
    }
}

#[cfg(test)]
#[path = "gestures_tests.rs"]
mod tests;
