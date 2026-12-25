//! What a camera's picture says about its settings, as far as a hand needs them: how bright,
//! how grainy and how sharp the hand is in it, how quickly it moves, and whether lamps draw
//! bands across the picture. Measured by the camera's worker beside the hands themselves, and
//! read by [`crate::hand_shutter`].

use lumap_core::geom::Vec2;
use lumap_vision::gestures::{palm_size, HandPose};
use lumap_vision::pointer::main_hand;
use lumap_vision::Gray;

/// The hand in one picture.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct HandLook {
    /// How bright the middle of the palm is, 0 to 255. The median, so that a ring or a line of
    /// light on it does not count.
    pub bright: f64,
    /// How far the camera's noise spreads there, in the same levels.
    pub grain: f64,
    /// How steep the steepest edges round it are, as a share of its contrast. 0 when there is
    /// too little contrast to tell.
    pub sharp: f64,
    /// How sure the tracker is of it, `0..=1`.
    pub sure: f64,
    /// How quickly it moves, in palms a second. 0 when the picture before did not show it.
    pub speed: f64,
}

/// One picture.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct Look {
    /// The main hand, when this very picture shows it.
    pub hand: Option<HandLook>,
    /// How bright the picture is as a whole, 0 to 255: three quarters of it are darker than
    /// this. A lamp in view, always pure white, does not count.
    pub level: f64,
    /// How much brighter and darker its rows became since the picture before, side to side
    /// alike, as the bands of a flickering lamp do: a share of their brightness.
    pub bands: f64,
}

/// Blocks of rows and columns that bands are looked for in. A lamp of 100 Hz draws three or
/// four bands in a webcam's picture, so a band is several blocks high.
const ROWS: usize = 24;
const COLUMNS: usize = 3;
/// A pixel in this many, each way, is read for the whole picture.
const EVERY: usize = 4;
/// Added to a brightness before two are divided, so that black divides too.
const FLOOR: f64 = 8.0;
/// The longest between two pictures for a speed to be read from them, seconds.
const APART: f64 = 0.3;
/// The least contrast, in levels, that edges are judged by.
const CONTRAST: f64 = 24.0;

type Blocks = [[f64; COLUMNS]; ROWS];

/// Looks at one picture after another.
#[derive(Debug, Clone, Default)]
pub struct Looker {
    /// The main hand in the picture before: its number, where it was and when.
    last: Option<(u32, Vec2, f64)>,
    before: Option<((u32, u32), Blocks)>,
}

impl Looker {
    /// Looks at `picture`, taken at `t` seconds, in which `hands` were found.
    pub fn look(&mut self, picture: &Gray, hands: &[HandPose], t: f64) -> Look {
        let size = (picture.width, picture.height);
        let (w, h) = (size.0 as usize, size.1 as usize);
        if w == 0 || h == 0 || picture.data.len() < w * h {
            return Look::default();
        }
        let (level, blocks) = whole(picture);
        let bands = match &self.before {
            Some((was, before)) if *was == size => banded(before, &blocks),
            _ => 0.0,
        };
        self.before = Some((size, blocks));
        let hand = main_hand(hands).filter(|h| !h.carried);
        let hand = hand.and_then(|hand| {
            let (at, palm) = (middle(hand), palm_size(hand)?);
            let speed = self
                .last
                .filter(|(track, _, then)| *track == hand.track && t > *then && t - then <= APART)
                .map_or(0.0, |(_, was, then)| at.distance(was) / palm / (t - then));
            self.last = Some((hand.track, at, t));
            Some(HandLook {
                speed,
                sure: hand.score,
                ..skin(picture, at, palm)?
            })
        });
        if hand.is_none() {
            self.last = None;
        }
        Look { hand, level, bands }
    }
}

/// The middle of the palm: between the wrist and the knuckles.
fn middle(hand: &HandPose) -> Vec2 {
    let corners = [0, 5, 9, 13, 17];
    let sum = corners
        .iter()
        .fold(Vec2::ZERO, |sum, i| sum + hand.landmarks[*i]);
    sum * (1.0 / corners.len() as f64)
}

/// How bright the picture is and how bright each block of it is.
fn whole(picture: &Gray) -> (f64, Blocks) {
    let (w, h) = (picture.width as usize, picture.height as usize);
    let mut counts = [0usize; 256];
    let mut sums = [[(0.0, 0usize); COLUMNS]; ROWS];
    for y in (0..h).step_by(EVERY) {
        let row = &mut sums[y * ROWS / h];
        for x in (0..w).step_by(EVERY) {
            let v = picture.data[y * w + x];
            counts[usize::from(v)] += 1;
            let block = &mut row[x * COLUMNS / w];
            block.0 += f64::from(v);
            block.1 += 1;
        }
    }
    let blocks = sums.map(|row| row.map(|(sum, n)| sum / n.max(1) as f64));
    (share(&counts, 0.75), blocks)
}

/// The level that a `part` of what was counted is at or under.
fn share(counts: &[usize; 256], part: f64) -> f64 {
    let all: usize = counts.iter().sum();
    let mut under = 0;
    for (level, n) in counts.iter().enumerate() {
        under += n;
        if under > 0 && under as f64 >= all as f64 * part {
            return level as f64;
        }
    }
    0.0
}

/// How much the rows changed against each other from one picture to the next. A band reaches
/// from side to side, so the middle one of the three columns counts: somebody who moves
/// changes one. What changes from top to bottom evenly (the exposure, the room's light) is
/// taken off first.
fn banded(before: &Blocks, now: &Blocks) -> f64 {
    let mut change = [0.0; ROWS];
    for ((change, was), is) in change.iter_mut().zip(before).zip(now) {
        let mut sides = [0.0; COLUMNS];
        for ((side, was), is) in sides.iter_mut().zip(was).zip(is) {
            *side = ((is + FLOOR) / (was + FLOOR)).ln();
        }
        sides.sort_by(f64::total_cmp);
        *change = sides[COLUMNS / 2];
    }
    let n = ROWS as f64;
    let mean = change.iter().sum::<f64>() / n;
    let half = (n - 1.0) / 2.0;
    let place = |i: usize| i as f64 - half;
    let steep = change
        .iter()
        .enumerate()
        .map(|(i, c)| place(i) * (c - mean))
        .sum::<f64>()
        / (0..ROWS).map(|i| place(i) * place(i)).sum::<f64>();
    let off = change
        .iter()
        .enumerate()
        .map(|(i, c)| (c - mean - steep * place(i)).powi(2))
        .sum::<f64>();
    (off / n).sqrt()
}

/// How bright, grainy and sharp the hand is whose palm, `palm` pixels long, has its middle `at`.
/// `None` when it is hardly in the picture.
fn skin(picture: &Gray, at: Vec2, palm: f64) -> Option<HandLook> {
    let counts = disc(picture, at, palm * 0.4, |x, y| picture.at(x, y));
    let all: usize = counts.iter().sum();
    if all < 9 {
        return None;
    }
    Some(HandLook {
        bright: share(&counts, 0.5),
        grain: grain(picture, at, palm * 0.4),
        sharp: sharp(picture, at, palm * 1.2),
        ..HandLook::default()
    })
}

/// The pixels of the square round `at` that reaches `reach` pixels, no more than some 40 each way.
fn places(picture: &Gray, at: Vec2, reach: f64) -> impl Iterator<Item = (i64, i64)> {
    let (w, h) = (i64::from(picture.width), i64::from(picture.height));
    let reach = reach.clamp(1.0, 4096.0);
    let every = ((reach / 20.0).ceil() as usize).max(1);
    let (left, right) = ((at.x - reach) as i64, (at.x + reach) as i64);
    let (top, bottom) = ((at.y - reach) as i64, (at.y + reach) as i64);
    (top..=bottom)
        .step_by(every)
        .flat_map(move |y| (left..=right).step_by(every).map(move |x| (x, y)))
        .filter(move |(x, y)| *x > 0 && *y > 0 && *x < w - 1 && *y < h - 1)
}

/// Counts what `of` gives for the pixels nearer than `reach` to `at`.
fn disc(picture: &Gray, at: Vec2, reach: f64, of: impl Fn(i64, i64) -> u8) -> [usize; 256] {
    let mut counts = [0; 256];
    for (x, y) in places(picture, at, reach) {
        if Vec2::new(x as f64, y as f64).distance(at) <= reach {
            counts[usize::from(of(x, y))] += 1;
        }
    }
    counts
}

/// How far the noise spreads in the palm (Immerkaer's way): what is left of each pixel once
/// everything that changes evenly round it is taken off.
fn grain(picture: &Gray, at: Vec2, reach: f64) -> f64 {
    let (mut sum, mut n) = (0.0, 0usize);
    for (x, y) in places(picture, at, reach) {
        let v = |dx, dy| f64::from(picture.at(x + dx, y + dy));
        let corners = v(-1, -1) + v(1, -1) + v(-1, 1) + v(1, 1);
        let sides = v(0, -1) + v(0, 1) + v(-1, 0) + v(1, 0);
        sum += (corners - 2.0 * sides + 4.0 * v(0, 0)).abs();
        n += 1;
    }
    sum * std::f64::consts::FRAC_PI_2.sqrt() / (6.0 * n.max(1) as f64)
}

/// How steep the steepest twentieth of the slopes round the hand is.
fn sharp(picture: &Gray, at: Vec2, reach: f64) -> f64 {
    let levels = disc(picture, at, reach, |x, y| picture.at(x, y));
    let contrast = share(&levels, 0.95) - share(&levels, 0.05);
    if contrast < CONTRAST {
        return 0.0;
    }
    let slopes = disc(picture, at, reach, |x, y| {
        let across = picture.at(x + 1, y).abs_diff(picture.at(x - 1, y));
        across.max(picture.at(x, y + 1).abs_diff(picture.at(x, y - 1)))
    });
    (share(&slopes, 0.95) / contrast).min(1.0)
}

#[cfg(test)]
#[path = "hand_look_tests.rs"]
mod tests;
