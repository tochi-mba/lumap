//! Did the projector move, or does something stand in its light?
//!
//! Somebody sitting down, a cat on a shelf or a chair hides part of what a projector lights, so
//! the middle of its light shifts though the projector never moved. Its four sides tell the two
//! apart. A projector that moved takes its whole picture with it: both opposite sides land the
//! same way off, along nearly all of their length. A body changes some lines of some sides, each
//! by another amount.
//!
//! So each side is asked on its own. Line by line, where does the light begin now and where did
//! it begin at the scan, in projector pixels? The side says the *commonest* answer (not the
//! middle one: a body hides lines, and does not shift them alike), and only when enough of its
//! lines agree. A move is believed only when opposite sides say the same ([`answer`]). Anything
//! else is something in the way, and then nothing may be moved.
//!
//! These are rules about shifts, not about photos, so a check that finds the sides some other
//! way (from the edges of the picture already on the wall) can ask [`answer`] the same question.

use crate::correspondence::Correspondence;
use crate::Gray;

/// A side answers only when at least this share of its lines agree.
pub const AGREE_SHARE: f64 = 0.4;
/// Opposite sides say the same when they are this close, in projector pixels.
pub const PAIR_PX: f64 = 6.0;
/// Lines say the same when they are this close, in projector pixels.
const LINE_PX: f64 = 3.0;
/// A shift under this many projector pixels is none.
const LEAST_PX: f64 = 2.0;
/// Nor is one under this share of a camera pixel: an edge between two pixels shows in either.
const LEAST_GRAIN: f64 = 0.75;
/// A picture that changed its size shows on every side, along this share of its lines: more
/// than anything that stands in the light leaves.
const WHOLE_SHARE: f64 = 0.8;
/// One line in this many is asked.
const EVERY: u32 = 3;
/// A light's edge this close to the edge of the camera's picture runs off it.
const FRAME: i64 = 2;

/// What one side of the light says.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Side {
    /// How far it moved, in projector pixels: `+` is right or down.
    pub shift: f64,
    /// The share of its lines that say so, 0 to 1.
    pub share: f64,
    /// Projector pixels one camera pixel spans there: nothing finer can be told.
    pub grain: f64,
    /// The camera sees this side. Where the light runs off its picture there is none to see,
    /// and the side has no vote.
    pub seen: bool,
}

impl Side {
    /// True when enough of its lines agree to believe it.
    #[must_use]
    pub fn answers(&self) -> bool {
        self.seen && self.share >= AGREE_SHARE
    }
}

/// What the four sides of a projector's light say, in the projector's own directions.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Sides {
    /// The side at the projector's first column.
    pub left: Side,
    /// The side at its last column.
    pub right: Side,
    /// The side at its first row.
    pub top: Side,
    /// The side at its last row.
    pub bottom: Side,
}

impl Sides {
    /// Projector pixels one camera pixel spans along the side the camera sees the most finely:
    /// 0 when it sees none.
    #[must_use]
    pub fn grain(&self) -> f64 {
        [&self.left, &self.right, &self.top, &self.bottom]
            .iter()
            .filter(|s| s.seen)
            .map(|s| s.grain)
            .min_by(f64::total_cmp)
            .unwrap_or(0.0)
    }
}

/// What the sides of the light add up to.
#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Answer {
    /// The projector is where it was.
    Still,
    /// The projector's picture moved as a whole, in projector pixels (`+` right and down).
    Moved {
        /// Across.
        dx: f64,
        /// Down.
        dy: f64,
    },
    /// Every side moved, opposite ones different ways: zoomed or tilted, so no slide puts it
    /// right.
    Reshaped,
    /// Opposite sides disagree, or one does not know: something stands in the light.
    InTheWay,
    /// Too little of the light's outline is in the camera's picture to say.
    CannotTell,
}

/// What two opposite sides say together.
enum Pair {
    /// Both say this, to within `grain`.
    Both { shift: f64, grain: f64 },
    /// One runs off the camera's picture; the other says this.
    One { shift: f64, grain: f64 },
    /// Neither is in the camera's picture.
    Unseen,
    /// They disagree, or one that is seen does not know.
    Blocked,
}

fn pair(a: &Side, b: &Side) -> Pair {
    match (a.seen, b.seen) {
        (false, false) => Pair::Unseen,
        (true, false) | (false, true) => {
            let s = if a.seen { a } else { b };
            if s.answers() {
                Pair::One {
                    shift: s.shift,
                    grain: s.grain,
                }
            } else {
                Pair::Blocked
            }
        }
        (true, true) => {
            let near = PAIR_PX.max(1.5 * a.grain.max(b.grain));
            if !a.answers() || !b.answers() || (a.shift - b.shift).abs() > near {
                return Pair::Blocked;
            }
            // The side the camera sees more finely, and along more of its length, counts more.
            let weight = |s: &Side| s.share / s.grain.max(0.1).powi(2);
            let (wa, wb) = (weight(a), weight(b));
            Pair::Both {
                shift: (a.shift * wa + b.shift * wb) / (wa + wb),
                grain: a.grain.min(b.grain),
            }
        }
    }
}

/// What the sides say together. The scene may be moved only on [`Answer::Moved`]; saying *in
/// the way* once too often costs nothing, because then everything stays where it is.
#[must_use]
pub fn answer(s: &Sides) -> Answer {
    let all = [&s.left, &s.right, &s.top, &s.bottom];
    let grain = all.iter().fold(0.0_f64, |g, side| g.max(side.grain));
    let apart = |a: &Side, b: &Side| (a.shift - b.shift).abs() > PAIR_PX.max(1.5 * grain);
    if all.iter().all(|x| x.seen && x.share >= WHOLE_SHARE)
        && apart(&s.left, &s.right)
        && apart(&s.top, &s.bottom)
    {
        return Answer::Reshaped;
    }
    let none = |shift: f64, grain: f64| shift.abs() < LEAST_PX.max(LEAST_GRAIN * grain);
    match (pair(&s.left, &s.right), pair(&s.top, &s.bottom)) {
        (Pair::Blocked, _) | (_, Pair::Blocked) => Answer::InTheWay,
        (Pair::Unseen, _) | (_, Pair::Unseen) => Answer::CannotTell,
        (
            Pair::Both {
                shift: dx,
                grain: gx,
            },
            Pair::Both {
                shift: dy,
                grain: gy,
            },
        ) => {
            if none(dx, gx) && none(dy, gy) {
                Answer::Still
            } else {
                Answer::Moved { dx, dy }
            }
        }
        // A side off the picture cannot back up a move. It is not needed to rule one out.
        (
            Pair::Both {
                shift: dx,
                grain: gx,
            }
            | Pair::One {
                shift: dx,
                grain: gx,
            },
            Pair::Both {
                shift: dy,
                grain: gy,
            }
            | Pair::One {
                shift: dy,
                grain: gy,
            },
        ) => {
            if none(dx, gx) && none(dy, gy) {
                Answer::Still
            } else {
                Answer::CannotTell
            }
        }
    }
}

/// Which way the camera's lines run: along its rows (they cross the light's left and right) or
/// down its columns (its top and bottom).
#[derive(Clone, Copy, PartialEq)]
enum Lines {
    Rows,
    Columns,
}

/// Where the light begins and ends along every [`EVERY`]th line of the camera's picture.
struct Outline {
    ends: Vec<Option<(i64, i64)>>,
    /// How many pixels a line has.
    length: i64,
}

impl Outline {
    /// The outline of `light` (255 inside), with line `k` read `nudge` pixels further on: the
    /// camera's own shift across the lines.
    fn of(light: &Gray, lines: Lines, nudge: i64) -> Self {
        let (count, length) = match lines {
            Lines::Rows => (light.height, light.width),
            Lines::Columns => (light.width, light.height),
        };
        let lit = |line: i64, at: u32| match lines {
            Lines::Rows => light.get(at, line as u32) > 0,
            Lines::Columns => light.get(line as u32, at) > 0,
        };
        let ends = (0..count)
            .step_by(EVERY as usize)
            .map(|k| {
                let line = i64::from(k) + nudge;
                if !(0..i64::from(count)).contains(&line) {
                    return None;
                }
                let first = (0..length).find(|&at| lit(line, at))?;
                let last = (first..length).rev().find(|&at| lit(line, at))?;
                Some((i64::from(first), i64::from(last)))
            })
            .collect();
        Self {
            ends,
            length: i64::from(length),
        }
    }

    /// True when a line's end at `at` is the light's own, not where the camera's picture stops.
    fn inside(&self, at: i64) -> bool {
        (FRAME..self.length - FRAME).contains(&at)
    }
}

/// The projector position the scan read at camera pixel (`at` along line `line`), across
/// (`axis` 0) or down (1).
fn read(map: &Correspondence, lines: Lines, line: u32, at: i64, axis: usize) -> Option<f64> {
    let at = u32::try_from(at).ok()?;
    let p = match lines {
        Lines::Rows => map.get(at, line),
        Lines::Columns => map.get(line, at),
    }?;
    Some(if axis == 0 { p.x } else { p.y })
}

/// Projector pixels a camera pixel spans just inside the light's edge at `at` on `line`, from
/// the scan's map; `inward` is 1 at a line's first end and -1 at its last. Signed: a mirrored
/// camera reads the map backwards.
fn span_at(
    map: &Correspondence,
    lines: Lines,
    line: u32,
    (at, inward): (i64, i64),
    axis: usize,
) -> Option<f64> {
    let look = |s: i64| read(map, lines, line, at + inward * s, axis).map(|p| (s, p));
    let (near, a) = (2..=8).find_map(look)?;
    let (far, b) = (12..=32).rev().find_map(look)?;
    let span = (b - a) / (inward * (far - near)) as f64;
    (span.abs() > 1e-3).then_some(span)
}

fn middle(v: &mut [f64]) -> Option<f64> {
    v.sort_by(f64::total_cmp);
    v.get(v.len() / 2).copied()
}

/// What one side says: `first` picks the beginning or the end of every line, `camera` is the
/// camera's own shift along the lines, and `typical` the span of a camera pixel where the map
/// has nothing to read.
#[allow(clippy::too_many_arguments)]
fn side(
    then: &Outline,
    now: &Outline,
    map: &Correspondence,
    lines: Lines,
    first: bool,
    axis: usize,
    camera: f64,
    typical: f64,
) -> Side {
    let end = |e: (i64, i64)| if first { e.0 } else { e.1 };
    let inward = if first { 1 } else { -1 };
    let (mut total, mut off) = (0u32, 0u32);
    // Each line that can be compared: how far its end moved in camera pixels, and the span.
    let mut moved: Vec<(f64, Option<f64>)> = Vec::new();
    let mut asked = 0u32;
    for (k, (a, b)) in then.ends.iter().zip(&now.ends).enumerate() {
        let Some(a) = a.map(end) else { continue };
        total += 1;
        if !then.inside(a) || b.map(end).is_some_and(|b| !now.inside(b)) {
            off += 1;
            continue;
        }
        asked += 1;
        let Some(b) = b.map(end) else { continue };
        let span = span_at(map, lines, k as u32 * EVERY, (a, inward), axis);
        moved.push(((b - a) as f64 - camera, span));
    }
    if total == 0 || off * 2 > total {
        return Side::default();
    }
    let mut spans: Vec<f64> = moved.iter().filter_map(|m| m.1).collect();
    let usual = middle(&mut spans).unwrap_or(typical);
    let grain = usual.abs();
    let near = LINE_PX.max(grain);
    let mut shifts: Vec<f64> = moved
        .iter()
        .map(|(d, span)| d * span.unwrap_or(usual))
        .collect();
    shifts.sort_by(f64::total_cmp);
    // The commonest shift: the window that holds the most lines, the one nearest to none when
    // several do.
    let mut best: Option<(usize, f64, f64)> = None;
    for &about in &shifts {
        let from = shifts.partition_point(|&s| s < about - near);
        let to = shifts.partition_point(|&s| s <= about + near);
        let n = to - from;
        if best.is_none_or(|(m, at, _)| n > m || (n == m && about.abs() < at.abs())) {
            let mean = shifts[from..to].iter().sum::<f64>() / n as f64;
            best = Some((n, about, mean));
        }
    }
    let (agree, _, shift) = best.unwrap_or_default();
    Side {
        shift,
        share: agree as f64 / f64::from(asked.max(1)),
        grain,
        seen: true,
    }
}

/// The projector pixels a camera pixel spans on the whole, for where the map has no reading:
/// the light's usual length along the lines holds the whole picture.
fn typical(then: &Outline, across: u32) -> f64 {
    let mut lengths: Vec<f64> = then
        .ends
        .iter()
        .flatten()
        .map(|(a, b)| (b - a + 1) as f64)
        .collect();
    middle(&mut lengths).map_or(1.0, |l| f64::from(across) / l.max(1.0))
}

/// True when the projector's columns run along the camera's columns: a projector or a camera on
/// its side. The camera's rows then cross the light's top and bottom.
fn on_its_side(map: &Correspondence) -> bool {
    const FAR: u32 = 8;
    let (mut along, mut across) = (0.0, 0.0);
    let step = (map.cam_w.max(map.cam_h) / 48).max(1) as usize;
    for y in (0..map.cam_h).step_by(step) {
        for x in (0..map.cam_w).step_by(step) {
            if let (Some(a), Some(b)) = (map.get(x, y), map.get(x + FAR, y)) {
                along += (b.x - a.x).abs();
                across += (b.y - a.y).abs();
            }
        }
    }
    across > along
}

/// Asks the four sides of the projector's light. `then` and `now` are where its light lands in
/// the camera's picture (255 inside), at the scan and now; `map` is the scan's; `camera` is the
/// camera's own shift since the scan, in camera pixels.
#[must_use]
pub fn sides(then: &Gray, now: &Gray, map: &Correspondence, camera: (f64, f64)) -> Sides {
    if then.width != now.width || then.height != now.height {
        return Sides::default();
    }
    let turned = on_its_side(map);
    let ends = |lines: Lines| {
        let (along, across, axis) = match lines {
            Lines::Rows => (camera.0, camera.1, usize::from(turned)),
            Lines::Columns => (camera.1, camera.0, usize::from(!turned)),
        };
        let a = Outline::of(then, lines, 0);
        let b = Outline::of(now, lines, across.round() as i64);
        let size = if axis == 0 { map.proj_w } else { map.proj_h };
        let usual = typical(&a, size);
        [true, false].map(|first| side(&a, &b, map, lines, first, axis, along, usual))
    };
    let (rows, columns) = (ends(Lines::Rows), ends(Lines::Columns));
    let (across, down) = if turned {
        (columns, rows)
    } else {
        (rows, columns)
    };
    Sides {
        left: across[0],
        right: across[1],
        top: down[0],
        bottom: down[1],
    }
}

#[cfg(test)]
#[path = "sides_tests.rs"]
mod tests;
