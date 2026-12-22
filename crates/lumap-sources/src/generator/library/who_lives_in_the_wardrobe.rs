//! *Who lives in the wardrobe*: the front of a wardrobe (or a door) cut away, and small people
//! living behind it at the hour of the show. A door is one column of four rooms, a wide front
//! two rows of five, anything between two by two. Every room is a small box with a lamp, a few
//! pieces of furniture and one resident in silhouette, and its lamp burns only while that
//! resident is home and awake: a dark room is true black. In the small hours one lamp is left,
//! and a cat walks the roof.
//!
//! With music the residents bob between the beats, except the man downstairs: he gets out of
//! his chair and bangs on his ceiling with a broom on every fourth beat.
//!
//! No lamp ever blinks. The hour alone switches one, over half a second, and the music only
//! moves the people. And nothing here can flash, whatever moves it and however fast: the rooms
//! are lit so low ([`WALL`], [`NEAR_LAMP`], [`BULB`]) that no sixty-fourth of the picture ever
//! gives a tenth of full light, so none can come up by that much, even where a dial that is
//! dragged or a clock that is set switches lamps at a step.
//!
//! Everything that moves repeats within [`ROUND`], so the picture has no seam and may be moved
//! by whole rounds onto the beat of a song. A resident sways once in four seconds, an arm
//! swings once in eight and the broom goes up once in two.
//!
//! What it costs: a wash of light over each room, then about a dozen small shapes a room, each
//! drawn only into the pixels around it. Nothing is kept between frames.

use super::super::canvas::{cover, off_line, smoothstep, Canvas};
use super::super::{hash, scratch};
use crate::{AudioPulse, Frame, ShowHour};
use std::f64::consts::{PI, TAU};
use std::sync::Arc;

/// How many seconds everything that moves takes to come round, at speed 1: 32 beats at the two
/// beats a second the look counts (`GeneratorKind::cycle` says the same).
const ROUND: f64 = 16.0;
/// How many seconds of the show's clock a lamp takes to come on or go out.
const FADE: f64 = 0.5;
/// Seconds in a day.
const DAY: f64 = 86_400.0;
/// The hour drawn when nothing says what time it is: the evening, most lamps on.
const EVENING: f64 = 20.0;
/// The hours the cat is out on the roof.
const CAT_HOURS: (f64, f64) = (2.0, 4.0);

/// How much of the picture's height is left over the roof for the cat, and how thick the walls
/// and floors between two rooms are, in the square measure.
const ROOF: f64 = 0.13;
const GAP: f64 = 0.03;
/// How bright the walls and floors are: enough to see that a dark house is one.
const SLAB: f64 = 0.05;
/// The narrowest a room may be for its height before what is in it is drawn smaller: the
/// furniture reaches 0.33 of a room's height either side of its middle.
const NARROWEST: f64 = 0.66;

/// How much of the room's light a silhouette and a piece of furniture let through.
const PERSON: f64 = 0.05;
const WOOD: f64 = 0.38;
/// How bright a lit wall is far from the lamp, and how much brighter right beside it. Together
/// they stay under 0.35, a tenth of full light once the projector has turned it into light:
/// somebody dark moving in front of a wall takes less than that away. Raise them, or the lamp,
/// and dragging the time of day can flash; the tests measure it.
const WALL: f64 = 0.22;
const NEAR_LAMP: f64 = 0.12;
/// The lamp itself, the brightest thing in the picture, and how big it is in the room's units:
/// a small disc, or its own light would be a flash when the dial switches it.
const BULB: [f64; 3] = [0.7, 0.67, 0.58];
const BULB_R: f64 = 0.024;
/// The cat in the moonlight.
const MOONLIT: [f64; 3] = [0.3, 0.33, 0.4];
/// The wallpapers.
const PAPERS: [[f64; 3]; 4] = [
    [1.0, 0.95, 0.85],
    [0.88, 1.0, 0.88],
    [0.86, 0.92, 1.0],
    [1.0, 0.86, 0.86],
];

/// What a room is for, and so what its resident does while the lamp is on.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Room {
    /// Someone reads in an armchair.
    Parlour,
    /// Someone stirs a pot.
    Kitchen,
    /// Someone sits in the bath.
    Bath,
    /// Someone reads in bed.
    Bedroom,
}

/// The room numbered `n`: from the bottom left, along each floor and then up.
fn room(n: usize) -> Room {
    match n % 4 {
        0 => Room::Parlour,
        1 => Room::Kitchen,
        2 => Room::Bath,
        _ => Room::Bedroom,
    }
}

/// The hours room `n`'s resident is home and awake. Between the first four somebody always is,
/// and at three in the morning it is only the one who reads in bed.
fn hours(n: usize) -> &'static [(f64, f64)] {
    match (room(n), n < 4) {
        (Room::Parlour, _) => &[(9.0, 15.0), (16.9, 23.1)],
        (Room::Kitchen, true) => &[(3.9, 9.3), (14.8, 20.6)],
        (Room::Kitchen, false) => &[(6.4, 9.3), (16.8, 20.6)],
        (Room::Bath, _) => &[(6.6, 8.6), (21.2, 22.4)],
        (Room::Bedroom, true) => &[(19.5, 4.1)],
        (Room::Bedroom, false) => &[(19.5, 22.9)],
    }
}

/// How many hours later than [`hours`] room `n` lives: the first four keep them, and each of
/// the others is a little apart from the rest, so no two lamps ever change together.
fn later(n: usize) -> f64 {
    if n < 4 {
        0.0
    } else {
        0.15 * (n as f64 - 6.5)
    }
}

/// How much of something that is there from hour `on` to hour `off` is there at `seconds`
/// since midnight, 0 to 1: it comes and goes over [`FADE`].
fn between(seconds: f64, on: f64, off: f64) -> f64 {
    let since = (seconds - on * 3600.0).rem_euclid(DAY);
    let long = (off - on).rem_euclid(24.0) * 3600.0;
    smoothstep(0.0, FADE, since) * (1.0 - smoothstep(long, long + FADE, since))
}

/// How far on room `n`'s lamp is at `seconds` since midnight, 0 to 1. It is on for its
/// resident and for nobody else.
fn lamp(n: usize, seconds: f64) -> f64 {
    let late = later(n);
    hours(n)
        .iter()
        .map(|&(on, off)| between(seconds, on + late, off + late))
        .fold(0.0, f64::max)
}

/// How many rooms a front of this shape has across and up.
fn grid(c: &Canvas) -> (usize, usize) {
    let shape = c.ax / c.ay;
    if shape < 0.6 {
        (1, 4)
    } else if shape < 1.6 {
        (2, 2)
    } else {
        (5, 2)
    }
}

/// Where a room is, in the square measure.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Cell {
    /// Its middle across.
    x: f64,
    /// Its floor.
    floor: f64,
    wide: f64,
    high: f64,
    /// How long one unit of what is drawn in it is: its height, or less in a narrow room.
    scale: f64,
    /// 1, or -1 where the room is laid out the other way round.
    flip: f64,
}

/// Where room `n` of canvas `c` is.
fn cell(c: &Canvas, n: usize) -> Cell {
    let (across, up) = grid(c);
    let (w, h) = (c.ax / across as f64, (c.ay - ROOF) / up as f64);
    let (wide, high) = (w - GAP, h - GAP);
    Cell {
        x: -0.5 * c.ax + ((n % across) as f64 + 0.5) * w,
        floor: 0.5 * c.ay - (n / across) as f64 * h - 0.5 * GAP,
        wide,
        high,
        scale: high.min(wide / NARROWEST),
        flip: if hash(n as i64, 5, 17) < 0.5 {
            1.0
        } else {
            -1.0
        },
    }
}

/// How a shape goes over what is already there.
#[derive(Debug, Clone, Copy)]
struct Ink {
    /// How much of the light behind it comes through.
    keep: f64,
    /// Its own light.
    glow: [f64; 3],
    /// How much of the shape is there at all, 0 to 1.
    there: f64,
}

impl Ink {
    /// Something dark that stands in the room's light.
    fn shade(keep: f64) -> Self {
        Self {
            keep,
            glow: [0.0; 3],
            there: 1.0,
        }
    }

    /// Something that hides what is behind it and is `glow` itself.
    fn solid(glow: [f64; 3]) -> Self {
        Self {
            keep: 0.0,
            glow,
            there: 1.0,
        }
    }

    /// The same, only `there` of it.
    fn faded(self, there: f64) -> Self {
        Self { there, ..self }
    }

    /// Puts it on a pixel it covers `k` of.
    #[inline]
    fn on(self, pixel: &mut [f64; 3], k: f64) {
        let k = k * self.there;
        for (p, g) in pixel.iter_mut().zip(self.glow) {
            *p = *p * (1.0 - k + k * self.keep) + k * g;
        }
    }
}

/// Draws in one room, in its own units: `(0, 0)` is the middle of its floor and up is up.
struct Pen<'a> {
    c: Canvas,
    lit: &'a mut [[f64; 3]],
    x: f64,
    floor: f64,
    scale: f64,
    flip: f64,
}

impl Pen<'_> {
    /// Where a point of the room is, in the square measure.
    fn at(&self, p: (f64, f64)) -> (f64, f64) {
        (
            self.x + self.flip * p.0 * self.scale,
            self.floor - p.1 * self.scale,
        )
    }

    /// A line from `a` to `b` with round ends, `r` to either side; a disc when they are one.
    fn limb(&mut self, a: (f64, f64), b: (f64, f64), r: f64, ink: Ink) {
        let (c, a, b, r) = (self.c, self.at(a), self.at(b), r * self.scale);
        let half = (0.5 * (b.0 - a.0), 0.5 * (b.1 - a.1));
        let middle = across_and_down(&c, (a.0 + half.0, a.1 + half.1));
        let reach = (half.0.abs() + r + c.px, half.1.abs() + r + c.px);
        c.around(middle, reach, |i, dx, dy| {
            let off = off_line(dx, dy, (-half.0, -half.1), half);
            ink.on(&mut self.lit[i], cover(r - off, c.px));
        });
    }

    /// An upright box with its middle at `middle`, `half` to either side and up and down.
    fn block(&mut self, middle: (f64, f64), half: (f64, f64), ink: Ink) {
        let (c, w, h) = (self.c, half.0 * self.scale, half.1 * self.scale);
        let middle = across_and_down(&c, self.at(middle));
        c.around(middle, (w + c.px, h + c.px), |i, dx, dy| {
            let inside = (w - dx.abs()).min(h - dy.abs());
            ink.on(&mut self.lit[i], cover(inside, c.px));
        });
    }
}

/// A point of the square measure as [`Canvas::around`] takes it: 0 to 1 across and down.
fn across_and_down(c: &Canvas, p: (f64, f64)) -> (f64, f64) {
    (p.0 / c.ax + 0.5, p.1 / c.ay + 0.5)
}

/// Where a person's joints are: head, neck, hip, a knee and its foot, the other knee and its
/// foot, a hand and the other hand.
type Pose = [(f64, f64); 9];

/// At the stove.
const COOKS: Pose = [
    (-0.02, 0.54),
    (-0.025, 0.43),
    (-0.03, 0.28),
    (-0.045, 0.15),
    (-0.06, 0.02),
    (-0.01, 0.15),
    (-0.005, 0.02),
    (0.12, 0.34),
    (0.08, 0.3),
];
/// In the armchair, holding a book.
const SITS: Pose = [
    (-0.08, 0.48),
    (-0.09, 0.37),
    (-0.07, 0.21),
    (0.05, 0.21),
    (0.06, 0.02),
    (0.07, 0.2),
    (0.09, 0.02),
    (0.05, 0.33),
    (0.06, 0.31),
];
/// Out of it, holding a broom upright.
const STANDS: Pose = [
    (0.005, 0.54),
    (0.0, 0.43),
    (0.0, 0.28),
    (-0.03, 0.15),
    (-0.04, 0.02),
    (0.03, 0.15),
    (0.04, 0.02),
    (0.1, 0.36),
    (0.1, 0.46),
];
/// In the bath, the rest of them under the rim.
const BATHES: Pose = [
    (-0.1, 0.38),
    (-0.1, 0.27),
    (-0.06, 0.12),
    (0.06, 0.23),
    (0.12, 0.1),
    (0.09, 0.21),
    (0.15, 0.1),
    (0.02, 0.27),
    (0.05, 0.24),
];
/// Sitting up in bed, holding a book.
const LIES: Pose = [
    (-0.18, 0.46),
    (-0.19, 0.35),
    (-0.17, 0.21),
    (-0.02, 0.26),
    (0.13, 0.19),
    (0.0, 0.25),
    (0.15, 0.18),
    (-0.06, 0.33),
    (-0.05, 0.31),
];
/// How much of a sway, and of a bob, each joint takes: feet stay where they are.
const SWAYS: [f64; 9] = [1.0, 0.8, 0.2, 0.0, 0.0, 0.0, 0.0, 0.6, 0.6];
const BOBS: [f64; 9] = [1.0, 1.0, 1.0, 0.5, 0.0, 0.5, 0.0, 1.0, 1.0];

/// How everybody moves at one moment.
#[derive(Debug, Clone, Copy)]
struct Beat {
    /// The look's own clock, in seconds.
    t: f64,
    /// How much music there is to move to, 0 to 1.
    lively: f64,
    /// How high in the bob between two beats they are: 0 on the beat, 1 half way.
    hop: f64,
    /// How far up the broom is: 1 on every fourth beat.
    broom: f64,
}

impl Beat {
    fn of(t: f64, pulse: AudioPulse) -> Self {
        // Two beats a second, four to the bar: held on a song, `t` counts the song's own.
        let bar = (t / 2.0).rem_euclid(1.0);
        Self {
            t,
            lively: smoothstep(0.0, 0.3, f64::from(pulse.bass)),
            hop: (PI * f64::from(pulse.beat_phase)).sin().powi(2),
            broom: smoothstep(0.55, 0.75, bar) * (1.0 - smoothstep(0.77, 0.97, bar)),
        }
    }
}

/// `pose` swayed `sway` across and bobbed `bob` up.
fn moved(pose: Pose, sway: f64, bob: f64) -> Pose {
    std::array::from_fn(|i| {
        let (x, y) = pose[i];
        (x + sway * SWAYS[i], y + bob * BOBS[i])
    })
}

/// The point `k` of the way from `a` to `b`.
fn part_way(a: (f64, f64), b: (f64, f64), k: f64) -> (f64, f64) {
    (a.0 + (b.0 - a.0) * k, a.1 + (b.1 - a.1) * k)
}

/// A person in silhouette; `bun` gives them one.
fn person(pen: &mut Pen<'_>, pose: &Pose, bun: bool) {
    let ink = Ink::shade(PERSON);
    let [head, neck, hip, knee, foot, other_knee, other_foot, hand, other_hand] = *pose;
    pen.limb(neck, hip, 0.05, ink);
    for (knee, foot) in [(knee, foot), (other_knee, other_foot)] {
        pen.limb(hip, knee, 0.026, ink);
        pen.limb(knee, foot, 0.02, ink);
    }
    for hand in [hand, other_hand] {
        pen.limb(neck, hand, 0.016, ink);
    }
    pen.limb(head, head, 0.045, ink);
    if bun {
        let bun = (head.0 - 0.035, head.1 + 0.04);
        pen.limb(bun, bun, 0.02, ink);
    }
}

/// The furniture of room `n` and who lives there, under a lamp `on` far on. `high` is the
/// ceiling, in the room's units.
fn furnish(pen: &mut Pen<'_>, n: usize, high: f64, on: f64, beat: Beat) {
    let wood = Ink::shade(WOOD);
    let enamel = Ink::solid([0.15 * on; 3]);
    let turn = TAU * hash(n as i64, 7, 19);
    let sway = 0.012 * (TAU * beat.t / 4.0 + turn).sin();
    let slow = (TAU * beat.t / 8.0 + turn).sin();
    let bob = 0.035 * beat.lively * beat.hop;
    let bun = hash(n as i64, 11, 23) < 0.5;
    match room(n) {
        Room::Parlour => {
            // The armchair, a side table and a picture.
            pen.block((-0.06, 0.085), (0.1, 0.085), wood);
            pen.block((-0.15, 0.2), (0.03, 0.2), wood);
            pen.block((0.24, 0.09), (0.05, 0.09), wood);
            pen.block((0.22, 0.6), (0.06, 0.05), wood);
            // Only the man downstairs minds the music, and he does not dance.
            let up = if n == 0 { beat.lively } else { 0.0 };
            let bob = if n == 0 { 0.0 } else { bob };
            let lift = 0.1 * beat.broom;
            let mut pose = moved(
                std::array::from_fn(|i| part_way(SITS[i], STANDS[i], up)),
                sway,
                bob,
            );
            for hand in &mut pose[7..] {
                hand.1 += up * lift;
            }
            person(pen, &pose, bun);
            let book = Ink::shade(PERSON).faded(1.0 - up);
            pen.limb((0.055, 0.3 + bob), (0.085, 0.39 + bob), 0.012, book);
            if up > 0.0 {
                let broom = Ink::shade(PERSON).faded(up);
                let top = high - 0.16 + 0.14 * beat.broom;
                pen.limb((0.1, 0.25 + lift), (0.1, top), 0.01, broom);
                pen.block((0.1, top), (0.045, 0.02), broom);
            }
        }
        Room::Kitchen => {
            // The stove with its pot, and a shelf with two jars.
            pen.block((0.2, 0.11), (0.1, 0.11), wood);
            pen.block((0.18, 0.25), (0.045, 0.03), wood);
            pen.block((-0.22, 0.62), (0.09, 0.012), wood);
            pen.block((-0.26, 0.66), (0.02, 0.028), wood);
            pen.block((-0.19, 0.655), (0.022, 0.022), wood);
            let mut pose = moved(COOKS, sway, bob);
            pose[7].0 += 0.03 * slow;
            person(pen, &pose, bun);
            let ladle = (pose[7].0 + 0.03, 0.27);
            pen.limb(pose[7], ladle, 0.009, Ink::shade(PERSON));
        }
        Room::Bath => {
            // A mirror and a towel, then the bath in front of whoever is in it.
            pen.block((0.18, 0.56), (0.045, 0.07), wood);
            pen.block((-0.27, 0.4), (0.035, 0.09), wood);
            let mut pose = moved(BATHES, sway, bob);
            pose[7].1 += 0.03 * slow;
            person(pen, &pose, bun);
            pen.block((0.02, 0.1), (0.21, 0.085), enamel);
        }
        Room::Bedroom => {
            // The bed, a picture, and the blanket over the sleeper's legs.
            pen.block((0.02, 0.1), (0.28, 0.06), wood);
            pen.block((-0.29, 0.2), (0.015, 0.2), wood);
            pen.block((0.15, 0.6), (0.07, 0.045), wood);
            let mut pose = moved(LIES, sway, bob);
            pose[8].1 += 0.015 * slow;
            person(pen, &pose, bun);
            let book = ((-0.055, 0.3 + bob), (-0.025, 0.39 + bob));
            pen.limb(book.0, book.1, 0.012, Ink::shade(PERSON));
            pen.block((0.07, 0.19), (0.22, 0.045), enamel);
        }
    }
}

/// The wash of light in room `n` from a lamp `on` far on, over whatever the slab left there.
fn wash(pen: &mut Pen<'_>, n: usize, at: Cell, bulb: (f64, f64), on: f64) {
    let c = pen.c;
    let paper = PAPERS[(hash(n as i64, 13, 29) * 4.0) as usize % PAPERS.len()];
    let half = (0.5 * at.wide, 0.5 * at.high);
    let middle = (at.x, at.floor - half.1);
    let bulb = pen.at(bulb);
    let bulb = (bulb.0 - middle.0, bulb.1 - middle.1);
    let reach = (half.0 + c.px, half.1 + c.px);
    c.around(across_and_down(&c, middle), reach, |i, dx, dy| {
        let k = cover((half.0 - dx.abs()).min(half.1 - dy.abs()), c.px);
        let far = (dx - bulb.0).hypot(dy - bulb.1) / at.scale;
        let light = on * (WALL + NEAR_LAMP / (1.0 + 6.0 * far * far));
        Ink::solid(paper.map(|p| p * light)).on(&mut pen.lit[i], k);
    });
}

/// The cat, `there` far there: in from the left, along the roof and off to the right, once a
/// round.
fn cat(pen: &mut Pen<'_>, t: f64, there: f64) {
    let fur = Ink::solid(MOONLIT).faded(there);
    let step = 0.012 * (TAU * t / 2.0).sin();
    let tail = 0.01 * (TAU * t / 4.0).sin();
    pen.limb((-0.04, 0.055), (0.035, 0.055), 0.02, fur);
    pen.limb((0.06, 0.08), (0.06, 0.08), 0.02, fur);
    for ear in [0.05, 0.068] {
        pen.limb((ear, 0.095), (ear, 0.106), 0.005, fur);
    }
    for (hip, foot) in [(-0.04, -0.04 + step), (0.03, 0.03 - step)] {
        pen.limb((hip, 0.045), (foot, 0.006), 0.008, fur);
    }
    pen.limb((-0.05, 0.06), (-0.08 + tail, 0.1), 0.006, fur);
}

/// Draws the house at `t` (seconds on the look's own clock, so its speed is how briskly they
/// live) for `hour`, or for the evening when nothing says.
pub(super) fn draw(
    t: f64,
    c: Canvas,
    color: [f32; 4],
    pulse: AudioPulse,
    hour: Option<ShowHour>,
) -> Frame {
    let seconds = hour.map_or(EVENING * 3600.0, |h| h.seconds);
    let beat = Beat::of(t, pulse);
    let mut lit = c.dots();
    let wide = c.w as usize;
    let roof = -0.5 * c.ay + ROOF;
    for (y, row) in lit.chunks_exact_mut(wide).enumerate() {
        let (u, v) = c.uv(0, y as u32);
        let slab = SLAB * cover(c.sq(u, v).1 - roof, c.px);
        row.fill([slab; 3]);
    }
    let (across, up) = grid(&c);
    for n in 0..across * up {
        let at = cell(&c, n);
        let on = lamp(n, seconds);
        let mut pen = Pen {
            c,
            lit: &mut lit,
            x: at.x,
            floor: at.floor,
            scale: at.scale,
            flip: at.flip,
        };
        let high = at.high / at.scale;
        let bulb = (-0.12, high - 0.13);
        wash(&mut pen, n, at, bulb, on);
        if on > 0.0 {
            pen.limb((bulb.0, high), bulb, 0.005, Ink::shade(WOOD));
            pen.limb(bulb, bulb, BULB_R, Ink::solid(BULB.map(|b| b * on)));
            furnish(&mut pen, n, high, on, beat);
        }
    }
    let out = between(seconds, CAT_HOURS.0, CAT_HOURS.1);
    if out > 0.0 {
        let mut pen = Pen {
            c,
            lit: &mut lit,
            // From beyond the left edge to beyond the right one, so it is never seen to jump.
            x: (c.ax + 0.24) * ((t / ROUND).rem_euclid(1.0) - 0.5),
            floor: roof,
            scale: 1.0,
            flip: 1.0,
        };
        cat(&mut pen, t, out);
    }
    let lit = Arc::new(lit);
    let drawn = {
        let lit = Arc::clone(&lit);
        c.paint(color, move |x, y| lit[y as usize * wide + x as usize])
    };
    scratch::give_dots(lit);
    drawn
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
#[path = "who_lives_in_the_wardrobe_tests.rs"]
mod tests;
