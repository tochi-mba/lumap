//! *Advent door*: twenty-four painted shutters, and one more is open every day of December.
//! The days gone by stand open on a small lamplit scene; today's is knocked ajar from the inside
//! and swings open a few seconds after the look starts, and again on every hour; tomorrow's lets
//! a crack of light out. Outside the twenty-four days every shutter is shut and one peeps.
//!
//! Told nothing (a preview, a render) it draws the fifteenth: some open and some shut.
//!
//! Safe by how it is drawn. The look is told its own time and not its speed, which may be ten,
//! so nothing here counts on a wait: what brightens only ever goes on brightening. The picture
//! comes up once from a few hundredths of its light. Each knock leaves today's shutter a little
//! further ajar, and opening it uncovers more, so a place it hides goes from dark to light once
//! after the picture is up; its number is gone before it turns, so no stroke sweeps past a place.
//! The breath of the scenes and the beat share one swell of [`SWELL`] of their light, too little
//! to be a flash whatever the music does from one picture to the next. The knocks of the hour
//! keep the clock's time, whatever the speed.
//!
//! What it costs: everything that does not change is worked out once for a size (a [`Sheet`]);
//! a frame looks each pixel up and mixes two colours.

use super::super::canvas::{cover, off_line, smoothstep, Canvas};
use super::super::hash;
use crate::{AudioPulse, Frame, ShowHour};
use lumap_core::project::GeneratorKind;
use std::f64::consts::{PI, TAU};
use std::sync::{Arc, Mutex, PoisonError};

/// How many shutters there are.
const SHUTTERS: usize = 24;
/// The ways to lay them out, across and down.
const GRIDS: [(usize, usize); 8] = [
    (1, 24),
    (2, 12),
    (3, 8),
    (4, 6),
    (6, 4),
    (8, 3),
    (12, 2),
    (24, 1),
];
/// How many times its height a shutter's place is wide, as near as the surface allows.
const SHAPE: f64 = 0.72;
/// The dark border round all of them, in the square measure.
const MARGIN: f64 = 0.03;
/// The day drawn when nothing says what day it is.
const UNTOLD_DAY: u32 = 15;

/// The shutters' two paints and the colour of their numbers.
const RED: [f64; 3] = [0.62, 0.10, 0.08];
const GREEN: [f64; 3] = [0.07, 0.36, 0.14];
const CREAM: [f64; 3] = [0.90, 0.82, 0.60];
/// The lamp behind the shutters at each end of its dial: about as bright as each other, so
/// moving the dial changes the colour of the light and hardly how much there is.
const COOL: [f64; 3] = [0.66, 0.70, 0.76];
const WARM: [f64; 3] = [1.0, 0.62, 0.24];
/// The most any part of any pixel is ever given: nothing is full white.
const MOST: f64 = 0.92;

/// How far the knocks leave today's shutter ajar, how far tomorrow's stands off, and how far one
/// peeps when it is not December, as shares of the shutter's width. The numbers end short of all.
const KNOCK: f64 = 0.12;
const CRACK: f64 = 0.05;
const PEEP: f64 = 0.09;
/// The lamp's glow in a gap, on top of what is behind the shutter.
const GLOW: f64 = 0.45;

/// How bright the picture is as it starts, dim enough that starting again is no flash, and when
/// it is all there (seconds of the look).
const FIRST: f64 = 0.06;
const UP: f64 = 1.5;
/// When today's shutter opens after the look starts, and how long it takes.
const OPENS: f64 = 5.0;
const SWINGS: f64 = 1.4;
/// The same after the hour strikes, in seconds of the clock; it shuts first.
const HOUR_SHUTS: f64 = 3.0;
const HOUR_OPENS: f64 = 7.6;
/// How long the things that change with the date take after midnight, in seconds.
const SETTLES: f64 = 8.0;
/// How much of the open scenes' light comes and goes, with their breath and with the music
/// together: under a tenth of full light even in the brightest gap, where the lamp's glow is.
const SWELL: f64 = 0.06;
/// How long one breath of the scenes takes, how long the lamp behind tomorrow's shutter takes to
/// flicker once, and how long one peep does.
const BREATH: f64 = 9.0;
const FLICKER: f64 = 18.0;
const PEEPS: f64 = 12.0;

/// The numbers' digits, three cells across and five down, each row's left cell the high bit.
const DIGITS: [[u8; 5]; 10] = [
    [7, 5, 5, 5, 7],
    [2, 6, 2, 2, 7],
    [7, 1, 7, 4, 7],
    [7, 1, 7, 1, 7],
    [5, 5, 7, 1, 1],
    [7, 4, 7, 1, 7],
    [7, 4, 7, 5, 7],
    [7, 1, 1, 1, 1],
    [7, 5, 7, 5, 7],
    [7, 5, 7, 1, 7],
];

/// The number on the shutter in place `cell` (row by row): every one from 1 to 24 once, mixed
/// up as they are on a paper calendar.
fn number(cell: usize) -> u32 {
    (cell * 7 % SHUTTERS) as u32 + 1
}

/// How the shutters lie on a canvas, in the square measure.
#[derive(Debug, Clone, Copy, PartialEq)]
struct Grid {
    cols: usize,
    rows: usize,
    /// How wide and how tall one shutter's place is, with the dark gap round it.
    wide: f64,
    tall: f64,
    /// The gap on each side.
    gap: f64,
}

impl Grid {
    /// The layout whose shutters come nearest the shape of a real one on this canvas.
    fn of(c: &Canvas) -> Self {
        let place = |(cols, rows): (usize, usize)| {
            (
                (c.ax - 2.0 * MARGIN) / cols as f64,
                (c.ay - 2.0 * MARGIN) / rows as f64,
            )
        };
        let off = |grid: (usize, usize)| {
            let (w, h) = place(grid);
            (w / h / SHAPE).ln().abs()
        };
        let mut best = GRIDS[0];
        for grid in GRIDS {
            if off(grid) < off(best) {
                best = grid;
            }
        }
        let (wide, tall) = place(best);
        Self {
            cols: best.0,
            rows: best.1,
            wide,
            tall,
            gap: 0.05 * wide.min(tall),
        }
    }

    /// How wide a shutter itself is, and how tall.
    fn shutter(&self) -> (f64, f64) {
        (self.wide - 2.0 * self.gap, self.tall - 2.0 * self.gap)
    }

    /// The middle of place `cell`, from the top left of the picture.
    fn middle(&self, cell: usize) -> (f64, f64) {
        (
            MARGIN + ((cell % self.cols) as f64 + 0.5) * self.wide,
            MARGIN + ((cell / self.cols) as f64 + 0.5) * self.tall,
        )
    }

    /// The place the point `(x, y)` (from the top left of the picture) is in, if any.
    fn cell(&self, x: f64, y: f64) -> Option<usize> {
        let (col, row) = ((x - MARGIN) / self.wide, (y - MARGIN) / self.tall);
        if col < 0.0 || row < 0.0 {
            return None;
        }
        let (col, row) = (col as usize, row as usize);
        (col < self.cols && row < self.rows).then_some(row * self.cols + col)
    }

    /// The paint of the shutter in place `cell`: red and green by turns.
    fn paint(&self, cell: usize) -> [f64; 3] {
        if (cell % self.cols + cell / self.cols).is_multiple_of(2) {
            RED
        } else {
            GREEN
        }
    }
}

/// Everything about one pixel that never changes.
#[derive(Clone, Copy)]
struct Spot {
    /// The shutter's place it is in; `None` between them.
    cell: Option<u8>,
    /// How far across the shutter it is from the hinge, and how far down, 0 to 1.
    s: f32,
    r: f32,
    /// How much of the pixel is inside the opening.
    edge: f32,
    /// How light the shutter's slat is here, and how much of the pixel its number covers.
    shade: f32,
    digit: f32,
    /// What is behind the shutter, before the lamp colours it.
    scene: [f32; 3],
}

/// A picture's worth of [`Spot`]s.
struct Sheet {
    w: u32,
    h: u32,
    grid: Grid,
    spots: Vec<Spot>,
}

/// How many sizes are kept: a surface's, a preview's and a couple more.
const KEPT: usize = 4;
static SHEETS: Mutex<Vec<Arc<Sheet>>> = Mutex::new(Vec::new());

/// The sheet for canvas `c`, worked out only when none of its size is kept.
fn sheet(c: &Canvas) -> Arc<Sheet> {
    kept_in(
        &mut SHEETS.lock().unwrap_or_else(PoisonError::into_inner),
        c,
    )
}

/// The sheet for canvas `c` out of `kept`, put there (in place of the oldest) if it is not.
fn kept_in(kept: &mut Vec<Arc<Sheet>>, c: &Canvas) -> Arc<Sheet> {
    if let Some(found) = kept.iter().find(|s| (s.w, s.h) == (c.w, c.h)) {
        return Arc::clone(found);
    }
    let made = Arc::new(Sheet::new(c));
    if kept.len() >= KEPT {
        kept.remove(0);
    }
    kept.push(Arc::clone(&made));
    made
}

impl Sheet {
    fn new(c: &Canvas) -> Self {
        let grid = Grid::of(c);
        let mut spots = Vec::with_capacity(c.w as usize * c.h as usize);
        for y in 0..c.h {
            for x in 0..c.w {
                let (u, v) = c.uv(x, y);
                spots.push(spot(&grid, u * c.ax, v * c.ay, c.px));
            }
        }
        Self {
            w: c.w,
            h: c.h,
            grid,
            spots,
        }
    }
}

/// Works out the pixel whose middle is at `(x, y)` from the top left, `px` across.
fn spot(grid: &Grid, x: f64, y: f64, px: f64) -> Spot {
    let dark = Spot {
        cell: None,
        s: 0.0,
        r: 0.0,
        edge: 0.0,
        shade: 0.0,
        digit: 0.0,
        scene: [0.0; 3],
    };
    let Some(cell) = grid.cell(x, y) else {
        return dark;
    };
    let (w, h) = grid.shutter();
    let (mx, my) = grid.middle(cell);
    let (dx, dy) = (x - mx, y - my);
    let edge = cover((0.5 * w - dx.abs()).min(0.5 * h - dy.abs()), px);
    if edge <= 0.0 {
        return dark;
    }
    let (s, r) = (
        (dx / w + 0.5).clamp(0.0, 1.0),
        (dy / h + 0.5).clamp(0.0, 1.0),
    );
    // Nine slats, each lighter at its top edge. They run right across, so a shutter that is
    // turning sweeps nothing past a place.
    let shade = 0.74 + 0.26 * (1.0 - (r * 9.0).fract());
    // The scenes keep their shape: one unit is the shutter's width, or less on a flat one.
    let unit = w.min(h / 1.3);
    Spot {
        cell: Some(cell as u8),
        s: s as f32,
        r: r as f32,
        edge: edge as f32,
        shade: shade as f32,
        digit: written(number(cell), dx, dy, (w, h), px) as f32,
        scene: scene(number(cell), dx / unit, dy / unit, px / unit).map(|v| v as f32),
    }
}

/// How much of a pixel at `(dx, dy)` from the middle of a shutter `size` big the number `n`
/// covers.
fn written(n: u32, dx: f64, dy: f64, size: (f64, f64), px: f64) -> f64 {
    /// Looks at the pixel in this many places across and down.
    const LOOKS: u32 = 4;
    // Two digits and the gap between them are seven cells: seven tenths of the width.
    let cw = 0.1 * size.0;
    let ch = (1.6 * cw).min(0.12 * size.1);
    let across = if n < 10 { 3.0 } else { 7.0 };
    let mut hits = 0;
    for j in 0..LOOKS {
        for i in 0..LOOKS {
            let at = |k: u32| ((f64::from(k) + 0.5) / f64::from(LOOKS) - 0.5) * px;
            let x = (dx + at(i)) / cw + 0.5 * across;
            let y = (dy + at(j)) / ch + 2.5;
            if x < 0.0 || y < 0.0 || x >= across || y >= 5.0 {
                continue;
            }
            let (x, y) = (x as usize, y as usize);
            let digit = if n >= 10 && x < 4 { n / 10 } else { n % 10 };
            let col = x % 4;
            if col < 3 && DIGITS[digit as usize][y] & (4 >> col) != 0 {
                hits += 1;
            }
        }
    }
    f64::from(hits) / f64::from(LOOKS * LOOKS)
}

/// Lays `ink` over `under`, `k` of it.
fn over(under: &mut [f64; 3], ink: [f64; 3], k: f64) {
    for (u, i) in under.iter_mut().zip(ink) {
        *u += (i - *u) * k;
    }
}

/// How far inside a disc of radius `r` the point `(x, y)` from its middle is.
fn disc(x: f64, y: f64, r: f64) -> f64 {
    r - x.hypot(y)
}

/// How far inside a box, `w` and `h` from its middle to its sides, the point is.
fn block(x: f64, y: f64, w: f64, h: f64) -> f64 {
    (w - x.abs()).min(h - y.abs())
}

/// How far inside a triangle the point is, its tip at the top of it (`y` 0), `h` tall and
/// `w` from its middle to each corner.
fn peak(x: f64, y: f64, w: f64, h: f64) -> f64 {
    ((y * w / h - x.abs()) * h / h.hypot(w)).min(h - y)
}

/// How far inside a five-pointed star with its points `r` out the point is.
fn star(x: f64, y: f64, r: f64) -> f64 {
    let out = x.hypot(y);
    let turn = (x.atan2(-y) + PI / 5.0).rem_euclid(TAU / 5.0) - PI / 5.0;
    let (px, py) = (out * turn.cos(), out * turn.sin().abs());
    let (sin, cos) = (PI / 5.0).sin_cos();
    let (bx, by) = (0.42 * r * cos - r, 0.42 * r * sin);
    (bx * py - by * (px - r)) / bx.hypot(by)
}

const IVORY: [f64; 3] = [0.88, 0.86, 0.78];
const GOLD: [f64; 3] = [0.90, 0.70, 0.22];
const WOOD: [f64; 3] = [0.34, 0.20, 0.11];
/// The two colours a scene is drawn in: the eight scenes come round three times, each time in
/// other colours.
const INKS: [([f64; 3], [f64; 3]); 3] = [
    ([0.80, 0.16, 0.12], [0.16, 0.55, 0.24]),
    ([0.24, 0.42, 0.82], [0.62, 0.60, 0.20]),
    ([0.72, 0.28, 0.60], [0.14, 0.50, 0.52]),
];

/// What is behind the shutter of day `n` at `(x, y)` from its middle, where the shutter is
/// about one across; `p` is the size of a pixel in the same measure.
fn scene(n: u32, x: f64, y: f64, p: f64) -> [f64; 3] {
    let inks = INKS[(n as usize - 1) / 8 % INKS.len()];
    // A small lit room: brighter in the middle, a pale floor.
    let wall = 0.32 + 0.34 * (-(x * x + y * y) / 0.16).exp();
    let mut rgb = [wall; 3];
    over(&mut rgb, [0.74, 0.71, 0.66], cover(y - 0.36, p));
    match (n - 1) % 8 {
        0 => candle(&mut rgb, x, y, p, inks),
        1 => robin(&mut rgb, x, y, p, inks),
        2 => train(&mut rgb, x, y, p, inks),
        3 => globe(&mut rgb, x, y, p, inks),
        4 => over(&mut rgb, GOLD, cover(star(x, y + 0.02, 0.34), p)),
        5 => fir(&mut rgb, x, y, p, inks),
        6 => house(&mut rgb, x, y, p, inks),
        _ => bell(&mut rgb, x, y, p, inks),
    }
    rgb
}

/// The two colours of a scene.
type Inks = ([f64; 3], [f64; 3]);

fn candle(rgb: &mut [f64; 3], x: f64, y: f64, p: f64, (body, dish): Inks) {
    over(rgb, dish, cover(block(x, y - 0.37, 0.24, 0.04), p));
    over(rgb, body, cover(block(x, y - 0.14, 0.09, 0.2), p));
    let flame = disc(x, y + 0.17, 0.075).max(peak(x, y + 0.36, 0.07, 0.18));
    over(rgb, IVORY, cover(flame, p));
}

fn robin(rgb: &mut [f64; 3], x: f64, y: f64, p: f64, (breast, _): Inks) {
    for leg in [-0.05, 0.05] {
        let off = off_line(x, y, (leg, 0.25), (leg, 0.38));
        over(rgb, GOLD, cover(0.018 - off, p));
    }
    let tail = off_line(x, y, (-0.15, 0.08), (-0.34, 0.0));
    let body = disc(x, y - 0.08, 0.2)
        .max(disc(x - 0.09, y + 0.12, 0.13))
        .max(0.05 - tail);
    over(rgb, WOOD, cover(body, p));
    over(rgb, breast, cover(disc(x - 0.08, y - 0.05, 0.13), p));
    let beak = off_line(x, y, (0.2, -0.13), (0.28, -0.11));
    over(rgb, GOLD, cover(0.025 - beak, p));
    over(rgb, IVORY, cover(disc(x - 0.13, y + 0.16, 0.025), p));
}

fn train(rgb: &mut [f64; 3], x: f64, y: f64, p: f64, (body, cab): Inks) {
    over(rgb, body, cover(block(x - 0.05, y - 0.14, 0.27, 0.11), p));
    over(rgb, body, cover(block(x - 0.2, y + 0.02, 0.05, 0.1), p));
    over(rgb, cab, cover(block(x + 0.2, y - 0.05, 0.13, 0.2), p));
    over(rgb, GOLD, cover(block(x + 0.2, y + 0.03, 0.07, 0.06), p));
    for wheel in [-0.2, 0.03, 0.22] {
        over(rgb, GOLD, cover(disc(x - wheel, y - 0.29, 0.08), p));
    }
    for (cx, cy, r) in [(0.2, -0.2, 0.06), (0.1, -0.31, 0.08)] {
        over(rgb, IVORY, cover(disc(x - cx, y - cy, r), p));
    }
}

fn globe(rgb: &mut [f64; 3], x: f64, y: f64, p: f64, (foot, tree): Inks) {
    let glass = disc(x, y + 0.03, 0.31);
    over(rgb, [0.62, 0.76, 0.86], 0.7 * cover(glass, p));
    over(rgb, IVORY, cover(glass.min(y - 0.14), p));
    over(rgb, tree, cover(peak(x, y + 0.2, 0.15, 0.36), p));
    for (cx, cy) in [(-0.17, -0.1), (0.14, -0.18), (0.2, 0.02), (-0.09, -0.23)] {
        over(rgb, IVORY, cover(disc(x - cx, y - cy, 0.028), p));
    }
    over(rgb, foot, cover(block(x, y - 0.32, 0.23, 0.07), p));
}

fn fir(rgb: &mut [f64; 3], x: f64, y: f64, p: f64, (balls, tree): Inks) {
    over(rgb, WOOD, cover(block(x, y - 0.34, 0.045, 0.08), p));
    let boughs = peak(x, y + 0.34, 0.17, 0.26)
        .max(peak(x, y + 0.2, 0.24, 0.29))
        .max(peak(x, y + 0.04, 0.3, 0.33));
    over(rgb, tree, cover(boughs, p));
    for (cx, cy) in [(-0.05, -0.15), (0.08, 0.03), (-0.14, 0.1), (0.15, 0.23)] {
        over(rgb, balls, cover(disc(x - cx, y - cy, 0.04), p));
    }
    over(rgb, GOLD, cover(star(x, y + 0.36, 0.1), p));
}

fn house(rgb: &mut [f64; 3], x: f64, y: f64, p: f64, (walls, roof): Inks) {
    over(rgb, walls, cover(block(x, y - 0.18, 0.24, 0.2), p));
    over(rgb, roof, cover(peak(x, y + 0.32, 0.34, 0.32), p));
    over(rgb, IVORY, cover(block(x + 0.1, y - 0.14, 0.07, 0.07), p));
    over(rgb, WOOD, cover(block(x - 0.11, y - 0.26, 0.06, 0.12), p));
}

fn bell(rgb: &mut [f64; 3], x: f64, y: f64, p: f64, (ribbon, _): Inks) {
    over(rgb, WOOD, cover(disc(x, y - 0.26, 0.07), p));
    let dome = disc(x, y + 0.08, 0.17);
    let skirt = peak(x, y + 0.42, 0.29, 0.66).min(y + 0.1);
    over(rgb, GOLD, cover(dome.max(skirt), p));
    for side in [-0.09, 0.09] {
        over(rgb, ribbon, cover(disc(x - side, y + 0.28, 0.075), p));
    }
}

/// How one shutter stands.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
struct Shutter {
    /// How far it has swung open, 0 to 1.
    open: f64,
    /// How far its free edge stands off all the way down, in its upper half and in its lower
    /// half, as shares of its width.
    crack: f64,
    upper: f64,
    lower: f64,
    /// How bright the lamp behind it is.
    lamp: f64,
    /// How much of the lamp's glow is in its gap: gone as it turns, whatever this says.
    glow: f64,
}

impl Shutter {
    /// How much of its number is still there: gone before it starts to turn.
    fn number(&self) -> f64 {
        1.0 - smoothstep(0.0, 0.2, self.open)
    }

    /// How far it has turned.
    fn swing(&self) -> f64 {
        smoothstep(0.2, 1.0, self.open)
    }

    /// Whether nothing of it is moving or standing off.
    fn shut(&self) -> bool {
        self.open + self.crack <= 0.0
    }
}

/// One knock from inside, `since` seconds after it began: the shutter jumps ajar, 0 to 1, and
/// stays there. It never falls back: a gap that opened and shut would be a light going on and off.
fn knock(since: f64) -> f64 {
    smoothstep(0.0, 0.15, since)
}

/// How far today's shutter is open `t` seconds after the look started, and how far the knocks
/// have left its upper and its lower half ajar.
fn at_the_start(t: f64) -> (f64, f64, f64) {
    (
        ((t - OPENS) / SWINGS).clamp(0.0, 1.0),
        knock(t - 2.4),
        knock(t - 3.7),
    )
}

/// The same `seconds` after midnight: every hour it shuts, is knocked and opens again. At
/// midnight it was shut already.
fn on_the_hour(seconds: f64) -> (f64, f64, f64) {
    let since = seconds.rem_euclid(3600.0);
    let open = if since >= HOUR_OPENS {
        ((since - HOUR_OPENS) / SWINGS).min(1.0)
    } else if seconds < 3600.0 {
        0.0
    } else {
        1.0 - (since / HOUR_SHUTS).min(1.0)
    };
    // The upper half is knocked twice, 2.4 seconds apart, half as far each time.
    let upper = 0.5 * (knock(since - 4.0) + knock(since - 6.4));
    (open, upper, knock(since - 5.2))
}

/// Which day of the twenty-four a date is, if it is one.
fn day_of((_, month, day): (i32, u32, u32)) -> Option<u32> {
    (month == 12 && (1..=24).contains(&day)).then_some(day)
}

/// How bright the lamp behind the open shutter of day `n` is: it breathes, and once the start is
/// over it keeps the time of the music that plays instead. Always from `1 - SWELL` to 1: the two
/// are mixed, never added, so no music can move it further.
fn swell(n: u32, t: f64, pulse: AudioPulse) -> f64 {
    let breath = 0.5 + 0.5 * (TAU * t / BREATH + f64::from(n) * 1.9).sin();
    let playing = f64::from((2.0 * pulse.env.max(pulse.bass)).clamp(0.0, 1.0));
    let beat = f64::from(pulse.beat_hit.clamp(0.0, 1.0));
    let level = breath + (beat - breath) * playing * smoothstep(10.0, 14.0, t);
    1.0 - SWELL * (1.0 - level)
}

/// How every shutter stands at `t` seconds of the look and `hour`, place by place.
fn shutters(t: f64, pulse: AudioPulse, hour: Option<ShowHour>) -> [Shutter; SHUTTERS] {
    let day = hour.map_or(Some(UNTOLD_DAY), |h| day_of(h.date));
    // What midnight changed eases in after it.
    let settled = hour.map_or(1.0, |h| smoothstep(0.0, SETTLES, h.seconds));
    let (first, first_up, first_low) = at_the_start(t);
    let (again, again_up, again_low) = hour.map_or((1.0, 1.0, 1.0), |h| on_the_hour(h.seconds));
    let knocked = first_up.min(again_up);
    // Yesterday it was tomorrow's and stood off a little; before the first, none did.
    let stood_off = if day == Some(1) { 0.0 } else { CRACK };
    let today = Shutter {
        open: first.min(again),
        crack: stood_off * (1.0 - settled),
        upper: KNOCK * knocked,
        lower: KNOCK * first_low.min(again_low),
        lamp: 1.0,
        // It comes with the first knock, never as the hour shuts the shutter: started just
        // after an hour it would light up, dim and light up again.
        glow: knocked.max(1.0 - settled),
    };
    // On the 25th they all swing shut just after midnight.
    let closing = hour.map_or(0.0, |h| {
        if (h.date.1, h.date.2) == (12, 25) {
            1.0 - (h.seconds / SETTLES).min(1.0)
        } else {
            0.0
        }
    });
    let round = (t / PEEPS).floor();
    let peeping = (hash(round as i64, 47, 3) * SHUTTERS as f64) as usize;
    let quiet = hour.map_or(1.0, |h| {
        smoothstep(SETTLES, 2.0 * SETTLES, h.seconds) * smoothstep(86_398.0, 86_390.0, h.seconds)
    });
    let peep = PEEP * quiet * (PI * (t / PEEPS - round)).sin().powi(2);
    std::array::from_fn(|cell| {
        let n = number(cell);
        match day {
            Some(d) if n < d => Shutter {
                open: 1.0,
                lamp: swell(n, t, pulse),
                ..Shutter::default()
            },
            Some(d) if n == d => today,
            Some(d) if n == d + 1 => Shutter {
                crack: CRACK * settled,
                lamp: 0.85 + 0.1 * (TAU * t / FLICKER).sin(),
                glow: 1.0,
                ..Shutter::default()
            },
            Some(_) => Shutter::default(),
            None => Shutter {
                open: closing,
                crack: if cell == peeping { peep } else { 0.0 },
                lamp: swell(n, t, pulse),
                glow: 1.0 - closing,
                ..Shutter::default()
            },
        }
    })
}

/// The light of the lamp with its dial set at `dial` (0 to 1; `None` is the look's default).
fn lamp(dial: Option<f32>) -> [f64; 3] {
    let warmth = GeneratorKind::AdventDoor
        .dial()
        .map_or(0.7, |d| d.value(dial));
    std::array::from_fn(|i| COOL[i] + (WARM[i] - COOL[i]) * warmth)
}

/// Draws the door `t` seconds after the look started (on its own clock), its lamp's dial set at
/// `dial`, for `hour`, or for the fifteenth when nothing says what day it is.
pub(super) fn draw(
    t: f64,
    c: Canvas,
    color: [f32; 4],
    pulse: AudioPulse,
    dial: Option<f32>,
    hour: Option<ShowHour>,
) -> Frame {
    // Run backwards it is the same: it starts at 0 either way.
    let t = t.abs();
    let sheet = sheet(&c);
    let grid = sheet.grid;
    let doors = shutters(t, pulse, hour);
    let paints: [[f64; 3]; SHUTTERS] = std::array::from_fn(|cell| grid.paint(cell));
    let lamp = lamp(dial);
    let up = FIRST + (1.0 - FIRST) * smoothstep(0.0, UP, t);
    // One pixel across a shutter, and the light today's spills on the shut ones round it.
    let soft = c.px / grid.shutter().0;
    let day = hour.map_or(Some(UNTOLD_DAY), |h| day_of(h.date));
    let spill = (0..SHUTTERS)
        .find(|&cell| Some(number(cell)) == day)
        .map(|cell| (cell, grid.middle(cell), 0.4 * doors[cell].swing()))
        .filter(|(_, _, gain)| *gain > 0.0);
    let turns = doors.map(|d| (d.swing(), d.number()));
    let wide = c.w as usize;
    c.paint(color, move |x, y| {
        let spot = &sheet.spots[y as usize * wide + x as usize];
        let Some(cell) = spot.cell.map(usize::from) else {
            return [0.0; 3];
        };
        let door = &doors[cell];
        let (swing, number) = turns[cell];
        let (s, r) = (f64::from(spot.s), f64::from(spot.r));
        // The shutter itself, darker as it turns away.
        let slat = f64::from(spot.shade) * (1.0 - 0.5 * swing);
        let ink = f64::from(spot.digit) * number;
        let mut rgb: [f64; 3] =
            std::array::from_fn(|i| paints[cell][i] * slat * (1.0 - ink) + CREAM[i] * ink);
        if let Some((_, (mx, my), gain)) = spill.filter(|(from, ..)| *from != cell && door.shut()) {
            let (u, v) = c.uv(x, y);
            let (dx, dy) = (u * c.ax - mx, v * c.ay - my);
            let k = gain * (-(dx * dx + dy * dy) / (0.8 * grid.tall * grid.tall)).exp();
            for (part, l) in rgb.iter_mut().zip(lamp) {
                *part *= 1.0 + k * l;
            }
        }
        // How far across it still reaches; what is behind shows past that. The further of ajar
        // and turned, not their sum: as it goes from one to the other nothing covers up again.
        let lift = door.crack
            + door.upper * smoothstep(0.5, 0.15, r)
            + door.lower * smoothstep(0.5, 0.85, r);
        let reach = 1.0 - lift.max(0.9 * swing);
        let behind = 1.0 - cover(reach - s, soft);
        if behind > 0.0 {
            let glow = GLOW * door.glow * (1.0 - swing);
            let lit =
                std::array::from_fn(|i| (f64::from(spot.scene[i]) + glow) * lamp[i] * door.lamp);
            over(&mut rgb, lit, behind);
        }
        let k = f64::from(spot.edge) * up;
        rgb.map(|v| v.min(MOST) * k)
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
#[path = "advent_door_tests.rs"]
mod tests;
