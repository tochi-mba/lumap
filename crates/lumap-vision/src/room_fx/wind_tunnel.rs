//! Wind Tunnel: fine streaks of smoke stream across the room and part round every real thing,
//! as air does round a car in a wind tunnel: squeezed and fast past its sides, slow behind it,
//! with small eddies shed one side after the other.
//!
//! The wind is worked out from the scan, once: the scan's edges, depth steps and what stands
//! proud of the wall round it make the *things* on a small grid ([`COLS`] across), and the
//! stream function of a wind from the left is solved round them, so the air neither enters a
//! thing nor piles up in front of it. The slow air behind a thing and its eddies are laid over
//! that as the smoke goes by.
//!
//! It lights a room with people in it. What is shown never brightens or dims faster than
//! [`RATE`], whatever the smoke, the music or the camera do, and that is by the clock on the
//! wall, not the effect's own, so a show at four times the speed is held to it too. A change
//! of the tint is paid for out of the same [`RATE`]. Nothing is brighter than [`PEAK`], half
//! that on a pale wall.
//!
//! Where the camera shows a person the light goes out at once, and stays out for [`KEEP_OFF`]
//! after the last picture that showed them. With no camera's picture there is nobody to keep
//! dark: the effect cannot know.

use super::fx_kit::{ease_in_out, swell, BigMoments};
use super::light_kit::{allowed, fits, unit, Drive, Rng};
use super::nature::away;
use crate::features::label_regions;
use crate::image::{Gray, Rgba};
use crate::paint::light;
use crate::room_fields::{RoomFields, VecField};

/// The grid the wind is worked out on is at most this many cells across.
const COLS: usize = 160;
/// Seconds an undisturbed streak takes to cross the picture.
const CROSSING: f32 = 9.0;
/// The fastest the air ever goes, against 1 for undisturbed wind.
const FASTEST: f32 = 2.2;
/// The most steps a streak takes in a frame, each at most a cell long.
const MOST_STEPS: f32 = 24.0;

/// How far something stands proud of what is round it to be in the wind's way (see
/// `RoomFields::relief`): half of what counts as a peak there.
const PROUD: f32 = 0.08;
/// A mark on the wall smaller than this many cells each way is a speck, not a thing.
const SPECK: usize = 3;
/// Something taller than this share of the picture is the room itself (a corner, a door
/// frame), not a thing in it: it would stop the wind altogether.
const TALL: f32 = 0.6;
/// Sweeps of the solver, and how far each overshoots: enough for a grid of [`COLS`].
const SWEEPS: usize = 250;
const RELAX: f32 = 1.9;

/// How many things shed a wake, the tallest first.
const BODIES: usize = 8;
/// How much of the wind is missing right behind a thing.
const LEE: f32 = 0.65;
/// An eddy is shed every this many heights of the thing the wind has gone (a Strouhal number
/// of 0.2, what a real one has)...
const EDDIES_APART: f32 = 5.0;
/// ...and drifts at this share of the wind.
const EDDY_PACE: f32 = 0.8;
/// How far behind a thing its wake is felt, in its heights: three eddies.
const WAKE: f32 = 13.0;
/// How fast an eddy turns at its rim, against 1 for the wind.
const EDDY_SPIN: f32 = 0.7;

/// The fastest a pixel may brighten or dim, in shares of full light a second. A flash is up
/// and down again by a tenth of full light or more. That takes the least where the wall is
/// brightest, over a white picture (dark smoke) or added to one: 0.045 of the frame's numbers
/// each way, 0.039 as 8 bits round it. So one takes 0.43 s, and no place on the wall can flash
/// more than 2.3 times a second (2.6 while the tint moves too), whatever is under the smoke.
/// That is with the projector's contrast, brightness, gain, gamma and sharpness neutral and the
/// source on one surface: they come after this, and what makes light steeper makes it faster.
const RATE: f32 = 0.18;
/// The fastest a channel of the tint may change, a second. What it moves the light by, at most
/// this times [`PEAK`], is taken off what the smoke may use of [`RATE`] meanwhile.
const TINT_RATE: f32 = 0.15;
/// The fastest light leaves a person: from [`PEAK`] to nothing in a quarter of a second.
const FALL: f32 = 2.6;
/// Seconds a place stays dark after a person was last seen there. Light that fell at [`FALL`]
/// takes this long and a fifth of a second more, at the least, to be a tenth up again, so a
/// mask that flickers makes less than two flashes a second.
const KEEP_OFF: f32 = 0.6;
/// The brightest a pixel is, of full light; half this where the wall is pale.
const PEAK: f32 = 0.66;
/// The wall is mid grey up to this luma, and pale from that much over it.
const GREY: f32 = 0.5;
const PALE_OVER: f32 = 0.4;
/// Seconds the smoke takes to thin to a third.
const TRAIL: f32 = 2.4;
/// Seconds of the way in, from black.
const WAY_IN: f32 = 2.0;
/// Seconds the first streak has the room to itself, and over which the rest then join it.
const ALONE: f32 = 2.0;
const GATHER: f32 = 6.0;
/// A streak that left the picture comes back within this many seconds.
const REST: f32 = 1.5;
/// Light under this is none: less than 8 bits show.
const DARK: f32 = 0.002;
/// Each new streak starts this share of the picture's height on from the last, which spreads
/// any number of them evenly (the golden ratio).
const SPREAD: f64 = 0.618_033_988_749_895;

/// A thing that sheds a wake, in cells.
#[derive(Debug, Clone, Copy)]
struct Body {
    /// Where its far side is.
    back: f32,
    /// The middle of it.
    y: f32,
    /// How tall it is.
    size: f32,
}

/// The box round one region of a grid.
#[derive(Debug, Clone, Copy)]
struct Extent {
    left: usize,
    right: usize,
    top: usize,
    bottom: usize,
    /// The sum of its cells' rows, and how many there are.
    rows: f32,
    cells: f32,
}

impl Extent {
    fn wide(&self) -> usize {
        self.right - self.left + 1
    }

    fn tall(&self) -> usize {
        self.bottom - self.top + 1
    }

    /// The row its middle is on.
    fn middle(&self) -> f32 {
        self.rows / self.cells.max(1.0)
    }
}

/// The boxes round the `count` regions of `labels`, region 1 first.
fn extents(labels: &[u32], count: u32, cols: usize) -> Vec<Extent> {
    let none = Extent {
        left: usize::MAX,
        right: 0,
        top: usize::MAX,
        bottom: 0,
        rows: 0.0,
        cells: 0.0,
    };
    let mut out = vec![none; count as usize];
    for (i, &l) in labels.iter().enumerate().filter(|(_, l)| **l > 0) {
        let (x, y) = (i % cols, i / cols);
        let e = &mut out[l as usize - 1];
        e.left = e.left.min(x);
        e.right = e.right.max(x);
        e.top = e.top.min(y);
        e.bottom = e.bottom.max(y);
        e.rows += y as f32;
        e.cells += 1.0;
    }
    out
}

/// The cells of `mask` that belong to a thing: neither a speck nor as tall as the room.
fn things(mask: &[bool], cols: usize, rows: usize) -> Vec<bool> {
    let (labels, count) = label_regions(cols, rows, true, |i| u32::from(mask[i]));
    let thing: Vec<bool> = extents(&labels, count, cols)
        .iter()
        .map(|e| e.wide().max(e.tall()) >= SPECK && e.tall() as f32 <= TALL * rows as f32)
        .collect();
    labels
        .iter()
        .map(|&l| l > 0 && thing[l as usize - 1])
        .collect()
}

/// Marks what `solid` closes in (the inside of a frame, say) as solid too.
fn fill(solid: &mut [bool], cols: usize, rows: usize) {
    let (labels, count) = label_regions(cols, rows, false, |i| u32::from(!solid[i]));
    let mut open = vec![false; count as usize + 1];
    for (i, &l) in labels.iter().enumerate() {
        let (x, y) = (i % cols, i / cols);
        if x == 0 || y == 0 || x + 1 == cols || y + 1 == rows {
            open[l as usize] = true;
        }
    }
    for (s, &l) in solid.iter_mut().zip(&labels) {
        *s |= !open[l as usize];
    }
}

/// The air in the room: a grid of cells, which of them are things, and the wind round them.
/// Places are in cells; speeds are against 1 for undisturbed wind, which blows to the right.
#[derive(Debug, Clone)]
struct Air {
    cols: usize,
    rows: usize,
    /// A cell's side, in pixels.
    cell: f32,
    solid: Vec<bool>,
    flow: VecField,
    bodies: Vec<Body>,
}

impl Air {
    fn new(fields: &RoomFields) -> Self {
        let cols = (fields.width as usize).clamp(1, COLS);
        let cell = (fields.width as f32 / cols as f32).max(1.0);
        let rows = ((fields.height as f32 / cell).ceil() as usize).max(1);
        let mut air = Self {
            cols,
            rows,
            cell,
            solid: vec![false; cols * rows],
            flow: VecField::new(cols as u32, rows as u32),
            bodies: Vec::new(),
        };
        air.flow.data.fill([1.0, 0.0]);
        if fits(fields, fields.width, fields.height) {
            air.find_things(fields);
            air.blow_round_them();
        }
        air
    }

    /// The cell at `p`; `None` off the grid.
    fn index(&self, p: [f32; 2]) -> Option<usize> {
        let inside =
            p[0] >= 0.0 && p[1] >= 0.0 && p[0] < self.cols as f32 && p[1] < self.rows as f32;
        inside.then(|| p[1] as usize * self.cols + p[0] as usize)
    }

    fn is_solid(&self, p: [f32; 2]) -> bool {
        self.index(p).is_some_and(|i| self.solid[i])
    }

    /// Marks the cells of the things the scan found.
    fn find_things(&mut self, fields: &RoomFields) {
        let short = fields.width.min(fields.height) as f32;
        let round = fields.relief.blurred(((short / 6.0) as u32).max(1));
        let mut lines = vec![false; self.solid.len()];
        let mut proud = lines.clone();
        for y in 0..fields.height {
            for x in 0..fields.width {
                let i = y as usize * fields.width as usize + x as usize;
                let p = [(x as f32 + 0.5) / self.cell, (y as f32 + 0.5) / self.cell];
                let Some(at) = self.index(p) else {
                    continue;
                };
                proud[at] |= fields.relief.data[i] - round.data[i] >= PROUD
                    || allowed(fields, x, y, true) < 0.5;
                lines[at] |= fields.edge_dt.data[i] < 0.5 || fields.steps_proj.data[i] > 0.0;
            }
        }
        let all: Vec<bool> = lines.iter().zip(&proud).map(|(l, p)| *l || *p).collect();
        self.solid = things(&all, self.cols, self.rows);
        // Lines that tie a thing to the floor and the ceiling make it as tall as the room:
        // what stands proud there is still a thing by itself.
        for (p, s) in proud.iter_mut().zip(&self.solid) {
            *p &= !*s;
        }
        let rest = things(&proud, self.cols, self.rows);
        for (s, r) in self.solid.iter_mut().zip(rest) {
            *s |= r;
        }
        fill(&mut self.solid, self.cols, self.rows);
    }

    /// Solves the wind round the things: the stream function is even across the picture's
    /// border and one number on each thing, and smooth between. Its slope is the wind.
    fn blow_round_them(&mut self) {
        let (cols, rows) = (self.cols, self.rows);
        let (labels, count) = label_regions(cols, rows, true, |i| u32::from(self.solid[i]));
        if count == 0 {
            return;
        }
        let boxes = extents(&labels, count, cols);
        // The air splits at the middle of a thing, or all goes over one that stands on the
        // bottom of the picture (and under one that hangs from its top).
        let on_thing = |e: &Extent| {
            if e.bottom + 1 == rows {
                e.bottom as f32
            } else if e.top == 0 {
                0.0
            } else {
                e.middle()
            }
        };
        let mut stream: Vec<f32> = labels
            .iter()
            .enumerate()
            .map(|(i, &l)| match l {
                0 => (i / cols) as f32,
                l => on_thing(&boxes[l as usize - 1]),
            })
            .collect();
        let (last_x, last_y) = (cols.saturating_sub(1), rows.saturating_sub(1));
        for _ in 0..SWEEPS {
            for y in 1..last_y {
                for i in y * cols + 1..y * cols + last_x {
                    if !self.solid[i] {
                        let round =
                            stream[i - 1] + stream[i + 1] + stream[i - cols] + stream[i + cols];
                        stream[i] += RELAX * (0.25 * round - stream[i]);
                    }
                }
            }
        }
        for y in 1..last_y {
            for i in y * cols + 1..y * cols + last_x {
                let along = 0.5 * (stream[i + cols] - stream[i - cols]);
                let across = -0.5 * (stream[i + 1] - stream[i - 1]);
                self.flow.data[i] = held([along, across]);
            }
        }
        for (f, solid) in self.flow.data.iter_mut().zip(&self.solid) {
            if *solid {
                *f = [0.0; 2];
            }
        }
        self.bodies = boxes
            .iter()
            .filter(|e| e.tall() >= SPECK)
            .map(|e| Body {
                back: e.right as f32 + 1.0,
                y: 0.5 * (e.top + e.bottom + 1) as f32,
                size: e.tall() as f32,
            })
            .collect();
        self.bodies.sort_by(|a, b| b.size.total_cmp(&a.size));
        self.bodies.truncate(BODIES);
    }

    /// The wind at `p` once `gone` cells of undisturbed wind have blown: the solved wind, less
    /// what is missing behind the things, and their eddies.
    fn wind_at(&self, p: [f32; 2], gone: f64) -> [f32; 2] {
        let mut wind = self.flow.sample(p[0], p[1]);
        for b in &self.bodies {
            let (along, across) = (p[0] - b.back, p[1] - b.y);
            if along < -b.size || along > WAKE * b.size || across.abs() > 2.0 * b.size {
                continue;
            }
            if along >= 0.0 {
                let off = across / (0.5 * b.size);
                let slow = 1.0 - LEE * (-along / (3.0 * b.size) - off * off).exp();
                wind = wind.map(|v| v * slow);
            }
            let eddy = eddies(b, along, across, gone);
            wind = [wind[0] + eddy[0], wind[1] + eddy[1]];
        }
        held(wind)
    }

    /// `p` moved by `by`, along the side of a thing where that is in the way; `None` when it
    /// can go neither way.
    fn slide(&self, p: [f32; 2], by: [f32; 2]) -> Option<[f32; 2]> {
        [by, [0.0, by[1]], [by[0], 0.0]]
            .into_iter()
            .map(|d| [p[0] + d[0], p[1] + d[1]])
            .find(|q| !self.is_solid(*q))
    }
}

/// `wind` no faster than [`FASTEST`].
fn held(wind: [f32; 2]) -> [f32; 2] {
    let speed = wind[0].hypot(wind[1]);
    if speed > FASTEST {
        wind.map(|v| v * FASTEST / speed)
    } else {
        wind
    }
}

/// What the eddies of `b` add to the wind `along` and `across` behind it, once `gone` cells of
/// wind have blown. One leaves its upper side, then one its lower, each turning the way the
/// fast air outside rolls the slow air inside.
fn eddies(b: &Body, along: f32, across: f32, gone: f64) -> [f32; 2] {
    let apart = f64::from(b.size * EDDIES_APART);
    let newest = (gone / apart).floor();
    let rim = 0.35 * b.size;
    let mut out = [0.0; 2];
    for older in 0..3u8 {
        let number = newest - f64::from(older);
        if number < 0.0 {
            break;
        }
        let run = (gone - number * apart) as f32;
        let side = if number % 2.0 < 0.5 { -1.0 } else { 1.0 };
        let d = [along - EDDY_PACE * run, across - side * rim];
        let q = (d[0] * d[0] + d[1] * d[1]) / (rim * rim);
        // Grown over a height of the thing, and worn out after eight.
        let grown = unit(run / b.size) * (-run / (8.0 * b.size)).exp();
        let turn = -side * EDDY_SPIN * grown * (0.5 * (1.0 - q)).exp() / rim;
        out = [out[0] - turn * d[1], out[1] + turn * d[0]];
    }
    out
}

/// The head of one streak of smoke.
#[derive(Debug, Clone, Copy)]
struct Streak {
    /// Where it is, in cells.
    at: [f32; 2],
    /// How bright its smoke is, 0 to 1.
    light: f32,
    /// Which way it goes round somebody standing right in front of it: up (-1) or down (1).
    side: f32,
    /// How much further it may go, in cells of undisturbed wind.
    left: f32,
    /// Seconds until it starts again, while it is not flying.
    wait: f32,
    flying: bool,
}

/// Smoke in the wind round the room's things. Made once per scan (it solves the wind then, some
/// milliseconds); a frame allocates nothing.
#[derive(Debug, Clone)]
pub struct WindTunnel {
    width: u32,
    height: u32,
    air: Air,
    /// The most light each pixel may give: [`PEAK`], less on a pale wall, none on a thing.
    most: Vec<f32>,
    /// The smoke on each pixel, 0 to 1.
    smoke: Vec<f32>,
    /// The light each pixel gives, which follows the smoke no faster than [`RATE`].
    shown: Vec<f32>,
    /// Seconds each pixel still stays dark for a person who was seen there.
    kept_off: Vec<f32>,
    /// The tint as it is drawn, which follows the show's no faster than [`TINT_RATE`]; `None`
    /// before the first frame.
    tint: Option<[f32; 3]>,
    /// This one's part of the light, when several blow on one wall.
    share: f32,
    streaks: Vec<Streak>,
    /// How many streaks have started, and where down the picture the first did.
    started: u32,
    first: f64,
    rng: Rng,
    moments: BigMoments,
    /// The music as the wind feels it: `Drive::audio`, eased.
    heard: f32,
    /// Cells of undisturbed wind blown so far.
    gone: f64,
    /// Seconds since it was made, by the clock on the wall, up to [`WAY_IN`].
    age: f32,
}

impl WindTunnel {
    /// The wind round the things of `fields`, its smoke seeded with `seed`.
    #[must_use]
    pub fn new(fields: &RoomFields, seed: u32) -> Self {
        let (w, h) = (fields.width, fields.height);
        let n = w as usize * h as usize;
        let air = Air::new(fields);
        let most = (0..n)
            .map(|i| {
                let (x, y) = (i % w as usize, i / w as usize);
                let p = [(x as f32 + 0.5) / air.cell, (y as f32 + 0.5) / air.cell];
                if air.is_solid(p) {
                    return 0.0;
                }
                let luma = fields.albedo_luma.data.get(i).copied().unwrap_or(GREY);
                PEAK * (1.0 - 0.5 * unit((luma - GREY) / PALE_OVER))
            })
            .collect();
        let mut rng = Rng::new(seed);
        // The first streak starts near the middle of the picture.
        let first = 0.5 + 0.1 * f64::from(rng.signed());
        let count = (h as usize / 4).clamp(8, 120);
        let streaks = (0..count)
            .map(|i| Streak {
                at: [0.0; 2],
                light: 0.0,
                side: 1.0,
                left: 0.0,
                wait: if i == 0 {
                    0.0
                } else {
                    ALONE + GATHER * i as f32 / count as f32
                },
                flying: false,
            })
            .collect();
        Self {
            width: w,
            height: h,
            air,
            most,
            smoke: vec![0.0; n],
            shown: vec![0.0; n],
            kept_off: vec![0.0; n],
            tint: None,
            share: 1.0,
            streaks,
            started: 0,
            first,
            rng,
            moments: BigMoments::new(u64::from(seed), 18.0, 26.0),
            heard: 0.0,
            gone: 0.0,
            age: 0.0,
        }
    }

    /// Gives it `share` (0 to 1) of the light one alone may give, and of how fast that may
    /// change: with a half each, two on one wall are together no brighter and no faster than
    /// one.
    pub fn set_share(&mut self, share: f32) {
        self.share = unit(share);
    }

    /// Moves one frame on and draws it into `out`. `real_dt` is the seconds since the last
    /// frame by the clock on the wall, whatever the show's speed (which `drive.dt` has in it):
    /// how fast light may change goes by that.
    pub fn render(&mut self, out: &mut Rgba, fields: &RoomFields, drive: &Drive<'_>, real_dt: f64) {
        // A frame that came late moves the light no further than one that is a tenth late.
        let real = if real_dt.is_finite() {
            real_dt.clamp(0.0, 0.1) as f32
        } else {
            0.0
        };
        self.age = (self.age + real).min(WAY_IN);
        self.blow(drive);
        self.show(out, fields, drive, real);
    }

    /// Moves the wind and its smoke on.
    fn blow(&mut self, drive: &Drive<'_>) {
        let dt = drive.step();
        if dt <= 0.0 {
            return;
        }
        self.moments.step(dt, drive.hit());
        // The music leans on the wind and a big moment is a gust; neither touches the light.
        self.heard += (unit(drive.audio) - self.heard) * (1.0 - (-dt / 0.3).exp());
        let gust = 1.0 + 0.5 * self.heard + 1.3 * swell(self.moments.since(), 0.6, 1.5);
        let run = (dt * gust * self.air.cols as f32 / CROSSING).min(MOST_STEPS / FASTEST);
        self.gone += f64::from(run);
        let keep = (-dt / TRAIL).exp();
        for s in &mut self.smoke {
            // Gone, not ever smaller numbers, which are slow to reckon with.
            *s = if *s < DARK { 0.0 } else { *s * keep };
        }
        let people = drive.people_at(self.width, self.height);
        let wanted = self.streaks.len() as f32 * (0.25 + 0.75 * unit(drive.intensity));
        let mut streaks = std::mem::take(&mut self.streaks);
        for (i, streak) in streaks.iter_mut().enumerate() {
            if !streak.flying {
                streak.wait -= dt;
                // With less smoke asked for, the ones out there finish and do not come back.
                if streak.wait > 0.0 || i as f32 >= wanted || !self.start(streak) {
                    continue;
                }
            }
            self.fly(streak, run, people);
        }
        self.streaks = streaks;
    }

    /// Starts `streak` at the left of the picture, on from where the last one did. False when
    /// things stand all along there.
    fn start(&mut self, streak: &mut Streak) -> bool {
        for _ in 0..8 {
            let down = (self.first + f64::from(self.started) * SPREAD).fract();
            self.started = self.started.wrapping_add(1);
            let at = [0.0, down as f32 * self.air.rows as f32];
            if self.air.is_solid(at) {
                continue;
            }
            *streak = Streak {
                at,
                light: 0.55 + 0.45 * self.rng.unit(),
                side: if self.rng.signed() < 0.0 { -1.0 } else { 1.0 },
                left: 3.0 * self.air.cols as f32,
                wait: 0.0,
                flying: true,
            };
            return true;
        }
        streak.wait = REST;
        false
    }

    /// Takes `streak` on by `run` cells of undisturbed wind, leaving smoke behind it.
    fn fly(&mut self, streak: &mut Streak, run: f32, people: Option<&Gray>) {
        let steps = (run * FASTEST).ceil().max(1.0) as usize;
        let each = run / steps as f32;
        let reach = self.height as f32 * 0.12;
        for _ in 0..steps {
            let mut wind = self.air.wind_at(streak.at, self.gone);
            let px = streak.at.map(|v| v * self.air.cell);
            if let Some(out) = people.and_then(|p| away(p, px, reach)) {
                let side = if out[1].abs() > 0.2 {
                    out[1].signum()
                } else {
                    streak.side
                };
                wind = held([0.5 * wind[0] + 0.5 * out[0], wind[1] + 0.9 * side]);
            }
            let next = self.air.slide(streak.at, wind.map(|v| v * each));
            let next = next.filter(|n| streak.left > 0.0 && self.air.index(*n).is_some());
            let Some(next) = next else {
                streak.flying = false;
                streak.wait = REST * self.rng.unit();
                return;
            };
            let went = (next[0] - streak.at[0]).hypot(next[1] - streak.at[1]);
            // One the air holds still somewhere gives up sooner.
            streak.left -= if went < 0.2 * each { 6.0 * each } else { each };
            self.leave_smoke(px, next.map(|v| v * self.air.cell), streak.light);
            streak.at = next;
        }
    }

    /// Smoke of `light` along the line from `a` to `b`, in pixels. Where there is smoke already
    /// the brighter stays, so streaks that run together never add up.
    fn leave_smoke(&mut self, a: [f32; 2], b: [f32; 2], light: f32) {
        let puffs = (b[0] - a[0]).hypot(b[1] - a[1]).ceil().max(1.0) as usize;
        let reach = 0.75 + 0.004 * self.height as f32;
        let (w, h) = (i64::from(self.width), i64::from(self.height));
        for k in 1..=puffs {
            let t = k as f32 / puffs as f32;
            let p = [a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t];
            let span = |c: f32, size: i64| {
                let from = ((c - reach).floor() as i64).max(0);
                let to = ((c + reach).floor() as i64).min(size - 1);
                from..=to
            };
            for y in span(p[1], h) {
                for x in span(p[0], w) {
                    let d = (x as f32 + 0.5 - p[0]).hypot(y as f32 + 0.5 - p[1]);
                    let smoke = &mut self.smoke[(y * w + x) as usize];
                    *smoke = smoke.max(light * unit(1.0 - d / reach));
                }
            }
        }
    }

    /// Moves the tint toward `wanted` over `real` seconds; the most any channel of it moved.
    fn follow_tint(&mut self, wanted: [f32; 3], real: f32) -> f32 {
        let most = TINT_RATE * self.share * real;
        let mut moved = 0.0f32;
        for (now, to) in self.tint.get_or_insert(wanted).iter_mut().zip(wanted) {
            let by = (to - *now).clamp(-most, most);
            *now += by;
            moved = moved.max(by.abs());
        }
        moved
    }

    /// Lets each pixel's light follow the smoke on it, no faster than [`RATE`], and draws it.
    fn show(&mut self, out: &mut Rgba, fields: &RoomFields, drive: &Drive<'_>, real: f32) {
        let (w, h) = (self.width, self.height);
        light::begin(out, w, h);
        let strength = self.share * drive.strength() * ease_in_out(self.age / WAY_IN);
        let moved = self.follow_tint(drive.rgb(), real);
        let [r, g, b] = self
            .tint
            .unwrap_or_default()
            .map(|c| (c * 255.0).round() as u8);
        let people = drive.people_at(w, h);
        // The light is the tint times the alpha: what the one moved, the other may not.
        let most = RATE * self.share * real - PEAK * moved;
        for (i, px) in out.data.chunks_exact_mut(4).enumerate() {
            let shown = self.shown[i];
            let kept_off = &mut self.kept_off[i];
            *kept_off = if people.is_some_and(|p| p.data[i] > 0) {
                KEEP_OFF
            } else {
                (*kept_off - real).max(0.0)
            };
            let person = *kept_off > 0.0;
            let mut to = self.smoke[i] * self.most[i] * strength;
            if to < DARK {
                if shown <= 0.0 {
                    continue;
                }
                to = 0.0;
            } else if person {
                to = 0.0;
            } else {
                let (x, y) = (i as u32 % w, i as u32 / w);
                to *= allowed(fields, x, y, drive.respect_clutter);
            }
            let fall = if person { FALL * real } else { most };
            let now = shown + (to - shown).clamp(-fall, most);
            self.shown[i] = now;
            let alpha = (unit(now) * 255.0).round() as u8;
            if alpha > 0 {
                px.copy_from_slice(&[r, g, b, alpha]);
            }
        }
    }
}

#[cfg(test)]
#[path = "wind_tunnel_tests.rs"]
mod tests;
