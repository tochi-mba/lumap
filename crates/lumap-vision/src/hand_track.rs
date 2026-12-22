//! Following hands from one picture to the next, so that a hand once found stays found, stays
//! the same hand, and is found further away.
//!
//! The next picture is cut out round where the hand's 21 points were in the last one, as
//! `MediaPipe` does. Palms are looked for only while fewer hands are followed than may be, and
//! then in one place of each picture: round where a hand was just missed or lost, or else in
//! the piece of the picture `hand_places` says. So a picture never costs more than one look
//! for palms, however far away the hand may be.
//!
//! Nothing here runs a model: it asks [`LookForHands`], which the `hands` module answers with
//! the shipped models and the tests with a made-up room.

use crate::gestures::HandPose;
use crate::hand_places::{Cells, Places};
use crate::{Gray, Rgba};
use lumap_core::geom::Vec2;
use std::sync::atomic::{AtomicU32, Ordering};

/// The most hands followed at once.
pub const MOST_HANDS: usize = 2;
/// How long a hand that is missed is carried on, in seconds.
pub const CARRY_ON: f64 = 0.35;
/// Without a picture for this long, in seconds, whoever was there may have gone.
const FORGET_AFTER: f64 = 1.0;
/// Two cut-outs sharing at least this much are on one hand.
const SAME_HAND: f32 = 0.5;
/// Points this far apart on average, in cut-outs, are two hands, however near they are.
const TWO_HANDS: f32 = 0.15;
/// The hand followed longest keeps a hand two of them claim, unless the other expected it
/// nearer by this many cut-outs.
const NEARER: f32 = 0.05;
/// A hand coming back within this many cut-outs of where it was missed is the same one.
const NEAR_BY: f32 = 1.5;
/// The furthest a cut-out is moved on from where the hand was, in cut-outs.
const FURTHEST: f32 = 0.4;
/// How much of a hand's newest speed is believed, against what it was.
const NEW_SPEED: f32 = 0.5;
/// A cut-out narrower than this, in pixels, holds no hand that can be read.
const SMALLEST: f32 = 16.0;
/// How large the square is in which a missed hand is looked for, in cut-outs.
const LOST_WIDE: f32 = 2.5;
/// A palm's cut-out: moved towards the fingers by this many palms, and this many palms wide.
const PALM_TOWARDS_FINGERS: f32 = 0.4;
const PALMS_WIDE: f32 = 3.0;
/// The same from a hand's own points, in lengths of the box round them.
const POINTS_TOWARDS_FINGERS: f32 = 0.1;
const POINTS_WIDE: f32 = 2.0;
/// The points a followed hand is cut out round: all but the two outer joints of each finger
/// and the thumb's tip, so that a finger that folds does not make the cut-out jump.
const STEADY: [usize; 12] = [0, 1, 2, 3, 5, 6, 9, 10, 13, 14, 17, 18];
/// The points of a hand that a palm has, in a palm's order.
const PALM_POINTS: [usize; 7] = [0, 5, 9, 13, 17, 1, 2];
/// How long the place a hand was lost at is looked at every other time, in seconds...
const LOOK_BACK: f64 = 2.0;
/// While one hand is followed another is looked for no more often than this, in seconds: the
/// one that is there comes first, and looking costs more than three times what following does.
const SECOND_EVERY: f64 = 0.2;
/// Where nothing has moved for this long, in seconds...
const QUIET_AFTER: f64 = 3.0;
/// ...a hand is looked for no more often than this.
const QUIET_EVERY: f64 = 0.2;
/// How long a palm that was seen but could not be read is told of, in seconds.
const GLIMPSE: f64 = 1.0;

/// The number of the next new hand. One for the whole program, so that no two cameras and no
/// restarted worker ever give a number twice.
static NEXT_HAND: AtomicU32 = AtomicU32::new(1);

/// A palm as the palm finder gives it, in picture pixels.
#[derive(Debug, Clone, Copy)]
pub struct Palm {
    /// The middle of its box.
    pub centre: [f32; 2],
    /// How wide and tall its box is.
    pub size: [f32; 2],
    /// The wrist, the knuckles of the index, middle, ring and little fingers, and two points of
    /// the thumb.
    pub points: [[f32; 2]; 7],
    /// How sure the finder is, 0 to 1.
    pub score: f32,
}

impl Palm {
    /// The palm of a hand whose points are known.
    #[must_use]
    pub fn of(hand: &HandPose) -> Self {
        let points = PALM_POINTS.map(|i| flat(hand.landmarks[i]));
        let span = |k: usize| {
            let low = points.iter().map(|p| p[k]).fold(f32::INFINITY, f32::min);
            let high = points
                .iter()
                .map(|p| p[k])
                .fold(f32::NEG_INFINITY, f32::max);
            (f32::midpoint(low, high), high - low)
        };
        let ((x, wide), (y, tall)) = (span(0), span(1));
        Self {
            centre: [x, y],
            size: [wide, tall],
            points,
            score: hand.score as f32,
        }
    }

    /// How much of two palms' boxes is shared, 0 to 1.
    #[must_use]
    pub fn shared(&self, other: &Self) -> f32 {
        shared((self.centre, self.size), (other.centre, other.size))
    }
}

/// A square of the picture, turned any way: what a model is shown.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Cut {
    /// Its middle, in picture pixels.
    pub centre: [f32; 2],
    /// Which way the square's right goes in the picture, of length one.
    pub across: [f32; 2],
    /// Which way the square's down goes in the picture, of length one.
    pub down: [f32; 2],
    /// How long its sides are, in picture pixels.
    pub side: f32,
}

impl Cut {
    /// An upright square.
    #[must_use]
    pub fn square(centre: [f32; 2], side: f32) -> Self {
        Self {
            centre,
            across: [1.0, 0.0],
            down: [0.0, 1.0],
            side,
        }
    }

    /// The whole of a picture of `size`, with what it lacks of a square left empty beside it.
    #[must_use]
    pub fn whole(size: (u32, u32)) -> Self {
        Self::square(
            [size.0 as f32 / 2.0, size.1 as f32 / 2.0],
            size.0.max(size.1) as f32,
        )
    }

    /// The hand `palm` belongs to: upright (the middle finger's knuckle above the wrist), moved
    /// towards the fingers and three palms wide. `None` when the palm has no length.
    #[must_use]
    pub fn hand(palm: &Palm) -> Option<Self> {
        let [wrist, _, middle, ..] = palm.points;
        Self::round(
            &palm.points,
            [wrist[0] - middle[0], wrist[1] - middle[1]],
            (PALM_TOWARDS_FINGERS, PALMS_WIDE),
        )
    }

    /// The hand with these 21 points, for the next picture: upright (the knuckles above the
    /// wrist), moved a little towards the fingers and twice as wide as the hand. `None` when
    /// the points are no hand's.
    #[must_use]
    pub fn points(landmarks: &[Vec2; 21]) -> Option<Self> {
        if !landmarks.iter().all(|p| p.is_finite()) {
            return None;
        }
        let at = |i: usize| flat(landmarks[i]);
        let (wrist, index, middle, ring) = (at(0), at(5), at(9), at(13));
        let knuckles = |k: usize| f32::midpoint(f32::midpoint(index[k], ring[k]), middle[k]);
        Self::round(
            &STEADY.map(at),
            [wrist[0] - knuckles(0), wrist[1] - knuckles(1)],
            (POINTS_TOWARDS_FINGERS, POINTS_WIDE),
        )
    }

    /// A square round `points` with `down` turned to point down, moved up by the first of
    /// `shape` and as wide as the second, both in lengths of the box round the points.
    fn round(points: &[[f32; 2]], down: [f32; 2], shape: (f32, f32)) -> Option<Self> {
        let length = down[0].hypot(down[1]);
        if !length.is_finite() || length < 1.0 {
            return None;
        }
        let down = down.map(|v| v / length);
        let across = [down[1], -down[0]];
        let along = |axis: [f32; 2]| {
            let seen = points.iter().map(|p| p[0] * axis[0] + p[1] * axis[1]);
            let low = seen.clone().fold(f32::INFINITY, f32::min);
            let high = seen.fold(f32::NEG_INFINITY, f32::max);
            (f32::midpoint(low, high), high - low)
        };
        let ((x, wide), (y, tall)) = (along(across), along(down));
        let y = y - shape.0 * tall;
        Some(Self {
            centre: [across[0] * x + down[0] * y, across[1] * x + down[1] * y],
            across,
            down,
            side: shape.1 * wide.max(tall),
        })
    }

    /// Where in the picture the place `(u, v)` of the square is, both 0 to 1.
    #[must_use]
    pub fn at(&self, u: f32, v: f32) -> [f32; 2] {
        let (x, y) = ((u - 0.5) * self.side, (v - 0.5) * self.side);
        [
            self.centre[0] + self.across[0] * x + self.down[0] * y,
            self.centre[1] + self.across[1] * x + self.down[1] * y,
        ]
    }

    /// Whether the place `p` of the picture is in the square.
    #[must_use]
    pub fn holds(&self, p: [f32; 2]) -> bool {
        let off = [p[0] - self.centre[0], p[1] - self.centre[1]];
        [self.across, self.down]
            .iter()
            .all(|axis| (off[0] * axis[0] + off[1] * axis[1]).abs() <= self.side / 2.0)
    }

    /// How much two squares share, 0 to 1, as if neither were turned.
    #[must_use]
    pub fn shared(&self, other: &Self) -> f32 {
        shared(
            (self.centre, [self.side; 2]),
            (other.centre, [other.side; 2]),
        )
    }

    /// How far the middles of two squares are from each other, in pixels.
    fn apart(&self, other: &Self) -> f32 {
        (self.centre[0] - other.centre[0]).hypot(self.centre[1] - other.centre[1])
    }
}

/// How much two upright boxes share, 0 to 1: each its middle, and how wide and tall it is.
fn shared(a: ([f32; 2], [f32; 2]), b: ([f32; 2], [f32; 2])) -> f32 {
    let along = |k: usize| {
        let low = (a.0[k] - a.1[k] / 2.0).max(b.0[k] - b.1[k] / 2.0);
        let high = (a.0[k] + a.1[k] / 2.0).min(b.0[k] + b.1[k] / 2.0);
        (high - low).max(0.0)
    };
    let both = along(0) * along(1);
    both / (a.1[0] * a.1[1] + b.1[0] * b.1[1] - both).max(1e-6)
}

fn flat(p: Vec2) -> [f32; 2] {
    [p.x as f32, p.y as f32]
}

/// What following hands asks of the models about the newest picture.
pub trait LookForHands {
    /// The palms in `cut`.
    fn palms(&mut self, cut: &Cut) -> Vec<Palm>;
    /// The hand `cut` is round, or `None` when there is none.
    fn points(&mut self, cut: &Cut) -> Option<HandPose>;
}

/// A hand read in the newest picture, and the cut-out its points ask for next.
#[derive(Debug, Clone, Copy)]
struct Found {
    pose: HandPose,
    cut: Cut,
}

impl Found {
    fn read(look: &mut impl LookForHands, cut: &Cut) -> Option<Self> {
        let pose = look.points(cut)?;
        let next = Cut::points(&pose.landmarks)?;
        (next.side >= SMALLEST && cut.holds(next.centre)).then_some(Self { pose, cut: next })
    }

    /// Whether the points say that this and `other`, however near, are two hands.
    fn is_not(&self, other: &Self) -> bool {
        let (mine, theirs) = (&self.pose.landmarks, &other.pose.landmarks);
        let off: f64 = mine.iter().zip(theirs).map(|(a, b)| a.distance(*b)).sum();
        (off / mine.len() as f64) as f32 > TWO_HANDS * self.cut.side
    }
}

/// One hand that is followed.
#[derive(Debug, Clone, Copy)]
struct Followed {
    number: u32,
    /// Where it was last seen...
    pose: HandPose,
    cut: Cut,
    /// ...when, in seconds...
    seen_at: f64,
    /// ...and how fast it was moving, in pixels a second.
    speed: [f32; 2],
    /// Not seen in the newest picture, or behind another hand there.
    missed: bool,
}

impl Followed {
    fn new(found: &Found, t: f64) -> Self {
        Self {
            number: NEXT_HAND.fetch_add(1, Ordering::Relaxed),
            pose: found.pose,
            cut: found.cut,
            seen_at: t,
            speed: [0.0; 2],
            missed: false,
        }
    }

    /// Where it should be at `t`.
    fn guess(&self, t: f64, size: (u32, u32)) -> Cut {
        let since = (t - self.seen_at).max(0.0) as f32;
        let by = self.speed.map(|v| v * since);
        let (far, most) = (by[0].hypot(by[1]), FURTHEST * self.cut.side);
        let share = if far > most { most / far } else { 1.0 };
        // A hand on its way out of the picture comes back at the edge.
        let at =
            |k: usize, end: u32| (self.cut.centre[k] + by[k] * share).clamp(0.0, end.max(1) as f32);
        Cut {
            centre: [at(0, size.0), at(1, size.1)],
            ..self.cut
        }
    }

    fn take(&mut self, found: &Found, t: f64) {
        let since = (t - self.seen_at) as f32;
        if since > 1e-3 {
            for k in 0..2 {
                let speed = (found.cut.centre[k] - self.cut.centre[k]) / since;
                self.speed[k] += NEW_SPEED * (speed - self.speed[k]);
            }
        }
        self.pose = found.pose;
        self.cut = found.cut;
        self.seen_at = t;
        self.missed = false;
    }

    /// Whether the cut-out `cut`, made from a palm, is round this hand's own palm.
    fn has_palm(&self, cut: &Cut) -> bool {
        Cut::hand(&Palm::of(&self.pose)).is_some_and(|own| own.shared(cut) >= SAME_HAND)
    }

    fn told(&self) -> HandPose {
        HandPose {
            track: self.number,
            carried: self.missed,
            ..self.pose
        }
    }
}

/// Where a hand was lost, and when.
#[derive(Debug, Clone, Copy)]
struct Lost {
    cut: Cut,
    at: f64,
    /// The last look went there, so the next one goes elsewhere.
    looked: bool,
}

/// Follows up to [`MOST_HANDS`] hands. One for each camera.
#[derive(Debug, Default)]
pub struct Follower {
    /// The one followed longest first.
    hands: Vec<Followed>,
    size: (u32, u32),
    last_t: Option<f64>,
    /// Which of two missed hands is looked for.
    turn: usize,
    places: Places,
    cells: Cells,
    lost: Vec<Lost>,
    /// When a palm was last looked for, and when something last moved.
    looked: Option<f64>,
    stirred: f64,
    /// How long the last palm was that could not be read, in pixels, and when.
    glimpse: Option<(f32, f64)>,
}

impl Follower {
    /// Follows nobody yet.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Lets everybody go: another camera, or the camera sees the room from somewhere else.
    /// The next hand gets a number no hand has had.
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    /// Whether as many hands were seen in the newest picture as may be, so that none is looked
    /// for in the next.
    #[must_use]
    pub fn full(&self) -> bool {
        self.hands.iter().filter(|h| !h.missed).count() >= MOST_HANDS
    }

    /// Tells where the picture that is looked at next has changed: hands are looked for there
    /// first. Not needed while [`Follower::full`].
    pub fn notice(&mut self, picture: &Rgba) {
        self.cells.notice(picture);
    }

    /// Tells where in that picture people are known to be: anything but black in `mask`, their
    /// shadows for one. Hands are looked for near them too. Call it after [`Follower::notice`].
    pub fn see_people(&mut self, mask: &Gray) {
        self.cells.see_people(mask);
    }

    /// How long the palm is, in pixels, of a hand that was found a moment ago and could not be
    /// read, while no hand is followed: one too far away, most of the time.
    #[must_use]
    pub fn glimpse(&self) -> Option<f32> {
        let (long, at) = self.glimpse.filter(|_| self.hands.is_empty())?;
        let since = self.last_t? - at;
        (since <= GLIMPSE).then_some(long)
    }

    /// The hands in the picture of `size` that `look` looks at, taken at `t` seconds. The first
    /// is the main hand: the one followed longest. A hand that is missed stays in the list for
    /// [`CARRY_ON`] seconds, `carried`, with the points it was last seen with.
    pub fn follow(
        &mut self,
        look: &mut impl LookForHands,
        size: (u32, u32),
        t: f64,
    ) -> Vec<HandPose> {
        let late = |last: f64| t < last || t - last > FORGET_AFTER;
        if self.size != size || self.last_t.is_some_and(late) {
            // What was noticed is of this very picture.
            let cells = std::mem::take(&mut self.cells);
            *self = Self {
                size,
                cells,
                places: Places::new(size),
                stirred: t,
                ..Self::default()
            };
        }
        self.last_t = Some(t);
        if self.cells.stirs() {
            self.stirred = t;
        }
        self.turn = self.turn.wrapping_add(1);
        // A picture that is spent on the hands it has is not spent on looking for more too.
        let looking = !self.full();
        self.let_go(t);
        self.step(look, t);
        self.let_go(t);
        if looking && !self.full() {
            self.search(look, t);
        }
        self.hands.iter().map(Followed::told).collect()
    }

    fn let_go(&mut self, t: f64) {
        let lost = &mut self.lost;
        self.hands.retain(|h| {
            let stays = !h.missed || t - h.seen_at <= CARRY_ON;
            if !stays {
                lost.push(Lost {
                    cut: h.cut,
                    at: t,
                    looked: false,
                });
            }
            stays
        });
        lost.retain(|l| t - l.at <= LOOK_BACK);
    }

    /// Reads each followed hand where it should be now.
    fn step(&mut self, look: &mut impl LookForHands, t: f64) {
        let size = self.size;
        let guesses: Vec<Cut> = self.hands.iter().map(|h| h.guess(t, size)).collect();
        let mut found: Vec<Option<Found>> =
            guesses.iter().map(|cut| Found::read(look, cut)).collect();
        let mut behind = vec![false; found.len()];
        let pairs = (1..found.len()).flat_map(|b| (0..b).map(move |a| (a, b)));
        for (a, b) in pairs {
            let (Some(one), Some(two)) = (found[a], found[b]) else {
                continue;
            };
            if one.cut.shared(&two.cut) < SAME_HAND {
                continue;
            }
            if one.is_not(&two) {
                // One hand passes in front of the other. Both are read, so the newer one
                // keeps its place and its number, and says nothing until they part.
                behind[b] = true;
                continue;
            }
            // Two cut-outs on one hand. It is whose it was expected to be.
            let (off_a, off_b) = (one.cut.apart(&guesses[a]), two.cut.apart(&guesses[b]));
            let loser = if off_b + NEARER * two.cut.side < off_a {
                a
            } else {
                b
            };
            found[loser] = None;
        }
        for ((hand, found), behind) in self.hands.iter_mut().zip(found).zip(behind) {
            match found {
                Some(found) => {
                    hand.take(&found, t);
                    hand.missed = behind;
                }
                None => hand.missed = true,
            }
        }
    }

    /// Looks for palms no followed hand has, in one place.
    fn search(&mut self, look: &mut impl LookForHands, t: f64) {
        let Some(place) = self.place(t) else {
            return;
        };
        self.looked = Some(t);
        let mut palms = look.palms(&place);
        palms.sort_by(|a, b| b.score.total_cmp(&a.score));
        let mut tries = MOST_HANDS;
        for palm in palms {
            if self.full() || tries == 0 {
                return;
            }
            let Some(cut) = Cut::hand(&palm) else {
                continue;
            };
            if self.hands.iter().any(|h| !h.missed && h.has_palm(&cut)) {
                continue;
            }
            tries -= 1;
            if let Some(found) = Found::read(look, &cut) {
                self.welcome(&found, t);
            } else {
                let [wrist, _, middle, ..] = palm.points;
                let long = (wrist[0] - middle[0]).hypot(wrist[1] - middle[1]);
                self.glimpse = Some((long, t));
            }
        }
    }

    /// Takes a hand the search found: one that was missed near by, or a new one. One that is
    /// followed already is not taken twice.
    fn welcome(&mut self, found: &Found, t: f64) {
        let mut followed = self.hands.iter().filter(|h| !h.missed);
        if followed.any(|h| h.cut.shared(&found.cut) >= SAME_HAND) {
            return;
        }
        let size = self.size;
        let off = |h: &Followed| {
            let guessed = found.cut.apart(&h.guess(t, size));
            guessed.min(found.cut.apart(&h.cut)) / found.cut.side.max(h.cut.side)
        };
        let back = self
            .hands
            .iter_mut()
            .filter(|h| h.missed)
            .map(|h| (off(h), h))
            .filter(|(off, _)| *off <= NEAR_BY)
            .min_by(|a, b| a.0.total_cmp(&b.0));
        if let Some((_, hand)) = back {
            hand.take(found, t);
        } else if self.hands.len() < MOST_HANDS {
            self.hands.push(Followed::new(found, t));
            self.lost
                .retain(|l| l.cut.apart(&found.cut) > NEAR_BY * l.cut.side);
        }
    }

    /// Where to look for palms in this picture, if anywhere: round a hand that was just missed,
    /// where one was lost, or in the next piece of the picture.
    fn place(&mut self, t: f64) -> Option<Cut> {
        let missed: Vec<Cut> = self
            .hands
            .iter()
            .filter(|h| h.missed)
            .map(|h| h.cut)
            .collect();
        let round = |cut: Cut| Cut::square(cut.centre, LOST_WIDE * cut.side);
        if !missed.is_empty() {
            self.turn = self.turn.wrapping_add(1);
            return Some(round(missed[self.turn % missed.len()]));
        }
        let every = if !self.hands.is_empty() {
            SECOND_EVERY
        } else if self.lost.is_empty() && t - self.stirred > QUIET_AFTER {
            QUIET_EVERY
        } else {
            0.0
        };
        // Pictures are never exactly as far apart as they should be.
        if self.looked.is_some_and(|last| t - last < every - 1e-3) {
            return None;
        }
        if let Some(lost) = self.lost.iter_mut().find(|l| !l.looked) {
            lost.looked = true;
            return Some(round(lost.cut));
        }
        for lost in &mut self.lost {
            lost.looked = false;
        }
        let known: Vec<Cut> = self.hands.iter().map(|h| h.cut).collect();
        self.places.next(&self.cells, &known)
    }
}

#[cfg(test)]
#[path = "hand_track_tests.rs"]
mod tests;
