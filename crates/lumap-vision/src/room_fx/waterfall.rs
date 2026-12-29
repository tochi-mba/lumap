//! Cascade and pool: sheets of water fall down the wall from ledge to ledge. Each level ledge
//! and lip the scan found holds a pool; what runs over its front falls as a sheet to the next
//! ledge under it, or off the bottom of the picture. The sheets part, thicken and wander by
//! themselves, their streaks draw out as they gather speed, and they foam where they leave a
//! ledge and where they land. On a wall with no ledges the water makes steps of its own.
//!
//! Every twenty seconds or so (on the bar, with music) a flood comes down: ledge after ledge
//! overflows along its whole length. A beat sends a band of white water down every fall. Water
//! parts round a located lamp and carries its colour on downstream, into the pools and out of
//! them again; its trigger throws a fountain up, in a shape of its own. People's shadows
//! stop the water: it breaks on heads and shoulders and leaves them dry below.
//!
//! What falls is a function of how long ago it left its ledge, so it speeds up as water does,
//! and a sheet costs a look-up or two a pixel.

use super::fx_kit::{ease_out, light_edges_near, Afterglow, BigMoments};
use super::nature::{share, Drive};
use super::nature_kit::{along, bit, dot, lamp_tone, mix, shade, vec, Grain, Pulls};
use super::MAX_LAMPS;
use crate::image::Rgba;
use crate::paint::light::{self, Bloom};
use crate::physics::rng::Rng;
use crate::room_fields::RoomFields;

/// The most droplets alive at once.
pub const DROPS: usize = 1400;
/// The most pools simulated, the unseen one over the top of the picture among them.
const MAX_POOLS: usize = 18;
/// The most cells over every pool together.
const MAX_CELLS: usize = 4096;
/// How wide a pool's cell is, in pixels.
const CELL_PX: f32 = 3.0;
/// Gravity, in 360ths of the frame's height a second squared.
const GRAVITY: f32 = 430.0;
/// How deep a full pool is, in 360ths of the height.
const FULL: f32 = 5.0;
/// The least and most seconds between two floods, and how long one runs.
const FLOOD_EVERY: (f32, f32) = (17.0, 24.0);
const FLOOD: f32 = 3.2;
/// How long the flood and a beat's white water take from the top of the picture to its foot.
const FLOOD_FALLS: f32 = 1.1;
const BEAT_FALLS: f32 = 0.85;
/// How far the water stands off a lamp, in 360ths of the height.
const PARTS: f32 = 15.0;
/// The most beats on their way down at once.
const BEATS: usize = 6;
/// No cell.
const NONE: u32 = u32::MAX;
/// Minimum seconds between two trigger bursts on the same lamp (<= 2.22/s, under D7 3 Hz).
const MIN_TRIGGER_GAP: f32 = 0.45;
/// Hard ceiling on output RGB channel (0..=255) so additive crossings never hit pure white.
const MAX_OUT: u8 = 236;

/// Caps every visible pixel's RGB channels with uniform scaling so hue stays intact and no
/// pixel blows out to pure white. Transparent pixels remain strictly black.
fn cap_out_rgb(out: &mut Rgba) {
    for px in out.data.chunks_exact_mut(4) {
        if px[3] == 0 {
            continue;
        }
        let hi = px[0].max(px[1]).max(px[2]);
        if hi > MAX_OUT {
            let s = f32::from(MAX_OUT) / f32::from(hi);
            px[0] = (f32::from(px[0]) * s) as u8;
            px[1] = (f32::from(px[1]) * s) as u8;
            px[2] = (f32::from(px[2]) * s) as u8;
        }
    }
}

/// Where a droplet came from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DropKind {
    /// Fine rain from the top of the wall.
    Rain,
    /// Thrown up where a sheet lands or breaks on somebody.
    Splash,
    /// Thrown up by a lamp's fountain.
    Fountain,
}

#[derive(Debug, Clone, Copy)]
struct Drop {
    p: [f32; 2],
    v: [f32; 2],
    left: f32,
    kind: DropKind,
    /// The colour a lamp gave it.
    tone: Option<[f32; 3]>,
}

/// One pool, a row of cells.
#[derive(Debug, Clone, Copy)]
struct Pool {
    /// The left end, in pixels.
    x0: f32,
    /// The ledge's height.
    y: f32,
    /// Its first cell.
    start: usize,
    len: usize,
    /// How full it is, 0 to 1.
    level: f32,
    /// Not drawn itself: what feeds the wall from over the picture.
    unseen: bool,
}

/// One stretch of a pool, [`CELL_PX`] wide.
#[derive(Debug, Clone, Copy)]
struct Cell {
    /// How much runs over the front here, 0 to 1.
    flow: f32,
    /// The surface over the pool's level and how fast it moves, in pixels.
    wave: f32,
    speed: f32,
    /// A lamp's colour in the water, and how much of it.
    dye: [f32; 3],
    dyed: f32,
    /// Where what falls from here lands: the height, and the cell there.
    lands: f32,
    into: u32,
}

/// What a fall looks like `n` pixels under where it left.
#[derive(Debug, Clone, Copy)]
struct Fall {
    /// Seconds since it left.
    took: f32,
    /// The foam of the lip, and how much of the sheet is left as it spreads.
    lip: f32,
    thin: f32,
}

/// The Cascade and pool simulation.
#[derive(Debug, Clone)]
pub struct Waterfall {
    width: u32,
    height: u32,
    /// Pixels to a 360th of the frame's height.
    unit: f32,
    pools: Vec<Pool>,
    cells: Vec<Cell>,
    falls: Vec<Fall>,
    drops: Vec<Drop>,
    grain: Grain,
    rng: Rng,
    time: f32,
    rain_owed: f32,
    fountain_owed: [f32; MAX_LAMPS],
    /// Seconds since the last beats, and how big each was.
    beats: [(f32, f32); BEATS],
    beat_was: f32,
    beat_cooldown: f32,
    audio_level: f32,
    lamp_glow: [f32; MAX_LAMPS],
    moments: BigMoments,
    pulls: Pulls,
    trigger_cooldown: [f32; MAX_LAMPS],
    touched: u32,
    glow: Afterglow,
    bloom: Bloom,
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

/// True when `(x, y)` sits deep inside a solid unreached patch rather than on a real ledge.
fn deep_unreached(fields: &RoomFields, x: f32, y: f32, pad: f32) -> bool {
    if fields.unreached_mask.data.is_empty() {
        return false;
    }
    let h = fields.height.max(1) as f32 - 1.0;
    fields.unreached_mask.sample(x, y) > 0.5
        && fields.unreached_mask.sample(x, (y - pad).max(0.0)) > 0.5
        && fields.unreached_mask.sample(x, (y + pad).min(h)) > 0.5
}

/// The ledges water stands on: `(left, right, height)` of the scan's level rails (merged and
/// ranked so broken segments form clean pools, skipping unreached interiors), or a few steps
/// across the wall when there are none.
fn steps_of(fields: &RoomFields) -> Vec<(f32, f32, f32)> {
    let (w, h) = (fields.width as f32, fields.height as f32);
    let unit = (h / 360.0).max(0.2);
    let min_span = (12.0 * unit).max(3.0 * CELL_PX);
    let mut ranked: Vec<_> = fields
        .anchors
        .rails()
        .filter(|r| r.is_level())
        .filter_map(|r| {
            let (x0, x1) = (r.a[0].min(r.b[0]), r.a[0].max(r.b[0]));
            let y = f32::midpoint(r.a[1], r.b[1]);
            let span = x1 - x0;
            (span >= min_span && !deep_unreached(fields, f32::midpoint(x0, x1), y, 3.0 * unit))
                .then_some((x0, x1, y, r.score.max(0.1) * span))
        })
        .collect();
    ranked.sort_by(|a, b| b.3.total_cmp(&a.3));
    let mut out: Vec<(f32, f32, f32)> = Vec::new();
    for (x0, x1, y, _) in ranked {
        if let Some(m) = out.iter_mut().find(|m| {
            (m.2 - y).abs() <= 4.0 * unit && x0 <= m.1 + 8.0 * unit && x1 >= m.0 - 8.0 * unit
        }) {
            let (lw, rw) = ((m.1 - m.0).max(1.0), (x1 - x0).max(1.0));
            (m.0, m.1, m.2) = (m.0.min(x0), m.1.max(x1), (m.2 * lw + y * rw) / (lw + rw));
        } else if out.len() < MAX_POOLS - 1 {
            out.push((x0, x1, y));
        }
    }
    if out.is_empty() {
        out = [
            (0.16, 0.60, 0.24),
            (0.46, 0.88, 0.45),
            (0.12, 0.54, 0.64),
            (0.05, 0.95, 0.90),
        ]
        .into_iter()
        .map(|(a, b, y)| (a * w, b * w, y * h))
        .collect();
    }
    out.sort_by(|a, b| a.2.total_cmp(&b.2));
    out
}

impl Waterfall {
    /// Water over `fields`, already running: a pool on every level rail the scan found.
    #[must_use]
    pub fn new(fields: &RoomFields, seed: u64) -> Self {
        let (w, h) = (fields.width.max(1), fields.height.max(1));
        let unit = h as f32 / 360.0;
        let mut pools: Vec<Pool> = Vec::with_capacity(MAX_POOLS);
        let mut start = 0;
        let over = (0.0, w as f32, 0.0);
        for (k, (x0, x1, y)) in std::iter::once(over).chain(steps_of(fields)).enumerate() {
            let len = ((x1 - x0) / CELL_PX).ceil().max(1.0) as usize;
            if start + len > MAX_CELLS {
                break;
            }
            pools.push(Pool {
                x0,
                y,
                start,
                len,
                level: 0.4,
                unseen: k == 0,
            });
            start += len;
        }
        let mut cells = Vec::with_capacity(start);
        for (k, pool) in pools.iter().enumerate() {
            for i in 0..pool.len {
                let x = pool.x0 + (i as f32 + 0.5) * CELL_PX;
                // The next ledge down that is under it, and not a hand's breadth under.
                let under = pools[k + 1..].iter().find(|p| {
                    let across = x - p.x0;
                    across >= 0.0 && across < p.len as f32 * CELL_PX && p.y > pool.y + 6.0 * unit
                });
                let (lands, into) = under.map_or((h as f32, NONE), |p| {
                    let i = ((x - p.x0) / CELL_PX) as usize;
                    (p.y - FULL * 0.5 * unit, (p.start + i.min(p.len - 1)) as u32)
                });
                cells.push(Cell {
                    flow: 0.0,
                    wave: 0.0,
                    speed: 0.0,
                    dye: [1.0; 3],
                    dyed: 0.0,
                    lands,
                    into,
                });
            }
        }
        let falls = (0..=h)
            .map(|n| Fall {
                took: (2.0 * n as f32 / (GRAVITY * unit)).sqrt(),
                lip: (-(n as f32) / (3.5 * unit)).exp(),
                thin: 1.0 / (1.0 + n as f32 / (420.0 * unit)),
            })
            .collect();
        Self {
            width: w,
            height: h,
            unit,
            pools,
            cells,
            falls,
            drops: Vec::with_capacity(DROPS),
            grain: Grain::new(seed ^ 0xfa11),
            rng: Rng::new(seed),
            time: 0.0,
            rain_owed: 0.0,
            fountain_owed: [0.0; MAX_LAMPS],
            beats: [(f32::INFINITY, 0.0); BEATS],
            beat_was: 0.0,
            beat_cooldown: 0.0,
            audio_level: 0.0,
            lamp_glow: [0.0; MAX_LAMPS],
            moments: BigMoments::new(seed, FLOOD_EVERY.0, FLOOD_EVERY.1),
            pulls: Pulls::default(),
            trigger_cooldown: [0.0; MAX_LAMPS],
            touched: 0,
            glow: Afterglow::new(w, h),
            bloom: Bloom::default(),
        }
    }

    /// How hard the flood runs at height `y`, 0 to 1.
    fn flood(&self, y: f32) -> f32 {
        let since = self.moments.since() - y / self.height as f32 * FLOOD_FALLS;
        if since <= 0.0 {
            0.0
        } else if since < FLOOD {
            ease_out(since / 0.35)
        } else {
            (-(since - FLOOD) / 0.6).exp()
        }
    }

    /// Moves the water on by `dt` seconds.
    pub fn step(&mut self, drive: &Drive<'_>, dt: f32) {
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        let dt = dt.min(0.1);
        self.time += dt;
        let smooth = (3.0 * dt).min(1.0);
        self.audio_level += (share(drive.audio) - self.audio_level) * smooth;
        self.beat_cooldown = (self.beat_cooldown - dt).max(0.0);
        for (i, glow) in self.lamp_glow.iter_mut().enumerate() {
            let target = drive
                .lamps
                .iter()
                .filter(|l| usize::from(l.number) % MAX_LAMPS == i)
                .map(|l| share(l.trigger))
                .fold(0.0, f32::max);
            *glow += (target - *glow) * smooth;
        }
        self.glow.fade(dt, 0.5);
        for (since, _) in &mut self.beats {
            *since += dt;
        }
        if drive.hit() > 0.6 && self.beat_was <= 0.6 && self.beat_cooldown <= 0.0 {
            self.beat_cooldown = MIN_TRIGGER_GAP;
            self.beats.rotate_right(1);
            self.beats[0] = (0.0, 0.35 + 0.65 * share(drive.beat));
        }
        self.beat_was = drive.hit();
        if self.moments.step(dt, drive.hit()) {
            self.touched |= drive.lamps.iter().map(bit).fold(0, |a, b| a | b);
        }
        for k in 0..self.pools.len() {
            self.run(k, drive, dt);
            self.settle(k, dt);
        }
        self.rain(drive, dt);
        self.fountains(drive, dt);
        self.move_drops(drive, dt);
    }

    /// How much runs over each stretch of pool `k`, and what lands under it.
    fn run(&mut self, k: usize, drive: &Drive<'_>, dt: f32) {
        let mut pool = self.pools[k];
        let (u, t) = (self.unit, self.time);
        let flood = self.flood(pool.y);
        let more = 0.10 * drive.strength() + 0.14 * self.audio_level;
        // The wall's own supply is thinner than what the ledges gather.
        let least = if pool.unseen { 0.66 } else { 0.60 } - more;
        let full = 0.45 + 0.3 * drive.strength() + 0.25 * flood;
        pool.level += (full - pool.level) * (1.5 * dt).min(1.0);
        let ease = ((1.4 + 5.0 * flood) * dt).min(1.0);
        for i in 0..pool.len {
            let x = pool.x0 + (i as f32 + 0.5) * CELL_PX;
            let mut c = self.cells[pool.start + i];
            let own = self.grain.at(x / (21.0 * u) + 40.0 * k as f32, t * 0.07);
            let mut want = light::smoothstep(f64::from(least), f64::from(least) + 0.2, own.into());
            if !pool.unseen {
                // It always runs off the ends.
                let end = i.min(pool.len - 1 - i) as f32 * CELL_PX;
                want = want.max(f64::from(0.85 * share(1.4 - end / (7.0 * u))));
            }
            let mut want = (want as f32).max(flood * (0.62 + 0.5 * own));
            for lamp in drive.lamps.iter() {
                let off = (x - lamp.pos[0]).abs() / (2.1 * PARTS * u);
                if off < 1.0 && lamp.pos[1] > pool.y && lamp.pos[1] < c.lands + 4.0 * u {
                    want = want.max(share(1.5 - 1.5 * off * off));
                    self.dye(c.into, lamp_tone(lamp), 2.5 * dt);
                }
                let by = (lamp.pos[1] - pool.y).abs() < 12.0 * u;
                if by && off < 1.0 && !pool.unseen {
                    self.dye((pool.start + i) as u32, lamp_tone(lamp), 2.5 * dt);
                }
            }
            c.dye = self.cells[pool.start + i].dye;
            c.dyed = self.cells[pool.start + i].dyed;
            c.flow += (want - c.flow) * ease;
            self.cells[pool.start + i] = c;
            if c.flow > 0.1 {
                if c.into != NONE {
                    if c.dyed > 0.02 {
                        self.dye(c.into, c.dye, 1.6 * c.flow * c.dyed * dt);
                    }
                    let knock = (self.rng.unit() as f32 - 0.5) * 260.0 * u * c.flow * dt;
                    self.cells[c.into as usize].speed += knock;
                }
                self.splash(x, c, dt);
            }
        }
        self.pools[k] = pool;
        // Somewhere along the ledge the wet edge catches the light.
        if !pool.unseen {
            let at = pool.x0 + self.rng.unit() as f32 * pool.len as f32 * CELL_PX;
            let lit = [0.55, 0.8, 1.0, 0.2 + 0.2 * flood];
            light_edges_near(
                &mut self.glow,
                &super::fx_kit::RoomEdges::new(drive.fields),
                [at, pool.y],
                lit,
                (16.0 + 22.0 * flood) * u,
                9.0 * u,
            );
        }
    }

    /// Lets `by` of the colour `tone` into cell `into`.
    fn dye(&mut self, into: u32, tone: [f32; 3], by: f32) {
        if let Some(c) = self.cells.get_mut(into as usize) {
            let by = share(by);
            c.dye = mix(c.dye, tone, share(by / (c.dyed + by).max(1e-3)));
            c.dyed = (c.dyed + by).min(1.0);
        }
    }

    /// Droplets thrown up where the sheet `c` over `x` lands.
    fn splash(&mut self, x: f32, c: Cell, dt: f32) {
        let u = self.unit;
        let lands = c.lands < self.height as f32;
        if !lands || (self.rng.unit() as f32) > 2.6 * c.flow * dt {
            return;
        }
        let (a, b) = (self.rng.unit() as f32, self.rng.unit() as f32);
        self.push(Drop {
            p: [x, c.lands - 1.0],
            v: [(a - 0.5) * 90.0 * u, -(35.0 + 75.0 * b) * u],
            left: 0.7,
            kind: DropKind::Splash,
            tone: (c.dyed > 0.3).then_some(c.dye),
        });
    }

    /// The surface of pool `k` rocks, and what is dissolved in it spreads and clears.
    fn settle(&mut self, k: usize, dt: f32) {
        let pool = self.pools[k];
        let cells = &mut self.cells[pool.start..pool.start + pool.len];
        let last = cells.len() - 1;
        let spread = (5.0 * dt).min(0.25);
        for i in 0..=last {
            let (a, b) = (cells[i.saturating_sub(1)], cells[(i + 1).min(last)]);
            let c = &mut cells[i];
            c.speed += (a.wave + b.wave - 2.0 * c.wave) * 260.0 * dt - c.wave * 30.0 * dt;
            c.speed *= 1.0 - (2.5 * dt).min(1.0);
            let near = if a.dyed > b.dyed { a } else { b };
            if near.dyed > c.dyed {
                let by = (near.dyed - c.dyed) * spread;
                c.dye = mix(c.dye, near.dye, share(by / (c.dyed + by).max(1e-3)));
                c.dyed += by;
            }
            c.dyed *= 1.0 - (0.35 * dt).min(1.0);
        }
        let most = 2.2 * self.unit;
        for c in cells {
            c.wave = (c.wave + c.speed * dt).clamp(-most, most);
        }
    }

    /// A little fine rain, so the air is never empty.
    fn rain(&mut self, drive: &Drive<'_>, dt: f32) {
        let rate = 34.0 * (0.3 + 0.7 * drive.strength()) * (1.0 + self.audio_level);
        self.rain_owed = (self.rain_owed + rate * dt).min(32.0);
        while self.rain_owed >= 1.0 {
            self.rain_owed -= 1.0;
            let x = self.rng.unit() as f32 * self.width as f32;
            self.push(Drop {
                p: [x, -1.0],
                v: [0.0, 90.0 * self.unit],
                left: 4.0,
                kind: DropKind::Rain,
                tone: None,
            });
        }
    }

    /// Each lamp's fountain: a little while it stands, high while its trigger is pulled, and
    /// a burst when it is. Narrow, wide, or two jets, by the lamp's number.
    fn fountains(&mut self, drive: &Drive<'_>, dt: f32) {
        let pulled = self.pulls.step(&drive.lamps);
        for c in &mut self.trigger_cooldown {
            *c = (*c - dt).max(0.0);
        }
        self.fountain_owed[drive.lamps.len()..].fill(0.0);
        let each = (3.0 / drive.lamps.len().max(1) as f32).min(1.0);
        for (i, lamp) in drive.lamps.iter().enumerate() {
            let n = usize::from(lamp.number) % MAX_LAMPS;
            let push = share(lamp.trigger);
            self.fountain_owed[i] += (22.0 + 240.0 * push) * each * dt;
            if pulled[i] && self.trigger_cooldown[n] <= 0.0 {
                self.trigger_cooldown[n] = MIN_TRIGGER_GAP;
                self.fountain_owed[i] += 130.0 * each;
                self.touched |= bit(lamp);
            }
            let rise = self.height as f32 * (0.10 + 0.36 * push);
            let speed = (2.0 * GRAVITY * self.unit * rise).sqrt();
            while self.fountain_owed[i] >= 1.0 {
                self.fountain_owed[i] -= 1.0;
                let (a, b) = (self.rng.unit() as f32 - 0.5, self.rng.unit() as f32);
                let lean = match lamp.number % 3 {
                    0 => 0.24 * a,
                    1 => 1.5 * a,
                    _ => 0.12 * a + if b < 0.5 { 0.42 } else { -0.42 },
                };
                let speed = speed * (0.6 + 0.4 * self.rng.unit() as f32);
                self.push(Drop {
                    p: lamp.pos,
                    v: [speed * lean, -speed * (1.0 - 0.3 * lean.abs())],
                    left: 3.0,
                    kind: DropKind::Fountain,
                    tone: Some(lamp_tone(lamp)),
                });
            }
        }
    }

    /// Adds a droplet unless there are too many.
    fn push(&mut self, drop: Drop) {
        if self.drops.len() < DROPS {
            self.drops.push(drop);
        }
    }

    /// Droplets fall, bounce off people, and join the pool they land in.
    fn move_drops(&mut self, drive: &Drive<'_>, dt: f32) {
        let (h, u) = (self.height as f32, self.unit);
        let mut i = 0;
        while i < self.drops.len() {
            let mut d = self.drops[i];
            d.left -= dt;
            d.v[1] += GRAVITY * u * dt;
            let was = d.p;
            d.p = [d.p[0] + d.v[0] * dt, d.p[1] + d.v[1] * dt];
            if let Some(n) = drive.away_from_people(d.p, 3.0) {
                let into = d.v[0] * n[0] + d.v[1] * n[1];
                if into < 0.0 {
                    d.v = [d.v[0] - 1.6 * into * n[0], d.v[1] - 1.6 * into * n[1]];
                }
                if drive.person_at(d.p) {
                    d.p = [d.p[0] + n[0] * 1.5, d.p[1] + n[1] * 1.5];
                }
            }
            let landed = d.v[1] > 0.0 && self.land(was, &d);
            let real = d.p[0].is_finite() && d.p[1].is_finite();
            if landed || !real || d.left <= 0.0 || d.p[1] > h + 2.0 {
                self.drops.swap_remove(i);
            } else {
                self.drops[i] = d;
                i += 1;
            }
        }
    }

    /// Whether a droplet that was at `was` crossed a pool; if so it rocks it and dyes it.
    fn land(&mut self, was: [f32; 2], d: &Drop) -> bool {
        for k in 0..self.pools.len() {
            let pool = self.pools[k];
            if pool.unseen || was[1] > pool.y || d.p[1] < pool.y {
                continue;
            }
            let cell = ((d.p[0] - pool.x0) / CELL_PX).floor();
            if cell >= 0.0 && (cell as usize) < pool.len {
                let i = pool.start + cell as usize;
                self.cells[i].speed += 14.0 * self.unit;
                if let Some(tone) = d.tone {
                    self.dye(i as u32, tone, 0.12);
                }
                return true;
            }
        }
        false
    }

    /// Draws the water in `color` onto true black.
    pub fn render(&mut self, out: &mut Rgba, color: [f32; 4], drive: &Drive<'_>) {
        light::begin(out, self.width, self.height);
        let (rgb, alpha) = light::split(color);
        let alpha = alpha * (0.45 + 0.55 * drive.strength());
        let people = drive.people;
        let there = (people.width, people.height) == (self.width, self.height)
            && people.is_consistent()
            && people.data.iter().any(|v| *v > 0);
        for pool in &self.pools {
            self.draw_sheet(out, pool, rgb, alpha, drive, there);
        }
        self.glow.draw(out);
        for pool in self.pools.iter().filter(|p| !p.unseen) {
            self.draw_pool(out, pool, rgb, alpha);
        }
        self.draw_drops(out, rgb, alpha);
        self.draw_lamps(out, alpha, drive);
        self.bloom.finish(out, 0.9);
        mask_unreached(out, drive.fields);
        cap_out_rgb(out);
    }

    /// The sheet that falls from `pool`, column by column.
    fn draw_sheet(
        &self,
        out: &mut Rgba,
        pool: &Pool,
        rgb: [f32; 3],
        alpha: f32,
        drive: &Drive<'_>,
        people: bool,
    ) {
        let from = pool.x0.max(0.0) as usize;
        let to = ((pool.x0 + pool.len as f32 * CELL_PX) as usize).min(self.width as usize);
        let deep = shade(rgb);
        for x in from..to {
            let at = x as f32 + 0.5;
            let i = (((at - pool.x0) / CELL_PX) as usize).min(pool.len - 1);
            let c = self.cells[pool.start + i];
            let lit = Lit {
                pool,
                rgb,
                deep,
                alpha: if pool.unseen { alpha * 0.8 } else { alpha },
            };
            let bend = Bend::over(drive, at, pool.y, c.lands, self.unit);
            if c.flow < 0.01 && !bend.any() {
                continue;
            }
            let top = pool.y.max(0.0) as usize;
            let mut foot = (c.lands as usize).min(self.height as usize);
            let mut dry = false;
            if people {
                let stands = (top..foot).find(|y| drive.people.get(x as u32, *y as u32) > 0);
                dry = stands.is_some();
                foot = stands.unwrap_or(foot);
            }
            // Where nothing catches it there is no foam: it goes to mist over the picture's foot.
            let foams = if dry {
                1.7
            } else {
                f32::from(u8::from(c.into != NONE))
            };
            self.draw_column(out, x, (top, foot), foams, &lit, &bend);
        }
    }

    /// One column of a sheet, from pixel row `top` to `foot`.
    fn draw_column(
        &self,
        out: &mut Rgba,
        x: usize,
        (top, foot): (usize, usize),
        foams: f32,
        lit: &Lit<'_>,
        bend: &Bend,
    ) {
        let (u, t) = (self.unit, self.time);
        let at = x as f32 + 0.5;
        let straight = self.flow_at(lit.pool, at);
        // Two depths of streaks: fine ones a pixel or two wide, broad ones behind them.
        let (fine, broad) = (self.grain.line(x as i64), at / (5.5 * u));
        let k = broad.floor();
        let blend = broad - k;
        let (a, b) = (
            self.grain.line(k as i64 + 91),
            self.grain.line(k as i64 + 92),
        );
        for y in top..foot {
            let fall = self.falls[y - top];
            let (mut flow, mut tone, mut dyed) = straight;
            let mut rim = 0.0;
            if bend.any() {
                let Some(warped) = bend.at(at, y as f32 + 0.5, u) else {
                    continue;
                };
                if (warped.x - at).abs() > 0.3 {
                    (flow, tone, dyed) = self.flow_at(lit.pool, warped.x);
                }
                rim = warped.rim;
                tone = mix(
                    tone,
                    warped.tone,
                    share(warped.dye / (dyed + warped.dye).max(1e-3)),
                );
                dyed = dyed.max(warped.dye);
            }
            if flow < 0.015 {
                continue;
            }
            let when = fall.took - t;
            let back = along(a, when * 7.0) * (1.0 - blend) + along(b, when * 7.0) * blend;
            let front = along(fine, when * 13.0);
            let streak = (front * (0.45 + back) - 0.52).max(0.0) * 1.9;
            let foam = foams * (-((foot - y) as f32) / (6.0 * u)).exp() * (0.35 + 0.65 * front);
            // The last of a fall that nothing catches thins out over a hand's breadth.
            let last = if foams > 0.0 {
                1.0
            } else {
                share((foot - y) as f32 / (62.0 * u) - 0.1).sqrt()
            };
            let white = self.white_water(y as f32);
            let body = (0.10 + 0.42 * back * back) * fall.thin;
            let bright = flow * (body + streak * fall.thin + 0.5 * fall.lip + 0.75 * foam)
                + flow * white * (0.45 + 0.75 * front)
                + 0.7 * rim * flow;
            let hot = 0.75 * streak + 0.45 * fall.lip + 0.6 * foam + 0.9 * white + 0.5 * rim;
            // Deep blue where the water is thin, its own colour where it is thick.
            let own = mix(lit.deep, lit.rgb, share(0.25 + 1.3 * back * flow));
            let tone = mix(own, tone, 0.92 * dyed);
            let px = light::tint(tone, lit.alpha * bright * last, hot * (0.75 - 0.4 * dyed));
            light::blend(out, x as i64, y as i64, px);
        }
    }

    /// How much of the beats' white water is at height `y`.
    fn white_water(&self, y: f32) -> f32 {
        let down = y / self.height as f32 * BEAT_FALLS;
        let mut sum = 0.0;
        for (since, size) in self.beats {
            let off = (since - down) / 0.055;
            if off.abs() < 2.5 {
                sum += size * (-off * off).exp();
            }
        }
        sum
    }

    /// The flow over `pool` at `x`, and the colour in it and how much.
    fn flow_at(&self, pool: &Pool, x: f32) -> (f32, [f32; 3], f32) {
        let along = (x - pool.x0) / CELL_PX - 0.5;
        if along < -0.5 || along > pool.len as f32 - 0.5 {
            return (0.0, [1.0; 3], 0.0);
        }
        let i = along.max(0.0) as usize;
        let t = (along - i as f32).clamp(0.0, 1.0);
        let a = &self.cells[pool.start + i];
        let b = &self.cells[pool.start + (i + 1).min(pool.len - 1)];
        let of = |a: f32, b: f32| a + (b - a) * t;
        (of(a.flow, b.flow), mix(a.dye, b.dye, t), of(a.dyed, b.dyed))
    }

    /// The pool itself: deep water with a bright skin that rocks, and light moving in it.
    fn draw_pool(&self, out: &mut Rgba, pool: &Pool, rgb: [f32; 3], alpha: f32) {
        let (u, t) = (self.unit, self.time);
        let to = ((pool.x0 + pool.len as f32 * CELL_PX) as usize).min(self.width as usize);
        for x in pool.x0.max(0.0) as usize..to {
            let at = x as f32 + 0.5;
            let i = (((at - pool.x0) / CELL_PX) as usize).min(pool.len - 1);
            let c = &self.cells[pool.start + i];
            let next = &self.cells[pool.start + (i + 1).min(pool.len - 1)];
            let part = ((at - pool.x0) / CELL_PX).fract();
            let wave = c.wave + (next.wave - c.wave) * part;
            let end = i.min(pool.len - 1 - i) as f32 * CELL_PX;
            let round = share(0.45 + end / (6.0 * u)).sqrt();
            let deep = ((FULL * u * pool.level + wave) * round).max(1.0);
            let top = pool.y - deep;
            let tone = mix(rgb, c.dye, 0.92 * c.dyed);
            let glint = self.grain.at(at / (7.0 * u) + t * 0.9, t * 0.8 + pool.y);
            let glint = (glint * 1.5 - 0.72).max(0.0);
            for y in top.floor() as i64..=pool.y.ceil() as i64 {
                let under = y as f32 + 0.5 - top;
                let cover = share(under + 0.5);
                let skin = (-(under - 0.6).powi(2) / 1.3).exp();
                let body = 0.42 + 0.5 * glint;
                let bright = cover * (body + 0.55 * skin + 0.25 * c.flow);
                let hot = 0.5 * skin + 0.5 * glint + 0.2 * c.flow;
                light::blend(out, x as i64, y, light::tint(tone, alpha * bright, hot));
            }
        }
    }

    fn draw_drops(&self, out: &mut Rgba, rgb: [f32; 3], alpha: f32) {
        for d in &self.drops {
            let tone = d.tone.unwrap_or(rgb);
            match d.kind {
                DropKind::Splash => {
                    let lit = alpha * share(d.left * 3.0) * 0.9;
                    dot(out, d.p, light::tint(tone, lit, 0.55));
                }
                DropKind::Rain | DropKind::Fountain => {
                    let (long, bright, hot) = if d.kind == DropKind::Rain {
                        (0.035, 0.3, 0.1)
                    } else {
                        (0.045, 1.0, 0.45)
                    };
                    let back = [d.p[0] - d.v[0] * long, d.p[1] - d.v[1] * long];
                    let wide = f64::from(1.1 * self.unit.max(0.8));
                    light::segment(out, vec(back), vec(d.p), wide + 1.0, true, |r, k| {
                        let lit = alpha * bright * light::glow(r, wide) * (0.2 + 0.8 * k as f32);
                        light::tint(tone, lit, hot)
                    });
                }
            }
        }
    }

    /// The light a lamp gives the wet wall round it.
    fn draw_lamps(&self, out: &mut Rgba, alpha: f32, drive: &Drive<'_>) {
        for lamp in drive.lamps.iter() {
            let n = usize::from(lamp.number) % MAX_LAMPS;
            let tone = lamp_tone(lamp);
            let held = self.lamp_glow[n];
            let [r, g, b] = tone;
            let lit = [r, g, b, alpha * (0.45 + 0.25 * held)];
            let (reach, fall) = (80.0 * self.unit, 32.0 * self.unit);
            light_edges_near(out, drive.fields, lamp.pos, lit, reach, fall);
            let reach = f64::from((30.0 + 14.0 * held) * self.unit);
            light::radial_add(out, vec(lamp.pos), reach, |d, _| {
                let k = light::glow(d, reach * 0.45) * (1.0 - (d / reach) as f32);
                light::tint(tone, alpha * (0.20 + 0.22 * held) * k, 0.0)
            });
        }
    }

    /// The lamps something happened to since this was last asked, a bit each by their number:
    /// what a rumble answers to. Here, a fountain that bursts and a flood that comes.
    pub fn take_touches(&mut self) -> u32 {
        std::mem::take(&mut self.touched)
    }

    /// How much water the pools hold, in square pixels.
    #[must_use]
    pub fn pooled(&self) -> f32 {
        let seen = self.pools.iter().filter(|p| !p.unseen);
        seen.map(|p| p.level * FULL * self.unit * p.len as f32 * CELL_PX)
            .sum()
    }

    /// How many pools there are.
    #[must_use]
    pub fn pools(&self) -> usize {
        self.pools.iter().filter(|p| !p.unseen).count()
    }

    /// How much runs over the front of the pools, as a share of all that could.
    #[must_use]
    pub fn running(&self) -> f32 {
        let all: f32 = self.cells.iter().map(|c| c.flow).sum();
        all / self.cells.len().max(1) as f32
    }

    /// Every droplet's position and where it came from.
    pub fn drops(&self) -> impl Iterator<Item = ([f32; 2], DropKind)> + '_ {
        self.drops.iter().map(|d| (d.p, d.kind))
    }

    /// The capacities of every buffer: unchanged from one frame to the next once running.
    #[must_use]
    pub fn capacities(&self) -> [usize; 5] {
        [
            self.pools.capacity(),
            self.cells.capacity(),
            self.drops.capacity(),
            self.glow.capacity(),
            self.bloom.capacity(),
        ]
    }
}

/// What a sheet is drawn with.
struct Lit<'a> {
    pool: &'a Pool,
    rgb: [f32; 3],
    deep: [f32; 3],
    alpha: f32,
}

/// One lamp as water meets it.
#[derive(Debug, Clone, Copy, Default)]
struct Stone {
    at: [f32; 2],
    r: f32,
    tone: [f32; 3],
}

/// The lamps the water in one column has to go round.
struct Bend {
    list: [Stone; MAX_LAMPS],
    len: usize,
}

/// Where the water at a pixel came down from, the bright rim of water piling up on a lamp, and
/// the lamps' colour it carries.
struct Warped {
    x: f32,
    rim: f32,
    tone: [f32; 3],
    dye: f32,
}

impl Bend {
    /// Those near column `x` that stand in what falls from `top` to `foot`.
    fn over(drive: &Drive<'_>, x: f32, top: f32, foot: f32, unit: f32) -> Self {
        let mut out = Self {
            list: [Stone::default(); MAX_LAMPS],
            len: 0,
        };
        for lamp in drive.lamps.iter() {
            let r = PARTS * unit * (1.0 + 0.5 * share(lamp.trigger));
            let there = lamp.pos[1] > top - r && lamp.pos[1] < foot + r;
            if there && (x - lamp.pos[0]).abs() < 5.0 * r {
                out.list[out.len] = Stone {
                    at: lamp.pos,
                    r,
                    tone: lamp_tone(lamp),
                };
                out.len += 1;
            }
        }
        out
    }

    fn any(&self) -> bool {
        self.len > 0
    }

    /// The water at `(x, y)`; `None` where a lamp keeps the wall dry.
    fn at(&self, x: f32, y: f32, unit: f32) -> Option<Warped> {
        let mut out = Warped {
            x,
            rim: 0.0,
            tone: [1.0; 3],
            dye: 0.0,
        };
        for s in &self.list[..self.len] {
            let (dx, dy) = (x - s.at[0], y - s.at[1]);
            // The lee side is drawn out: water takes a while to close again.
            let along = if dy > 0.0 { dy * 0.36 } else { dy };
            let far = dx * dx + along * along;
            let r2 = s.r * s.r;
            if far < r2 {
                return None;
            }
            // The streamlines of water going round a round post.
            out.x -= dx * r2 / far;
            let off = far.sqrt() - s.r;
            let piles = share(1.0 - dy / (2.2 * s.r));
            out.rim += (-off / (2.4 * unit)).exp() * piles;
            let wide = 1.5 * s.r + 0.16 * dy.max(0.0);
            let down = if dy > 0.0 {
                (-dy / (260.0 * unit)).exp()
            } else {
                (dy / (0.8 * s.r)).exp()
            };
            let dye = (-(dx / wide).powi(2)).exp() * down;
            if dye > 0.01 {
                out.tone = mix(out.tone, s.tone, dye / (out.dye + dye));
                out.dye = (out.dye + dye).min(1.0);
            }
        }
        Some(out)
    }
}

#[cfg(test)]
#[path = "waterfall_tests.rs"]
mod tests;
