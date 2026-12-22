//! Following hands from one picture to the next, so that a hand once found stays found, stays
//! the same hand, and is found further away.
//!
//! The next picture is cut out round where the hand's 21 points were in the last one, as
//! `MediaPipe` does. Palms are looked for only while fewer hands are followed than may be, and
//! then in pieces of the full-size picture as well as in the whole of it: a hand across the
//! room is a few pixels of the whole picture once that is shrunk to what the palm finder takes.
//!
//! Nothing here runs a model: it asks [`LookForHands`], which the `hands` module answers with
//! the shipped models and the tests with a made-up room.

use crate::gestures::HandPose;
use crate::Rgba;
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
/// A piece of the picture is its longer side divided by this...
const PIECES_ACROSS: f32 = 3.0;
/// ...but no less than the palm finder's own picture: smaller pieces show it nothing more.
const SMALLEST_PIECE: f32 = 192.0;
/// From one piece to the next, in pieces: a hand on the edge of one is whole in the other.
const PIECE_STEP: f32 = 0.7;
/// Cells along the longer side of the picture that movement is measured in.
const CELLS: u32 = 32;
/// A cell whose brightness changes by less than this many levels has not moved.
const STILL: f32 = 3.0;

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

/// A piece of the picture palms are looked for in, and for how many pictures it has waited.
#[derive(Debug, Clone, Copy)]
struct Piece {
    cut: Cut,
    waited: u16,
}

/// Follows up to [`MOST_HANDS`] hands. One for each camera.
#[derive(Debug, Default)]
pub struct Follower {
    /// The one followed longest first.
    hands: Vec<Followed>,
    size: (u32, u32),
    last_t: Option<f64>,
    turn: usize,
    pieces: Vec<Piece>,
    stir: Stir,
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
        self.stir.notice(picture);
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
            self.reset();
            self.size = size;
            self.pieces = pieces(size);
        }
        self.last_t = Some(t);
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
        self.hands
            .retain(|h| !h.missed || t - h.seen_at <= CARRY_ON);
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

    /// Looks for palms no followed hand has, in a few places.
    fn search(&mut self, look: &mut impl LookForHands, t: f64) {
        let mut tries = MOST_HANDS;
        for place in self.places() {
            let mut palms = look.palms(&place);
            palms.sort_by(|a, b| b.score.total_cmp(&a.score));
            let mut any = false;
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
                    any |= self.welcome(&found, t);
                }
            }
            if any {
                // Enough for one picture.
                return;
            }
        }
    }

    /// Takes a hand the search found: one that was missed near by, or a new one. False when it
    /// is one that is followed already, or there is no room for it.
    fn welcome(&mut self, found: &Found, t: f64) -> bool {
        let mut followed = self.hands.iter().filter(|h| !h.missed);
        if followed.any(|h| h.cut.shared(&found.cut) >= SAME_HAND) {
            return false;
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
            return true;
        }
        let room = self.hands.len() < MOST_HANDS;
        if room {
            self.hands.push(Followed::new(found, t));
        }
        room
    }

    /// Where to look for palms in this picture. With nobody to follow: the whole picture and
    /// two pieces of it. While a hand is followed: one place, so that following it stays quick.
    fn places(&mut self) -> Vec<Cut> {
        for piece in &mut self.pieces {
            piece.waited = piece.waited.saturating_add(1);
        }
        let missed: Vec<Cut> = self
            .hands
            .iter()
            .filter(|h| h.missed)
            .map(|h| h.cut)
            .collect();
        if !missed.is_empty() {
            let lost = missed[self.turn % missed.len()];
            return vec![Cut::square(lost.centre, LOST_WIDE * lost.side)];
        }
        let whole = Cut::whole(self.size);
        if self.hands.is_empty() {
            let mut places = vec![whole];
            places.extend(self.piece(true));
            places.extend(self.piece(false));
            return places;
        }
        let place = match self.turn % 3 {
            0 => None,
            1 => self.piece(true),
            _ => self.piece(false),
        };
        vec![place.unwrap_or(whole)]
    }

    /// The piece that has waited longest, or, when `stirred`, one where something moved that
    /// is not a hand followed already.
    fn piece(&mut self, stirred: bool) -> Option<Cut> {
        let known: Vec<Cut> = self.hands.iter().map(|h| h.cut).collect();
        let stir = &self.stir;
        let due = |piece: &Piece| {
            let moved = if stirred {
                stir.within(&piece.cut, &known)
            } else {
                0.0
            };
            f32::from(piece.waited) * (1.0 + moved)
        };
        let next = self
            .pieces
            .iter_mut()
            .map(|piece| (due(piece), piece))
            .max_by(|a, b| a.0.total_cmp(&b.0));
        next.map(|(_, piece)| {
            piece.waited = 0;
            piece.cut
        })
    }
}

/// The pieces a picture of `size` is looked through in, overlapping. None for a picture so
/// small that they would show no more than the whole does.
fn pieces(size: (u32, u32)) -> Vec<Piece> {
    let (w, h) = (size.0 as f32, size.1 as f32);
    let side = (w.max(h) / PIECES_ACROSS).max(SMALLEST_PIECE);
    if side >= w.max(h) {
        return Vec::new();
    }
    let middles = |long: f32| -> Vec<f32> {
        let spare = long - side;
        if spare <= 0.0 {
            return vec![long / 2.0];
        }
        let steps = (spare / (PIECE_STEP * side)).ceil().max(1.0);
        (0..=steps as u16)
            .map(|i| side / 2.0 + spare * f32::from(i) / steps)
            .collect()
    };
    let across = middles(w);
    middles(h)
        .iter()
        .flat_map(|y| across.iter().map(move |x| [*x, *y]))
        .map(|centre| Piece {
            cut: Cut::square(centre, side),
            waited: 0,
        })
        .collect()
}

/// Where the picture changed since the one before, in coarse cells.
#[derive(Debug, Default)]
struct Stir {
    /// Pixels along a cell's side, and cells in a row.
    cell: u32,
    row: usize,
    before: Vec<f32>,
    change: Vec<f32>,
}

impl Stir {
    fn notice(&mut self, picture: &Rgba) {
        let (w, h) = (picture.width, picture.height);
        let cell = w.max(h).div_ceil(CELLS).max(1);
        let row = w.div_ceil(cell) as usize;
        let mut now = vec![0.0f32; row * h.div_ceil(cell) as usize];
        let mut count = vec![0.0f32; now.len()];
        // Eight places along a cell are plenty for its mean.
        let step = (cell / 8).max(1) as usize;
        for y in (0..h).step_by(step) {
            for x in (0..w).step_by(step) {
                let [r, g, b, _] = picture.get(x, y);
                let i = (y / cell) as usize * row + (x / cell) as usize;
                now[i] += (f32::from(r) + f32::from(g) + f32::from(b)) / 3.0;
                count[i] += 1.0;
            }
        }
        for (sum, n) in now.iter_mut().zip(&count) {
            *sum /= n.max(1.0);
        }
        self.change.clear();
        if self.row == row && self.cell == cell && self.before.len() == now.len() {
            let by: Vec<f32> = now.iter().zip(&self.before).map(|(a, b)| a - b).collect();
            // What the whole picture does together is the camera's exposure.
            let all = by.iter().sum::<f32>() / by.len().max(1) as f32;
            self.change
                .extend(by.iter().map(|v| ((v - all).abs() - STILL).max(0.0)));
        }
        self.cell = cell;
        self.row = row;
        self.before = now;
    }

    /// How much changed in `cut`, leaving out what is in any of `known`.
    fn within(&self, cut: &Cut, known: &[Cut]) -> f32 {
        let middle = |i: usize| {
            let (x, y) = (i % self.row, i / self.row);
            [x, y].map(|v| (v as f32 + 0.5) * self.cell as f32)
        };
        self.change
            .iter()
            .enumerate()
            .filter(|(_, change)| **change > 0.0)
            .filter(|(i, _)| {
                let at = middle(*i);
                cut.holds(at) && !known.iter().any(|k| k.holds(at))
            })
            .map(|(_, change)| *change)
            .sum()
    }
}

#[cfg(test)]
#[path = "hand_track_tests.rs"]
mod tests;
