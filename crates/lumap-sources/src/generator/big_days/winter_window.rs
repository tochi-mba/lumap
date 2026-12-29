//! *Winter window*: the surface is a window, and behind it a snowy wood under the moon with
//! one lit cottage. Frost grows from the corners of its panes, snow gathers on its bars and on
//! the sill, and a candle stands inside and warms whatever is near it. Now and then, and
//! whenever the big moment is asked for, a sleigh crosses the moon.

use super::sheet::{
    add, chance, cloud, edge, lay, noise, shown, step, swing, times, turn, At, Rgb, Sheet,
};
use super::{kept, sleigh, Canvas, Scene};
use crate::Frame;
use std::f32::consts::{FRAC_PI_2, FRAC_PI_4, PI};
use std::sync::Arc;

/// How wide the frame round the glass is, how thick half a bar is, and how high the sill.
const FRAME: f32 = 0.042;
const BAR: f32 = 0.011;
const SILL: f32 = 0.085;
/// How often the sleigh comes by itself, and how long it takes, in seconds.
const SLEIGH: (f64, f64) = (170.0, 7.5);
/// The light of the snow and the frost, and of the candle.
const COOL: Rgb = [0.50, 0.70, 1.0];
const WARM: Rgb = [1.0, 0.55, 0.18];

/// How the window is divided, and where things stand in it.
#[derive(Debug, Clone)]
struct Plan {
    ax: f32,
    ay: f32,
    /// Panes across and down, and how big one is.
    panes: (usize, usize),
    pane: At,
    /// Where the moon is and its radius.
    moon: At,
    moon_r: f32,
    /// How much bigger the land is on a tall window, and where the wood meets the sky.
    zoom: f32,
    land: f32,
    /// The candles on the sill: where each stands and how tall it is.
    candles: Vec<(At, f32)>,
}

impl Plan {
    fn of(c: &Canvas) -> Self {
        let (ax, ay) = (c.ax as f32, c.ay as f32);
        let count = |side: f32, pane: f32| ((side / pane).round() as usize).max(2);
        let across = count(ax, 0.55);
        let down = if ax > 2.5 { 2 } else { count(ay, 0.62) };
        let pane = (
            (ax - 2.0 * FRAME) / across as f32,
            (ay - FRAME - SILL) / down as f32,
        );
        let zoom = (1.0 + 0.42 * (ay - 1.0)).min(1.55);
        let middle = |i: usize| FRAME + pane.0 * (i as f32 + 0.5);
        let candles = if across < 4 {
            let x = middle(across - 1);
            vec![((x, ay - 0.050), 0.20), ((x + 0.075, ay - 0.042), 0.12)]
        } else {
            (0..across)
                .filter(|i| i % 3 == 2 || *i == 0)
                .map(|i| ((middle(i), ay - 0.050), 0.17 + 0.05 * (i % 2) as f32))
                .collect()
        };
        Self {
            ax,
            ay,
            panes: (across, down),
            pane,
            moon: (
                middle(if across < 4 { across - 1 } else { across - 2 }),
                FRAME + pane.1 * 0.5,
            ),
            moon_r: (0.095 * zoom).min(0.34 * pane.0.min(pane.1)),
            zoom,
            land: ay - 0.36 * zoom,
            candles,
        }
    }

    /// Where the cottage stands: in the pane the moon is not in.
    fn cottage(&self) -> f32 {
        FRAME + self.pane.0 * if self.panes.0 < 4 { 0.5 } else { 1.5 }
    }

    /// How far a place is from the four edges of its pane, inwards: left, right, up, down.
    fn within(&self, x: f32, y: f32) -> (f32, f32, f32, f32, usize) {
        let part = |v: f32, size: f32, count: usize| {
            let i = ((v / size).max(0.0) as usize).min(count - 1);
            let bar = |inner: bool| if inner { BAR } else { 0.0 };
            let (low, high) = (i as f32 * size, (i + 1) as f32 * size);
            (v - low - bar(i > 0), high - v - bar(i + 1 < count), i)
        };
        let (left, right, _) = part(x - FRAME, self.pane.0, self.panes.0);
        let (up, down, row) = part(y - FRAME, self.pane.1, self.panes.1);
        (left, right, up, down, row)
    }
}

/// All that stands still at one pixel of the window, packed small: a window has half a million.
#[derive(Debug, Clone, Copy, Default)]
struct Still {
    /// The night outside, each part 0 to 2.
    sky: [u16; 3],
    /// When frost reaches it, on the frost's own clock (`u16::MAX`: never), and how white it is.
    frost_at: u16,
    frost: u8,
    /// How much of it is glass, and the lamplight of the cottage behind it.
    glass: u8,
    lamp: u8,
    /// How light the wood is.
    wood: u8,
    /// Snow that lies here once enough has fallen: how light it is and how much it takes.
    snow: u8,
    snow_at: u8,
    /// How much of the candles' light falls on it, 0 to 2.
    candle: u8,
    /// How much of it a candle's wax covers, how round that is there, and how much of the
    /// flame shines through it.
    wax: u8,
    round: u8,
    through: u8,
}

/// `v`, 0 to `top`, in a byte.
fn byte(v: f32, top: f32) -> u8 {
    ((v / top).clamp(0.0, 1.0) * 255.0).round() as u8
}

/// What [`byte`] packed.
#[inline]
fn part(v: u8, top: f32) -> f32 {
    f32::from(v) * (top / 255.0)
}

/// How light wood ever is.
const WOOD: f32 = 0.25;

impl Still {
    #[inline]
    fn sky(&self) -> Rgb {
        self.sky.map(|v| f32::from(v) * (2.0 / 65535.0))
    }
}

/// How far inside a snowy pine a place is, and how much snow lies there. The tree is `tall`
/// and stands on `foot`.
fn pine(at: At, foot: At, tall: f32, seed: f32) -> (f32, f32) {
    let v = (at.1 - (foot.1 - tall)) / tall;
    if !(0.0..=1.0).contains(&v) {
        return (-1.0, 0.0);
    }
    let layer = v * 7.0 + 0.25 * seed.sin();
    let f = layer - layer.floor();
    let side = if at.0 > foot.0 { 5.0 } else { 0.0 };
    let ragged = 0.88 + 0.24 * noise(at.1 / tall * 38.0 + seed * 9.0, side + seed, 0.0);
    let half = if v > 0.94 {
        tall * 0.02
    } else {
        tall * (0.03 + 0.27 * v.powf(0.85)) * (0.55 + 0.45 * f) * ragged
    };
    let snow = (1.0 - f) * (0.6 + 0.8 * noise(at.0 / tall * 26.0, at.1 / tall * 26.0, seed));
    (half - (at.0 - foot.0).abs(), snow)
}

/// A row of pines: which row it is, where its feet are, how tall they are, how many, how light.
struct Row {
    seed: i64,
    foot: f32,
    tall: f32,
    count: usize,
    light: f32,
}

fn pines(sky: &mut Sheet<Rgb>, ax: f32, row: &Row) {
    let px = sky.px() * 1.2;
    for i in 0..row.count {
        let seed = row.seed as f32 + i as f32 * 1.7;
        let foot = (
            (i as f32 + 0.15 + 0.7 * chance(i, 3, row.seed)) * ax / row.count as f32,
            row.foot + 0.03 * chance(i, 7, row.seed),
        );
        let tall = row.tall * (0.65 + 0.6 * chance(i, 5, row.seed));
        sky.each(
            (foot.0 - 0.35 * tall, foot.1 - tall),
            (foot.0 + 0.35 * tall, foot.1),
            |p, x, y| {
                let (inside, snow) = pine((x, y), foot, tall, seed);
                let share = edge(inside, px);
                if share > 0.0 {
                    // The moon is to the right of them.
                    let lit = 0.5 + 0.5 * ((x - foot.0) / (tall * 0.18)).clamp(-1.0, 1.0);
                    let e = row.light * (0.35 + 0.65 * snow * snow * (0.5 + 0.9 * lit));
                    lay(p, [e * 0.50, e * 0.72, e * 1.12], share);
                }
            },
        );
    }
}

/// The cottage: `lamp` gets the light in its windows.
fn cottage(sky: &mut Sheet<Rgb>, lamp: &mut Sheet<f32>, foot: At, size: f32) {
    let px = sky.px() / size;
    let (from, to) = (
        (foot.0 - 1.1 * size, foot.1 - 1.6 * size),
        (foot.0 + 1.1 * size, foot.1 + 0.02),
    );
    let local = |x: f32, y: f32| ((x - foot.0) / size, (y - foot.1) / size);
    sky.each(from, to, |p, x, y| {
        let (x, y) = local(x, y);
        let gable = (y + 1.22) - x.abs() * 0.88;
        let wall = edge(0.62 - x.abs(), px) * edge(-y, px) * edge(gable, px);
        lay(p, [0.060, 0.046, 0.062], wall);
        let roof = edge(0.085 - (gable + 0.06).abs(), px) * edge(0.82 - x.abs(), px);
        let l = if x > 0.0 { 0.68 } else { 0.50 };
        lay(p, [l * 0.68, l * 0.84, l * 1.1], roof);
        let chimney =
            edge(0.09 - (x - 0.36).abs(), px) * edge(0.2 - (y + 1.18).abs(), px) * edge(-gable, px);
        lay(p, [0.09, 0.07, 0.09], chimney);
    });
    lamp.each(from, to, |p, x, y| {
        let (x, y) = local(x, y);
        let bars = |x: f32| {
            (1.0 - 0.75 * edge(0.018 - x.abs(), px))
                * (1.0 - 0.75 * edge(0.018 - (y + 0.36).abs(), px))
        };
        let pane = |at: f32| {
            edge(0.13 - (x - at).abs(), px) * edge(0.14 - (y + 0.36).abs(), px) * bars(x - at)
        };
        let round = edge(0.10 - x.hypot(y + 0.80), px);
        *p = pane(-0.32).max(pane(0.32)).max(round);
    });
}

/// The night, the moon, the far hills and the snow in front of them, at one place.
fn night(plan: &Plan, px: f32, x: f32, y: f32) -> Rgb {
    let zoom = plan.zoom;
    let k = (y / plan.land).min(1.0);
    let mut p = [
        0.012 + 0.075 * k * k,
        0.026 + 0.135 * k * k,
        0.095 + 0.265 * k * k,
    ];
    let (dx, dy, r) = (x - plan.moon.0, y - plan.moon.1, plan.moon_r);
    let d = dx.hypot(dy);
    let halo =
        0.26 * (1.0 - d / 0.80).max(0.0).powi(3) + 0.24 * (1.0 - d / (r * 2.7)).max(0.0).powi(2);
    for (v, c) in p.iter_mut().zip([0.75, 0.86, 1.0]) {
        *v += halo * c;
    }
    let disc = edge(r - d, px);
    if disc > 0.0 {
        let seas = step(
            0.36,
            0.56,
            cloud(dx / r * 1.3 + 3.0, dy / r * 1.3 + 9.0, 1.0, 4),
        );
        let l =
            1.04 + 0.14 * cloud(x * 17.0, y * 17.0, 3.0, 3) - 0.24 * seas - 0.18 * (d / r).powi(4);
        lay(&mut p, [l, l * 0.97, l * 0.88], disc);
    } else if k < 0.8 {
        // Stars as big as they look, whatever the picture's size.
        let cell = ((x / 0.0037) as usize, (y / 0.0037) as i64);
        if chance(cell.0, cell.1, 5) > 0.9985 {
            let star = 0.45 * (1.0 - k) * chance(cell.0, cell.1, 9) + 0.1;
            p = p.map(|v| v + star);
        }
    }
    let ridge = plan.land - zoom * (0.02 + 0.18 * cloud(x * 2.2 / zoom + 2.0, 1.0, 4.0, 4));
    lay(&mut p, [0.050, 0.082, 0.185], edge(y - ridge, px * 2.0));
    for i in 0..2_u8 {
        let n = f32::from(i);
        let roll = (x / zoom * (2.6 - n) + n * 2.0 + 1.0).sin();
        let top = plan.land + zoom * (0.055 + 0.085 * n + 0.045 * roll);
        let share = edge(y - top, px * 1.5);
        if share > 0.0 {
            let l = 0.27
                + 0.17 * n
                + 0.22 * (-(y - top) * 22.0).exp()
                + 0.14 * (cloud(x * 5.0, y * 16.0, 8.0 + n, 3) - 0.45);
            lay(&mut p, [l * 0.62, l * 0.78, l * 1.12], share);
        }
    }
    p
}

/// What of the window itself is at a place: the glass, the wood and the snow on them.
fn joinery(plan: &Plan, px: f32, x: f32, y: f32) -> Still {
    let (left, right, up, down, row) = plan.within(x, y);
    let inside = left.min(right).min(up.min(down));
    let glass = edge(inside, px);
    let grain = 0.75 + 0.5 * noise(x * 9.0 + y * 70.0, y * 9.0 + x * 70.0, 2.0);
    // The wood is bevelled: its side towards the pane catches the light.
    let bevel = (-(-inside).max(0.0) / 0.004).exp();
    // And it ends in black before the picture does, so that the light has no box.
    let rim = x.min(plan.ax - x).min(y).min(plan.ay - y);
    let ends = step(px * 0.5, 0.018, rim);
    let mut still = Still {
        glass: byte(glass, 1.0),
        wood: byte((0.050 + 0.10 * bevel) * grain * (1.0 - glass) * ends, WOOD),
        snow_at: 255,
        ..Still::default()
    };
    if row + 1 == plan.panes.1 && down <= 0.0 {
        // The sill, deep in snow at the back and darker towards the room.
        let k = -down;
        let round = (1.0 + left.min(right).min(0.0) * 24.0).max(0.0);
        let l = 0.80 * (-k * 10.0).exp() * (0.8 + 0.35 * cloud(x * 6.0, y * 20.0, 5.0, 3));
        still.glass = 0;
        still.snow = byte(l * round * ends, 1.0);
        still.snow_at = 0;
        return still;
    }
    // Snow on every bar, highest in the middle of the pane, for the most that ever falls.
    let bar = row as f32;
    let heap = 0.55 + 0.55 * cloud(x * 7.0, bar * 3.0, 6.0, 3) + 0.10 * noise(x * 40.0, bar, 2.0);
    let middle = (left.min(right) / 0.11 + 0.10).clamp(0.0, 1.0).sqrt();
    let deep = if row + 1 == plan.panes.1 {
        0.085
    } else {
        0.048
    };
    let high = (deep * MOST_SNOW * heap * middle).max(1e-4);
    if inside > -0.004 && down > -0.004 && down < high {
        still.snow_at = byte(down.max(0.0) / high, 1.0).min(254);
        still.snow = byte(0.36 + 0.12 * noise(x * 60.0, y * 60.0, 1.0), 1.0);
    }
    still
}

/// How much snow there is when the dial is all the way down, and all the way up.
const LEAST_SNOW: f32 = 0.35;
const MOST_SNOW: f32 = 1.65;

/// The frost on the panes: when it reaches each pixel, and how white it is there.
struct Frost {
    at: Sheet<(f32, f32)>,
}

impl Frost {
    /// One straight needle of ice from `a` to `b`, reached at `when.0` and grown at `when.1`.
    fn needle(&mut self, a: At, b: At, when: (f32, f32), half: f32, white: f32) {
        let px = self.at.px();
        let r = half * 2.6 + px;
        let (dx, dy) = (b.0 - a.0, b.1 - a.1);
        let long = dx * dx + dy * dy + 1e-12;
        self.at.each(
            (a.0.min(b.0) - r, a.1.min(b.1) - r),
            (a.0.max(b.0) + r, a.1.max(b.1) + r),
            |(at, lum), x, y| {
                let u = (((x - a.0) * dx + (y - a.1) * dy) / long).clamp(0.0, 1.0);
                let d = (x - a.0 - dx * u).hypot(y - a.1 - dy * u);
                let k = white * (edge(half - d, px) + 0.22 * (1.0 - d / r).max(0.0));
                if k > 0.01 {
                    if k > *lum * 0.6 {
                        *at = at.min(when.0 + (when.1 - when.0) * u + d * 0.6);
                    }
                    *lum = lum.max(k.min(1.0));
                }
            },
        );
    }

    /// One fern: a stem that bends, with feathers on both sides, inside the pane `pane`.
    fn fern(&mut self, from: At, lean: f32, long: f32, seed: usize, pane: (At, At)) {
        const JOINTS: u8 = 22;
        let inside =
            |p: At| p.0 > pane.0 .0 && p.0 < pane.1 .0 && p.1 > pane.0 .1 && p.1 < pane.1 .1;
        let s = seed as i64;
        let joint = long / f32::from(JOINTS);
        let bend = (chance(seed, 1, 1) - 0.5) * 0.10;
        let (mut at, mut lean, mut t) = (from, lean, 0.02 * chance(seed, 4, 4));
        for i in 0..JOINTS {
            let f = f32::from(i) / f32::from(JOINTS);
            let next = (at.0 + lean.cos() * joint, at.1 + lean.sin() * joint);
            if !inside(next) {
                break;
            }
            self.needle(at, next, (t, t + joint), 0.0022 * (1.0 - f) + 0.0006, 0.95);
            for side in [-1_i8, 1] {
                let which = i64::from(side);
                let feather = long
                    * 0.34
                    * (1.0 - f).powf(0.8)
                    * (0.6 + 0.6 * chance(usize::from(i), s, which + 3))
                    * (f * 5.0 + 0.3).min(1.0);
                let out = f32::from(side) * (0.95 + 0.1 * chance(usize::from(i), s, 7));
                self.feather(at, (lean + out, f32::from(side)), feather, t, &inside);
            }
            (at, t, lean) = (next, t + joint, lean + bend);
        }
    }

    /// One feather of a fern, with barbs of its own; `way` is where it points and its side.
    fn feather(
        &mut self,
        from: At,
        way: (f32, f32),
        long: f32,
        since: f32,
        inside: &impl Fn(At) -> bool,
    ) {
        const PARTS: u8 = 5;
        let part = long / f32::from(PARTS);
        let (mut at, mut lean) = (from, way.0);
        for j in 0..PARTS {
            let g = f32::from(j) / f32::from(PARTS);
            let next = (at.0 + lean.cos() * part, at.1 + lean.sin() * part);
            if !inside(next) {
                return;
            }
            let t = since + long * g;
            let white = 0.75 * (1.0 - 0.4 * g);
            self.needle(at, next, (t, t + part), 0.0013 * (1.0 - g) + 0.0004, white);
            let barb = long * 0.30 * (1.0 - g);
            for side in [-0.85, 0.85] {
                let end = (
                    at.0 + (lean + side).cos() * barb,
                    at.1 + (lean + side).sin() * barb,
                );
                if barb > 0.006 && inside(end) {
                    self.needle(at, end, (t, t + barb), 0.0008, 0.5);
                }
            }
            at = next;
            lean -= way.1 * 0.05;
        }
    }

    /// The frost of the whole window.
    fn grown(c: &Canvas, plan: &Plan) -> Self {
        let mut frost = Self {
            at: Sheet::filled(c, (f32::MAX, 0.0)),
        };
        let mut seed = 0;
        for i in 0..plan.panes.0 {
            for j in 0..plan.panes.1 {
                let from = (
                    FRAME + i as f32 * plan.pane.0,
                    FRAME + j as f32 * plan.pane.1,
                );
                let to = (from.0 + plan.pane.0, from.1 + plan.pane.1);
                let corners = [
                    (from.0 + 0.012, from.1 + 0.012, FRAC_PI_4, 0.45),
                    (to.0 - 0.012, from.1 + 0.012, FRAC_PI_2 + FRAC_PI_4, 0.45),
                    (from.0 + 0.012, to.1 - 0.012, -FRAC_PI_4, 0.62),
                    (to.0 - 0.012, to.1 - 0.012, -FRAC_PI_2 - FRAC_PI_4, 0.62),
                ];
                for (x, y, lean, long) in corners {
                    for q in [-2.0_f32, -1.0, 0.0, 1.0, 2.0] {
                        let lean = lean + q * 0.36 + (chance(seed, 2, 2) - 0.5) * 0.25;
                        let long =
                            plan.pane.0.min(plan.pane.1) * long * (0.55 + 0.6 * chance(seed, 3, 3));
                        frost.fern((x, y), lean, long, seed, (from, to));
                        seed += 1;
                    }
                }
            }
        }
        // The soft bloom of ice along every edge.
        let near = |x: f32, y: f32| {
            let (left, right, up, down, _) = plan.within(x, y);
            left.min(right).min(up.min(down))
        };
        frost.at.redo(|(x, y), (at, lum)| {
            let d = near(x, y);
            if d <= 0.0 || d > 0.12 {
                return (at, lum);
            }
            let far = 0.020 + 0.10 * cloud(x * 14.0, y * 14.0, 1.0, 4);
            let grain = 0.55 + 0.75 * noise(x * 150.0, y * 150.0, 3.0);
            let k = 0.62 * (1.0 - d / far).max(0.0).powf(1.3) * grain;
            if k > lum {
                (at.min(d * 1.1), k)
            } else {
                (at, lum)
            }
        });
        frost
    }
}

/// Everything about a window that stands still.
struct Window {
    plan: Plan,
    still: Sheet<Still>,
}

fn window(c: &Canvas) -> Window {
    let plan = Plan::of(c);
    let px = 1.0 / c.w.min(c.h) as f32;
    let mut sky = Sheet::made(c, [0.0; 3], |(x, y)| night(&plan, px, x, y));
    let mut lamp = Sheet::filled(c, 0.0);
    let (zoom, land) = (plan.zoom, plan.land);
    let many = |n: f32| (plan.ax * n / zoom) as usize;
    let rows = [
        (11, 0.03, 0.15, many(13.0), 0.22),
        (23, 0.085, 0.25, many(5.0) + 1, 0.36),
        (37, 0.20, 0.46, many(2.2) + 1, 0.52),
    ];
    for (seed, foot, tall, count, light) in rows {
        let row = Row {
            seed,
            foot: land + foot * zoom,
            tall: tall * zoom,
            count,
            light,
        };
        pines(&mut sky, plan.ax, &row);
    }
    let foot = (plan.cottage(), land + 0.165 * zoom);
    cottage(&mut sky, &mut lamp, foot, 0.115 * zoom);
    let frost = Frost::grown(c, &plan);
    let mut still = Sheet::made(c, Still::default(), |(x, y)| {
        let mut s = joinery(&plan, px, x, y);
        let light: f32 = plan
            .candles
            .iter()
            .map(|((cx, cy), tall)| {
                let d = (x - cx).hypot((y - (cy - tall - 0.03)) * 0.9);
                0.42 / (1.0 + (d / 0.13).powi(2)) * (1.0 - d / 1.1).max(0.0)
            })
            .sum();
        s.candle = byte(light, 2.0);
        for (foot, tall) in &plan.candles {
            wax(&mut s, *foot, *tall, px, x, y);
        }
        s
    });
    let drawn = sky.at.iter().zip(&lamp.at).zip(&frost.at.at);
    for (s, ((sky, lamp), (at, lum))) in still.at.iter_mut().zip(drawn) {
        s.sky = sky.map(|v| (v.clamp(0.0, 2.0) * 32767.5) as u16);
        s.lamp = byte(*lamp, 1.0);
        s.frost = byte(*lum, 1.0);
        s.frost_at = if *at < 1.0 {
            (at.max(0.0) * 60_000.0) as u16
        } else {
            u16::MAX
        };
    }
    Window { plan, still }
}

/// The snow that falls at three depths, `amount` 0 to 1 of it.
fn falling(sky: &mut Sheet<Rgb>, plan: &Plan, t: f64, amount: f32) {
    let many = (40.0 + 420.0 * amount) * (plan.ax * plan.ay).sqrt();
    let drop = plan.ay + 0.1;
    for k in 0..many as usize {
        let which = chance(k, 11, 1);
        let (r, speed, light) = if which < 0.55 {
            (0.0032, 0.055, 0.55)
        } else if which < 0.9 {
            (0.0065, 0.10, 0.60)
        } else {
            (0.013, 0.18, 0.40)
        };
        let r = r * (0.7 + 0.6 * chance(k, 13, 1));
        let speed = speed * (0.8 + 0.4 * chance(k, 17, 1));
        let (down, nth) = turn(t, f64::from(drop / speed), chance(k, 19, 1));
        let sway = 0.03 * swing(t, 0.7 * (0.6 + f64::from(chance(k, 29, 1))), k as f32);
        let x = chance(k, 23, nth) * (plan.ax + 0.2) - 0.1 + sway;
        let at = (x, down * drop - 0.05);
        sky.light(at, r * 1.7, [light * 0.86, light * 0.94, light * 1.05]);
    }
}

/// The wax and the wick of the candle on `foot`, `tall` high, at a place.
fn wax(still: &mut Still, foot: At, tall: f32, px: f32, x: f32, y: f32) {
    const R: f32 = 0.026;
    let (u, top) = ((x - foot.0) / R, foot.1 - tall);
    let rim = top + 0.25 * R * (u * 2.0).cos() + 0.12 * R * (u * 9.0).sin();
    let share = edge(R - u.abs() * R, px) * edge(y - rim, px) * edge(foot.1 - y, px);
    if share > 0.0 {
        still.wax = byte(share, 1.0);
        still.through = byte((-(y - top) / tall * 2.3).exp(), 1.2);
        still.round = byte(0.35 + 0.65 * (1.0 - u * u).max(0.0).sqrt(), 1.0);
    }
    let wick =
        edge(0.0016 - (x - foot.0).abs(), px) * edge(rim - y, px) * edge(y - top + 0.014, px);
    if wick > 0.0 {
        still.wax = still.wax.max(byte(wick, 1.0));
        still.round = 60;
    }
}

/// A candle's flame standing on `foot`.
pub(super) fn flame(out: &mut Sheet<Rgb>, foot: At, tall: f32, t: f64, k: f32) {
    let sway = 0.10 * swing(t, 2.1, k) + 0.06 * swing(t, 5.3, k * 2.0);
    let tall = tall * (1.0 + 0.06 * swing(t, 7.1, k) + 0.05 * swing(t, 4.3, k * 3.0));
    out.each(
        (foot.0 - tall * 0.5, foot.1 - tall * 1.1),
        (foot.0 + tall * 0.5, foot.1 + tall * 0.2),
        |p, x, y| {
            let v = (foot.1 - y) / tall;
            if !(-0.12..=1.0).contains(&v) {
                return;
            }
            let across = (x - foot.0) / tall - sway * v * v;
            let u = (v + 0.12) / 1.12;
            let half = 0.20 * (PI * u.powf(0.62)).sin() * (1.0 - 0.35 * u) + 1e-4;
            let d = 1.0 - across.abs() / half;
            if d > 0.0 {
                let e = (d * 2.2).min(1.0);
                let core = (d * 1.5 - 0.15).clamp(0.0, 1.0) * (1.0 - 0.55 * u);
                // Blue and clear just above the wick.
                let low = (1.0 - u * 5.0).max(0.0);
                p[0] += e * (1.0 - 0.75 * low);
                p[1] += e * (0.50 + 0.42 * core) * (1.0 - 0.6 * low);
                p[2] += e * (0.10 + 0.62 * core * core) + 0.45 * low * e;
            }
        },
    );
}

/// Draws one frame of the window.
pub(super) fn draw(s: &Scene) -> Frame {
    let kept = kept("winter window", &s.c, || window(&s.c));
    let plan = &kept.plan;
    let t = s.t;
    let mut air = Sheet::dark(&s.c);
    falling(&mut air, plan, t, s.dial);
    if let Some(into) = s.moment_or_own(SLEIGH.0, SLEIGH.1) {
        let behind = |i: usize| kept.still.at[i].sky();
        let over = sleigh::Sky {
            ax: plan.ax,
            moon: plan.moon,
            moon_r: plan.moon_r,
            behind: &behind,
        };
        sleigh::cross(&mut air, &over, into / SLEIGH.1 as f32, t);
    }
    let flicker = 1.0
        + 0.07 * swing(t, 7.3, 0.0)
        + 0.06 * swing(t, 4.1, 1.0)
        + 0.05 * swing(t, 11.7, 0.0)
        + 0.25 * s.pulse.bass
        + 0.15 * s.pulse.beat_hit;
    // Wide soft candle halos go on a quarter-size sheet (16x fewer writes); flames stay full-res.
    let mut glow = Sheet::small(&s.c);
    let mut near = Sheet::dark(&s.c);
    for (i, (foot, tall)) in plan.candles.iter().enumerate() {
        let top = foot.1 - tall;
        glow.light(
            (foot.0, top - 0.03),
            0.22,
            times([0.30, 0.15, 0.035], flicker),
        );
        flame(&mut near, (foot.0, top - 0.012), 0.085, t, i as f32 * 2.0);
    }
    // The frost creeps in and draws back over five minutes, and the snow builds up over seven.
    let frost = 0.20 + 0.20 * swing(t, std::f64::consts::TAU / 300.0, -1.2);
    let fallen = 0.72 - 0.28 * swing(t, std::f64::consts::TAU / 420.0, FRAC_PI_2);
    let amount = LEAST_SNOW + (MOST_SNOW - LEAST_SNOW) * s.dial;
    let lamps = 0.93 + 0.05 * swing(t, 3.1, 0.0);
    let (air, glow, near) = (Arc::new(air), Arc::new(glow), Arc::new(near));
    let drawn = {
        let (kept, air, glow, near) = (
            Arc::clone(&kept),
            Arc::clone(&air),
            Arc::clone(&glow),
            Arc::clone(&near),
        );
        let c = s.c;
        let wide = c.w as usize;
        c.paint(s.color, move |x, y| {
            let i = y as usize * wide + x as usize;
            let still = &kept.still.at[i];
            let candle = part(still.candle, 2.0) * flicker;
            let since = frost - f32::from(still.frost_at) / 60_000.0;
            let ice = part(still.frost, 1.0) * step(0.0, 0.06, since);
            let (mut glass, mut snow) = (part(still.glass, 1.0), 0.0);
            if still.snow > 0 {
                let need = part(still.snow_at, 1.0) * (MOST_SNOW / amount);
                let lies = ((fallen - need) * 7.0).clamp(0.0, 1.0);
                let deep = if still.snow_at == 0 {
                    0.0
                } else {
                    0.45 * need.min(1.0)
                };
                snow = (part(still.snow, 1.0) + deep) * lies;
                glass *= 1.0 - lies;
            }
            let (sky, lamp) = (still.sky(), part(still.lamp, 1.0) * lamps);
            let wood = part(still.wood, WOOD);
            let mut out: Rgb = [0.0; 3];
            for (j, v) in out.iter_mut().enumerate() {
                let outside = sky[j] + lamp * [1.0, 0.62, 0.20][j] + air.at[i][j];
                let pane =
                    outside * (1.0 - 0.75 * ice) + ice * (0.56 * COOL[j] + 1.6 * candle * WARM[j]);
                *v = pane * glass
                    + wood * ([0.55, 0.62, 0.85][j] + candle * [7.2, 4.05, 1.65][j])
                    + snow * (0.80 * COOL[j] + 1.7 * candle * WARM[j]);
            }
            if still.wax > 0 {
                let l = (0.20 + 0.85 * part(still.through, 1.2) * flicker) * part(still.round, 1.0);
                lay(&mut out, [l, l * 0.70, l * 0.42], part(still.wax, 1.0));
            }
            add(&mut out, glow.soft(x, y), 1.0);
            add(&mut out, near.at[i], 1.0);
            let (u, v) = c.uv(x, y);
            let ends = step(c.px as f32 * 0.5, 0.03, c.border(u, v) as f32);
            shown(out.map(|ch| ch * ends))
        })
    };
    Sheet::done(air);
    Sheet::done(glow);
    Sheet::done(near);
    drawn
}
