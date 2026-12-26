//! Is the camera framed well enough to scan? From two photos (the projector white, then black)
//! it finds where the projector's light lands in the camera's view and says what to fix: the
//! camera cannot see it, it runs off an edge of the picture, it is tiny or far off, the room
//! drowns it out, it comes out burnt (pure white, with nothing left to read), or something
//! stands in it. Black bars in the camera's own picture are said too ([`bars()`]).

mod bars;

pub use bars::{bars, bars_of, Bars};

use crate::image::Gray;

/// A side of the camera's picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Side {
    /// Left edge.
    Left,
    /// Right edge.
    Right,
    /// Top edge.
    Top,
    /// Bottom edge.
    Bottom,
}

impl Side {
    fn word(self) -> &'static str {
        match self {
            Self::Left => "left",
            Self::Right => "right",
            Self::Top => "top",
            Self::Bottom => "bottom",
        }
    }
}

/// Something about the camera's view that will spoil a scan.
#[derive(Debug, Clone, PartialEq)]
pub enum Problem {
    /// No projector light reaches the camera's picture.
    Blind,
    /// The projection runs off these edges of the picture.
    CutOff(Vec<Side>),
    /// The projection covers this little of the picture.
    Small(f64),
    /// The projector barely brightens the wall (a bright room, a weak projector).
    Dim,
    /// Part of the projection is hidden, mostly around this area of it.
    Blocked(&'static str),
    /// The room's light washes out this share of what the projector lights: pale surfaces
    /// in daylight, which the projector brightens too little for stripes to read.
    Washed(f64),
    /// The projector's own light comes out pure white over this share of what it lights.
    Burnt(f64),
    /// The room's own light, a window or a lamp, comes out pure white over this share of the
    /// place the projector lights, the projector black or not.
    Overlit(f64),
    /// The projection covers this share of the picture: enough to scan, but the camera could
    /// come closer and see edges finer.
    Far(f64),
    /// Black bars take up part of the camera's own picture: a phone standing upright.
    Bars(Bars),
}

impl Problem {
    /// What to do about it, in a sentence.
    pub fn advice(&self) -> String {
        match self {
            Self::Blind => "The camera can't see the projector's light. Point the camera at the \
                            wall where the projector shines."
                .into(),
            Self::CutOff(sides) => {
                let names: Vec<&str> = sides.iter().map(|s| s.word()).collect();
                format!(
                    "The projection runs off the {} of the camera's view. Turn the camera \
                     towards it, or move it back so the whole picture fits with a little \
                     space around it.",
                    join(&names)
                )
            }
            Self::Small(f) => format!(
                "The projection fills only {:.0}% of the camera's view. Move the camera closer, \
                 or zoom in, so it fills most of the picture.",
                f * 100.0
            ),
            Self::Dim => "The projector barely brightens the wall in the camera's view. lumap \
                          reads faint stripes too, but for more detail move the camera closer or \
                          turn the projector's brightness up."
                .into(),
            Self::Blocked(area) => format!(
                "The {area} of the projection sends no light back to the camera. If something \
                 is in the way, move it or step out of the light. If something dark stands \
                 there (black furniture, an open doorway), carry on: the scan reads round it."
            ),
            Self::Washed(share) => format!(
                "Daylight washes out about {:.0}% of what the projector lights: the pale surfaces there will not read. Close the curtains or scan after dark, or scan anyway: darker and shaded surfaces will read.",
                share * 100.0
            ),
            Self::Burnt(share) => format!(
                "The projector's light comes out pure white over about {:.0}% of what it lights, \
                 so nothing can be read there. Turn the camera's exposure down, or put a lamp on \
                 so that the camera turns it down itself.",
                share * 100.0
            ),
            Self::Overlit(share) => format!(
                "The room's own light comes out pure white over about {:.0}% of the place the \
                 projector lights, so nothing can be read there. Close the curtain or switch \
                 the lamp off, or turn the camera's exposure down.",
                share * 100.0
            ),
            Self::Far(share) => format!(
                "Come closer: the light fills only {:.0}% of the picture, so edges come out \
                 coarse. Move the camera closer, or zoom in, until the light fills most of the \
                 picture.",
                share * 100.0
            ),
            Self::Bars(found) => found.advice(),
        }
    }

    /// True when a scan stops before the stripes to say it. Being far off never stops one.
    pub fn pauses(&self) -> bool {
        !matches!(self, Self::Far(_))
    }

    /// True when scanning anyway would surely fail (rather than lose a little).
    pub fn is_blocking(&self) -> bool {
        matches!(self, Self::Blind)
    }
}

fn join(words: &[&str]) -> String {
    match words {
        [] => String::new(),
        [one] => (*one).to_string(),
        [rest @ .., last] => format!("{} and {last}", rest.join(", ")),
    }
}

/// What the check found.
#[derive(Debug, Clone, PartialEq)]
pub struct Framing {
    /// Problems, worst first; empty when the view is good.
    pub problems: Vec<Problem>,
    /// Where the projector's light lands: 255 inside, 0 outside, camera resolution.
    pub footprint: Gray,
    /// Its bounds in camera pixels: left, top, right, bottom (empty when blind).
    pub bounds: Option<[u32; 4]>,
    /// Share of the camera's picture it covers.
    pub coverage: f64,
    /// How bright the room is next to the projector's own light, inside the projection: the
    /// typical brightness with the projector black over its typical brightening when white.
    /// 0 is a dark room; around 1 or more, room light rivals the projector.
    pub room_light: f64,
}

impl Framing {
    /// How the room's light compares with the projector's, for the scan sheet to say.
    pub fn light(&self) -> Light {
        if self.room_light >= BRIGHT_ROOM {
            Light::Bright
        } else if self.room_light >= LIT_ROOM {
            Light::Lit
        } else {
            Light::Dark
        }
    }

    /// True when nothing in the view should stop a scan (coming closer may still help).
    pub fn good(&self) -> bool {
        !self.problems.iter().any(Problem::pauses)
    }

    /// The share of what the projector lights that its own light burns, when that is too much.
    pub fn burnt(&self) -> Option<f64> {
        self.problems.iter().find_map(|p| match p {
            Problem::Burnt(share) => Some(*share),
            _ => None,
        })
    }

    /// What to do when the camera is far off, in words.
    pub fn far(&self) -> Option<String> {
        self.problems
            .iter()
            .find(|p| matches!(p, Problem::Far(_)))
            .map(Problem::advice)
    }

    /// What to do about black bars in the camera's picture, in words.
    pub fn bars(&self) -> Option<String> {
        self.problems
            .iter()
            .find(|p| matches!(p, Problem::Bars(_)))
            .map(Problem::advice)
    }

    /// True when the projector's light hardly shows, or not at all.
    pub fn faint(&self) -> bool {
        self.problems
            .iter()
            .any(|p| matches!(p, Problem::Blind | Problem::Dim))
    }
}

/// The room's light next to the projector's.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Light {
    /// The projector's light is most of what the camera sees.
    Dark,
    /// Room light is there, but the projector clearly outshines it.
    Lit,
    /// Room light rivals the projector.
    Bright,
}

/// `room_light` from which a room counts as lit.
const LIT_ROOM: f64 = 0.25;
/// `room_light` from which room light rivals the projector.
const BRIGHT_ROOM: f64 = 1.0;

/// Share of the picture's width or height counted as touching an edge.
const EDGE_BAND: f64 = 0.015;
/// Share of the projection's side that must touch an edge to count as cut off.
const EDGE_TOUCH: f64 = 0.15;
/// Smaller than this share of the picture is too small to scan well.
const SMALL: f64 = 0.04;
/// Typical white-minus-black brightness below which the projector is drowned out.
const DIM: u8 = 28;
/// Share of the projection's outline that may be dark inside before it counts as blocked.
const HOLES: f64 = 0.06;

/// A camera level from which a place is burnt: pure white, with nothing left to read.
pub const BURNT: u8 = 250;
/// Share of what the projector lights that may be burnt before it is a problem. Glossy things
/// burn a little in every scan, a good one too.
pub const BURNT_SHARE: f64 = 0.15;
/// A burnt place this bright with the projector black is burnt by the room.
const ROOM_BURNS: u8 = 200;
/// Share of the projection's place that is pure white with the projector black too before the
/// room is what burns it. A television or a lamp in the light is less.
const ROOM_SHARE: f64 = 0.25;
/// Less of the picture than this is far off...
const FAR: f64 = 0.30;
/// ...unless the light already spans this much of its width or height: then there is no coming
/// closer without cutting it off.
const FAR_SPAN: f64 = 0.7;

/// Whose light burns the picture, and over how much of the place the projector lights, from the
/// photos as they were taken. The projection is `footprint`, inside `bounds`; a bright place
/// that the projector only just makes pure white is its place too, though it gains too little
/// to be in the footprint.
fn burning(
    white: &Gray,
    black: &Gray,
    footprint: &Gray,
    [x0, y0, x1, y1]: [u32; 4],
) -> Option<Problem> {
    let (mut lit, mut burnt, mut by_room, mut always) = (0usize, 0usize, 0usize, 0usize);
    for y in 0..white.height {
        for x in 0..white.width {
            let (w, b) = (white.get(x, y), black.get(x, y));
            let inside = (x0..=x1).contains(&x) && (y0..=y1).contains(&y);
            if footprint.get(x, y) > 0 {
                lit += 1;
                burnt += usize::from(w >= BURNT);
                by_room += usize::from(w >= BURNT && b >= ROOM_BURNS);
            } else {
                let tipped = (ROOM_BURNS..=BURNT - 6).contains(&b);
                always += usize::from(w >= BURNT && (tipped || (inside && b >= BURNT)));
            }
        }
    }
    let share = burnt as f64 / lit.max(1) as f64;
    let room = (by_room + always) as f64 / (lit + always).max(1) as f64;
    if room >= ROOM_SHARE {
        Some(Problem::Overlit(room))
    } else if share < BURNT_SHARE {
        None
    } else if by_room * 2 > burnt {
        Some(Problem::Overlit(share))
    } else {
        Some(Problem::Burnt(share))
    }
}

/// The room's light burning most of the picture with the projector black: nothing the projector
/// adds can show.
fn swamped(black: &Gray) -> Option<Problem> {
    let burnt = black.data.iter().filter(|&&v| v >= BURNT).count();
    let share = burnt as f64 / black.data.len().max(1) as f64;
    (share >= 0.5).then_some(Problem::Overlit(share))
}

/// Checks a camera's framing from its photos of the projector white and black.
/// When an unlit anchor is present, `white` is normalized against `black` in `f32` first so an
/// exposure shift between the two photos does not make the projector look blind or dim.
pub fn check(white: &Gray, black: &Gray) -> Framing {
    let g_white = crate::exposure::anchor_white_gain(white, black).unwrap_or(1.0);
    check_with_gains(white, black, g_white, 1.0)
}

/// Checks framing using explicit relative exposure gains `(white_gain, black_gain)` divided in
/// `f32`, while testing highlight clipping on raw `white`.
pub fn check_with_gains(white: &Gray, black: &Gray, white_gain: f64, black_gain: f64) -> Framing {
    let found_bars = bars(white, black);
    let mut found = the_light(white, black, white_gain, black_gain);
    if let Some(b) = found_bars {
        // Gaps explained by the black bars must not be reported as something blocking the light.
        found.problems.retain(|p| !matches!(p, Problem::Blocked(_)));
        found.problems.insert(0, Problem::Bars(b));
    }
    found
}

/// Where the projector's light lands, and what is wrong with it.
#[allow(clippy::too_many_lines)]
fn the_light(white: &Gray, black: &Gray, white_gain: f64, black_gain: f64) -> Framing {
    let (w, h) = (white.width, white.height);
    let empty = Framing {
        problems: vec![Problem::Blind],
        footprint: Gray::new(w, h),
        bounds: None,
        coverage: 0.0,
        room_light: 0.0,
    };
    if w == 0 || h == 0 || black.width != w || black.height != h {
        return empty;
    }
    let white_f = crate::exposure::divide_f32(white, white_gain);
    let black_f = crate::exposure::divide_f32(black, black_gain);
    let diff: Vec<f32> = white_f
        .iter()
        .zip(&black_f)
        .map(|(a, b)| (*a - *b).max(0.0))
        .collect();
    let mut sorted = diff.clone();
    sorted.sort_by(f32::total_cmp);
    let p99 = sorted[sorted.len() * 99 / 100];
    if p99 < 15.0 {
        let problems = swamped(black).into_iter().chain([Problem::Blind]).collect();
        return Framing { problems, ..empty };
    }
    let threshold = (f64::from(p99) * 0.35).max(12.0) as f32;
    let mut footprint = Gray::new(w, h);
    let mut lit = 0usize;
    for (i, d) in diff.iter().enumerate() {
        if *d >= threshold {
            footprint.data[i] = 255;
            lit += 1;
        }
    }
    let footprint = main_patches(&clean(&footprint));
    let lit_now = footprint.data.iter().filter(|&&v| v > 0).count();
    let coverage = lit_now as f64 / (w as usize * h as usize) as f64;
    if lit_now < (w as usize * h as usize) / 500 || lit == 0 {
        return Framing { footprint, ..empty };
    }
    let (mut x0, mut y0, mut x1, mut y1) = (w, h, 0, 0);
    for y in 0..h {
        for x in 0..w {
            if footprint.get(x, y) > 0 {
                x0 = x0.min(x);
                y0 = y0.min(y);
                x1 = x1.max(x);
                y1 = y1.max(y);
            }
        }
    }
    let mut problems = Vec::new();
    // Cut off: a long stretch of the footprint lies against an edge of the picture.
    let band_x = ((f64::from(w) * EDGE_BAND).ceil() as u32).max(1);
    let band_y = ((f64::from(h) * EDGE_BAND).ceil() as u32).max(1);
    let touching = |xs: std::ops::Range<u32>, ys: std::ops::Range<u32>, along_x: bool| {
        let mut hits = std::collections::BTreeSet::new();
        for y in ys.clone() {
            for x in xs.clone() {
                if footprint.get(x, y) > 0 {
                    hits.insert(if along_x { x } else { y });
                }
            }
        }
        hits.len()
    };
    let span_x = f64::from(x1 - x0 + 1);
    let span_y = f64::from(y1 - y0 + 1);
    let mut cut = Vec::new();
    if touching(0..band_x, 0..h, false) as f64 > span_y * EDGE_TOUCH {
        cut.push(Side::Left);
    }
    if touching(w - band_x..w, 0..h, false) as f64 > span_y * EDGE_TOUCH {
        cut.push(Side::Right);
    }
    if touching(0..w, 0..band_y, true) as f64 > span_x * EDGE_TOUCH {
        cut.push(Side::Top);
    }
    if touching(0..w, h - band_y..h, true) as f64 > span_x * EDGE_TOUCH {
        cut.push(Side::Bottom);
    }
    if !cut.is_empty() {
        problems.push(Problem::CutOff(cut));
    }
    // Blocked: dark gaps inside the projection, row by row. (Something covering a corner
    // reads as a smaller projection; telling the two apart needs the projector's shape.)
    let mut inside = 0usize;
    let mut holes = [0usize; 9];
    for y in y0..=y1 {
        let row: Vec<u32> = (x0..=x1).filter(|&x| footprint.get(x, y) > 0).collect();
        let (Some(&first), Some(&last)) = (row.first(), row.last()) else {
            continue;
        };
        for x in first..=last {
            inside += 1;
            if footprint.get(x, y) == 0 {
                let gx = ((x - x0) * 3 / (x1 - x0 + 1)).min(2) as usize;
                let gy = ((y - y0) * 3 / (y1 - y0 + 1)).min(2) as usize;
                holes[gy * 3 + gx] += 1;
            }
        }
    }
    let hidden: usize = holes.iter().sum();
    if inside > 0 && hidden as f64 / inside as f64 > HOLES {
        let worst = holes
            .iter()
            .enumerate()
            .max_by_key(|(_, n)| **n)
            .map_or(4, |(i, _)| i);
        let area = [
            "top left",
            "top",
            "top right",
            "left side",
            "middle",
            "right side",
            "bottom left",
            "bottom",
            "bottom right",
        ][worst];
        problems.push(Problem::Blocked(area));
    }
    if coverage < SMALL {
        problems.push(Problem::Small(coverage));
    }
    // Washed out: pixels the projector brightens a little over strong room light, against
    // those it lights clearly. They lie wherever pale paint is, the projection's edges too
    // (its bounds are set by what it lights clearly), and the projector's own small gain
    // tells them from the room outside its light.
    let (mut washed, mut clear) = (0usize, 0usize);
    for (i, f) in footprint.data.iter().enumerate() {
        if *f > 0 {
            clear += 1;
        } else if crate::trouble::washed_f32(white_f[i], black_f[i], white.data[i]) {
            washed += 1;
        }
    }
    let washed_share = washed as f64 / (washed + clear).max(1) as f64;
    if washed_share >= WASHED_WARN {
        problems.push(Problem::Washed(washed_share));
    }
    // Dim: the typical brightening inside the footprint.
    let mut inside_diff: Vec<f32> = diff
        .iter()
        .zip(&footprint.data)
        .filter(|(_, f)| **f > 0)
        .map(|(d, _)| *d)
        .collect();
    inside_diff.sort_by(f32::total_cmp);
    let brightening = inside_diff.get(inside_diff.len() / 2).copied();
    if brightening.is_some_and(|m| m < f32::from(DIM)) {
        problems.push(Problem::Dim);
    }
    let mut inside_black: Vec<f32> = black_f
        .iter()
        .zip(&footprint.data)
        .filter(|(_, f)| **f > 0)
        .map(|(b, _)| *b)
        .collect();
    inside_black.sort_by(f32::total_cmp);
    let room = inside_black
        .get(inside_black.len() / 2)
        .copied()
        .unwrap_or(0.0);
    let room_light = f64::from(room) / f64::from(brightening.unwrap_or(0.0).max(1.0));
    if let Some(burn) = burning(white, black, &footprint, [x0, y0, x1, y1]) {
        // Burnt or overlit light spoils the reading even when the wall also reaches an edge.
        problems.insert(0, burn);
    }
    let spans = span_x >= f64::from(w) * FAR_SPAN || span_y >= f64::from(h) * FAR_SPAN;
    let judged = problems.iter().any(|p| {
        matches!(
            p,
            Problem::CutOff(_) | Problem::Small(_) | Problem::Washed(_) | Problem::Overlit(_)
        )
    });
    if coverage < FAR && !spans && !judged {
        problems.push(Problem::Far(coverage));
    }
    Framing {
        problems,
        footprint,
        bounds: Some([x0, y0, x1, y1]),
        coverage,
        room_light,
    }
}

/// The share of the projection that room light may wash out before the check says so.
const WASHED_WARN: f64 = 0.15;

/// A lit patch smaller than this share of the largest one is not the projection: a television
/// or a window that changed between the two photos, or a glint of bounced light.
const STRAY: f64 = 0.05;

/// Keeps the projection itself: the largest lit patch and any other at least a twentieth of
/// its size (something standing in the light can split the projection in two).
fn main_patches(mask: &Gray) -> Gray {
    let (w, h) = (mask.width as usize, mask.height as usize);
    let mut label = vec![0u32; w * h];
    let mut sizes = vec![0usize];
    let mut stack = Vec::new();
    for start in 0..w * h {
        if mask.data[start] == 0 || label[start] != 0 {
            continue;
        }
        let id = sizes.len() as u32;
        sizes.push(0);
        label[start] = id;
        stack.push(start);
        while let Some(i) = stack.pop() {
            sizes[id as usize] += 1;
            let (x, y) = (i % w, i / w);
            let mut visit = |j: usize| {
                if mask.data[j] > 0 && label[j] == 0 {
                    label[j] = id;
                    stack.push(j);
                }
            };
            if x > 0 {
                visit(i - 1);
            }
            if x + 1 < w {
                visit(i + 1);
            }
            if y > 0 {
                visit(i - w);
            }
            if y + 1 < h {
                visit(i + w);
            }
        }
    }
    let largest = sizes.iter().copied().max().unwrap_or(0);
    let keep = (largest as f64 * STRAY).max(1.0);
    Gray {
        width: mask.width,
        height: mask.height,
        data: label
            .iter()
            .map(|&l| {
                if l > 0 && sizes[l as usize] as f64 >= keep {
                    255
                } else {
                    0
                }
            })
            .collect(),
    }
}

/// Removes specks (lit pixels with few lit neighbours) and fills pinholes.
fn clean(mask: &Gray) -> Gray {
    let count = |x: u32, y: u32| {
        let mut n = 0;
        for dy in -1i64..=1 {
            for dx in -1i64..=1 {
                if mask.at(i64::from(x) + dx, i64::from(y) + dy) > 0 {
                    n += 1;
                }
            }
        }
        n
    };
    Gray::from_fn(mask.width, mask.height, |x, y| {
        let n = count(x, y);
        if (mask.get(x, y) > 0 && n >= 4) || n >= 7 {
            255
        } else {
            0
        }
    })
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;

    /// A camera picture with the projector lighting `rect` (left, top, right, bottom), and a
    /// dark patch over `hole` when given.
    fn scene(rect: [u32; 4], hole: Option<[u32; 4]>, lift: u8) -> (Gray, Gray) {
        let inside = |r: [u32; 4], x: u32, y: u32| x >= r[0] && x < r[2] && y >= r[1] && y < r[3];
        let white = Gray::from_fn(160, 90, |x, y| {
            let blocked = hole.is_some_and(|h| inside(h, x, y));
            if inside(rect, x, y) && !blocked {
                20 + lift
            } else {
                20
            }
        });
        (white, Gray::from_fn(160, 90, |_, _| 20))
    }

    #[test]
    fn a_good_view_has_no_problems() {
        let (w, b) = scene([30, 15, 130, 75], None, 150);
        let f = check(&w, &b);
        assert!(f.problems.is_empty(), "{:?}", f.problems);
        assert_eq!(f.bounds, Some([30, 15, 129, 74]));
        assert!(f.coverage > 0.3);
    }

    #[test]
    fn a_television_beside_the_projection_is_not_part_of_it() {
        // The projection, and a small patch that happened to be brighter in the white photo.
        let (mut w, b) = scene([60, 15, 140, 75], None, 150);
        for y in 30..38 {
            for x in 5..15 {
                w.set(x, y, 140);
            }
        }
        let f = check(&w, &b);
        assert_eq!(f.bounds, Some([60, 15, 139, 74]));
        assert!(f.problems.is_empty(), "{:?}", f.problems);
        assert_eq!(f.footprint.get(10, 34), 0);
        // Something standing in the light splits the projection: both halves are still it.
        let (w, b) = scene([20, 15, 140, 75], Some([70, 0, 90, 90]), 150);
        let f = check(&w, &b);
        assert_eq!(f.bounds, Some([20, 15, 139, 74]));
    }

    #[test]
    fn each_problem_is_found_and_explained() {
        let (w, b) = scene([0, 0, 0, 0], None, 0);
        assert_eq!(check(&w, &b).problems, vec![Problem::Blind]);
        let (w, b) = scene([0, 20, 100, 70], None, 150);
        assert!(matches!(&check(&w, &b).problems[0], Problem::CutOff(s) if s == &vec![Side::Left]));
        let (w, b) = scene([60, 0, 160, 90], None, 150);
        assert!(
            matches!(&check(&w, &b).problems[0], Problem::CutOff(s) if s.len() == 3),
            "right, top and bottom"
        );
        let (w, b) = scene([70, 40, 85, 50], None, 150);
        assert!(check(&w, &b)
            .problems
            .iter()
            .any(|p| matches!(p, Problem::Small(_))));
        let (w, b) = scene([30, 15, 130, 75], Some([60, 30, 90, 55]), 150);
        assert_eq!(check(&w, &b).problems, vec![Problem::Blocked("middle")]);
        let (w, b) = scene([30, 15, 130, 75], None, 22);
        assert_eq!(check(&w, &b).problems, vec![Problem::Dim]);
        for p in [
            Problem::Blind,
            Problem::CutOff(vec![Side::Top, Side::Right]),
            Problem::Small(0.02),
            Problem::Dim,
            Problem::Blocked("top"),
        ] {
            assert!(!p.advice().is_empty());
        }
        assert!(Problem::CutOff(vec![Side::Top, Side::Right])
            .advice()
            .contains("top and right"));
        assert!(Problem::Blind.is_blocking() && !Problem::Dim.is_blocking());
        let mismatched = check(&Gray::new(4, 4), &Gray::new(2, 2));
        assert_eq!(mismatched.problems, vec![Problem::Blind]);
    }

    /// Paints `rect` of `photo` at `level`.
    fn paint(photo: &mut Gray, rect: [u32; 4], level: u8) {
        for y in rect[1]..rect[3] {
            for x in rect[0]..rect[2] {
                photo.set(x, y, level);
            }
        }
    }

    #[test]
    fn a_projection_that_comes_out_pure_white_is_burnt() {
        // 60 of the projection's 100 columns are pure white.
        let (mut w, b) = scene([30, 15, 130, 75], None, 150);
        paint(&mut w, [30, 15, 90, 75], 255);
        let f = check(&w, &b);
        assert_eq!(f.problems, vec![Problem::Burnt(0.6)]);
        assert_eq!(f.burnt(), Some(0.6));
        assert!(!f.good() && !Problem::Burnt(0.6).is_blocking());
        let said = Problem::Burnt(0.6).advice();
        assert!(said.contains("projector's light") && said.contains("60%"));
        // A glossy thing burns a twentieth of every scan.
        let (mut w, b) = scene([30, 15, 130, 75], None, 150);
        paint(&mut w, [30, 15, 35, 75], 255);
        let f = check(&w, &b);
        assert!(f.problems.is_empty(), "{:?}", f.problems);
        assert!(f.good());
    }

    #[test]
    fn a_television_or_a_lamp_in_view_is_not_burnt() {
        // Pure white in both photos: a television beside the light, a lamp in it.
        for bright in [[2, 20, 24, 60], [60, 40, 66, 46]] {
            let (mut w, mut b) = scene([30, 15, 130, 75], None, 150);
            paint(&mut w, bright, 255);
            paint(&mut b, bright, 255);
            let f = check(&w, &b);
            assert!(f.problems.is_empty(), "{bright:?}: {:?}", f.problems);
        }
    }

    #[test]
    fn the_room_burning_the_picture_is_told_from_the_projector_doing_it() {
        // Daylight has the left half of the projection at 210 before the projector adds to it.
        let (mut w, mut b) = scene([30, 15, 130, 75], None, 150);
        paint(&mut w, [30, 15, 80, 75], 255);
        paint(&mut b, [30, 15, 80, 75], 210);
        let f = check(&w, &b);
        assert!(f.burnt().is_none(), "{:?}", f.problems);
        assert!(
            f.problems.iter().any(|p| matches!(p, Problem::Overlit(_))),
            "{:?}",
            f.problems
        );
        assert!(Problem::Overlit(0.5).advice().contains("curtain"));
        // A room pure white all over: the projector does not show, and why is said first.
        let all = Gray::from_fn(160, 90, |_, _| 255);
        let f = check(&all, &all);
        assert_eq!(f.problems, vec![Problem::Overlit(1.0), Problem::Blind]);
    }

    #[test]
    fn a_far_camera_is_told_to_come_closer_and_never_stopped() {
        // 48 by 30 of 160 by 90: a tenth of the picture.
        let (w, b) = scene([56, 30, 104, 60], None, 150);
        let f = check(&w, &b);
        assert_eq!(f.problems, vec![Problem::Far(0.1)]);
        assert!(f.good());
        assert!(f.far().is_some_and(|a| a.starts_with("Come closer")));
        // Well framed, or a wide strip that already spans the picture: nothing to do.
        for rect in [[30, 15, 130, 75], [20, 35, 140, 60]] {
            let (w, b) = scene(rect, None, 150);
            let f = check(&w, &b);
            assert_eq!(f.far(), None, "{rect:?}");
            assert!(f.problems.is_empty(), "{rect:?}: {:?}", f.problems);
        }
    }

    #[test]
    fn room_light_is_measured_against_the_projector() {
        let footprint = |v: u8| {
            Gray::from_fn(100, 60, |x, y| {
                if (20..80).contains(&x) && (15..45).contains(&y) {
                    v
                } else {
                    0
                }
            })
        };
        // Dark room: black is black, white brightens a lot.
        let dark = check(&footprint(200), &Gray::new(100, 60));
        assert_eq!(dark.light(), Light::Dark);
        // Lights on: the wall is already bright with the projector black.
        let lit_black = Gray::from_fn(100, 60, |_, _| 90);
        let lit_white = Gray::from_fn(100, 60, |x, y| {
            if (20..80).contains(&x) && (15..45).contains(&y) {
                160
            } else {
                90
            }
        });
        let lit = check(&lit_white, &lit_black);
        assert!(lit.room_light > 1.0, "{}", lit.room_light);
        assert_eq!(lit.light(), Light::Bright);
        assert_eq!(
            check(&Gray::new(100, 60), &Gray::new(100, 60)).room_light,
            0.0
        );
    }

    #[test]
    fn daylight_on_pale_paint_is_said_before_the_stripes() {
        // A daylit room at 150 with the projector black. The projector lights x 30..130:
        // the dark half of it (x < 80) gains 80, the pale half gains 8.
        let white = Gray::from_fn(160, 90, |x, y| {
            let lit = (30..130).contains(&x) && (15..75).contains(&y);
            match (lit, x < 80) {
                (true, true) => 60 + 80,
                (true, false) => 150 + 8,
                (false, _) => 150,
            }
        });
        let black = Gray::from_fn(160, 90, |x, y| {
            if (30..80).contains(&x) && (15..75).contains(&y) {
                60
            } else {
                150
            }
        });
        let f = check(&white, &black);
        let share = f
            .problems
            .iter()
            .find_map(|p| match p {
                Problem::Washed(share) => Some(*share),
                _ => None,
            })
            .unwrap_or_default();
        assert!((0.4..0.6).contains(&share), "{share}");
        let advice = Problem::Washed(share).advice();
        assert!(
            advice.contains("curtains") && advice.contains("50%"),
            "{advice}"
        );
        assert!(!Problem::Washed(share).is_blocking());
        // A dark room is never washed out.
        let (w, b) = scene([30, 15, 130, 75], None, 150);
        assert!(!check(&w, &b)
            .problems
            .iter()
            .any(|p| matches!(p, Problem::Washed(_))));
    }

    #[test]
    fn real_fault_comes_first_for_upright_burnt_blocked_and_cut_off_photos() {
        // Upright phone with a dark gap inside the light: bars lead and Blocked is suppressed.
        let wall = |x: u32, y: u32| 60 + ((x * 7 + y * 3) % 40) as u8;
        let black = Gray::from_fn(320, 180, |x, y| {
            if (110..210).contains(&x) {
                wall(x, y)
            } else {
                2
            }
        });
        let white = Gray::from_fn(320, 180, |x, y| {
            let lit = (118..202).contains(&x) && (30..150).contains(&y);
            let hole = (145..175).contains(&x) && (75..105).contains(&y);
            match ((110..210).contains(&x), lit && !hole) {
                (true, true) => wall(x, y).saturating_add(110),
                (true, false) => wall(x, y),
                (false, _) => 3,
            }
        });
        let upright = check(&white, &black);
        assert!(
            matches!(upright.problems.first(), Some(Problem::Bars(b)) if b.upright),
            "{:?}",
            upright.problems
        );
        assert!(
            !upright
                .problems
                .iter()
                .any(|p| matches!(p, Problem::Blocked(_))),
            "{:?}",
            upright.problems
        );
        assert_eq!(
            upright.problems[0].advice(),
            "The camera's picture is upright. Turn the phone on its side."
        );
        assert!(upright.problems[0].pauses() && !upright.problems[0].is_blocking());

        // Burnt wall that also reaches the left edge: Burnt is reported before CutOff.
        let (mut bw, bb) = scene([0, 15, 110, 75], None, 150);
        paint(&mut bw, [0, 15, 90, 75], 255);
        let burnt = check(&bw, &bb);
        assert!(
            matches!(burnt.problems.first(), Some(Problem::Burnt(_))),
            "{:?}",
            burnt.problems
        );
        assert!(
            burnt
                .problems
                .iter()
                .any(|p| matches!(p, Problem::CutOff(_))),
            "{:?}",
            burnt.problems
        );

        // Really blocked view (no bars, not burnt): Blocked is first.
        let (mw, mb) = scene([30, 15, 130, 75], Some([60, 30, 90, 55]), 150);
        let blocked = check(&mw, &mb);
        assert!(matches!(
            blocked.problems.first(),
            Some(Problem::Blocked(_))
        ));

        // Really cut-off view (no bars, not burnt): CutOff is first.
        let (cw, cb) = scene([0, 20, 100, 70], None, 150);
        let cut = check(&cw, &cb);
        assert!(matches!(cut.problems.first(), Some(Problem::CutOff(_))));
    }
}
