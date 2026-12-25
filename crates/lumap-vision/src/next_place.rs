//! Where the camera should stand for the next look at the room, worked out from what the looks
//! so far lack.
//!
//! The projector's picture is cut into cells. A cell no look has a reading in is missing, and
//! the readings round a missing part say why. Where they come from the rim of the camera's
//! picture, the camera cut that part off: it has to turn or step back. Where one side of it
//! stands off the wall, that thing hides it: the camera has to go to the other side. Where
//! neither holds, something there gives no light back, and no other place would read it.
//!
//! The place is given as a person would say it, with the side it brings into view by name.

use crate::calib::directions::CameraIntrinsics;
use crate::correspondence::Correspondence;
use crate::homography::{self, RansacSettings};
use lumap_core::geom::Vec2;

/// The cells the projector's picture is cut into, across and down.
const CELLS: (usize, usize) = (32, 18);
/// A missing part is at least this share of the picture.
const LEAST: f64 = 0.01;
/// How far off the wall something has to stand to hide what is beside it: how far its readings
/// lie from where the wall would have them, as a share of the picture's width.
const STANDS_OFF: f64 = 0.012;
/// A reading this close to the side of the camera's picture, as a share of it, is at its rim.
const RIM: f64 = 0.025;
/// One big step, in degrees round the wall, for a camera about 2 m from it.
const STEP_DEG: f32 = 21.5;
/// How far to the side a second look goes, and the furthest any goes, in degrees.
const ASIDE: f32 = 35.0;
const FURTHEST: f32 = 60.0;

/// Something in the room that has a name, by its outline in projector pixels.
#[derive(Debug, Clone, PartialEq)]
pub struct Thing {
    /// What it is called.
    pub name: String,
    /// Its outline.
    pub outline: Vec<Vec2>,
}

impl Thing {
    /// Its bounds: left, top, right, bottom.
    fn bounds(&self) -> Option<[f64; 4]> {
        let first = self.outline.first()?;
        let mut b = [first.x, first.y, first.x, first.y];
        for p in &self.outline {
            b = [b[0].min(p.x), b[1].min(p.y), b[2].max(p.x), b[3].max(p.y)];
        }
        Some(b)
    }
}

/// What to do with the camera, as seen facing the wall.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Stand {
    /// Further to the left.
    Left,
    /// Further to the right.
    Right,
    /// At the same place, higher.
    Higher,
    /// At the same place, lower.
    Lower,
    /// At the same place, turned this way or stepped back.
    Turn(&'static str),
}

/// The next place and what it brings.
#[derive(Debug, Clone, PartialEq)]
pub struct Place {
    /// What to do with the camera.
    pub stand: Stand,
    /// Its angle round the wall in degrees, left of the middle below zero. Only when it is known
    /// where the camera stands now.
    pub angle: Option<f32>,
    /// How many big steps to the side.
    pub steps: u32,
    /// What it brings into view: "the shelf's left side".
    pub brings: String,
    /// The share of the picture that is missing there.
    pub share: f64,
}

impl Place {
    /// Where to stand and how far that is, in words.
    pub fn go(&self) -> String {
        let steps = match self.steps {
            0 | 1 => "one big step".to_string(),
            2 => "two big steps".to_string(),
            3 => "three big steps".to_string(),
            n => format!("{n} big steps"),
        };
        match self.stand {
            Stand::Left => format!(
                "Stand about {steps} to the left of where the camera stood, facing the wall"
            ),
            Stand::Right => format!(
                "Stand about {steps} to the right of where the camera stood, facing the wall"
            ),
            Stand::Higher => "Hold the camera a head higher, where it stood".into(),
            Stand::Lower => "Hold the camera at knee height, where it stood".into(),
            Stand::Turn(way) => format!(
                "Turn the camera {way}, or step back, until all of the lit picture is in its view"
            ),
        }
    }

    /// The whole advice: where, and what for.
    pub fn say(&self) -> String {
        format!("{}. That brings {} into view.", self.go(), self.brings)
    }
}

/// What the looks so far ask for.
#[derive(Debug, Clone, PartialEq)]
pub enum Next {
    /// Nothing: every part of the picture was read and no edge is in doubt.
    Enough,
    /// Another look, from here.
    Go(Place),
    /// Something is not known, and another look would not tell: what, in words.
    ByHand(String),
}

/// The projector's picture as the looks have read it.
struct Read {
    /// How many readings each cell has.
    count: Vec<u32>,
    /// How far each cell stands off the wall, as a share of the picture's width.
    off: Vec<f64>,
    /// Which sides of the camera's picture each cell's readings touch: left 1, right 2, top 4,
    /// bottom 8.
    rim: Vec<u8>,
    /// The fewest readings that make a cell read.
    need: u32,
    size: (f64, f64),
}

impl Read {
    fn of(looks: &[&Correspondence]) -> Option<Self> {
        let first = looks.iter().find(|c| c.proj_w > 0 && c.proj_h > 0)?;
        let size = (f64::from(first.proj_w), f64::from(first.proj_h));
        let n = CELLS.0 * CELLS.1;
        let (mut count, mut sum, mut rim) = (vec![0u32; n], vec![0.0; n], vec![0u8; n]);
        let mut all = 0usize;
        for look in looks {
            if (f64::from(look.proj_w), f64::from(look.proj_h)) != size {
                continue;
            }
            let seen = samples(look);
            let wall = wall_of(&seen, size.0);
            all += seen.len();
            for &(cam, p) in &seen {
                let i = cell(p, size);
                count[i] += 1;
                let lies = wall.as_ref().and_then(|h| h.map(cam));
                sum[i] += lies.map_or(0.0, |q| (q.distance(p) / size.0).min(1.0));
                rim[i] |= touches(cam, look);
            }
        }
        if all == 0 {
            return None;
        }
        let off = (sum.iter().zip(&count))
            .map(|(s, c)| s / f64::from((*c).max(1)))
            .collect();
        Some(Self {
            count,
            off,
            rim,
            need: if all > n * 8 { 2 } else { 1 },
            size,
        })
    }

    fn is_read(&self, x: usize, y: usize) -> bool {
        self.count[y * CELLS.0 + x] >= self.need
    }

    /// The missing parts, the biggest first, as cells. A strip one cell wide is no part: the
    /// picture's own rim often lies between two cells.
    fn missing(&self) -> Vec<Vec<(usize, usize)>> {
        let (cols, rows) = CELLS;
        let mut open = vec![false; cols * rows];
        for y in 0..rows - 1 {
            for x in 0..cols - 1 {
                let block = [(x, y), (x + 1, y), (x, y + 1), (x + 1, y + 1)];
                if block.iter().all(|&(x, y)| !self.is_read(x, y)) {
                    for (x, y) in block {
                        open[y * cols + x] = true;
                    }
                }
            }
        }
        let mut parts = Vec::new();
        for start in 0..cols * rows {
            if !open[start] {
                continue;
            }
            open[start] = false;
            let mut part = vec![(start % cols, start / cols)];
            let mut next = 0;
            while let Some(&(x, y)) = part.get(next) {
                next += 1;
                let left = x.checked_sub(1).map(|x| (x, y));
                let up = y.checked_sub(1).map(|y| (x, y));
                let right = (x + 1 < cols).then_some((x + 1, y));
                let down = (y + 1 < rows).then_some((x, y + 1));
                for (x, y) in [left, up, right, down].into_iter().flatten() {
                    if std::mem::take(&mut open[y * cols + x]) {
                        part.push((x, y));
                    }
                }
            }
            if part.len() as f64 >= LEAST * (cols * rows) as f64 {
                parts.push(part);
            }
        }
        parts.sort_by_key(|part| std::cmp::Reverse(part.len()));
        parts
    }

    /// The read cells round `part` on each side: left, right, above, below.
    fn round(&self, part: &[(usize, usize)]) -> [Vec<usize>; 4] {
        let (cols, rows) = CELLS;
        let mut out: [Vec<usize>; 4] = Default::default();
        for &(x, y) in part {
            // Two cells out as well: the one at the rim of a missing part is often half read.
            for far in 1..=2 {
                let left = x.checked_sub(far).map(|x| (x, y));
                let right = (x + far < cols).then_some((x + far, y));
                let up = y.checked_sub(far).map(|y| (x, y));
                let down = (y + far < rows).then_some((x, y + far));
                for (side, at) in [left, right, up, down].into_iter().enumerate() {
                    if let Some((x, y)) = at.filter(|&(x, y)| self.is_read(x, y)) {
                        out[side].push(y * cols + x);
                    }
                }
            }
        }
        out
    }

    /// Which way the camera cut `part` off, if it did: most readings beside it come from the rim
    /// of the camera's picture.
    fn cut(&self, round: &[Vec<usize>; 4]) -> Option<&'static str> {
        let beside: Vec<usize> = round.iter().flatten().copied().collect();
        [
            (1u8, "to the left"),
            (2, "to the right"),
            (4, "up"),
            (8, "down"),
        ]
        .into_iter()
        .map(|(bit, way)| {
            let at_rim = beside.iter().filter(|&&i| self.rim[i] & bit != 0).count();
            (at_rim, way)
        })
        .max_by_key(|(n, _)| *n)
        .filter(|(n, _)| *n > 0 && n * 3 >= beside.len())
        .map(|(_, way)| way)
    }

    /// Where to go to see round what hides a part, and the side of it that hides: what stands
    /// off the wall on one side of the part and not on the other.
    fn hidden(&self, round: &[Vec<usize>; 4]) -> Option<Stand> {
        let off = |side: usize| {
            let mut all: Vec<f64> = round[side].iter().map(|&i| self.off[i]).collect();
            all.sort_by(f64::total_cmp);
            all.get(all.len() / 2).copied().unwrap_or(0.0)
        };
        let (left, right, above, below) = (off(0), off(1), off(2), off(3));
        [
            (right - left, Stand::Left),
            (left - right, Stand::Right),
            (below - above, Stand::Higher),
            (above - below, Stand::Lower),
        ]
        .into_iter()
        .max_by(|a, b| a.0.total_cmp(&b.0))
        .filter(|(by, _)| *by >= STANDS_OFF)
        .map(|(_, stand)| stand)
    }

    /// How far `thing` stands off the wall, as a share of the picture's width.
    fn stands_off(&self, thing: &Thing) -> f64 {
        let Some([x0, y0, x1, y1]) = thing.bounds() else {
            return 0.0;
        };
        let (cols, rows) = CELLS;
        let mut all = Vec::new();
        for y in 0..rows {
            for x in 0..cols {
                let at = self.middle(x, y);
                let inside = at.x >= x0 && at.x <= x1 && at.y >= y0 && at.y <= y1;
                if inside && self.is_read(x, y) {
                    all.push(self.off[y * cols + x]);
                }
            }
        }
        all.sort_by(f64::total_cmp);
        all.get(all.len() / 2).copied().unwrap_or(0.0)
    }

    /// The middle of a cell, in projector pixels.
    fn middle(&self, x: usize, y: usize) -> Vec2 {
        Vec2::new(
            (x as f64 + 0.5) / CELLS.0 as f64 * self.size.0,
            (y as f64 + 0.5) / CELLS.1 as f64 * self.size.1,
        )
    }

    /// What going `stand` brings into view of `part`: the side of the thing that hides it by
    /// name, or else the part of the picture.
    fn brings(&self, part: &[(usize, usize)], stand: Stand, things: &[Thing]) -> String {
        let (mut x0, mut y0, mut x1, mut y1) = (usize::MAX, usize::MAX, 0, 0);
        for &(x, y) in part {
            (x0, y0, x1, y1) = (x0.min(x), y0.min(y), x1.max(x), y1.max(y));
        }
        let (mx, my) = (usize::midpoint(x0, x1), usize::midpoint(y0, y1));
        let (at, side) = match stand {
            Stand::Left => (self.middle(x1 + 1, my), "left side"),
            Stand::Right => (self.middle(x0.saturating_sub(1), my), "right side"),
            Stand::Higher => (self.middle(mx, y1 + 1), "top"),
            Stand::Lower => (self.middle(mx, y0.saturating_sub(1)), "underside"),
            Stand::Turn(_) => return part_name(part),
        };
        let near = 2.5 * self.size.0 / CELLS.0 as f64;
        let away = |b: [f64; 4]| {
            let dx = (b[0] - at.x).max(at.x - b[2]).max(0.0);
            let dy = (b[1] - at.y).max(at.y - b[3]).max(0.0);
            dx.hypot(dy)
        };
        let whole = self.size.0 * self.size.1;
        things
            .iter()
            .filter(|t| !t.name.trim().is_empty())
            .filter_map(|t| Some((t, t.bounds()?)))
            // The wall itself is behind everything.
            .filter(|(_, b)| (b[2] - b[0]) * (b[3] - b[1]) < whole * 0.5)
            .map(|(t, b)| (t, away(b)))
            .filter(|(_, d)| *d <= near)
            .min_by(|a, b| a.1.total_cmp(&b.1))
            .map_or_else(
                || part_name(part),
                |(t, _)| format!("{}'s {side}", t.name.trim()),
            )
    }
}

/// The readings of `look` on an even grid: camera pixel and projector pixel.
fn samples(look: &Correspondence) -> Vec<(Vec2, Vec2)> {
    let step = (look.cam_w / 320).max(1) as usize;
    let mut out = Vec::new();
    for y in (0..look.cam_h).step_by(step) {
        for x in (0..look.cam_w).step_by(step) {
            if let Some(p) = look.get(x, y) {
                out.push((Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5), p));
            }
        }
    }
    out
}

/// The wall in `seen`, as the map of camera pixels to projector pixels most readings lie on.
fn wall_of(seen: &[(Vec2, Vec2)], across: f64) -> Option<lumap_core::geom::Homography> {
    let pairs: Vec<(Vec2, Vec2)> = thinned(seen);
    let settings = RansacSettings {
        threshold: (across * 0.006).max(1.5),
        iterations: 300,
        seed: 11,
    };
    homography::ransac(&pairs, &settings).map(|(h, _)| h)
}

/// At most about 1500 of `seen`, evenly.
fn thinned(seen: &[(Vec2, Vec2)]) -> Vec<(Vec2, Vec2)> {
    let step = seen.len().div_ceil(1500).max(1);
    seen.iter().step_by(step).copied().collect()
}

/// The cell projector pixel `p` lies in.
fn cell(p: Vec2, size: (f64, f64)) -> usize {
    let along = |v: f64, across: f64, n: usize| {
        ((v / across * n as f64).floor().max(0.0) as usize).min(n - 1)
    };
    along(p.y, size.1, CELLS.1) * CELLS.0 + along(p.x, size.0, CELLS.0)
}

/// The sides of the camera's picture that `cam` is at the rim of.
fn touches(cam: Vec2, look: &Correspondence) -> u8 {
    let (w, h) = (f64::from(look.cam_w), f64::from(look.cam_h));
    let (rx, ry) = ((w * RIM).max(1.0), (h * RIM).max(1.0));
    let sides = [
        (cam.x <= rx, 1u8),
        (cam.x >= w - rx, 2),
        (cam.y <= ry, 4),
        (cam.y >= h - ry, 8),
    ];
    sides.iter().filter(|(at, _)| *at).map(|(_, bit)| bit).sum()
}

/// The part of the picture `part` lies in, in words.
fn part_name(part: &[(usize, usize)]) -> String {
    let n = part.len().max(1) as f64;
    let x = part.iter().map(|c| c.0 as f64 + 0.5).sum::<f64>() / n / CELLS.0 as f64;
    let y = part.iter().map(|c| c.1 as f64 + 0.5).sum::<f64>() / n / CELLS.1 as f64;
    let third = |v: f64| ((v * 3.0) as usize).min(2);
    let name = [
        "top left",
        "top",
        "top right",
        "left side",
        "middle",
        "right side",
        "bottom left",
        "bottom",
        "bottom right",
    ][third(y) * 3 + third(x)];
    format!("the {name} of the picture")
}

/// How far to go to the side `stand` from `stood` (degrees, when known): the angle, when it is
/// known, and big steps.
fn walk(stand: Stand, stood: Option<f32>) -> (Option<f32>, u32) {
    let from = stood.unwrap_or(0.0);
    let to = match stand {
        Stand::Left => (from - STEP_DEG).clamp(-FURTHEST, -ASIDE),
        Stand::Right => (from + STEP_DEG).clamp(ASIDE, FURTHEST),
        Stand::Higher | Stand::Lower | Stand::Turn(_) => return (stood, 0),
    };
    let steps = ((to - from).abs() / STEP_DEG).round().max(1.0) as u32;
    (stood.map(|_| to), steps)
}

/// A place to one side of where the camera stood, for looks that lack nothing but depth.
pub(crate) fn aside(stand: Stand, stood: Option<f32>) -> Place {
    let (angle, steps) = walk(stand, stood);
    Place {
        stand,
        angle,
        steps,
        brings: "the sides of what stands off the wall".into(),
        share: 0.0,
    }
}

/// Where to stand for the next look: `looks` are the maps so far, `stood` where the last one was
/// taken (see [`stood_at`]), `things` what has a name in the picture, and `unsure` the ones
/// whose edges are in doubt.
pub fn next_place(
    looks: &[&Correspondence],
    stood: Option<f32>,
    things: &[Thing],
    unsure: &[Thing],
) -> Next {
    let Some(read) = Read::of(looks) else {
        return Next::Enough;
    };
    let cells = (CELLS.0 * CELLS.1) as f64;
    let parts = read.missing();
    for part in &parts {
        let round = read.round(part);
        let Some(stand) = read
            .cut(&round)
            .map(Stand::Turn)
            .or_else(|| read.hidden(&round))
        else {
            continue;
        };
        let (angle, steps) = walk(stand, stood);
        return Next::Go(Place {
            stand,
            angle,
            steps,
            brings: read.brings(part, stand, things),
            share: part.len() as f64 / cells,
        });
    }
    // Something that stands off the wall shows its far side from the far side.
    let deep = unsure.iter().find(|t| read.stands_off(t) >= STANDS_OFF);
    if let (Some(thing), Some(from)) = (deep, stood) {
        let (stand, side) = if from > 0.0 {
            (Stand::Left, "left side")
        } else {
            (Stand::Right, "right side")
        };
        let (angle, steps) = walk(stand, stood);
        return Next::Go(Place {
            stand,
            angle,
            steps,
            brings: format!("{}'s {side}", thing.name.trim()),
            share: 0.0,
        });
    }
    if let Some(thing) = unsure.first() {
        return Next::ByHand(format!(
            "The edges of {} are not sure, and another photo would not make them surer.",
            thing.name.trim()
        ));
    }
    if let Some(part) = parts.first() {
        let mut part = part_name(part);
        part.replace_range(..1, "T");
        return Next::ByHand(format!(
            "{part} did not read: what is there gives too little light back, and another photo \
             would not read it either."
        ));
    }
    Next::Enough
}

/// The parts of the picture no look has read, as a picture for the projector that lights them
/// and nothing else, with what they are called. `None` when nothing is missing.
pub fn unread_parts(looks: &[&Correspondence]) -> Option<(crate::Gray, String)> {
    let read = Read::of(looks)?;
    let parts = read.missing();
    let name = part_name(parts.first()?);
    let (cols, rows) = CELLS;
    let mut open = vec![false; cols * rows];
    for &(x, y) in parts.iter().flatten() {
        open[y * cols + x] = true;
    }
    let (w, h) = (read.size.0 as u32, read.size.1 as u32);
    let picture = crate::Gray::from_fn(w, h, |x, y| {
        let at = Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
        if open[cell(at, read.size)] {
            255
        } else {
            0
        }
    });
    Some((picture, name))
}

/// Where the camera of this map stood, in degrees round the middle of the lit picture: left of
/// it below zero, right of it above. Measured from how the wall's picture is slanted in the
/// camera's, taking the projector to stand square on; `None` when that does not hold together,
/// as in a corner or with a tilted projector.
pub fn stood_at(look: &Correspondence) -> Option<f32> {
    let across = f64::from(look.proj_w);
    let seen = thinned(&samples(look));
    if seen.len() < 60 || across <= 0.0 {
        return None;
    }
    let middle = Vec2::new(across / 2.0, f64::from(look.proj_h) / 2.0);
    let pairs: Vec<(Vec2, Vec2)> = seen
        .iter()
        .map(|&(cam, p)| {
            let on_wall = Vec2::new((p.x - middle.x) / across, (p.y - middle.y) / across);
            (on_wall, cam)
        })
        .collect();
    let settings = RansacSettings {
        threshold: (f64::from(look.cam_w) * 0.01).max(1.5),
        iterations: 300,
        seed: 13,
    };
    let (h, flat) = homography::ransac(&pairs, &settings)?;
    if flat.iter().filter(|&&on| on).count() * 10 < pairs.len() * 7 {
        return None;
    }
    let k = CameraIntrinsics::guess(look.cam_w, look.cam_h);
    let m = h.matrix();
    let column = |c: usize| {
        let z = m.at(2, c);
        [
            (m.at(0, c) - k.cx * z) / k.focal,
            (m.at(1, c) - k.cy * z) / k.focal,
            z,
        ]
    };
    let dot = |a: [f64; 3], b: [f64; 3]| a[0] * b[0] + a[1] * b[1] + a[2] * b[2];
    let (h1, h2, t) = (column(0), column(1), column(2));
    let (n1, n2) = (dot(h1, h1).sqrt(), dot(h2, h2).sqrt());
    let square = (0.8..=1.25).contains(&(n1 / n2)) && dot(h1, h2).abs() <= 0.2 * n1 * n2;
    if !square || !n1.is_finite() || n1 <= 0.0 {
        return None;
    }
    let scale = (2.0 / (n1 + n2)).copysign(t[2]);
    let by = |v: [f64; 3]| v.map(|c| c * scale);
    let (r1, r2, t) = (by(h1), by(h2), by(t));
    let r3 = [
        r1[1] * r2[2] - r1[2] * r2[1],
        r1[2] * r2[0] - r1[0] * r2[2],
        r1[0] * r2[1] - r1[1] * r2[0],
    ];
    let (aside, before) = (-dot(r1, t), dot(r3, t));
    let angle = aside.atan2(before).to_degrees() as f32;
    (before > 0.0 && angle.abs() <= 85.0).then_some(angle)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    const PROJ: (u32, u32) = (1920, 1080);

    /// What a 320 by 180 camera reads: `at` gives the projector pixel each camera pixel sees.
    fn look(at: impl Fn(f64, f64) -> Option<(f64, f64)>) -> Correspondence {
        let (w, h) = (320u32, 180u32);
        let proj: Vec<[f32; 2]> = (0..w * h)
            .map(|i| {
                let (x, y) = (f64::from(i % w) + 0.5, f64::from(i / w) + 0.5);
                match at(x, y) {
                    Some((px, py))
                        if (0.0..f64::from(PROJ.0)).contains(&px)
                            && (0.0..f64::from(PROJ.1)).contains(&py) =>
                    {
                        [px as f32, py as f32]
                    }
                    _ => [f32::NAN, f32::NAN],
                }
            })
            .collect();
        Correspondence {
            cam_w: w,
            cam_h: h,
            proj_w: PROJ.0,
            proj_h: PROJ.1,
            confidence: vec![200; proj.len()],
            band: Vec::new(),
            proj,
        }
    }

    /// The whole wall, seen from in front, with a little room round it.
    fn wall(x: f64, y: f64) -> (f64, f64) {
        ((x - 16.0) / 288.0 * 1920.0, (y - 9.0) / 162.0 * 1080.0)
    }

    /// The wall with a shelf on it, projector pixels 960..1320 by 360..780, standing off it so
    /// far that the camera sees it `aside` pixels to the right of where the wall would be. The
    /// wall behind it on that side is hidden from the camera.
    fn shelf(aside: f64) -> Correspondence {
        look(move |x, y| {
            let (px, py) = wall(x, y);
            if !(360.0..780.0).contains(&py) {
                Some((px, py))
            } else if (960.0..1320.0).contains(&(px - aside)) {
                Some((px - aside, py))
            } else if (960.0..1320.0).contains(&px) {
                // The shelf's own shadow.
                None
            } else {
                Some((px, py))
            }
        })
    }

    fn the_shelf() -> Thing {
        Thing {
            name: "Shelf".into(),
            outline: vec![
                Vec2::new(960.0, 360.0),
                Vec2::new(1320.0, 360.0),
                Vec2::new(1320.0, 780.0),
                Vec2::new(960.0, 780.0),
            ],
        }
    }

    #[test]
    fn what_the_shelf_hides_on_its_left_is_seen_from_the_left() {
        // From the right the shelf covers the strip 780..960 on its left.
        let one = shelf(-180.0);
        let Next::Go(place) = next_place(&[&one], None, &[the_shelf()], &[]) else {
            panic!("something is missing");
        };
        assert_eq!((place.stand, place.steps), (Stand::Left, 2));
        assert_eq!(place.angle, None, "nobody measured where the camera stood");
        assert_eq!(
            place.say(),
            "Stand about two big steps to the left of where the camera stood, facing the wall. \
             That brings Shelf's left side into view."
        );
        // On its right, from the right; and without a name the part of the picture is said.
        let other = shelf(180.0);
        let Next::Go(place) = next_place(&[&other], Some(-10.0), &[], &[]) else {
            panic!("something is missing");
        };
        assert_eq!(place.stand, Stand::Right);
        assert_eq!((place.angle, place.steps), (Some(35.0), 2));
        assert_eq!(place.brings, "the right side of the picture");
        // The two together leave nothing to ask for.
        assert_eq!(next_place(&[&one, &other], None, &[], &[]), Next::Enough);
        assert!(unread_parts(&[&one, &other]).is_none());
    }

    #[test]
    fn the_part_nobody_read_can_be_lit_by_itself() {
        let one = shelf(-180.0);
        let (picture, name) = unread_parts(&[&one]).unwrap();
        assert_eq!((picture.width, picture.height), PROJ);
        assert_eq!(name, "the middle of the picture");
        assert_eq!(picture.get(870, 570), 255);
        assert_eq!((picture.get(200, 570), picture.get(870, 60)), (0, 0));
    }

    #[test]
    fn a_picture_the_camera_cut_off_asks_to_turn_it() {
        // The camera looks too far right: the left quarter of the picture is out of its view.
        let one = look(|x, y| {
            let (px, py) = wall(x, y);
            Some((px + 600.0, py))
        });
        let Next::Go(place) = next_place(&[&one], None, &[], &[]) else {
            panic!("something is missing");
        };
        assert_eq!(place.stand, Stand::Turn("to the left"));
        assert_eq!(place.brings, "the left side of the picture");
    }

    #[test]
    fn a_dark_thing_on_the_wall_is_not_walked_round() {
        // A black picture on a flat wall reads from nowhere.
        let one = look(|x, y| {
            let (px, py) = wall(x, y);
            let black = (1500.0..1860.0).contains(&px) && (60.0..420.0).contains(&py);
            (!black).then_some((px, py))
        });
        let Next::ByHand(why) = next_place(&[&one], None, &[], &[]) else {
            panic!("a photo would not help");
        };
        assert!(
            why.starts_with("The top right of the picture did not read"),
            "{why}"
        );
    }

    #[test]
    fn edges_in_doubt_ask_for_the_far_side_or_for_a_hand() {
        let whole = shelf(30.0);
        let shelf = [the_shelf()];
        // The camera stood right of the middle: the shelf's left side is the far one.
        let Next::Go(place) = next_place(&[&whole], Some(20.0), &shelf, &shelf) else {
            panic!("the shelf stands off the wall");
        };
        assert_eq!(place.stand, Stand::Left);
        assert_eq!((place.angle, place.steps), (Some(-35.0), 3));
        assert_eq!(place.brings, "Shelf's left side");
        // Not known where it stood, or a poster flat on the wall: by hand.
        let poster = [Thing {
            name: "Poster".into(),
            outline: vec![Vec2::new(200.0, 200.0), Vec2::new(500.0, 600.0)],
        }];
        for (stood, unsure) in [(None, &shelf), (Some(20.0), &poster)] {
            let Next::ByHand(why) = next_place(&[&whole], stood, &[], unsure) else {
                panic!("no photo would help");
            };
            assert!(why.contains("another photo would not"), "{why}");
        }
        assert_eq!(next_place(&[&whole], Some(20.0), &shelf, &[]), Next::Enough);
        assert_eq!(next_place(&[], None, &[], &[]), Next::Enough);
    }

    /// The flat wall from `angle` degrees round, 1.4 picture widths away.
    fn from(angle: f64) -> Correspondence {
        let (sin, cos) = angle.to_radians().sin_cos();
        let k = CameraIntrinsics::guess(320, 180);
        look(move |x, y| {
            let (u, v) = ((x - k.cx) / k.focal, (y - k.cy) / k.focal);
            // Looking at the middle of the picture from (1.4 sin, 0, -1.4 cos).
            let ray = [u * cos - sin, v, u * sin + cos];
            let t = 1.4 * cos / ray[2];
            let (wx, wy) = (1.4 * sin + t * ray[0], t * ray[1]);
            Some((wx * 1920.0 + 960.0, wy * 1920.0 + 540.0))
        })
    }

    #[test]
    fn where_the_camera_stood_is_measured_and_not_made_up() {
        for angle in [-40.0, -12.0, 0.0, 35.0] {
            let got = f64::from(stood_at(&from(angle)).unwrap());
            assert!((got - angle).abs() < 2.0, "{angle}: {got}");
        }
        // A mirrored picture, or one that saw next to nothing, does not say.
        let mirrored = look(|x, y| Some((1920.0 - wall(x, y).0, wall(x, y).1)));
        assert_eq!(stood_at(&mirrored), None);
        let hardly = look(|x, y| (x < 6.0 && y < 6.0).then_some((x, y)));
        assert_eq!(stood_at(&hardly), None);
    }
}
