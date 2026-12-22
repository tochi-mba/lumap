//! Does this camera see this projector? The projector shows a patchwork of large squares, half
//! of them light, that swap with their opposite in a slow rhythm of its own. A spot of the
//! camera's picture counts only when its brightness follows that rhythm, and the spots together
//! only when they lie as the squares do. A lamp follows no rhythm, a television its own, and
//! light thrown back by the room hardly changes, because half the squares are always lit.
//!
//! The answer is one of *all of it*, *part of it*, *no* and *cannot tell*, with the delay of the
//! camera, which squares it sees and which way up its picture is. Doubt always reads *cannot
//! tell*: to say that a good camera sees nothing sends somebody to turn it away from the wall.

mod aim;
mod follow;
mod place;
mod render;
mod still;
mod words;

use crate::framing::Side;
use crate::image::Gray;
use follow::Series;
use lumap_core::geom::Vec2;
use place::Found;
use serde::{Deserialize, Serialize};
use std::collections::VecDeque;

pub use aim::{
    AimArrow, AimGuide, AimJudge, AimKind, BRIGHT_LEVEL, FIRST_WINDOW, GENTLE_LEVEL, RING_RGBA,
    SETTLE_WINDOW, SIGNAL_RGBA,
};
pub use render::render_aim;
pub use still::Still;

/// Squares across.
pub const COLS: usize = 6;
/// Squares down.
pub const ROWS: usize = 4;
/// Squares in all.
pub const SQUARES: usize = COLS * ROWS;
/// Seconds the wall holds one state at least.
pub const STEP: f64 = 0.4;
/// Seconds one round of the rhythm takes.
pub const ROUND: f64 = STEP * RHYTHM.len() as f64;
/// The longest delay of a camera that can be found, in seconds.
pub const MAX_DELAY: f64 = ROUND / 2.0;
/// Seconds a swap fades over.
const FADE: f64 = 0.1;
/// The rhythm: `1` is the patchwork, `-1` its opposite. As much of one as of the other, and
/// unlike itself at every delay. Eight swaps in a round.
const RHYTHM: [f64; 16] = [
    1.0, 1.0, 1.0, -1.0, 1.0, 1.0, -1.0, 1.0, 1.0, -1.0, -1.0, -1.0, 1.0, -1.0, -1.0, -1.0,
];

/// Columns and rows of averages a camera's picture is judged by.
const ACROSS: usize = 32;
const DOWN: usize = 18;
const SPOTS: usize = ACROSS * DOWN;
/// Seconds between two pictures that are kept: more say nothing new.
const EVERY: f64 = 0.045;
/// The weakest light that would have been found must be under this, or nothing was proved.
const FLOOR: f64 = 2.0;

/// The squares that are light first, for up to three projectors whose light can meet. No patch
/// of 3 by 3 squares comes twice in them, however it is turned or mirrored, so any such patch
/// says where it is and which way up.
const LIGHT: [[&str; ROWS]; 3] = [
    ["##...#", ".#.##.", "..####", "#.#..."],
    ["###.#.", "#...#.", "##..##", "...##."],
    ["..##.#", "#..#.#", "#.#.##", "#.#..."],
];

/// How far the wall is from the patchwork's opposite (`-1`) to the patchwork itself (`1`),
/// `at` seconds after it began.
pub fn state(at: f64) -> f64 {
    let at = at.rem_euclid(ROUND);
    let step = ((at / STEP) as usize).min(RHYTHM.len() - 1);
    let now = RHYTHM[step];
    let before = RHYTHM[(step + RHYTHM.len() - 1) % RHYTHM.len()];
    let faded = ((at - step as f64 * STEP) / FADE).clamp(0.0, 1.0);
    before + (now - before) * faded
}

/// One projector's arrangement of light and dark squares.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Patchwork([bool; SQUARES]);

impl Patchwork {
    /// The arrangement of the projector at position `index` in the show.
    pub fn for_output(index: usize) -> Self {
        let rows = LIGHT[index % LIGHT.len()];
        let mut squares = [false; SQUARES];
        for (square, c) in squares.iter_mut().zip(rows.iter().flat_map(|r| r.chars())) {
            *square = c == '#';
        }
        Self(squares)
    }

    /// `1` for a square that is light while the rhythm is `1`, `-1` for the others.
    fn sign(&self, square: usize) -> f64 {
        if self.0[square] {
            1.0
        } else {
            -1.0
        }
    }

    /// The picture for a projector of `width` by `height` pixels while the rhythm is at
    /// `state`, its light squares at `level` of 255 and its dark ones black. Greys only.
    pub fn render(&self, state: f64, level: u8, width: u32, height: u32) -> Gray {
        let shade = |square: usize| {
            let lit = f64::midpoint(1.0, state * self.sign(square));
            (lit * f64::from(level)).round().clamp(0.0, 255.0) as u8
        };
        let shades: Vec<u8> = (0..SQUARES).map(shade).collect();
        Gray::from_fn(width, height, |x, y| {
            let col = x as usize * COLS / width.max(1) as usize;
            let row = y as usize * ROWS / height.max(1) as usize;
            shades[row * COLS + col]
        })
    }
}

/// What became of one square in the camera's picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Square {
    /// The camera sees it.
    Seen,
    /// It lies beyond the edge of the picture.
    OutOfView,
    /// It lies in the picture and sends no light back: something is in the way, or it falls on
    /// something very dark.
    Dark,
}

/// Why a camera's pictures do not say whether it sees the projector.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Doubt {
    /// Too few pictures came, or too unevenly.
    FewPictures,
    /// It sends the same picture again and again.
    Stuck,
    /// Too much of the picture is burnt out.
    TooBright,
    /// The picture changes too much by itself to tell so little light apart.
    Restless,
    /// Something follows the projector's light, but does not lie as the squares do.
    Unclear,
}

/// Whether a camera sees a projector.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    /// Every square, with all of the projection inside the picture.
    All,
    /// Some squares are out of view or hidden.
    Part,
    /// Good pictures, and the patchwork is not in them.
    No,
    /// The pictures do not say.
    Unsure(Doubt),
}

/// Which way up the projection is in the camera's picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct Turn {
    /// Quarter turns clockwise.
    pub quarters: u8,
    /// Mirrored: the camera looks into a mirror or a window, or its picture is flipped.
    pub mirrored: bool,
}

/// What the check found.
#[derive(Debug, Clone, PartialEq)]
pub struct Sighting {
    /// The answer.
    pub answer: Answer,
    /// How far behind the camera is, in seconds, once it is known.
    pub delay: Option<f64>,
    /// Every square, row by row from the projector's top left; none when they could not be
    /// laid over the picture.
    pub squares: Option<[Square; SQUARES]>,
    /// The edges of the picture the projection runs off.
    pub off: Vec<Side>,
    /// Which way up it is, when only one way fits.
    pub turn: Option<Turn>,
    /// The projection's corners in the picture (`0..=1` both ways), from its own top left
    /// clockwise.
    pub corners: Option<[Vec2; 4]>,
    /// The weakest light, in levels of 255, that would have been found.
    pub floor: f64,
}

impl Sighting {
    /// An answer with no place to it.
    fn only(answer: Answer, floor: f64) -> Self {
        Self {
            answer,
            delay: None,
            squares: None,
            off: Vec::new(),
            turn: None,
            corners: None,
            floor,
        }
    }

    /// True when the camera sees the projector, in full or in part.
    pub fn sees(&self) -> bool {
        matches!(self.answer, Answer::All | Answer::Part)
    }
}

/// One picture of the camera, as averages.
#[derive(Debug, Clone)]
pub(super) struct Look {
    at: f64,
    spots: Vec<f32>,
}

/// Judges a camera's pictures of one patchwork as they arrive.
#[derive(Debug, Clone)]
pub struct Judge {
    pub(super) patchwork: Patchwork,
    pub(super) looks: VecDeque<Look>,
    /// The picture's width over its height.
    pub(super) aspect: f64,
}

impl Judge {
    /// Starts judging pictures of `patchwork`.
    pub fn new(patchwork: Patchwork) -> Self {
        Self {
            patchwork,
            looks: VecDeque::new(),
            aspect: 16.0 / 9.0,
        }
    }

    /// Adds a new picture (`width * height * 4` bytes of RGBA) that arrived `at` seconds after
    /// the patchwork began. Pass each picture once.
    pub fn push(&mut self, (width, height): (u32, u32), rgba: &[u8], at: f64) {
        let soon = self.looks.back().is_some_and(|l| at - l.at < EVERY);
        let small = (width as usize) < ACROSS || (height as usize) < DOWN;
        if soon || small || rgba.len() < width as usize * height as usize * 4 {
            return;
        }
        self.aspect = f64::from(width) / f64::from(height);
        self.looks.push_back(Look {
            at,
            spots: averages(width as usize, height as usize, rgba),
        });
        while self.looks.front().is_some_and(|l| at - l.at > ROUND) {
            self.looks.pop_front();
        }
    }

    /// The answer, or `None` while it is too early for one. A camera that sees the projector is
    /// told after one round and its own delay; one that does not, only after the longest delay.
    ///
    /// This takes a few hundredths of a second: it is not for the thread that draws.
    pub fn verdict(&self) -> Option<Sighting> {
        let now = self.looks.back()?.at;
        if now < ROUND {
            return None;
        }
        let late = now >= ROUND + MAX_DELAY;
        let unsure = |doubt, floor| late.then(|| Sighting::only(Answer::Unsure(doubt), floor));
        if !self.evenly() {
            return unsure(Doubt::FewPictures, f64::INFINITY);
        }
        if self.stuck() {
            // Burnt out all over is the same picture again and again as well.
            let why = if self.burnt() {
                Doubt::TooBright
            } else {
                Doubt::Stuck
            };
            return unsure(why, f64::INFINITY);
        }
        let best = Series::new(&self.looks).best();
        let floor = best.floor();
        if best.both_ways() {
            if now < ROUND + best.delay {
                return None;
            }
            match place::lay(&best, &self.patchwork, self.aspect, None) {
                Found::Laid(found) => {
                    return Some(Sighting {
                        answer: found.answer(),
                        delay: Some(best.delay),
                        squares: Some(found.squares),
                        off: found.off,
                        turn: found.turn,
                        corners: Some(found.corners),
                        floor,
                    })
                }
                Found::Unclear => return unsure(Doubt::Unclear, floor),
                Found::Nothing => {}
            }
            if best.patches() >= 4 && best.strength() > FLOOR {
                return unsure(Doubt::Unclear, floor);
            }
        }
        if self.burnt() {
            return unsure(Doubt::TooBright, floor);
        }
        if floor > FLOOR {
            return unsure(Doubt::Restless, floor);
        }
        late.then(|| Sighting::only(Answer::No, floor))
    }

    /// Enough pictures came, with no long gap.
    pub(super) fn evenly(&self) -> bool {
        let gap = self
            .looks
            .iter()
            .zip(self.looks.iter().skip(1))
            .map(|(a, b)| b.at - a.at)
            .fold(0.0, f64::max);
        let span = match (self.looks.front(), self.looks.back()) {
            (Some(a), Some(b)) => b.at - a.at,
            _ => 0.0,
        };
        self.looks.len() >= 24 && gap < 1.5 && span > ROUND * 0.8
    }

    /// Every picture is the same one to the last bit, which no camera's are.
    pub(super) fn stuck(&self) -> bool {
        let first = self.looks.front().map(|l| &l.spots);
        self.looks.iter().all(|l| Some(&l.spots) == first)
    }

    /// More than a third of the picture is as bright as it can be.
    pub(super) fn burnt(&self) -> bool {
        let white = |l: &Look| l.spots.iter().filter(|v| **v >= 250.0).count();
        let all: usize = self.looks.iter().map(white).sum();
        all * 3 > self.looks.len() * SPOTS
    }
}

/// Averages of a picture's brightness, `ACROSS` by `DOWN`, from at most 8 by 8 pixels each.
fn averages(width: usize, height: usize, rgba: &[u8]) -> Vec<f32> {
    let mut out = Vec::with_capacity(SPOTS);
    for row in 0..DOWN {
        let (y0, y1) = (row * height / DOWN, (row + 1) * height / DOWN);
        for col in 0..ACROSS {
            let (x0, x1) = (col * width / ACROSS, (col + 1) * width / ACROSS);
            let (dx, dy) = ((x1 - x0).div_ceil(8).max(1), (y1 - y0).div_ceil(8).max(1));
            let (mut sum, mut n) = (0.0f32, 0.0f32);
            for y in (y0..y1).step_by(dy) {
                for x in (x0..x1).step_by(dx) {
                    let p = &rgba[(y * width + x) * 4..];
                    sum += 0.2126 * f32::from(p[0])
                        + 0.7152 * f32::from(p[1])
                        + 0.0722 * f32::from(p[2]);
                    n += 1.0;
                }
            }
            out.push(sum / n.max(1.0));
        }
    }
    out
}

#[cfg(test)]
mod tests;
