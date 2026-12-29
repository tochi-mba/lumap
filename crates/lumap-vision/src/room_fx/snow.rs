//! Snow that settles: three depths of snowfall (a deep blue haze of far flakes, the ones that
//! land, and a few big soft ones close by) in a wind that never blows the same way twice, and
//! drifts that grow on the room's real ledges with icicles under them.
//!
//! Every twenty seconds or so (on the bar, with music) a gust crosses the room: the flakes
//! streak, the drifts smoke off their ledges and the edges it passes glint. On a beat the
//! drifts hop, as dust does on a loudspeaker, and the icicles ring in turn. A located lamp is
//! an ember in its own colour: flakes swirl round it, some one way and some the other, drifts
//! near it melt and drip, and its trigger is a blast that clears the snow round it. People's
//! shadows gather snow on their heads and shoulders and shed it when they move.
//!
//! A drift is a depth for every pixel along its ledge, so it is smooth and as wide as the ledge
//! is. With no ledge there is a snowy ground along the bottom of the picture.

use super::fx_kit::{ease_out, light_edges_near, swell, Afterglow, BigMoments, FadeEnvelope};
use super::nature::{share, Drive};
use super::nature_kit::{bit, dot, lamp_tone, mix, shade, vec, Grain, Pulls};
use super::wonder_kit::cap_out_rgb;
use super::{Lamp, MAX_LAMPS};
use crate::image::Rgba;
use crate::paint::light::{self, Bloom};
use crate::physics::rng::Rng;
use crate::room_fields::RoomFields;
use std::ops::Range;

mod air;

/// The most flakes in the air at full intensity: far, landing and near ones.
const FLAKES: [usize; 3] = [640, 460, 40];
/// The share of the landing flakes that come down on the first ledge under them; the others
/// fall in front of the wall, so there is snow under a long shelf too.
const LANDS: f32 = 0.4;
/// How fast each depth falls, in 360ths of the frame's height a second.
const FALLS: [f32; 3] = [20.0, 44.0, 78.0];
/// The most specks of powder, meltwater and sparks at once.
pub const MOTES: usize = 1500;
/// The most ledges snow lies on, and pixels along them all.
const LEDGES: usize = 64;
const CELLS: usize = 8192;
/// The most icicles.
const ICICLES: usize = 120;
/// How deep a drift gets, and the ground of a room with no ledges, in 360ths of the height.
const DRIFT: f32 = 13.0;
const GROUND: f32 = 34.0;
/// A ledge nearer the top of the picture than this, in 360ths of the height, is left bare:
/// there is no room over it for snow, and it would keep the snow off the whole wall.
const HIGH: f32 = 16.0;
/// Ledges that together span less than this share of the frame's width leave it a ground.
const FEW: f32 = 0.2;
/// The least and most seconds between two gusts, and how long one takes across the room.
const GUST_EVERY: (f32, f32) = (15.0, 22.0);
const GUST_CROSSES: f32 = 1.3;
/// How far a lamp's warmth reaches, in 360ths of the height.
const WARM: f32 = 74.0;
/// How long a blast from a lamp lasts, in seconds, and how far it reaches.
const BLAST: f32 = 0.8;
const BLAST_REACH: f32 = 125.0;

#[derive(Debug, Clone, Copy)]
struct Flake {
    p: [f32; 2],
    v: [f32; 2],
    /// 0 far, 1 landing, 2 near.
    depth: usize,
    size: f32,
    phase: f32,
}

/// One pixel along a ledge.
#[derive(Debug, Clone, Copy)]
struct Cell {
    x: f32,
    /// The ledge's height.
    y: f32,
    /// How deep snow can lie here: less toward the ledge's ends.
    most: f32,
    depth: f32,
}

#[derive(Debug, Clone, Copy)]
struct Icicle {
    p: [f32; 2],
    most: f32,
    len: f32,
    wide: f32,
    /// When it last rang.
    rang: f32,
}

/// What a speck in the air is.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    /// Blown snow: goes with the wind and hangs.
    Powder,
    /// Snow the beat or a person threw up, and meltwater: falls.
    Falling,
}

#[derive(Debug, Clone, Copy)]
struct Mote {
    p: [f32; 2],
    v: [f32; 2],
    left: f32,
    life: f32,
    /// A lamp's colour, or the snow's own.
    tone: Option<[f32; 3]>,
    kind: Kind,
}

/// The Snow that settles simulation.
#[derive(Debug, Clone)]
pub struct Snowfall {
    width: u32,
    height: u32,
    /// Pixels to a 360th of the frame's height.
    unit: f32,
    flakes: Vec<Flake>,
    cells: Vec<Cell>,
    ledges: Vec<Range<usize>>,
    /// The cells of each column, top down: where column `x`'s start in `column`.
    starts: Vec<u32>,
    column: Vec<u32>,
    icicles: Vec<Icicle>,
    motes: Vec<Mote>,
    /// The top of the shadow in each column (the frame's height for none) and the snow on it.
    tops: Vec<f32>,
    dust: Vec<f32>,
    grain: Grain,
    rng: Rng,
    time: f32,
    moments: BigMoments,
    /// Which way the gust blows.
    toward: f32,
    beat_was: f32,
    beats: usize,
    pulls: Pulls,
    /// Seconds since each lamp's blast.
    blasts: [f32; MAX_LAMPS],
    touched: u32,
    glow: Afterglow,
    bloom: Bloom,
    fade: FadeEnvelope,
}

/// Masks rendered light out of solid unreached occluder pixels (`1.0 - unreached_mask`).
fn mask_unreached(out: &mut Rgba, fields: &RoomFields) {
    let n = out.width as usize * out.height as usize;
    if n == 0 || (out.width, out.height) != (fields.width, fields.height) {
        return;
    }
    if fields.unreached_mask.data.len() != n || out.data.len() != n * 4 {
        return;
    }
    for (px, &u) in out
        .data
        .chunks_exact_mut(4)
        .zip(&fields.unreached_mask.data)
    {
        if px[3] == 0 || !u.is_finite() || u <= 0.0 {
            continue;
        }
        let a = (f32::from(px[3]) * (1.0 - u).clamp(0.0, 1.0)).round() as u8;
        if a == 0 {
            px.fill(0);
        } else {
            px[3] = a;
        }
    }
}

/// The ledges snow lies on, each as its height along whole pixels from its left end: the scan's
/// ranked level rails (skipping unreached interiors), then long smoothed depth-step runs.
fn ledges_of(fields: &RoomFields, unit: f32) -> Vec<(usize, Vec<f32>)> {
    let (w, h) = (fields.width as usize, fields.height as usize);
    let has_unreached = fields.unreached_mask.data.len() == w * h;
    let mut rails: Vec<_> = fields.anchors.rails().filter(|r| r.is_level()).collect();
    rails.sort_by(|a, b| (b.score * b.length()).total_cmp(&(a.score * a.length())));
    let mut out: Vec<(usize, Vec<f32>)> = Vec::new();
    for rail in rails {
        let mid = rail.at(0.5);
        let deep = has_unreached
            && fields.unreached_mask.sample(mid[0], mid[1]) > 0.5
            && fields
                .unreached_mask
                .sample(mid[0], (mid[1] - 3.0 * unit).max(0.0))
                > 0.5
            && fields
                .unreached_mask
                .sample(mid[0], (mid[1] + 3.0 * unit).min(h as f32 - 1.0))
                > 0.5;
        if rail.a[1].min(rail.b[1]) < HIGH * unit || deep {
            continue;
        }
        let (a, b) = if rail.a[0] <= rail.b[0] {
            (rail.a, rail.b)
        } else {
            (rail.b, rail.a)
        };
        let (x0, x1) = (a[0].floor() as usize, (b[0].ceil() as usize).min(w));
        if x1 < x0 + 6 || out.len() >= LEDGES {
            continue;
        }
        let slope = (b[1] - a[1]) / (b[0] - a[0]).max(1.0);
        out.push((
            x0,
            (x0..x1)
                .map(|x| a[1] + slope * (x as f32 + 0.5 - a[0]))
                .collect(),
        ));
    }
    if fields.steps_proj.data.len() != w * h {
        return out;
    }
    let least = (24.0 * unit).max(12.0) as usize;
    for y in (HIGH * unit).ceil() as usize..h {
        let mut x = 0;
        while x < w {
            let from = x;
            while x < w
                && fields.steps_proj.data[y * w + x] > 0.5
                && !(has_unreached && fields.unreached_mask.data[y * w + x] > 0.5)
            {
                x += 1;
            }
            let close = |(x0, line): &(usize, Vec<f32>)| {
                let (lo, hi) = (from.max(*x0), x.min(*x0 + line.len()));
                (lo..hi).any(|cx| (line[cx - *x0] - y as f32).abs() < 12.0 * unit)
            };
            if x - from >= least && out.len() < LEDGES && !out.iter().any(close) {
                let raw: Vec<f32> = (from..x)
                    .map(|cx| {
                        let (mut sum, mut wt) = (0.0f32, 0.0f32);
                        for dy in -2i32..=2 {
                            let yy = (y as i32 + dy).clamp(0, h as i32 - 1) as usize;
                            let v = fields.steps_proj.data[yy * w + cx];
                            if v > 0.5 {
                                (sum, wt) = (sum + yy as f32 * v, wt + v);
                            }
                        }
                        if wt > 0.0 {
                            sum / wt
                        } else {
                            y as f32
                        }
                    })
                    .collect();
                let smooth = (0..raw.len())
                    .map(|i| {
                        (raw[i.saturating_sub(1)] + raw[i] * 2.0 + raw[(i + 1).min(raw.len() - 1)])
                            * 0.25
                    })
                    .collect();
                out.push((from, smooth));
            }
            x += 1;
        }
    }
    out
}

impl Snowfall {
    /// A winter's morning over `fields`: snow in the air and a first cover on the ledges.
    #[must_use]
    pub fn new(fields: &RoomFields, seed: u64) -> Self {
        let (w, h) = (fields.width.max(1), fields.height.max(1));
        let unit = h as f32 / 360.0;
        let grain = Grain::new(seed ^ 0x51);
        let mut rng = Rng::new(seed);
        let mut lines = ledges_of(fields, unit);
        let hung = lines.len();
        let span: usize = lines.iter().map(|(_, l)| l.len()).sum();
        if (span as f32) < FEW * w as f32 {
            lines.push((0, vec![h as f32 * 0.965; w as usize]));
        }
        let mut cells = Vec::with_capacity(CELLS.min(w as usize * LEDGES));
        let mut ledges = Vec::with_capacity(lines.len());
        let mut icicles = Vec::with_capacity(ICICLES);
        for (k, (x0, line)) in lines.iter().enumerate() {
            let from = cells.len();
            if from >= CELLS {
                break;
            }
            let ground = k >= hung;
            let n = line.len();
            for (i, y) in line.iter().enumerate().take(CELLS - from) {
                let x = (x0 + i) as f32 + 0.5;
                let end = (i.min(n - 1 - i) as f32 + 0.5) / (13.0 * unit);
                let dunes = grain.at(x / (34.0 * unit) + 17.0 * k as f32, k as f32 + 0.5);
                let most = if ground {
                    GROUND * unit * (0.25 + 0.75 * dunes)
                } else {
                    DRIFT * unit * end.min(1.0).sqrt() * (0.5 + 0.5 * dunes)
                };
                cells.push(Cell {
                    x,
                    y: *y,
                    most,
                    depth: most * 0.4,
                });
            }
            ledges.push(from..cells.len());
            if !ground {
                hang(&mut icicles, &cells[from..], unit, &mut rng);
            }
        }
        let (starts, column) = by_column(&cells, w as usize);
        let mut out = Self {
            width: w,
            height: h,
            unit,
            flakes: Vec::with_capacity(FLAKES.iter().sum()),
            cells,
            ledges,
            starts,
            column,
            icicles,
            motes: Vec::with_capacity(MOTES),
            tops: vec![h as f32; w as usize],
            dust: vec![0.0; w as usize],
            grain,
            rng,
            time: 0.0,
            moments: BigMoments::new(seed, GUST_EVERY.0, GUST_EVERY.1),
            toward: 1.0,
            beat_was: 0.0,
            beats: 0,
            pulls: Pulls::default(),
            blasts: [f32::INFINITY; MAX_LAMPS],
            touched: 0,
            glow: Afterglow::new(w, h),
            bloom: Bloom::default(),
            fade: FadeEnvelope::started(),
        };
        for (depth, many) in FLAKES.into_iter().enumerate() {
            for _ in 0..many {
                let mut f = out.flake(depth);
                f.p[1] = out.rng.unit() as f32 * h as f32;
                out.flakes.push(f);
            }
        }
        out
    }

    /// A new flake over the top of the frame.
    fn flake(&mut self, depth: usize) -> Flake {
        let u = self.rng.unit() as f32;
        let size = match depth {
            0 => 0.35 + 0.5 * u,
            1 => 0.9 + 1.1 * u * u,
            _ => 2.4 + 2.0 * u,
        };
        Flake {
            p: [
                self.rng.unit() as f32 * self.width as f32,
                -4.0 * self.unit * (1.0 + self.rng.unit() as f32),
            ],
            v: [0.0, FALLS[depth] * self.unit],
            depth,
            size: size * self.unit.max(0.5),
            phase: self.rng.unit() as f32 * std::f32::consts::TAU,
        }
    }

    /// How hard the gust blows at `x`, 0 to 1.
    fn gust(&self, x: f32) -> f32 {
        let across = x / self.width as f32;
        let from = if self.toward > 0.0 {
            across
        } else {
            1.0 - across
        };
        swell(self.moments.since() - from * GUST_CROSSES, 0.35, 0.8)
    }

    /// The wind at `p`, in pixels a second.
    fn wind(&self, p: [f32; 2]) -> [f32; 2] {
        let (t, u) = (self.time, self.unit);
        let slow = 11.0 * (t * 0.31 + 1.0).sin() + 8.0 * (t * 0.173 + p[1] / (190.0 * u)).sin();
        let g = self.gust(p[0]);
        let eddy = (p[0] / (31.0 * u) + t * 4.3).sin() * (p[1] / (43.0 * u) - t * 3.1).cos();
        [
            (slow + self.toward * 300.0 * g + 40.0 * g * eddy) * u,
            90.0 * g * eddy * u,
        ]
    }

    /// Switches the 2 s way-in / way-out envelope without jumping.
    pub fn set_active(&mut self, active: bool) {
        self.fade.set_active(active);
    }

    /// Instant bypass for Blackout: drops the output to dark immediately.
    pub fn cut_black(&mut self) {
        self.fade.cut_black();
    }

    /// Moves the snow on by `dt` seconds.
    pub fn step(&mut self, drive: &Drive<'_>, dt: f32) {
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        let dt = dt.min(0.1);
        self.time += dt;
        self.fade.step(dt, self.fade.is_active());
        self.glow.fade(dt, 0.7);
        if self.moments.step(dt, drive.hit()) {
            self.toward = if self.rng.unit() < 0.5 { 1.0 } else { -1.0 };
        }
        for since in &mut self.blasts {
            *since += dt;
        }
        let pulled = self.pulls.step(&drive.lamps);
        for (lamp, _) in drive.lamps.iter().zip(pulled).filter(|(_, p)| *p) {
            self.blasts[usize::from(lamp.number) % MAX_LAMPS] = 0.0;
            self.touched |= bit(lamp);
        }
        self.gather_on_people(drive, dt);
        self.fall(drive, dt);
        self.drift(drive, dt);
        if drive.hit() > 0.6 && self.beat_was <= 0.6 {
            self.hop(share(drive.beat));
        }
        self.beat_was = drive.hit();
        self.move_motes(drive, dt);
        self.hang_on(drive, dt);
    }

    /// The push the lamps give something at `p`: round them, and away in a blast.
    fn push(&self, p: [f32; 2], drive: &Drive<'_>) -> [f32; 2] {
        let mut out = [0.0; 2];
        for lamp in drive.lamps.iter() {
            let d = [p[0] - lamp.pos[0], p[1] - lamp.pos[1]];
            let r = d[0].hypot(d[1]).max(1.0);
            let away = [d[0] / r, d[1] / r];
            let warm = share(1.0 - r / (WARM * self.unit));
            if warm > 0.0 {
                let spin = if lamp.number.is_multiple_of(2) {
                    1.0
                } else {
                    -1.0
                };
                let round = spin * 150.0 * self.unit * warm.sqrt();
                let hold = -26.0 * self.unit * warm;
                out[0] += -away[1] * round + away[0] * hold;
                out[1] += away[0] * round + away[1] * hold - 34.0 * self.unit * warm;
            }
            let since = self.blasts[usize::from(lamp.number) % MAX_LAMPS];
            if since < BLAST {
                let front = BLAST_REACH * self.unit * ease_out(since / BLAST);
                let near = share(1.0 - (r - front).abs() / (46.0 * self.unit));
                let hard = 520.0 * self.unit * near * (1.0 - since / BLAST);
                out = [out[0] + away[0] * hard, out[1] + away[1] * hard];
            }
        }
        out
    }

    /// Every flake goes with the wind; the ones that land do, on a drift or on somebody.
    fn fall(&mut self, drive: &Drive<'_>, dt: f32) {
        let (w, h) = (self.width as f32, self.height as f32);
        let hurry = 1.0 + 0.7 * share(drive.audio);
        for i in 0..self.flakes.len() {
            let mut f = self.flakes[i];
            let [wx, wy] = self.wind(f.p);
            // What is close moves more.
            let near = [0.45, 0.8, 1.35][f.depth];
            let sway = (f.phase + self.time * (0.9 + 0.25 * f.depth as f32)).sin();
            let mut want = [
                wx * near + sway * 11.0 * near * self.unit,
                wy * near + FALLS[f.depth] * self.unit * hurry * (0.7 + 0.3 * f.size / self.unit),
            ];
            if f.depth > 0 {
                let p = self.push(f.p, drive);
                want = [want[0] + p[0], want[1] + p[1]];
            }
            let ease = (6.0 * dt).min(1.0);
            f.v = [
                f.v[0] + (want[0] - f.v[0]) * ease,
                f.v[1] + (want[1] - f.v[1]) * ease,
            ];
            let was = f.p;
            f.p = [(f.p[0] + f.v[0] * dt).rem_euclid(w), f.p[1] + f.v[1] * dt];
            let melted = f.depth == 1 && self.melt_flake(&f, drive);
            let lands = f.phase < LANDS * std::f32::consts::TAU;
            let landed = f.depth == 1 && self.land(was, f.p, lands);
            let lost = !f.p[0].is_finite() || !f.p[1].is_finite();
            if melted || landed || lost || f.p[1] > h + 6.0 * self.unit {
                f = self.flake(f.depth);
            }
            self.flakes[i] = f;
        }
    }

    /// Whether a flake reached a lamp; it goes up in a spark of its colour.
    fn melt_flake(&mut self, f: &Flake, drive: &Drive<'_>) -> bool {
        let Some(lamp) = drive.lamps.nearest(f.p) else {
            return false;
        };
        let near = (f.p[0] - lamp.pos[0]).hypot(f.p[1] - lamp.pos[1]);
        if near > 9.0 * self.unit {
            return false;
        }
        let tone = Some(lamp_tone(lamp));
        let v = [f.v[0] * 0.3, -46.0 * self.unit];
        self.throw(f.p, v, 0.9, tone, Kind::Powder);
        true
    }

    /// Whether a flake that went from `was` to `now` came down on somebody, or on a drift if it
    /// is one that `lands`.
    fn land(&mut self, was: [f32; 2], now: [f32; 2], lands: bool) -> bool {
        let x = (now[0].max(0.0) as usize).min(self.width as usize - 1);
        if now[1] >= self.tops[x] {
            self.dust[x] = (self.dust[x] + 1.5 * self.unit).min(7.0 * self.unit);
            return true;
        }
        if !lands {
            return false;
        }
        for k in self.starts[x]..self.starts[x + 1] {
            let i = self.column[k as usize] as usize;
            let top = self.cells[i].y - self.cells[i].depth;
            if was[1] <= top + 1.0 && now[1] >= top {
                // A flake is a handful of snow, laid over a few pixels.
                let from = i.saturating_sub(2);
                for c in self.cells[from..].iter_mut().take(5) {
                    if (c.x - now[0]).abs() < 4.0 {
                        c.depth = (c.depth + 0.7 * self.unit).min(c.most);
                    }
                }
                return true;
            }
        }
        false
    }

    /// Drifts fill, even out, smoke away in a gust or a blast and melt near a lamp.
    fn drift(&mut self, drive: &Drive<'_>, dt: f32) {
        let fill = 0.11 * (0.3 + 0.7 * drive.strength()) * (1.0 + share(drive.audio)) * dt;
        for k in 0..self.ledges.len() {
            let ledge = self.ledges[k].clone();
            let mut left = self.cells[ledge.start].depth;
            for i in ledge.clone() {
                let mut c = self.cells[i];
                let right = self.cells[(i + 1).min(ledge.end - 1)].depth;
                let was = c.depth;
                c.depth += 0.16 * (left + right - 2.0 * was);
                left = was;
                c.depth += (c.most - c.depth).max(0.0) * fill;
                let at = [c.x, c.y - c.depth];
                let g = self.gust(c.x);
                if g > 0.12 {
                    self.smoke(&mut c, 2.0 * g * dt, [self.toward * 260.0 * g, -70.0], None);
                }
                if !drive.lamps.is_empty() {
                    self.warm(&mut c, at, drive, dt);
                }
                c.depth = c.depth.clamp(0.0, c.most);
                self.cells[i] = c;
            }
            // The front of the gust glints along the ledge as it passes.
            let step = (22.0 * self.unit).max(4.0) as usize;
            for i in ledge.step_by(step) {
                let c = self.cells[i];
                let g = self.gust(c.x);
                if g > 0.6 {
                    let lit = [0.75, 0.88, 1.0, 0.7 * g];
                    let (far, fall) = (20.0 * self.unit, 9.0 * self.unit);
                    light_edges_near(
                        &mut self.glow,
                        &super::fx_kit::RoomEdges::new(drive.fields),
                        [c.x, c.y],
                        lit,
                        far,
                        fall,
                    );
                }
            }
        }
    }

    /// Takes the share `part` of a drift into the air at speed `v` (in units a second).
    fn smoke(&mut self, c: &mut Cell, part: f32, v: [f32; 2], tone: Option<[f32; 3]>) {
        let off = c.depth * part.min(1.0);
        c.depth -= off;
        if (self.rng.unit() as f32) < off / (4.0 * self.unit) {
            let (a, b) = (self.rng.unit() as f32, self.rng.unit() as f32);
            let v = [
                v[0] * (0.4 + 0.8 * a) * self.unit,
                v[1] * (0.2 + 1.2 * b) * self.unit,
            ];
            let at = [c.x, c.y - c.depth];
            self.throw(at, v, 0.9 + 1.1 * a, tone, Kind::Powder);
        }
    }

    /// What the lamps do to the drift at `at`: melt it, and blow it off in a blast.
    fn warm(&mut self, c: &mut Cell, at: [f32; 2], drive: &Drive<'_>, dt: f32) {
        for lamp in drive.lamps.iter() {
            let d = [at[0] - lamp.pos[0], at[1] - lamp.pos[1]];
            let r = d[0].hypot(d[1]).max(1.0);
            let near = share(1.0 - r / (WARM * self.unit));
            if near > 0.0 && c.depth > 0.35 * c.most {
                c.depth *= 1.0 - (1.2 * near * dt).min(1.0);
                if (self.rng.unit() as f32) < 0.9 * near * dt {
                    let at = [c.x, c.y + 1.0];
                    let v = [0.0, 12.0 * self.unit];
                    self.throw(at, v, 1.3, Some(lamp_tone(lamp)), Kind::Falling);
                }
            }
            let since = self.blasts[usize::from(lamp.number) % MAX_LAMPS];
            let front = BLAST_REACH * self.unit * ease_out(since / BLAST);
            if since < BLAST && (r - front).abs() < 30.0 * self.unit {
                let v = [340.0 * d[0] / r, 240.0 * d[1] / r - 60.0];
                self.smoke(c, 6.0 * dt, v, Some(lamp_tone(lamp)));
            }
        }
    }

    /// The beat: snow jumps off the drifts, and every fourth icicle rings.
    fn hop(&mut self, size: f32) {
        let up = (45.0 + 110.0 * size) * self.unit;
        for i in 0..self.cells.len() {
            let c = self.cells[i];
            if c.depth > 1.5 * self.unit && self.rng.unit() < 0.07 {
                let (a, b) = (self.rng.unit() as f32, self.rng.unit() as f32);
                let v = [(a - 0.5) * 30.0 * self.unit, -up * (0.35 + 0.65 * b * b)];
                self.throw([c.x, c.y - c.depth], v, 1.0, None, Kind::Falling);
            }
        }
        self.beats += 1;
        for icicle in self.icicles.iter_mut().skip(self.beats % 4).step_by(4) {
            icicle.rang = self.time;
        }
    }

    /// Adds a speck unless there are too many.
    fn throw(&mut self, p: [f32; 2], v: [f32; 2], life: f32, tone: Option<[f32; 3]>, kind: Kind) {
        if self.motes.len() < MOTES {
            self.motes.push(Mote {
                p,
                v,
                left: life,
                life,
                tone,
                kind,
            });
        }
    }

    fn move_motes(&mut self, drive: &Drive<'_>, dt: f32) {
        let mut i = 0;
        while i < self.motes.len() {
            let mut m = self.motes[i];
            m.left -= dt;
            if m.kind == Kind::Powder {
                let [wx, wy] = self.wind(m.p);
                let push = self.push(m.p, drive);
                let ease = (2.2 * dt).min(1.0);
                m.v[0] += (wx + push[0] - m.v[0]) * ease;
                m.v[1] += (wy + push[1] + 9.0 * self.unit - m.v[1]) * ease;
            } else {
                m.v[1] += 330.0 * self.unit * dt;
            }
            m.p = [m.p[0] + m.v[0] * dt, m.p[1] + m.v[1] * dt];
            if m.left <= 0.0 || m.p[1] > self.height as f32 || !m.p[0].is_finite() {
                self.motes.swap_remove(i);
            } else {
                self.motes[i] = m;
                i += 1;
            }
        }
    }

    /// Icicles grow, and drip away near a lamp.
    fn hang_on(&mut self, drive: &Drive<'_>, dt: f32) {
        for icicle in &mut self.icicles {
            let mut rate = 0.03;
            if let Some(lamp) = drive.lamps.nearest(icicle.p) {
                let r = (icicle.p[0] - lamp.pos[0]).hypot(icicle.p[1] - lamp.pos[1]);
                rate -= 0.8 * share(1.0 - r / (WARM * self.unit));
            }
            icicle.len = (icicle.len + icicle.most * rate * dt).clamp(0.0, icicle.most);
        }
    }

    /// Snow lies on the top of a shadow in each column, and is shed where the shadow moves.
    fn gather_on_people(&mut self, drive: &Drive<'_>, dt: f32) {
        let (w, h) = (self.width as usize, self.height as usize);
        let people = drive.people;
        let there = people.width as usize == w
            && people.data.len() == w * h
            && people.data.iter().any(|v| *v > 0);
        for x in 0..w {
            let top = there
                .then(|| (0..h).find(|y| people.data[y * w + x] > 0))
                .flatten()
                .map_or(h as f32, |y| y as f32);
            let was = std::mem::replace(&mut self.tops[x], top);
            if (top - was).abs() > 7.0 * self.unit && self.dust[x] > 0.5 {
                if self.rng.unit() < 0.5 {
                    let side = (self.rng.unit() as f32 - 0.5) * 24.0 * self.unit;
                    let at = [x as f32 + 0.5, was - 1.0];
                    self.throw(at, [side, 0.0], 1.6, None, Kind::Falling);
                }
                self.dust[x] = 0.0;
            } else if top < h as f32 {
                self.dust[x] = (self.dust[x] + 0.9 * self.unit * dt).min(7.0 * self.unit);
            }
        }
        if !there {
            return;
        }
        let steep = 2.5;
        for x in 1..w - 1 {
            let slope = (self.tops[x + 1] - self.tops[x - 1]).abs() * 0.5;
            let mean = (self.dust[x - 1] + self.dust[x] + self.dust[x + 1]) / 3.0;
            // It slides off where a side is too steep.
            self.dust[x] = mean * share(1.0 - (slope - steep) * 4.0 * dt);
        }
    }

    /// Draws the snow in `color` onto true black.
    pub fn render(&mut self, out: &mut Rgba, color: [f32; 4], drive: &Drive<'_>) {
        light::begin(out, self.width, self.height);
        let (rgb, alpha) = light::split(color);
        let alpha = alpha * (0.45 + 0.55 * drive.strength());
        let beat = share(drive.beat);
        self.draw_flakes(out, rgb, alpha, drive, 0);
        self.draw_lamps(out, alpha, drive);
        for i in 0..self.cells.len() {
            let c = self.cells[i];
            if c.depth > 0.25 {
                let near = lit_by(&drive.lamps, [c.x, c.y], WARM * 1.25 * self.unit);
                let tone = near.map_or(rgb, |(tone, k)| mix(rgb, tone, k));
                self.draw_pile(out, [c.x, c.y, c.depth], tone, alpha, beat);
            }
        }
        for x in 0..self.width as usize {
            if self.dust[x] > 0.3 && self.tops[x] < self.height as f32 {
                let at = [x as f32 + 0.5, self.tops[x], self.dust[x]];
                self.draw_pile(out, at, rgb, alpha, beat);
            }
        }
        self.draw_icicles(out, rgb, alpha, drive);
        self.glow.draw(out);
        self.draw_veil(out, rgb, alpha);
        self.draw_flakes(out, rgb, alpha, drive, 1);
        self.draw_motes(out, rgb, alpha);
        self.bloom.finish(out, 0.9);
        mask_unreached(out, drive.fields);
        cap_out_rgb(out);
        self.fade.apply(out);
    }

    /// One column of a drift, `deep` pixels deep over the line at `y`: a bright crest over a
    /// blue body, with a slow light passing over it and grains that sparkle.
    fn draw_pile(
        &self,
        out: &mut Rgba,
        [x, y, deep]: [f32; 3],
        tone: [f32; 3],
        alpha: f32,
        beat: f32,
    ) {
        let (u, t) = (self.unit, self.time);
        let dark = shade(tone);
        let top = y - deep;
        let pass = 0.55 + 0.75 * self.grain.at(x / (52.0 * u) - t * 0.22, t * 0.09);
        let column = x as i64;
        let mut row = top.floor() as i64;
        while (row as f32) < y {
            let under = (row as f32 + 0.5 - top).max(0.0);
            let cover = share(row as f32 + 1.0 - top);
            let crest = (-under / (1.5 * u)).exp();
            let down = under / deep.max(1.0);
            let grain = self.grain.raw(column * 5 + row, row * 7 + column);
            let mut star = 0.0;
            if grain > 0.955 {
                star = (t * (1.0 + 60.0 * (grain - 0.955)) + grain * 900.0).sin();
                star = star.max(0.0).powi(10);
            }
            let body = (0.44 - 0.27 * down) * pass;
            let bright = body + (0.42 * pass + 0.3 * beat) * crest + 0.9 * star;
            let white = 0.55 * crest * pass + 0.4 * beat * crest + star;
            let lit = light::tint(mix(tone, dark, down), alpha * cover * bright, white);
            light::blend(out, column, row, lit);
            row += 1;
        }
    }

    fn draw_icicles(&self, out: &mut Rgba, rgb: [f32; 3], alpha: f32, drive: &Drive<'_>) {
        let t = self.time;
        let cold = mix(rgb, shade(rgb), 0.6);
        for (k, i) in self.icicles.iter().enumerate() {
            let near = lit_by(&drive.lamps, i.p, WARM * 1.25 * self.unit);
            let tone = near.map_or(cold, |(tone, k)| mix(cold, tone, k));
            let rang = swell(t - i.rang, 0.02, 0.35);
            // A gleam that slides down it now and then.
            let gleam = (t * 0.23 + k as f32 * 0.618).fract() * 4.0;
            for row in 0..i.len.ceil() as i64 {
                let down = (row as f32 + 0.5) / i.len.max(1.0);
                let half = i.wide * share(1.0 - down).powf(0.8);
                let here = (-((down - gleam) * 6.0).powi(2)).exp();
                let y = i.p[1] as i64 + 1 + row;
                let reach = half.ceil() as i64;
                for dx in -reach..=reach {
                    let cover = share(half + 0.5 - (dx as f32).abs());
                    let edge = 0.3 + 0.35 * share((dx as f32 + half) / (2.0 * half + 0.1));
                    let bright = cover * (edge + 0.7 * here + 0.75 * rang) * (1.0 - 0.35 * down);
                    let white = 0.6 * here + 0.6 * rang;
                    let lit = light::tint(tone, alpha * bright, white);
                    light::blend(out, i.p[0] as i64 + dx, y, lit);
                }
            }
        }
    }

    /// The far flakes (`from` 0), or the ones that land and the near ones (`from` 1).
    fn draw_flakes(
        &self,
        out: &mut Rgba,
        rgb: [f32; 3],
        alpha: f32,
        drive: &Drive<'_>,
        from: usize,
    ) {
        let deep = mix(rgb, shade(rgb), 0.8);
        let share_of = 0.35 + 0.65 * drive.strength();
        let mut first = 0;
        for (depth, many) in FLAKES.into_iter().enumerate() {
            let shown = (many as f32 * share_of) as usize;
            let list = &self.flakes[first..first + shown.min(many)];
            first += many;
            if (depth == 0) != (from == 0) {
                continue;
            }
            for f in list {
                if drive.person_at(f.p) {
                    continue;
                }
                let twinkle = 0.7 + 0.3 * (self.time * 2.1 + f.phase * 3.0).sin();
                let near = lit_by(&drive.lamps, f.p, WARM * 1.4 * self.unit);
                let tone = near.map_or(rgb, |(tone, k)| mix(rgb, tone, k));
                match depth {
                    0 => dot(out, f.p, light::tint(deep, alpha * 0.55 * twinkle, 0.0)),
                    1 => self.draw_flake(out, f, tone, alpha * twinkle),
                    _ => {
                        // Out of focus: a soft disc, brighter at its rim.
                        let r = f64::from(f.size);
                        light::radial_add(out, vec(f.p), r + 1.5, |d, _| {
                            let disc = light::smoothstep(r + 1.5, r - 1.0, d) as f32;
                            let rim = 0.65 + 0.35 * (d / r).min(1.0) as f32;
                            light::tint(tone, alpha * 0.3 * twinkle * disc * rim, 0.1)
                        });
                    }
                }
            }
        }
    }

    /// A flake in focus, drawn out along its way when it is blown.
    fn draw_flake(&self, out: &mut Rgba, f: &Flake, tone: [f32; 3], alpha: f32) {
        let r = f64::from(f.size);
        let fast = f.v[0].hypot(f.v[1]);
        if fast > 110.0 * self.unit {
            let back = [f.p[0] - f.v[0] * 0.045, f.p[1] - f.v[1] * 0.045];
            light::segment(out, vec(back), vec(f.p), r + 1.0, true, |d, k| {
                let lit = alpha * light::glow(d, r) * (0.15 + 0.85 * (k * k) as f32);
                light::tint(tone, lit, 0.3)
            });
            return;
        }
        light::radial_add(out, vec(f.p), r * 2.4, |d, _| {
            let core = light::disc(d, r * 0.8);
            let halo = 0.35 * light::glow(d, r * 1.3);
            light::tint(tone, alpha * core.max(halo), 0.45 * core)
        });
    }

    fn draw_motes(&self, out: &mut Rgba, rgb: [f32; 3], alpha: f32) {
        for m in &self.motes {
            let fade = share(m.left / m.life * 1.6);
            let tone = m.tone.unwrap_or(rgb);
            let bright = if m.kind == Kind::Powder { 0.5 } else { 0.85 };
            let lit = light::tint(tone, alpha * bright * fade, 0.25);
            dot(out, m.p, lit);
            if m.kind == Kind::Powder {
                let back = [m.p[0] - m.v[0] * 0.012, m.p[1] - m.v[1] * 0.012];
                dot(out, back, lit.map(|v| v * 0.55));
            }
        }
    }

    /// The warmth round each lamp, its blast, and the edges it lights.
    fn draw_lamps(&self, out: &mut Rgba, alpha: f32, drive: &Drive<'_>) {
        let u = self.unit;
        for lamp in drive.lamps.iter() {
            let tone = lamp_tone(lamp);
            let breath = 0.85 + 0.15 * (self.time * 1.7 + f32::from(lamp.number) * 2.1).sin();
            let [r, g, b] = tone;
            let lit = [r, g, b, alpha * 0.75 * breath];
            light_edges_near(
                out,
                &super::fx_kit::RoomEdges::new(drive.fields),
                lamp.pos,
                lit,
                95.0 * u,
                42.0 * u,
            );
            let reach = f64::from(60.0 * u);
            light::radial_add(out, vec(lamp.pos), reach, |d, _| {
                let k = light::glow(d, reach * 0.3) * (1.0 - (d / reach) as f32);
                let core = light::glow(d, f64::from(3.2 * u));
                light::tint(tone, alpha * breath * (0.24 * k + core), 0.75 * core)
            });
            self.draw_whirl(out, lamp, tone, alpha * breath);
            let since = self.blasts[usize::from(lamp.number) % MAX_LAMPS];
            if since < BLAST {
                let front = f64::from(BLAST_REACH * u * ease_out(since / BLAST));
                let left = (1.0 - since / BLAST).powi(2);
                let wide = f64::from(7.0 * u);
                light::radial_add(out, vec(lamp.pos), front + wide, |d, _| {
                    let ring = light::glow(d - front, wide * 0.45);
                    let wake = if d < front {
                        0.22 * (d / front) as f32
                    } else {
                        0.0
                    };
                    light::tint(tone, alpha * left * (0.8 * ring + wake), 0.4 * ring * left)
                });
            }
        }
    }

    /// The lamps something happened to since this was last asked, a bit each by their number:
    /// what a rumble answers to. Here, a blast.
    pub fn take_touches(&mut self) -> u32 {
        std::mem::take(&mut self.touched)
    }

    /// How much snow lies on the ledges, in square pixels.
    #[must_use]
    pub fn settled(&self) -> f32 {
        self.cells.iter().map(|c| c.depth).sum()
    }

    /// The top of the snow on every pixel along the ledges, and how deep it lies there.
    pub fn drifts(&self) -> impl Iterator<Item = ([f32; 2], f32)> + '_ {
        self.cells.iter().map(|c| ([c.x, c.y - c.depth], c.depth))
    }

    /// How much snow lies on people, in square pixels.
    #[must_use]
    pub fn on_people(&self) -> f32 {
        let there = |(top, _): &(&f32, &f32)| **top < self.height as f32;
        let on = self.tops.iter().zip(&self.dust).filter(there);
        on.map(|(_, d)| d).sum()
    }

    /// How many specks are in the air.
    #[must_use]
    pub fn motes(&self) -> usize {
        self.motes.len()
    }

    /// The capacities of every buffer: unchanged from one frame to the next once running.
    #[must_use]
    pub fn capacities(&self) -> [usize; 6] {
        [
            self.flakes.capacity(),
            self.cells.capacity(),
            self.icicles.capacity(),
            self.motes.capacity(),
            self.glow.capacity(),
            self.bloom.capacity(),
        ]
    }
}

/// The colour of the lamp nearest `p` and how much of it shows there, within `reach` of one.
fn lit_by(lamps: &super::Lamps, p: [f32; 2], reach: f32) -> Option<([f32; 3], f32)> {
    let lamp: &Lamp = lamps.nearest(p)?;
    let r = (p[0] - lamp.pos[0]).hypot(p[1] - lamp.pos[1]);
    let k = share(1.0 - r / reach);
    (k > 0.0).then(|| (lamp_tone(lamp), k.sqrt()))
}

/// Hangs icicles under a ledge, unevenly, mostly short ones and a few long.
fn hang(icicles: &mut Vec<Icicle>, ledge: &[Cell], unit: f32, rng: &mut Rng) {
    let mut x = 4.0 * unit;
    while (x as usize) < ledge.len() && icicles.len() < ICICLES {
        let c = ledge[x as usize];
        let u = rng.unit() as f32;
        let most = (4.0 + 22.0 * u * u * u) * unit;
        icicles.push(Icicle {
            p: [c.x, c.y],
            most,
            len: most * 0.55,
            wide: (0.7 + 1.1 * u) * unit,
            rang: f32::NEG_INFINITY,
        });
        x += (6.0 + 20.0 * rng.unit() as f32) * unit;
    }
}

/// The cells of each column of a frame `w` wide, top down.
fn by_column(cells: &[Cell], w: usize) -> (Vec<u32>, Vec<u32>) {
    let of = |c: &Cell| (c.x as usize).min(w - 1);
    let mut column: Vec<u32> = (0..cells.len() as u32).collect();
    column.sort_by(|a, b| {
        let (a, b) = (&cells[*a as usize], &cells[*b as usize]);
        of(a).cmp(&of(b)).then(a.y.total_cmp(&b.y))
    });
    let mut starts = vec![0u32; w + 1];
    for c in cells {
        starts[of(c) + 1] += 1;
    }
    for x in 0..w {
        starts[x + 1] += starts[x];
    }
    (starts, column)
}

#[cfg(test)]
#[path = "snow_tests.rs"]
mod tests;
