//! People made of numbers, whose hands do what hands do in front of a camera: hang, swing past,
//! hold a phone or a cup, take something from a shelf, or make a sign on purpose. For the tests
//! that say what is a sign and what is none; no person's movement is in it.
//!
//! A hand is 21 points in centimetres with joints that bend, turned in space and seen flat, so
//! that a hand seen from the side looks pinched or closed as a real one does. The points shiver
//! as the hand model's do. The same number gives the same person.

#![allow(clippy::wrong_self_convention, clippy::too_many_lines)]
use crate::gestures::HandPose;
use lumap_core::cammap::Gesture;
use lumap_core::Vec2;
use std::f64::consts::{FRAC_PI_2, PI, TAU};

type Point = [f64; 3];
type Points = [Point; 21];

/// Pixels a centimetre of the hand is in the picture.
const PIXELS: f64 = 5.0;
/// The lengths of each finger's three bones, first to little finger, and where its knuckle is.
const BONES: [[f64; 3]; 4] = [
    [4.5, 2.6, 2.2],
    [5.0, 3.0, 2.3],
    [4.6, 2.8, 2.3],
    [3.6, 2.0, 2.0],
];
const KNUCKLES: [[f64; 2]; 4] = [[-2.5, 9.0], [0.0, 9.2], [2.0, 8.7], [3.8, 7.8]];
const THUMB_OUT: [Point; 4] = [
    [-2.5, 2.5, 0.8],
    [-5.0, 5.0, 1.2],
    [-7.2, 7.2, 1.6],
    [-9.0, 9.0, 1.8],
];
const THUMB_LOOSE: [Point; 4] = [
    [-2.5, 2.5, 0.8],
    [-5.0, 5.0, 2.0],
    [-6.0, 7.6, 3.0],
    [-6.0, 10.0, 3.8],
];
const THUMB_IN: [Point; 4] = [
    [-2.5, 2.5, 1.0],
    [-4.2, 4.6, 2.6],
    [-3.2, 6.6, 4.2],
    [-0.6, 7.2, 4.6],
];
const THUMB_UP: [Point; 4] = [
    [-2.5, 2.5, 0.8],
    [-4.6, 4.6, 1.2],
    [-7.6, 5.6, 1.4],
    [-10.4, 6.2, 1.5],
];
const THUMB_ROUND: [Point; 4] = [
    [-2.5, 2.5, 1.2],
    [-4.6, 4.8, 3.4],
    [-4.4, 7.0, 5.4],
    [-3.0, 8.6, 7.0],
];
const STRAIGHT: [f64; 3] = [4.0, 6.0, 4.0];
const CURLED: [f64; 3] = [80.0, 98.0, 62.0];

/// Even numbers from 0 to 1 that are the same every time.
#[derive(Debug, Clone)]
pub struct Chance(u64);

impl Chance {
    /// Person number `seed`.
    #[must_use]
    pub fn new(seed: u64) -> Self {
        Self(seed.wrapping_mul(7919).wrapping_add(17))
    }

    fn next(&mut self) -> f64 {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as f64 / f64::from(1u32 << 31)
    }

    fn from_to(&mut self, low: f64, high: f64) -> f64 {
        low + (high - low) * self.next()
    }

    /// Round 0, `spread` wide, and never further than twice that.
    fn about(&mut self, spread: f64) -> f64 {
        let sum: f64 = (0..12).map(|_| self.next()).sum();
        ((sum - 6.0) * spread).clamp(-2.0 * spread, 2.0 * spread)
    }

    fn side(&mut self) -> f64 {
        if self.next() < 0.5 {
            -1.0
        } else {
            1.0
        }
    }
}

/// What somebody's hand does without meaning a sign.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Doing {
    /// Walks past, the hand hanging and swinging.
    WalksPast,
    /// Walks towards the camera, away from it or across, the hand held any way it may hang.
    WalksAnyWay,
    /// Walks with something in a hand that is held up.
    Carries,
    /// Stands with the hand hanging.
    Stands,
    /// Raises a phone and looks at it or talks.
    Phones,
    /// Opens the hand on the way to a thing, takes it and draws back.
    TakesSomething,
    /// Sits, a hand on a knee or an arm of the chair.
    Sits,
    /// Raises the hand to the head and leaves it there, anything from relaxed to flat.
    HoldsHead,
    /// Talks with the hands, relaxed, half open or open.
    Talks,
    /// Talks with every shape a hand has. Among them are an open hand that closes to a fist and
    /// stays, which is the very sign: some of these are read, and always will be.
    TalksWithFists,
    /// Holds a thing up, sets it on a shelf, lets go and stays a moment: a closed hand that opens.
    SetsSomethingDown,
}

impl Doing {
    /// The ones that make no sign.
    pub const NOTHING: [Self; 9] = [
        Self::WalksPast,
        Self::WalksAnyWay,
        Self::Carries,
        Self::Stands,
        Self::Phones,
        Self::TakesSomething,
        Self::Sits,
        Self::HoldsHead,
        Self::Talks,
    ];
    /// The ones that make the movement of a sign without meaning it, now and then.
    pub const NEARLY: [Self; 2] = [Self::TalksWithFists, Self::SetsSomethingDown];
}

fn fingers(bends: [[f64; 3]; 4], thumb: Option<[Point; 4]>) -> Points {
    let mut points = [[0.0; 3]; 21];
    for (f, knuckle) in KNUCKLES.iter().enumerate() {
        let mut at = [knuckle[0], knuckle[1], 0.0];
        points[5 + 4 * f] = at;
        let mut bend = 0.0f64;
        for j in 0..3 {
            bend += bends[f][j].to_radians();
            at = [
                at[0],
                at[1] + BONES[f][j] * bend.cos(),
                at[2] + BONES[f][j] * bend.sin(),
            ];
            points[6 + 4 * f + j] = at;
        }
    }
    let thumb = thumb.unwrap_or_else(|| {
        // Its tip on the first finger's.
        let tip = points[8];
        let (base, end) = (
            [-4.8, 4.8, 2.4],
            [tip[0] - 0.36, tip[1] - 0.3, tip[2] + 0.36],
        );
        let half = std::array::from_fn(|k| f64::midpoint(base[k], end[k]));
        [[-2.5, 2.5, 0.8], base, half, end]
    });
    points[1..5].copy_from_slice(&thumb);
    points
}

fn open() -> Points {
    fingers([STRAIGHT; 4], Some(THUMB_OUT))
}

fn loose(bends: [f64; 3], more: f64) -> Points {
    let bends = std::array::from_fn(|k| bends.map(|b| b + more * k as f64));
    fingers(bends, Some(THUMB_LOOSE))
}

fn relaxed() -> Points {
    loose([30.0, 40.0, 20.0], 5.0)
}

fn half_open() -> Points {
    loose([18.0, 26.0, 14.0], 4.0)
}

/// Round a phone or a cup.
fn grip() -> Points {
    fingers([[48.0, 60.0, 35.0]; 4], Some(THUMB_ROUND))
}

fn sign(gesture: Gesture) -> Points {
    match gesture {
        Gesture::OpenPalm | Gesture::SwipeLeft | Gesture::SwipeRight => open(),
        Gesture::Fist => fingers([CURLED; 4], Some(THUMB_IN)),
        Gesture::ThumbsUp => fingers([CURLED; 4], Some(THUMB_UP)),
        Gesture::Point => fingers([STRAIGHT, CURLED, CURLED, CURLED], Some(THUMB_IN)),
        Gesture::Pinch => fingers(
            [
                [42.0, 48.0, 26.0],
                [22.0, 26.0, 14.0],
                [16.0, 20.0, 12.0],
                [12.0, 16.0, 10.0],
            ],
            None,
        ),
    }
}

fn mix(a: &Points, b: &Points, share: f64) -> Points {
    let share = share.clamp(0.0, 1.0);
    let share = share * share * (3.0 - 2.0 * share);
    std::array::from_fn(|i| std::array::from_fn(|k| a[i][k] + (b[i][k] - a[i][k]) * share))
}

/// The hand with its outer fingers `by` radians apart from the middle; a finger that pinches
/// stays where it is.
fn spread(points: &Points, by: f64) -> Points {
    let mut out = *points;
    let [a, b] = [points[4], points[8]];
    let apart = (0..3).map(|k| (a[k] - b[k]).powi(2)).sum::<f64>().sqrt();
    let by = by * (apart / 6.0).min(1.0);
    for (f, share) in [1.0, 0.35, -0.35, -1.0].into_iter().enumerate() {
        let (sin, cos) = (by * share).sin_cos();
        let [x0, y0, _] = points[5 + 4 * f];
        for point in &mut out[6 + 4 * f..9 + 4 * f] {
            let (x, y) = (point[0] - x0, point[1] - y0);
            (point[0], point[1]) = (x0 + x * cos - y * sin, y0 + x * sin + y * cos);
        }
    }
    out
}

/// How far a hand has gone that moves off and stops gently, 0 to 1.
fn gently(share: f64) -> f64 {
    let u = share.clamp(0.0, 1.0);
    u * u * u * (10.0 - 15.0 * u + 6.0 * u * u)
}

/// How a hand is turned: round the upright, towards the camera, and in the picture.
#[derive(Clone, Copy)]
struct Turn(f64, f64, f64);

/// One person's hand in front of a camera.
struct Person {
    chance: Chance,
    /// Pictures a second.
    rate: f64,
    /// How far the points shiver, in centimetres, and where each is off for a while.
    shiver: f64,
    off: [Vec2; 21],
    sway: [f64; 6],
    left: bool,
    size: f64,
    /// How broad the hand is beside others, and how far its fingers spread, in radians.
    broad: f64,
    spread: f64,
    taken: Vec<(f64, HandPose)>,
}

impl Person {
    fn new(seed: u64) -> Self {
        let mut chance = Chance::new(seed);
        let rate = [10.0, 15.0, 20.0, 30.0][(chance.next() * 4.0) as usize % 4];
        let shiver = chance.from_to(0.15, 0.35);
        let sway = [
            chance.from_to(0.2, 0.6),
            chance.from_to(1.5, 5.0),
            chance.from_to(0.0, 6.0),
            chance.from_to(0.2, 0.6),
            chance.from_to(1.5, 5.0),
            chance.from_to(0.0, 6.0),
        ];
        Self {
            left: chance.next() < 0.5,
            broad: chance.from_to(0.88, 1.12),
            spread: chance.from_to(0.0, 14.0).to_radians(),
            chance,
            rate,
            shiver,
            off: [Vec2::ZERO; 21],
            sway,
            size: 1.0,
            taken: Vec::new(),
        }
    }

    fn times(&self, seconds: f64) -> impl Iterator<Item = f64> {
        let rate = self.rate;
        (0..(seconds * rate) as u32).map(move |i| f64::from(i) / rate)
    }

    /// Takes a picture at `t` of the hand `points`, turned by `turn`, its wrist at `at`
    /// centimetres and `near` times as large as it was.
    fn take(&mut self, t: f64, points: &Points, turn: Turn, (at, near): (Vec2, f64)) {
        let Turn(yaw, pitch, roll) = turn;
        let [a, b, c, d, e, f] = self.sway;
        let sway = Vec2::new(a * (b * t + c).sin(), d * (e * t + f).sin());
        let points = spread(points, self.spread).map(|[x, y, z]| [x * self.broad, y, z]);
        let mut landmarks = [Vec2::ZERO; 21];
        for (i, out) in landmarks.iter_mut().enumerate() {
            let [x, y, z] = points[i];
            let x = if self.left { -x } else { x };
            let (x, z) = (x * yaw.cos() - z * yaw.sin(), x * yaw.sin() + z * yaw.cos());
            let y = y * pitch.cos() - z * pitch.sin();
            let seen = Vec2::new(
                x * roll.cos() - y * roll.sin(),
                -(x * roll.sin() + y * roll.cos()),
            );
            let s = self.shiver;
            let more = Vec2::new(self.chance.about(s), self.chance.about(s));
            self.off[i] = self.off[i] * 0.8 + more * 0.6;
            let new = Vec2::new(self.chance.about(s), self.chance.about(s));
            *out = ((seen + sway + (self.off[i] + new) * 0.7) * near * self.size + at) * PIXELS;
        }
        self.taken.push((
            t,
            HandPose {
                landmarks,
                handedness: 0.5,
                score: 0.9,
                track: 1,
                // The tracker misses a picture now and then.
                carried: self.chance.next() < 0.03,
            },
        ));
    }

    /// Raises the hand from where it hangs to `turn`, going from `from` to `to`, a `share` of
    /// the way.
    fn raise(&mut self, t: f64, (from, to): (&Points, &Points), turn: Turn, share: f64) {
        let gone = gently(share);
        let way = if turn.2 < 0.0 { -1.0 } else { 1.0 };
        let roll = way * PI * (1.0 - gone) + turn.2 * gone;
        let at = Vec2::new(0.0, (1.0 - gone) * 45.0);
        let points = mix(from, to, share);
        self.take(t, &points, Turn(turn.0, turn.1, roll), (at, 1.0));
    }

    /// Any way a person may stand to the camera.
    fn anyhow(&mut self) -> f64 {
        self.chance.from_to(0.0, TAU)
    }

    /// An open hand as somebody holds it who means it: up to half way to half open.
    fn flat(&mut self) -> Points {
        mix(&open(), &half_open(), self.chance.from_to(0.0, 0.45))
    }

    /// Turned to the camera or to the wall, more or less.
    fn shown(&mut self) -> Turn {
        let back = if self.chance.next() < 0.5 { PI } else { 0.0 };
        let yaw = self.chance.about(0.3) + back;
        Turn(yaw, self.chance.about(0.2), self.chance.about(0.3))
    }
}

/// Talks for five seconds: from one of `shapes` to another, a little way each time.
fn talks(p: &mut Person, yaw: f64, shapes: &[Points]) {
    let turn = (p.chance.from_to(-0.4, 0.6), p.chance.from_to(-1.0, 1.0));
    let turn = Turn(yaw, turn.0, turn.1);
    let (mut since, mut long) = (0.0, 0.5);
    let (mut from, mut to) = (Vec2::ZERO, Vec2::ZERO);
    let (mut was, mut held) = (relaxed(), relaxed());
    for t in p.times(5.0) {
        if t - since >= long {
            (since, from, was) = (t, to, held);
            long = p.chance.from_to(0.35, 0.9);
            to = Vec2::new(p.chance.from_to(-12.0, 12.0), p.chance.from_to(-9.0, 9.0));
            held = shapes[(p.chance.next() * shapes.len() as f64) as usize % shapes.len()];
        }
        let gone = gently((t - since) / long / 0.8);
        let points = mix(&was, &held, gone);
        p.take(t, &points, turn, (from.lerp(to, gone), 1.0));
    }
}

/// Sets a thing on a shelf, lets go, stays for a moment and takes the hand back.
fn sets_down(p: &mut Person, yaw: f64, way: f64) {
    let turn = Turn(
        yaw,
        p.chance.from_to(-0.4, 0.6),
        p.chance.from_to(-1.4, 1.4),
    );
    let far = way * p.chance.from_to(20.0, 55.0);
    let there = p.chance.from_to(0.6, 1.0);
    let lets_go = there + p.chance.from_to(0.1, 0.4);
    let leaves = lets_go + p.chance.from_to(0.3, 0.7);
    let empty = [half_open(), open()][usize::from(p.chance.next() < 0.5)];
    for t in p.times(3.0) {
        let held = if t < leaves {
            mix(&grip(), &empty, (t - lets_go) / 0.25)
        } else {
            mix(&empty, &relaxed(), (t - leaves) / 0.3)
        };
        let x = gently(t / there) - gently((t - leaves) / 0.7);
        p.take(t, &held, turn, (Vec2::new(far * x, 0.0), 1.0));
    }
}

/// The hand of person `seed` in one picture after another, with its time in seconds, while they
/// do `what` and mean no sign.
#[must_use]
pub fn passes(what: Doing, seed: u64) -> Vec<(f64, HandPose)> {
    let mut p = Person::new(seed);
    let yaw = p.anyhow();
    let way = p.chance.side();
    match what {
        Doing::WalksPast => {
            let (look, start) = (p.chance.from_to(-0.35, 0.35), p.anyhow());
            for t in p.times(2.0) {
                let swing = (t * 6.0 + start).sin() * 0.45;
                let at = Vec2::new(way * t * 120.0, 0.0);
                p.take(t, &relaxed(), Turn(yaw, swing + look, PI), (at, 1.0));
            }
        }
        Doing::WalksAnyWay => walks_any_way(&mut p, yaw, way),
        Doing::Carries => {
            let speed = way * p.chance.from_to(10.0, 140.0);
            let turn = Turn(
                yaw,
                p.chance.from_to(-0.5, 0.5),
                p.chance.from_to(-1.4, 1.4),
            );
            let held = mix(&grip(), &sign(Gesture::Fist), p.chance.next());
            for t in p.times(3.0) {
                let at = Vec2::new(speed * t, 2.0 * (t * 11.0).sin());
                p.take(t, &held, turn, (at, 1.0));
            }
        }
        Doing::Stands => {
            let other = [half_open(), open(), grip()][(p.chance.next() * 3.0) as usize % 3];
            let held = mix(&relaxed(), &other, p.chance.next() * 0.8);
            let turn = Turn(yaw, p.chance.about(0.25), PI + p.chance.about(0.25));
            for t in p.times(4.0) {
                p.take(t, &held, turn, (Vec2::ZERO, 1.0));
            }
        }
        Doing::Phones => {
            let turn = Turn(
                yaw,
                p.chance.from_to(-0.5, 0.7),
                p.chance.from_to(-0.9, 0.9),
            );
            let (up, down) = (p.chance.from_to(0.4, 0.9), p.chance.from_to(3.0, 3.6));
            for t in p.times(4.2) {
                let share = if t < down {
                    t / up
                } else {
                    1.0 - (t - down) / up
                };
                p.raise(t, (&relaxed(), &grip()), turn, share);
            }
        }
        Doing::Sits => {
            let other = [half_open(), open(), grip()][(p.chance.next() * 3.0) as usize % 3];
            let rests = mix(&relaxed(), &other, p.chance.next() * 0.8);
            let stirs = mix(&rests, &half_open(), 0.6);
            let turn = Turn(yaw, p.chance.from_to(0.4, 1.2), p.chance.from_to(-1.9, 1.9));
            let when = p.chance.from_to(1.0, 3.0);
            for t in p.times(4.0) {
                let held = mix(&rests, &stirs, (t - when) / 0.3);
                p.take(t, &held, turn, (Vec2::ZERO, 1.0));
            }
        }
        Doing::HoldsHead => {
            let turn = Turn(
                yaw,
                p.chance.from_to(-0.6, 0.6),
                p.chance.from_to(-1.0, 1.0),
            );
            let up = p.chance.from_to(0.4, 0.9);
            let least = [relaxed(), open()][usize::from(p.chance.next() < 0.5)];
            let held = mix(&half_open(), &least, p.chance.next());
            for t in p.times(3.5) {
                p.raise(t, (&relaxed(), &held), turn, t / up);
            }
        }
        Doing::Talks => talks(&mut p, yaw, &[relaxed(), half_open(), half_open(), open()]),
        Doing::TalksWithFists => {
            let fist = sign(Gesture::Fist);
            let shapes = [relaxed(), half_open(), open(), grip(), fist];
            talks(&mut p, yaw, &shapes);
        }
        Doing::SetsSomethingDown => sets_down(&mut p, yaw, way),
        Doing::TakesSomething => {
            let turn = Turn(
                yaw,
                p.chance.from_to(-0.4, 0.6),
                p.chance.from_to(-1.4, 1.4),
            );
            let far = way * p.chance.from_to(20.0, 55.0);
            let there = p.chance.from_to(0.5, 0.9);
            let back = there + p.chance.from_to(0.25, 0.45);
            for t in p.times(3.0) {
                let (x, held) = if t < there {
                    let held = mix(&relaxed(), &open(), t / there * 1.3);
                    (gently(t / there), held)
                } else {
                    let held = mix(&open(), &grip(), (t - there) / 0.25);
                    (1.0 - gently((t - back) / 0.7), held)
                };
                p.take(t, &held, turn, (Vec2::new(far * x, 0.0), 1.0));
            }
        }
    }
    p.taken
}

fn walks_any_way(p: &mut Person, yaw: f64, way: f64) {
    let (start, pace, swings) = (
        p.anyhow(),
        p.chance.from_to(4.5, 7.0),
        p.chance.from_to(0.2, 0.6),
    );
    let speed = way * p.chance.from_to(0.0, 150.0);
    let nearer = p.chance.from_to(-0.1, 0.6);
    let other = [half_open(), grip(), open()][(p.chance.next() * 3.0) as usize % 3];
    let held = mix(&relaxed(), &other, p.chance.next());
    let (look, lean) = (p.chance.from_to(-0.35, 0.35), p.chance.about(0.3));
    for t in p.times(3.0) {
        let swing = (t * pace + start).sin() * swings;
        let at = Vec2::new(speed * t + 30.0 * swing * yaw.sin().abs(), 0.0);
        let turn = Turn(yaw, swing + look, PI + lean);
        p.take(t, &held, turn, (at, 1.0 + nearer * t / 3.0));
    }
}

/// Person `seed` makes `gesture` on purpose, as the guide says to: the hand comes up, is open for
/// a moment (or closed, before it is the open hand), makes the sign and holds it. Nobody opens
/// the hand as flat as a drawing. `size` is the hand's, 1 for a grown-up's.
#[must_use]
pub fn means(gesture: Gesture, seed: u64, size: f64) -> Vec<(f64, HandPose)> {
    let mut p = Person::new(seed);
    p.size = size;
    let shown = p.shown();
    let flat = p.flat();
    let up = p.chance.from_to(0.35, 0.6);
    let begins = up + p.chance.from_to(0.3, 0.7);
    if matches!(gesture, Gesture::SwipeLeft | Gesture::SwipeRight) {
        let right = gesture == Gesture::SwipeRight;
        swipes(&mut p, (right, &flat), shown, (up, begins));
        return p.taken;
    }
    let (closing, holds) = (p.chance.from_to(0.12, 0.28), p.chance.from_to(0.6, 1.1));
    let (first, then) = if gesture == Gesture::OpenPalm {
        (sign(Gesture::Fist), flat)
    } else {
        (flat, sign(gesture))
    };
    let roll = if gesture == Gesture::ThumbsUp {
        // The hand lies on its side, whichever hand it is and whichever way it faces.
        let mirrored = p.left != (shown.0.cos() < 0.0);
        shown.2 * 0.6 + if mirrored { FRAC_PI_2 } else { -FRAC_PI_2 }
    } else {
        shown.2
    };
    for t in p.times(begins + closing + holds) {
        if t < up {
            p.raise(t, (&relaxed(), &first), shown, t / up);
        } else {
            let share = (t - begins) / closing;
            let turn = Turn(shown.0, shown.1, shown.2 + (roll - shown.2) * gently(share));
            let held = mix(&first, &then, share);
            p.take(t, &held, turn, (Vec2::ZERO, 1.0));
        }
    }
    p.taken
}

/// Swipes, stops, and takes the hand back.
fn swipes(p: &mut Person, (right, flat): (bool, &Points), shown: Turn, (up, begins): (f64, f64)) {
    let way = if right { 1.0 } else { -1.0 };
    let far = way * p.chance.from_to(20.0, 55.0) * p.size;
    let slant = p.chance.from_to(-0.25, 0.25);
    let ends = begins + p.chance.from_to(0.22, 0.45);
    let back = ends + p.chance.from_to(0.2, 0.6);
    let takes = p.chance.from_to(0.5, 0.9);
    for t in p.times(back + takes + 0.3) {
        if t < up {
            p.raise(t, (&relaxed(), flat), shown, t / up);
        } else {
            let there = gently((t - begins) / (ends - begins));
            let x = there - gently((t - back) / takes);
            let turn = Turn(shown.0, shown.1, shown.2 + 0.25 * x * way);
            let at = Vec2::new(far * x, far * slant * x);
            p.take(t, flat, turn, (at, 1.0));
        }
    }
}

/// Person `seed` draws five lines, one soon after the other, and moves all the while. With each
/// picture goes whether thumb and finger are together in it.
#[must_use]
pub fn draws(seed: u64) -> Vec<(f64, HandPose, bool)> {
    let mut p = Person::new(seed);
    let (shown, flat) = (p.shown(), p.flat());
    let (up, pace) = (0.45, p.chance.from_to(0.6, 2.0));
    let begins = up + p.chance.from_to(0.3, 0.5);
    let mut lines = Vec::new();
    let mut t = begins;
    for _ in 0..5 {
        let end = t + p.chance.from_to(0.3, 0.9);
        lines.push((t, end));
        t = end + p.chance.from_to(0.25, 0.6);
    }
    let mut together = Vec::new();
    for t in p.times(t) {
        if t < up {
            p.raise(t, (&relaxed(), &flat), shown, t / up);
            together.push(false);
            continue;
        }
        let near = |(from, to): &(f64, f64)| ((t - from + 0.1).min(to + 0.1 - t) / 0.1).min(1.0);
        let share = lines.iter().map(near).fold(0.0, f64::max);
        let gone = t - up;
        let at = Vec2::new(20.0 * (pace * gone).sin(), 10.0 * (2.1 * pace * gone).sin())
            * (gone / 0.3).min(1.0);
        let held = mix(&flat, &sign(Gesture::Pinch), share);
        p.take(t, &held, shown, (at, 1.0));
        together.push(share >= 1.0);
    }
    let taken = p.taken.into_iter().zip(together);
    taken.map(|((t, hand), on)| (t, hand, on)).collect()
}
