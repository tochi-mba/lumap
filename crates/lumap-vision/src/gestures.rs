//! Hand gestures from the 21 landmarks of a tracked hand: the pinch that puts the pen down, an
//! open hand, a fist, a point, a thumbs-up and quick sideways swipes. Pure and model-free: the
//! landmarks come from the hand tracker (the `hands` module, feature `hands`) or from anything
//! else that uses `MediaPipe`'s landmark order, which is how the tests drive it.
//!
//! Every reading is a confidence in `0..=1` for lumap's camera map, where `0.5` and up counts as
//! pressed. A sign is only read from a hand that means one, because a hand that hangs, swings
//! past, holds a phone or rests on a table is in every one of these shapes now and then:
//!
//! - The hand is held up, not hanging, and shows its palm or its back rather than its edge.
//! - It changes on purpose. A fist, a thumb, a point or a pinch was an open hand first, for a
//!   moment; the open hand was a closed one first. A hand that rests in a lap or at a head, open
//!   or not, stays as it is and so means nothing, however long it is there.
//! - It is nearly still while the sign is held ([`SIGN_HOLD`], [`OPEN_HOLD`]); how far that has
//!   come is told below the half that counts. Once it counts the hand may move.
//! - It ends only after [`SIGN_LETS_GO`] without it: one missed picture ends none.
//!
//! The pinch is the pen, and a line has to start where the fingers close: it is on at once, from
//! a hand that had stopped, open, just before. A hand that reaches for something does not stop
//! open, so it draws nothing. From then on lines follow one another without a stop
//! ([`PEN_READY`]), and whoever never stopped draws from the second pinch on: nobody grabs twice
//! in a row. Who needs a pinch that was meant (a mapped sign, a grabbed corner) waits for it, and
//! [`GestureClassifier::only_a_pen`] says when it draws but is no sign. While the pen is down
//! every other gesture reads zero, so a fast stroke never swipes the show along and a hand closing
//! mid-stroke never clears the paint. Swipes are one-reading pulses, left and right as the picture
//! has them (the `swipe` module). Distances are measured in palms, so none of this depends on how
//! far the hand is from the camera, how large it is, or which hand it is.

use crate::swipe::{Moves, Swipes};
use lumap_core::cammap::{Gesture, OPEN_HOLD, SIGN_HOLD, SIGN_LETS_GO};
use lumap_core::Vec2;
use std::collections::VecDeque;
use std::ops::RangeInclusive;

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
pub const NOT_YET: f64 = 0.49;
/// Minimum tracker confidence accepted for starting or advancing a sign.
pub const MIN_HAND_SCORE: f64 = 0.60;
/// A hand slower than this, in palms a second, is nearly still: a sign is held.
const STILL: f64 = 1.3;
/// The same for the open hand, which nothing but its stillness tells from one that talks.
const VERY_STILL: f64 = 1.0;
/// One slower than this can show that it is open...
const SLOW: f64 = 2.0;
/// ...or over [`QUICK`] seconds has come to a stop after turning.
const STOPPED: f64 = 0.5;
/// ...this one can be about to swipe...
const SWIPE_SLOW: f64 = 2.0;
/// ...and this one, over [`QUICK`] seconds, has stopped to draw.
const PEN_SLOW: f64 = 1.5;
const QUICK: f64 = 0.07;
/// How far apart the outer knuckles are, in palms, of a hand that shows its palm or its back.
/// Nearer together it shows its edge, where every shape looks like another...
const EDGE_ON: f64 = 0.38;
/// ...and further apart it points at the camera or away from it, and its fingers look short.
const END_ON: f64 = 1.1;
/// The same for a hand whose thumb and finger meet to draw.
const PEN_FACES: RangeInclusive<f64> = 0.42..=0.95;
/// A hand hangs when its fingers point down more than this, 1 being straight down.
const HANGS: f64 = 0.64;
/// An open hand that is a sign points up at least this much, -1 being straight up, and so does the
/// closed one it comes from.
const UPRIGHT: f64 = -0.5;
/// Every finger out at least this far is an open hand, and none further than that a closed one.
const OPEN: f64 = 0.6;
const CLOSED: f64 = 0.35;
/// The last three fingers of a closed hand are no longer than this in the mean, in palms. Relaxed
/// ones that point at the camera reach no further along the hand, but are longer.
const CURLED: f64 = 0.52;
/// The last three fingers of a pinch stay this far out in the mean: a grab curls all four.
const PINCH_OTHERS: f64 = 0.75;
/// How an open hand looks that shows that a sign may come...
const SHOWN: Flat = Flat {
    long: 0.5,
    wide: (0.45, 0.95),
    thumb: 0.3,
    down: -0.4,
};
/// ...a line...
const PEN_SHOWN: Flat = Flat {
    long: 0.5,
    wide: (0.5, 0.95),
    thumb: 0.35,
    down: -0.6,
};
/// ...a swipe...
const SWIPE_SHOWN: Flat = Flat {
    long: 0.5,
    wide: (0.5, 0.95),
    thumb: 0.3,
    down: -0.6,
};
/// ...and how one looks, over the time it is held, that is a sign itself.
const OPEN_SIGN: Flat = Flat {
    long: 0.55,
    wide: (0.55, 0.86),
    thumb: 0.35,
    down: -0.75,
};
/// A swiping hand keeps its fingers at least this long, in palms.
const SWIPE_LONG: f64 = 0.45;
/// How long a hand has to be open, in seconds, before it can close to a sign or a line...
const OPEN_FIRST: f64 = 0.18;
/// ...and how soon after that a sign begins...
const CLOSES_WITHIN: f64 = 0.8;
/// ...or a first line.
const PEN_WITHIN: f64 = 0.7;
/// How soon after it was closed a hand has to be open for that to be a sign.
const OPENS_WITHIN: f64 = 0.5;
/// Thumb and finger this far apart, in palms, are not about to meet...
const PARTED: f64 = 0.85;
/// ...and this far apart they have let go.
const LET_GO: f64 = 0.6;
/// A second pinch this soon after a first one that drew nothing draws, in seconds.
const TWICE: RangeInclusive<f64> = 0.15..=2.0;
/// The pen stays ready for this long, in seconds, between one line and the next.
pub const PEN_READY: f64 = 4.0;
/// A hand that hangs for this long, in seconds, has to be opened again.
const HANGS_FOR: f64 = 0.2;
/// The most one picture adds to the time a sign was held, in seconds.
const STEP: f64 = 0.25;
/// A shape that is no sign for this long, in seconds, is told why.
const TELL_AFTER: f64 = 0.4;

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

/// What a shape lacks to be a sign.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Lacks {
    /// The hand hangs down.
    Raised,
    /// It was not open before it closed.
    OpenFirst,
    /// It was not closed before it opened.
    CloseFirst,
    /// Its fingers are not quite closed.
    Closed,
    /// It shows its edge to the camera.
    Turned,
    /// It moves.
    Still,
}

/// A sign that is not one yet, and why.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct AlmostSign {
    /// The sign it would be.
    pub gesture: Gesture,
    /// What it lacks.
    pub lacks: Lacks,
}

/// Turns a stream of hand poses into gesture readings, one call per camera frame.
#[derive(Debug, Clone, Default)]
pub struct GestureClassifier {
    pen: Pen,
    open_palm: Sign,
    fist: Sign,
    thumbs_up: Sign,
    point: Sign,
    ready: Ready,
    /// How the open hand looked in the last [`OPEN_HOLD`] seconds, each with its time.
    looks: VecDeque<(f64, [f64; 4])>,
    moves: Moves,
    swipes: Swipes,
    /// Whose signs these are.
    track: u32,
    /// When the hand was last seen.
    last: Option<f64>,
    /// When the hand was first missed, until it is seen again.
    gone: Option<f64>,
    almost: Option<AlmostSign>,
}

impl GestureClassifier {
    /// A classifier that has seen no hand yet.
    pub fn new() -> Self {
        Self::default()
    }

    /// Readings for the hand seen at time `t` (seconds, increasing), one per gesture in
    /// [`Gesture::ALL`] order. Without a hand (or with a degenerate, low-confidence, or
    /// non-finite one) everything stays as it was for [`SIGN_LETS_GO`] and then reads zero; the
    /// next hand starts afresh. A hand that is carried on over pictures that missed it changes
    /// nothing. A non-finite timestamp changes nothing.
    pub fn update(&mut self, hand: Option<&HandPose>, t: f64) -> Vec<GestureReading> {
        if !t.is_finite() {
            return readings_vec(self.as_it_was());
        }
        if let Some(other) = hand.filter(|h| h.track != self.track) {
            self.forget();
            self.track = other.track;
        }
        if self.last.is_some_and(|last| t < last) {
            self.forget();
        }
        self.almost = None;
        let readings = if hand.is_some_and(|h| h.carried) {
            // When the tracker gives it up, it has been waited for long enough already.
            self.gone.get_or_insert(t);
            self.as_it_was()
        } else if let Some(shape) = hand
            .filter(|h| h.score.is_finite() && h.score >= MIN_HAND_SCORE)
            .and_then(Shape::measure)
        {
            self.gone = None;
            self.classify(&shape, t)
        } else {
            self.miss(t)
        };
        readings_vec(readings)
    }

    fn miss(&mut self, t: f64) -> [f64; 7] {
        let gone = *self.gone.get_or_insert(t);
        if t - gone >= SIGN_LETS_GO {
            self.forget();
        }
        self.as_it_was()
    }

    /// The shape the hand has held for a moment without making a sign, and what it lacks.
    #[must_use]
    pub fn almost(&self) -> Option<AlmostSign> {
        self.almost
    }

    /// Whether the pinch that is on only draws: the hand did not show itself open, slowly, before
    /// it, so nothing that waits for a sign should take it for one.
    #[must_use]
    pub fn only_a_pen(&self) -> bool {
        self.pen.sign.on && !self.pen.meant
    }

    /// When the hand last showed that it means something: held up open for a moment, making a
    /// sign, or drawing.
    #[must_use]
    pub fn meant_at(&self) -> Option<f64> {
        let when = [self.ready.shown, self.pen.drew];
        when.into_iter().flatten().reduce(f64::max)
    }

    /// Values in [`Gesture::ALL`] order.
    fn classify(&mut self, shape: &Shape, t: f64) -> [f64; 7] {
        let since = self.last.map_or(0.0, |last| (t - last).clamp(0.0, STEP));
        self.last = Some(t);
        self.moves.push(t, shape.middle, shape.palm);
        let speed = self.moves.speed().unwrap_or(f64::INFINITY);
        let quick = self.moves.quick(QUICK).unwrap_or(f64::INFINITY);
        self.ready.see(shape, speed, quick, t);
        self.ready.stops_to_draw(shape, quick, t);
        self.pen.update(shape, &self.ready, t);
        let pen_down = self.pen.down();
        if pen_down && self.pen.meant {
            self.ready.shown = Some(t);
        }
        if self.pen.sign.on && !pen_down {
            // The fingers have only just parted, or one picture misread them: nothing else
            // starts yet, and nothing that was held ends.
            self.swipes.stop();
            return self.as_it_was();
        }
        let signs = [&self.open_palm, &self.fist, &self.thumbs_up, &self.point];
        let signing = pen_down || signs.into_iter().any(|sign| sign.on);
        self.ready.see_closed(shape, signing, t);
        let now = Now {
            shape,
            speed,
            first: self.ready.just_shown(t),
            opens: within(self.ready.closed, OPENS_WITHIN, t),
            flat: self.looks_flat(shape, t),
            since,
            t,
        };
        let raw = |v: f64| if pen_down { 0.0 } else { v };
        let curled = shape.fingers.iter().fold(1.0_f64, |m, e| m.min(1.0 - e));
        let open = shape.fingers.iter().fold(1.0_f64, |m, &e| m.min(e));
        let [index, middle, ring, little] = shape.fingers;
        let point = index.min(1.0 - middle).min(1.0 - ring).min(1.0 - little);
        let thumb = curled.min(shape.thumb).min(shape.thumb_up);
        let mut almost = self.pen.refused(shape, t);
        if pen_down && !self.pen.meant {
            almost = Some(AlmostSign {
                gesture: Gesture::Pinch,
                lacks: Lacks::OpenFirst,
            });
        }
        for (sign, gesture, raw) in [
            (&mut self.open_palm, Gesture::OpenPalm, raw(open)),
            (
                &mut self.fist,
                Gesture::Fist,
                raw(curled.min(1.0 - shape.thumb)),
            ),
            (&mut self.thumbs_up, Gesture::ThumbsUp, raw(thumb)),
            (&mut self.point, Gesture::Point, raw(point)),
        ] {
            let lacks = sign.hold(gesture, raw, &now);
            if sign.on && sign.latch.on && gesture != Gesture::OpenPalm {
                self.ready.shown = Some(t);
            }
            if let Some(lacks) = lacks.filter(|_| almost.is_none()) {
                almost = Some(AlmostSign { gesture, lacks });
            }
        }
        self.almost = almost;
        let rests = shape.shows(&SWIPE_SHOWN) && speed <= SWIPE_SLOW;
        let mut readings = self.as_it_was();
        if pen_down || shape.hangs() {
            self.swipes.stop();
        } else if let Some(way) =
            self.swipes
                .update(&self.moves, (rests, shape.long >= SWIPE_LONG), t)
        {
            readings[if way < 0.0 { 3 } else { 4 }] = 1.0;
        }
        readings
    }

    /// Whether the open hand looks like a sign in the mean of the last [`OPEN_HOLD`] seconds: one
    /// picture says too little of how a hand is turned.
    fn looks_flat(&mut self, shape: &Shape, t: f64) -> bool {
        if shape.fingers.iter().any(|f| *f <= POSE_OFF) {
            self.looks.clear();
            return false;
        }
        self.looks.push_back((t, shape.look()));
        while self
            .looks
            .front()
            .is_some_and(|(at, _)| *at < t - OPEN_HOLD - 1e-6)
        {
            self.looks.pop_front();
        }
        let share = 1.0 / self.looks.len() as f64;
        let mut mean = [0.0; 4];
        for (_, look) in &self.looks {
            for (sum, v) in mean.iter_mut().zip(look) {
                *sum += v * share;
            }
        }
        OPEN_SIGN.fits(&mean)
    }

    /// What every sign reads now, in [`Gesture::ALL`] order; a swipe is over as soon as it is
    /// told.
    fn as_it_was(&self) -> [f64; 7] {
        [
            self.pen.sign.value,
            self.open_palm.value,
            self.fist.value,
            0.0,
            0.0,
            self.thumbs_up.value,
            self.point.value,
        ]
    }

    /// The hand is gone: every gesture switches off, and the next hand has to be open first.
    fn forget(&mut self) {
        *self = Self {
            track: self.track,
            gone: self.gone,
            ..Self::default()
        };
    }
}

/// Packages readings in [`Gesture::ALL`] order.
fn readings_vec(readings: [f64; 7]) -> Vec<GestureReading> {
    Gesture::ALL
        .iter()
        .zip(readings)
        .map(|(&gesture, value)| GestureReading { gesture, value })
        .collect()
}

/// Whether `at` was no longer than `long` seconds before `t`.
fn within(at: Option<f64>, long: f64, t: f64) -> bool {
    at.is_some_and(|at| t - at <= long)
}

/// Whether something that is so now, when `on`, has been for `long` seconds at `t`. `since` is
/// when it began.
fn lasts(since: &mut Option<f64>, on: bool, long: f64, t: f64) -> bool {
    if !on {
        *since = None;
        return false;
    }
    t - *since.get_or_insert(t) >= long - 1e-6
}

/// How an open hand is held out and turned to the camera or away from it.
#[derive(Debug, Clone, Copy)]
struct Flat {
    /// The least a finger is long, in palms.
    long: f64,
    /// The least and the most the outer knuckles are apart.
    wide: (f64, f64),
    /// The least the thumb's tip is from the first knuckle.
    thumb: f64,
    /// The most its fingers point down.
    down: f64,
}

impl Flat {
    /// Whether a hand that looks like this (see [`Shape::look`]) is held so.
    fn fits(&self, [long, wide, thumb, down]: &[f64; 4]) -> bool {
        *long >= self.long
            && (self.wide.0..=self.wide.1).contains(wide)
            && *thumb >= self.thumb
            && *down <= self.down
    }
}

/// Whether the hand has shown that a sign may come.
#[derive(Debug, Clone, Copy, Default)]
struct Ready {
    /// Since when it is open and slow enough for a sign.
    open: Option<f64>,
    /// When it last was, for long enough, and when it last paused open for the pen.
    shown: Option<f64>,
    pen_shown: Option<f64>,
    /// When it was last closed without that being a sign.
    closed: Option<f64>,
    /// Since when it hangs, and whether that is long enough to start over.
    hangs: Option<f64>,
    hung: bool,
}

impl Ready {
    fn see(&mut self, shape: &Shape, speed: f64, quick: f64, t: f64) {
        let open = shape.shows(&SHOWN) && (speed <= SLOW || quick <= STOPPED);
        if lasts(&mut self.open, open, OPEN_FIRST, t) {
            self.shown = Some(t);
        }
        self.hung = lasts(&mut self.hangs, shape.hangs(), HANGS_FOR, t);
        if self.hung {
            (self.shown, self.pen_shown) = (None, None);
        }
    }

    /// The same for the pen, by a speed over a shorter time: who draws hardly stops.
    fn stops_to_draw(&mut self, shape: &Shape, quick: f64, t: f64) {
        if shape.shows(&PEN_SHOWN) && shape.gap >= PARTED && quick <= PEN_SLOW {
            self.pen_shown = Some(t);
        }
    }

    /// A closed hand that opens is a sign, unless it opens because its own is over (`signing`).
    fn see_closed(&mut self, shape: &Shape, signing: bool, t: f64) {
        let closed = shape.fingers.iter().all(|f| *f <= CLOSED) && shape.others <= CURLED;
        if signing {
            self.closed = None;
        } else if closed && shape.faces() && shape.down <= UPRIGHT {
            self.closed = Some(t);
        }
    }

    fn just_shown(&self, t: f64) -> bool {
        within(self.shown, CLOSES_WITHIN, t)
    }
}

/// The hand in the newest picture, as a sign that is held asks for it.
struct Now<'a> {
    shape: &'a Shape,
    /// In palms a second.
    speed: f64,
    /// It was open a moment ago.
    first: bool,
    /// It was closed a moment ago, and that was no sign.
    opens: bool,
    /// Its palm or its back was turned to the camera while it was open.
    flat: bool,
    /// Seconds since the picture before.
    since: f64,
    t: f64,
}

/// The pinch.
#[derive(Debug, Clone, Copy, Default)]
struct Pen {
    sign: Sign,
    /// Thumb and finger are together, in a hand that had not stopped open.
    refused: Option<f64>,
    /// When a hand that was open pinched and drew nothing, and when its fingers were last apart.
    tried: Option<f64>,
    parted: Option<f64>,
    /// It was open just before, as for any sign.
    meant: bool,
    /// When it last drew.
    drew: Option<f64>,
}

impl Pen {
    /// Whether thumb and finger are together in the newest picture, and draw.
    fn down(&self) -> bool {
        self.sign.latch.on && self.refused.is_none()
    }

    fn update(&mut self, shape: &Shape, ready: &Ready, t: f64) {
        if shape.parted() {
            self.parted = Some(t);
        }
        if shape.hangs() {
            self.tried = None;
        }
        if ready.hung {
            self.drew = None;
        }
        let was = self.sign.latch.on;
        let read = self.sign.latch.update(shape.pinch, 1.0, 0.0);
        if !self.sign.latch.on {
            self.refused = None;
        } else if !was {
            self.starts(shape, ready, t);
        }
        if self.down() {
            (self.sign.on, self.sign.missed, self.sign.value) = (true, None, read);
            self.drew = Some(t);
        } else {
            self.sign.ends(t);
        }
    }

    /// Thumb and finger have just met: it draws, or it is refused.
    fn starts(&mut self, shape: &Shape, ready: &Ready, t: f64) {
        let twice = self.tried.is_some_and(|at| {
            TWICE.contains(&(t - at)) && self.parted.is_some_and(|parted| parted > at)
        });
        let ready_to =
            twice || within(self.drew, PEN_READY, t) || within(ready.pen_shown, PEN_WITHIN, t);
        let others_open = shape.fingers[1..].iter().sum::<f64>() / 3.0 >= PINCH_OTHERS;
        if ready_to && PEN_FACES.contains(&shape.wide) && !shape.hangs() && others_open {
            self.refused = None;
            if !self.sign.on {
                self.meant = ready.just_shown(t);
            }
        } else {
            self.refused = Some(t);
            self.tried = (within(self.parted, PEN_WITHIN, t) && others_open).then_some(t);
        }
    }

    fn refused(&self, shape: &Shape, t: f64) -> Option<AlmostSign> {
        let since = self.refused?;
        (t - since >= TELL_AFTER).then_some(AlmostSign {
            gesture: Gesture::Pinch,
            lacks: if shape.hangs() {
                Lacks::Raised
            } else {
                Lacks::OpenFirst
            },
        })
    }
}

/// One sign: it counts once its shape was held long enough by a hand that means it, and goes on
/// counting for [`SIGN_LETS_GO`] after the first picture without it.
#[derive(Debug, Clone, Copy, Default)]
struct Sign {
    latch: Latch,
    /// When its shape was first seen, while it is seen...
    since: Option<f64>,
    /// ...whether the hand was open just before, or closed if this is the open hand...
    first: bool,
    /// ...and for how many seconds a hand that means it has held it.
    held: f64,
    /// When it was first missed, while it still counts.
    missed: Option<f64>,
    on: bool,
    value: f64,
}

impl Sign {
    /// Takes the raw score of `gesture` in the newest picture. Gives what the hand lacks, once
    /// it has had the shape for a moment and it is no sign.
    fn hold(&mut self, gesture: Gesture, raw: f64, now: &Now<'_>) -> Option<Lacks> {
        let read = self.latch.update(raw, POSE_ON, POSE_OFF);
        if !self.latch.on {
            (self.since, self.held) = (None, 0.0);
            self.ends(now.t);
            return None;
        }
        self.missed = None;
        if self.since.is_none() {
            self.first = if gesture == Gesture::OpenPalm {
                now.opens
            } else {
                now.first
            };
        }
        let since = *self.since.get_or_insert(now.t);
        if self.on {
            self.value = read;
            return None;
        }
        let open = gesture == Gesture::OpenPalm;
        let mut lacks = now.lacks(open, self.first);
        let need = if open { OPEN_HOLD } else { SIGN_HOLD };
        self.held = if lacks.is_none() {
            self.held + now.since
        } else {
            // One shaken picture costs a little, and moving on costs all of it.
            (self.held - 2.0 * now.since).max(0.0)
        };
        let long_enough = self.held >= need - 1e-6;
        self.on = long_enough && (!open || now.flat);
        if long_enough && !self.on {
            lacks = Some(Lacks::Turned);
        }
        self.value = if self.on {
            read
        } else {
            NOT_YET * (self.held / need).min(1.0)
        };
        lacks.filter(|_| now.t - since >= TELL_AFTER)
    }

    /// The newest picture does not show it.
    fn ends(&mut self, t: f64) {
        if self.on {
            let missed = *self.missed.get_or_insert(t);
            if t - missed < SIGN_LETS_GO {
                return;
            }
        }
        (self.on, self.missed, self.value) = (false, None, 0.0);
    }
}

/// An on/off state with hysteresis over a raw score in `0..=1`.
#[derive(Debug, Clone, Copy, Default)]
struct Latch {
    on: bool,
}

impl Latch {
    /// Switches on at `raw >= on_at` and off at `raw <= off_at`. Gives how strongly it is on,
    /// `0.5..=1`, and 0 while it is off.
    fn update(&mut self, raw: f64, on_at: f64, off_at: f64) -> f64 {
        self.on = if self.on { raw > off_at } else { raw >= on_at };
        if self.on {
            0.5 + 0.5 * ((raw - off_at) / (1.0 - off_at)).clamp(0.0, 1.0)
        } else {
            0.0
        }
    }
}

/// What the classifier needs to know about one hand, scale-free.
#[derive(Debug, Clone, Copy)]
struct Shape {
    /// Mean wrist-to-knuckle distance in pixels: the unit everything else is measured in.
    palm: f64,
    /// The middle of the palm.
    middle: Vec2,
    /// How far apart the outer knuckles are, in palms: least when the hand shows its edge.
    wide: f64,
    /// Which way the fingers' knuckles are from the wrist: 1 straight down, -1 straight up.
    down: f64,
    /// How long the shortest finger is, from its knuckle to its tip, in palms.
    long: f64,
    /// The same for the last three in the mean.
    others: f64,
    /// How far the thumb's tip is from the first knuckle, and from the first finger's tip.
    thumb_off: f64,
    gap: f64,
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
        let up = FINGERS
            .iter()
            .fold(Vec2::ZERO, |sum, f| sum + (lm[f[0]] - wrist));
        let gap = lm[THUMB_TIP].distance(lm[INDEX_TIP]) / palm;
        let closeness = ((PINCH_OPEN - gap) / (PINCH_OPEN - PINCH_CLOSE)).clamp(0.0, 1.0);
        let index_out = lm[INDEX_TIP].distance(wrist) / lm[INDEX_MCP].distance(wrist).max(1e-9);
        Some(Self {
            palm,
            middle: FINGERS.iter().fold(wrist, |sum, f| sum + lm[f[0]]) * 0.2,
            wide: lm[INDEX_MCP].distance(lm[PINKY_MCP]) / palm,
            down: up.y / up.length().max(1e-9),
            long: FINGERS
                .iter()
                .map(|f| lm[f[0]].distance(lm[f[3]]) / palm)
                .fold(f64::INFINITY, f64::min),
            others: FINGERS[1..]
                .iter()
                .map(|f| lm[f[0]].distance(lm[f[3]]) / palm)
                .sum::<f64>()
                / 3.0,
            thumb_off: lm[THUMB_TIP].distance(lm[INDEX_MCP]) / palm,
            gap,
            fingers,
            thumb: smoothstep(-0.05, 0.1, thumb_out),
            thumb_up: smoothstep(0.35, 0.75, thumb_up),
            pinch: closeness * smoothstep(0.8, 1.0, index_out),
        })
    }

    fn hangs(&self) -> bool {
        self.down > HANGS
    }

    /// It shows its palm or its back.
    fn faces(&self) -> bool {
        (EDGE_ON..=END_ON).contains(&self.wide)
    }

    /// What [`Flat::fits`] asks for: its shortest finger, its width, its thumb and which way it
    /// points.
    fn look(&self) -> [f64; 4] {
        [self.long, self.wide, self.thumb_off, self.down]
    }

    /// Every finger is out and none meets the thumb, in a hand held like `flat`.
    fn shows(&self, flat: &Flat) -> bool {
        self.fingers.iter().all(|f| *f >= OPEN) && self.pinch < 1.0 && flat.fits(&self.look())
    }

    /// Thumb and finger have let go of each other, in an open hand.
    fn parted(&self) -> bool {
        self.gap >= LET_GO
            && self.fingers.iter().all(|f| *f >= OPEN)
            && self.faces()
            && self.down <= PEN_SHOWN.down
    }
}

impl Now<'_> {
    /// What the hand lacks to make a sign: the open hand, when `open`, or another. `first` says
    /// that it had the shape a sign starts from.
    fn lacks(&self, open: bool, first: bool) -> Option<Lacks> {
        let still = if open { VERY_STILL } else { STILL };
        if self.shape.hangs() || (open && self.shape.down > UPRIGHT) {
            Some(Lacks::Raised)
        } else if !first {
            Some(if open {
                Lacks::CloseFirst
            } else {
                Lacks::OpenFirst
            })
        } else if !self.shape.faces() || (open && self.shape.wide < 0.5) {
            Some(Lacks::Turned)
        } else if !open && self.shape.others > CURLED {
            Some(Lacks::Closed)
        } else if self.speed > still {
            Some(Lacks::Still)
        } else {
            None
        }
    }
}

/// `0` below `edge0`, `1` above `edge1`, a smooth S between.
fn smoothstep(edge0: f64, edge1: f64, x: f64) -> f64 {
    let t = ((x - edge0) / (edge1 - edge0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

#[cfg(test)]
#[path = "gestures_tests.rs"]
mod tests;
