//! What the effects that live on the room's lines share (Trace the room, Kintsugi, Relief
//! contours, Tesla arcs and Letters): the room's lines at their true width, a figure of lines
//! for a wall that has none, what was heard and pulled this frame, and shades of one tint.
//!
//! A scan's depth steps are read in blocks as wide as its spacing, so drawn as they come they
//! are bars beside the edge they belong to. Here a step the scan has an edge for is that edge,
//! and one it has none for is a line one pixel wide.

#![allow(clippy::nonminimal_bool, clippy::needless_range_loop)]
use super::light_kit::{fits, unit, Drive, Rng};
use crate::image::Gray;
use crate::room_fields::{distance, RoomFields};

/// A depth step this near an edge (a share of the frame's shorter side) is that edge.
const SAME_EDGE: f32 = 1.0 / 24.0;
/// A depth step this near the border of the frame is where the picture ends.
const BORDER: f32 = 1.0 / 24.0;

/// Draws a figure of lines for a wall that has none.
pub(crate) type Figure = fn(u32, u32, &mut Rng) -> Gray;

/// The room's lines: `fields` with only what light on edges reads in it, each depth step thinned
/// to a line or left to the edge beside it. With no line in the room, those of `figure`; the
/// second value says whether it came to that.
pub(crate) fn room_lines(fields: &RoomFields, figure: Figure, seed: u32) -> (RoomFields, bool) {
    let (w, h) = (fields.width, fields.height);
    let mut mask = Gray::new(w, h);
    if fits(fields, w, h) {
        let short = w.min(h) as f32;
        let (near, rim) = (short * SAME_EDGE, (short * BORDER) as u32);
        for y in 0..h {
            for x in 0..w {
                let inside = x >= rim && y >= rim && x + rim < w && y + rim < h;
                let step = inside && fields.steps_proj.get(x, y) > 0.5;
                if step && fields.edge_dt.get(x, y) > near {
                    mask.set(x, y, 255);
                }
            }
        }
        thin(&mut mask);
        for (m, d) in mask.data.iter_mut().zip(&fields.edge_dt.data) {
            if *d < 0.5 {
                *m = 255;
            }
        }
    }
    let bare = mask.data.iter().all(|m| *m == 0);
    if bare {
        mask = figure(w, h, &mut Rng::new(seed));
    }
    let lines = RoomFields {
        width: w,
        height: h,
        edge_dt: distance(&mask).dt,
        ..RoomFields::default()
    };
    (lines, bare)
}

/// Wears every shape in `mask` down to a line one pixel wide that still joins what it joined
/// (Zhang and Suen's thinning).
fn thin(mask: &mut Gray) {
    let mut marks: Vec<usize> = (0..mask.data.len()).filter(|i| mask.data[*i] > 0).collect();
    loop {
        let mut worn = false;
        for second in [false, true] {
            let gone: Vec<usize> = marks
                .iter()
                .copied()
                .filter(|i| on_the_rim(mask, *i, second))
                .collect();
            worn |= !gone.is_empty();
            for i in gone {
                mask.data[i] = 0;
            }
            marks.retain(|i| mask.data[*i] > 0);
        }
        if !worn {
            break;
        }
    }
}

/// Whether marked pixel `i` may go without breaking its shape or shortening a line.
fn on_the_rim(mask: &Gray, i: usize, second: bool) -> bool {
    let (w, h) = (i64::from(mask.width), i64::from(mask.height));
    let (x, y) = (i as i64 % w, i as i64 / w);
    let on = |(dx, dy): (i64, i64)| {
        let (px, py) = (x + dx, y + dy);
        px >= 0 && py >= 0 && px < w && py < h && mask.data[(py * w + px) as usize] > 0
    };
    // Round from the top, clockwise.
    let round = [
        (0, -1),
        (1, -1),
        (1, 0),
        (1, 1),
        (0, 1),
        (-1, 1),
        (-1, 0),
        (-1, -1),
    ]
    .map(on);
    let count = round.iter().filter(|v| **v).count();
    let turns = (0..8).filter(|k| !round[*k] && round[(k + 1) % 8]).count();
    if !(2..=6).contains(&count) || turns != 1 {
        return false;
    }
    let (up, right, down, left) = (round[0], round[2], round[4], round[6]);
    if second {
        !(up && right && left) && !(up && down && left)
    } else {
        !(up && right && down) && !(right && down && left)
    }
}

/// Marks the straight line from `a` to `b`.
fn stroke(mask: &mut Gray, a: [f32; 2], b: [f32; 2]) {
    let steps = (b[0] - a[0]).abs().max((b[1] - a[1]).abs()).ceil().max(1.0) as usize;
    for k in 0..=steps {
        let t = k as f32 / steps as f32;
        let (x, y) = (a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t);
        if x >= 0.0 && y >= 0.0 && x < mask.width as f32 && y < mask.height as f32 {
            mask.set(x as u32, y as u32, 255);
        }
    }
}

/// How many cracks run from the middle of [`cracks`].
const RAYS: usize = 9;

/// The cracks of a broken bowl, as mended with gold: jagged lines out from one blow to the
/// border, some forked, joined by pieces of two rings.
pub(crate) fn cracks(w: u32, h: u32, rng: &mut Rng) -> Gray {
    let mut mask = Gray::new(w, h);
    let short = w.min(h) as f32;
    let blow = [
        w as f32 * (0.42 + 0.1 * rng.unit()),
        h as f32 * (0.42 + 0.1 * rng.unit()),
    ];
    let leg = short / 11.0;
    let far = w as f32 + h as f32;
    // Where each crack is after its third and its sixth leg: what the rings join.
    let mut joints = [[blow; 2]; RAYS];
    for (ray, joint) in joints.iter_mut().enumerate() {
        let mut heading = (ray as f32 + 0.6 * rng.unit()) * std::f32::consts::TAU / RAYS as f32;
        let mut at = blow;
        for k in 0..(far / leg) as usize {
            heading += 0.32 * rng.signed();
            let next = [at[0] + leg * heading.cos(), at[1] + leg * heading.sin()];
            stroke(&mut mask, at, next);
            at = next;
            if k == 2 {
                joint[0] = at;
            } else if k == 5 {
                joint[1] = at;
            }
            if k > 2 && rng.unit() < 0.2 {
                let mut side = heading + if rng.unit() < 0.5 { 0.8 } else { -0.8 };
                let mut tip = at;
                for _ in 0..3 {
                    side += 0.3 * rng.signed();
                    let end = [tip[0] + leg * side.cos(), tip[1] + leg * side.sin()];
                    stroke(&mut mask, tip, end);
                    tip = end;
                }
            }
        }
    }
    for ring in 0..2 {
        for ray in 0..RAYS {
            if rng.unit() < 0.75 {
                stroke(&mut mask, joints[ray][ring], joints[(ray + 1) % RAYS][ring]);
            }
        }
    }
    mask
}

/// The tracks of a circuit board, the same on the left and the right: straight runs that turn
/// by an eighth of a circle, well inside the frame.
pub(crate) fn circuit(w: u32, h: u32, rng: &mut Rng) -> Gray {
    const WAYS: [[f32; 2]; 8] = [
        [1.0, 0.0],
        [1.0, 1.0],
        [0.0, 1.0],
        [-1.0, 1.0],
        [-1.0, 0.0],
        [-1.0, -1.0],
        [0.0, -1.0],
        [1.0, -1.0],
    ];
    let mut mask = Gray::new(w, h);
    let cell = (w.min(h) as f32 / 12.0).max(3.0);
    let (cols, rows) = ((w as f32 / cell / 2.0).floor(), (h as f32 / cell).floor());
    let inside = |p: [f32; 2]| p[0] >= 1.0 && p[0] <= cols && p[1] >= 1.0 && p[1] <= rows - 1.0;
    if !inside([1.0, 1.0]) {
        return mask;
    }
    for _ in 0..9 {
        let mut at = [
            1.0 + (rng.unit() * (cols - 1.0)).floor(),
            1.0 + (rng.unit() * (rows - 2.0).max(0.0)).floor(),
        ];
        let mut way = rng.below(4) * 2;
        for _ in 0..8 {
            let run = 1.0 + (rng.unit() * 4.0).floor();
            let mut end = at;
            for _ in 0..run as usize {
                let next = [end[0] + WAYS[way][0], end[1] + WAYS[way][1]];
                if !inside(next) {
                    break;
                }
                end = next;
            }
            let (a, b) = (at.map(|v| v * cell), end.map(|v| v * cell));
            stroke(&mut mask, a, b);
            let over = w as f32 - 1.0;
            stroke(&mut mask, [over - a[0], a[1]], [over - b[0], b[1]]);
            at = end;
            way = (way + if rng.unit() < 0.5 { 1 } else { 7 }) % 8;
        }
    }
    mask
}

/// The least time between two answers to the beat, in seconds: however fast the music, no
/// more than three flashes a second.
const BEAT_GAP: f32 = 0.34;

/// What came this frame, for an effect to answer.
#[derive(Debug, Clone, Copy, Default)]
pub(crate) struct Heard {
    /// A beat landed.
    pub(crate) beat: bool,
    /// The lamps whose trigger was just pulled: bit `n` is the lamp numbered `n`.
    pub(crate) pulled: u32,
    /// A trigger was pulled, on a lamp in the picture or not.
    pub(crate) any: bool,
}

impl Heard {
    /// Whether the lamp numbered `number` was just pulled.
    pub(crate) fn from(self, number: u8) -> bool {
        self.pulled & bit(number) != 0
    }
}

/// The bit that stands for the lamp numbered `number`.
pub(crate) fn bit(number: u8) -> u32 {
    1u32.checked_shl(u32::from(number)).unwrap_or(0)
}

/// Turns pulses that die away into the one frame each came.
#[derive(Debug, Clone, Copy)]
pub(crate) struct Ears {
    on_beat: bool,
    quiet: f32,
    down: u32,
    any_down: bool,
}

impl Default for Ears {
    fn default() -> Self {
        Self {
            on_beat: false,
            quiet: BEAT_GAP,
            down: 0,
            any_down: false,
        }
    }
}

impl Ears {
    /// Moves on by `dt` seconds and says what came.
    pub(crate) fn step(&mut self, drive: &Drive<'_>, dt: f32) -> Heard {
        // Up over the first, down under the second, so one pulse is one pull.
        let turned = |v: f32, was: bool| if was { v > 0.35 } else { v > 0.6 };
        let mut out = Heard::default();
        self.quiet += dt;
        let over = turned(drive.hit(), self.on_beat);
        if over && !self.on_beat && self.quiet >= BEAT_GAP {
            out.beat = true;
            self.quiet = 0.0;
        }
        self.on_beat = over;
        let mut down = 0;
        let mut hardest = unit(drive.trigger);
        for lamp in drive.lamps.iter() {
            let b = bit(lamp.number);
            hardest = hardest.max(unit(lamp.trigger));
            if turned(unit(lamp.trigger), self.down & b != 0) {
                down |= b;
            }
        }
        out.pulled = down & !self.down;
        self.down = down;
        let any = turned(hardest, self.any_down);
        out.any = out.pulled != 0 || (any && !self.any_down);
        self.any_down = any;
        out
    }
}

/// `rgb` with its hue turned by `turns` of the colour circle: a neighbour of the show's own
/// colour. White and grey stay what they are.
pub(crate) fn turned(rgb: [f32; 3], turns: f32) -> [f32; 3] {
    let (sin, cos) = (turns * std::f32::consts::TAU).sin_cos();
    let (k, s) = ((1.0 - cos) / 3.0, sin * 0.577_35);
    let [r, g, b] = rgb;
    [
        unit(r * (cos + k) + g * (k - s) + b * (k + s)),
        unit(r * (k + s) + g * (cos + k) + b * (k - s)),
        unit(r * (k - s) + g * (k + s) + b * (cos + k)),
    ]
}

/// `a` to `b` by `k`.
pub(crate) fn mixed(a: [f32; 3], b: [f32; 3], k: f32) -> [f32; 3] {
    let k = unit(k);
    std::array::from_fn(|i| a[i] + (b[i] - a[i]) * k)
}

/// A lamp's colour as light on a wall: one whose light bar is off still shows, in `spare`.
pub(crate) fn lamp_tone(rgb: [f32; 3], spare: [f32; 3]) -> [f32; 3] {
    let most = rgb.iter().copied().fold(0.0, f32::max);
    if most < 0.08 {
        return spare;
    }
    rgb.map(|c| unit(c / most).max(0.06))
}

/// How far apart `a` and `b` are.
pub(crate) fn dist(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::super::Lamp;
    use super::*;
    use crate::room_fx::nature::fixture::fields;

    /// Fields 120 by 80 with an edge along row 40, and blocks of depth step 6 pixels tall
    /// beside it and far from it.
    fn room() -> RoomFields {
        let edge = Gray::from_fn(120, 80, |x, y| {
            if y == 40 && (20..100).contains(&x) {
                255
            } else {
                0
            }
        });
        let mut out = fields((120, 80), Some(&edge), None, None, &[]);
        for x in 20..100 {
            for y in (41..44).chain(60..66) {
                out.steps_proj.data[y * 120 + x] = 1.0;
            }
        }
        out
    }

    #[test]
    fn a_step_by_an_edge_is_that_edge_and_one_alone_is_a_line_a_pixel_wide() {
        let (lines, bare) = room_lines(&room(), cracks, 1);
        assert!(!bare);
        let on = |x: u32, y: u32| lines.edge_dt.get(x, y) < 0.5;
        assert!(on(60, 40), "the edge");
        assert!((41..46).all(|y| !on(60, y)), "the bar beside it is gone");
        let line: Vec<u32> = (55..72).filter(|y| on(60, *y)).collect();
        assert_eq!(line.len(), 1, "{line:?}");
        assert!((60..66).contains(&line[0]));
        // It keeps most of its length.
        let long = (0..120).filter(|x| (58..68).any(|y| on(*x, y))).count();
        assert!(long > 70, "{long}");
    }

    #[test]
    fn a_wall_with_no_line_gets_a_figure_the_same_each_time() {
        let blank = fields((160, 90), None, None, None, &[]);
        for figure in [cracks as Figure, circuit] {
            let (a, bare) = room_lines(&blank, figure, 5);
            assert!(bare);
            let count = a.edge_dt.data.iter().filter(|d| **d < 0.5).count();
            assert!(count > 200, "{count} pixels of line");
            assert_eq!(a.edge_dt, room_lines(&blank, figure, 5).0.edge_dt);
            assert_ne!(a.edge_dt, room_lines(&blank, figure, 6).0.edge_dt);
        }
        // Frames too small for a figure never panic.
        for (w, h) in [(0, 0), (1, 1), (3, 200)] {
            for figure in [cracks as Figure, circuit] {
                let _ = figure(w, h, &mut Rng::new(3));
            }
        }
    }

    #[test]
    fn a_pulse_is_heard_once_and_never_more_than_three_times_a_second() {
        let mut ears = Ears::default();
        let lamp = |trigger: f32| Lamp {
            number: 3,
            trigger,
            ..Lamp::default()
        };
        let mut beats = 0;
        for i in 0..60 {
            // A beat every fifth of a second for two seconds.
            let drive = Drive {
                raw_beat: if i % 6 == 0 { 1.0 } else { 0.0 },
                ..Drive::default()
            };
            beats += u32::from(ears.step(&drive, 1.0 / 30.0).beat);
        }
        assert!((4..=6).contains(&beats), "{beats}");
        let mut pulls = 0;
        for i in 0..20 {
            let v = (-f64::from(i) / 7.5).exp() as f32;
            let drive = Drive {
                lamps: [lamp(v)].into_iter().collect(),
                trigger: v,
                ..Drive::default()
            };
            let heard = ears.step(&drive, 1.0 / 30.0);
            assert_eq!(heard.any, heard.from(3));
            assert!(!heard.from(2));
            pulls += u32::from(heard.any);
        }
        assert_eq!(pulls, 1);
        assert_eq!(bit(200), 0);
    }

    #[test]
    fn shades_keep_white_white_and_a_dark_lamp_still_shows() {
        assert!(turned([1.0; 3], 0.3)
            .iter()
            .all(|v| (*v - 1.0).abs() < 1e-5));
        let third = turned([1.0, 0.0, 0.0], 1.0 / 3.0);
        assert!(third[1] > 0.99 && third[0] < 0.01, "{third:?}");
        assert_eq!(lamp_tone([0.0; 3], [0.2, 0.4, 0.6]), [0.2, 0.4, 0.6]);
        assert_eq!(lamp_tone([0.5, 0.0, 0.0], [1.0; 3])[0], 1.0);
        assert_eq!(mixed([0.0; 3], [1.0; 3], 0.5), [0.5; 3]);
        assert_eq!(dist([0.0, 0.0], [3.0, 4.0]), 5.0);
    }
}
