//! Kintsugi ("Architectural kintsugi"): the room's seams (every edge the scan found, and every
//! depth step it measured) are veins of gold, and molten metal is poured into them. It creeps
//! along slowly, white-hot at its front and swollen past the seam, cools behind it over seconds
//! through gold to a dim leaf that glitters, and lets a drop run down the wall here and there.
//!
//! A pour runs along the seams, not through the air: the time it reaches a seam pixel is the
//! length of the shortest way there along the seams, from wherever it can first leap onto them
//! (leaping through the air costs [`AIR`] times as much a pixel). That is worked out once per
//! pour (a Dijkstra over the seam pixels only), so a frame only reads it.
//!
//! Several pours run at once, each lamp's in its own colour, and where two meet they flash. A
//! seam keeps its own heat, so a new pour never puts an old one out. Every fourteen to
//! twenty-four seconds, on the bar when music plays, gold is poured from three places at once
//! and the whole room glows. A wall with no seam is mended like a broken bowl.

use super::fx_kit::{light_edges_near, swell, Afterglow, BigMoments, Canvas};
use super::light_kit::{blackbody, tinted, unit, Drive, Rng};
use super::lines::{bit, cracks, dist, lamp_tone, mixed, room_lines, Ears};
use super::{apply_clutter_mask, MAX_LAMPS};
use crate::image::Rgba;
use crate::paint::light::{self, Bloom};
use crate::room_fields::RoomFields;
use lumap_core::geom::Vec2;
use std::cmp::Reverse;
use std::collections::BinaryHeap;

/// How much a pixel of air costs a pour to cross, against 1 for a pixel of seam.
pub const AIR: f32 = 3.0;
/// Pixels within this of a line are seam.
const SEAM_REACH: f32 = 1.5;
/// How far molten gold may swell past the middle of its seam, in pixels.
const SWELL: f32 = 4.5;
/// How hot a seam rests, 0 to 1.
const RESTING: f32 = 0.2;
/// How long hot gold takes to cool to a third, in seconds.
const COOL: f32 = 1.9;
/// What a lamp's own colour turns to as it runs on.
const GOLD: [f32; 3] = [1.0, 0.62, 0.14];
/// The most pours that run at once.
const MOST_POURS: usize = 8;
/// The least and most seconds between two great pours.
const GREAT_EVERY: (f32, f32) = (14.0, 24.0);
/// Two fronts this near each other on a seam, in pixels, have met.
const MEET: f32 = 5.0;
const MOST_DRIPS: usize = 40;
const MOST_FLASHES: usize = 12;
/// No seam pixel: in the frame's index.
const NONE: u32 = u32::MAX;

/// A pixel gold can light.
#[derive(Debug, Clone, Copy)]
struct Gold {
    at: u32,
    /// The seam pixel it belongs to.
    seam: u32,
    /// How far it is from the middle of the seam, in pixels.
    d: f32,
    /// Its place in the slow swirl of the metal, in radians.
    grain: f32,
    /// When it glitters, 0 for one that never does.
    glint: f32,
}

/// One pour.
#[derive(Debug, Clone)]
struct Pour {
    /// Where it started, in pixels.
    origin: [f32; 2],
    /// When it reaches each seam pixel, in pixels of seam.
    arrival: Vec<f32>,
    last_arrival: f32,
    /// How long it has run, in seconds.
    t: f32,
    /// The colour of what is poured; gold when it is nobody's.
    rgb: Option<[f32; 3]>,
    running: bool,
}

/// A drop of gold running down the wall.
#[derive(Debug, Clone, Copy)]
struct Drip {
    p: [f32; 2],
    v: f32,
    left: f32,
    rgb: Option<[f32; 3]>,
}

/// Two pours that met.
#[derive(Debug, Clone, Copy)]
struct Flash {
    p: [f32; 2],
    age: f32,
}

/// Gold seams and what is poured into them. Made once per scan; a frame allocates nothing (the
/// first pour sizes the queue every later one reuses).
#[derive(Debug, Clone)]
pub struct Kintsugi {
    width: u32,
    height: u32,
    lines: RoomFields,
    bare: bool,
    /// The seam pixels, as indices into the frame.
    seams: Vec<u32>,
    /// The frame's pixels' places in `seams`, or [`NONE`].
    index: Vec<u32>,
    gold: Vec<Gold>,
    /// How hot each seam pixel is, and what was last poured there.
    heat: Vec<f32>,
    tone: Vec<Option<[f32; 3]>>,
    pours: Vec<Pour>,
    queue: BinaryHeap<Reverse<(u32, u32)>>,
    drips: Vec<Drip>,
    flashes: Vec<Flash>,
    spill: Afterglow,
    bloom: Bloom,
    ears: Ears,
    moments: BigMoments,
    /// Seconds since the last pour, and until the next in silence.
    since: f32,
    wait: f32,
    lamp_waits: [f32; MAX_LAMPS],
    /// Which anchor the next pour starts from.
    next_anchor: usize,
    strikes: u32,
    rng: Rng,
}

/// A pour that is not running, with room for `count` seam pixels.
fn blank_pour(count: usize) -> Pour {
    Pour {
        origin: [0.0; 2],
        arrival: vec![f32::MAX; count],
        last_arrival: 0.0,
        t: 0.0,
        rgb: None,
        running: false,
    }
}

impl Kintsugi {
    /// The seams of `fields`, seeded with `seed`.
    #[must_use]
    pub fn new(fields: &RoomFields, seed: u32) -> Self {
        let (w, h) = (fields.width, fields.height);
        let (lines, bare) = room_lines(fields, cracks, seed);
        let mut seams = Vec::new();
        let mut index = vec![NONE; w as usize * h as usize];
        for (i, slot) in index.iter_mut().enumerate() {
            if lines.edge_dt.data[i] < SEAM_REACH {
                *slot = seams.len() as u32;
                seams.push(i as u32);
            }
        }
        let count = seams.len();
        Self {
            width: w,
            height: h,
            gold: veins(&lines, &index, &mut Rng::new(seed ^ 0x601d)),
            bare,
            lines,
            seams,
            index,
            heat: vec![0.0; count],
            tone: vec![None; count],
            pours: vec![blank_pour(count); MOST_POURS],
            queue: BinaryHeap::new(),
            drips: Vec::with_capacity(MOST_DRIPS),
            flashes: Vec::with_capacity(MOST_FLASHES),
            spill: Afterglow::new(w, h),
            bloom: Bloom::default(),
            ears: Ears::default(),
            moments: BigMoments::new(u64::from(seed) + 0x601d, GREAT_EVERY.0, GREAT_EVERY.1),
            since: f32::MAX,
            wait: 0.0,
            lamp_waits: [0.0; MAX_LAMPS],
            next_anchor: 0,
            strikes: 0,
            rng: Rng::new(seed),
        }
    }

    /// How many seam pixels there are.
    #[must_use]
    pub fn seam_count(&self) -> usize {
        self.seams.len()
    }

    /// Whether the wall gave no seam, so it is mended like a broken bowl.
    #[must_use]
    pub fn on_its_own(&self) -> bool {
        self.bare
    }

    /// How many pours are running.
    #[must_use]
    pub fn pours(&self) -> usize {
        self.pours.iter().filter(|p| p.running).count()
    }

    /// How hot the seam at pixel `(x, y)` is, 0 to 1; `None` off the seams.
    #[must_use]
    pub fn heat_at(&self, x: u32, y: u32) -> Option<f32> {
        self.seam_at(x, y).map(|s| self.heat[s])
    }

    /// When the first pour that runs reaches pixel `(x, y)`, in pixels of seam; `None` off the
    /// seams or with none running.
    #[must_use]
    pub fn arrival_at(&self, x: u32, y: u32) -> Option<f32> {
        let s = self.seam_at(x, y)?;
        let running = self.pours.iter().filter(|p| p.running);
        running.map(|p| p.arrival[s]).reduce(f32::min)
    }

    fn seam_at(&self, x: u32, y: u32) -> Option<usize> {
        if x >= self.width || y >= self.height {
            return None;
        }
        let s = *self.index.get((y * self.width + x) as usize)?;
        (s != NONE).then_some(s as usize)
    }

    /// How fast gold runs, in pixels of seam a second: slowly.
    #[must_use]
    pub fn speed(&self) -> f32 {
        self.width.min(self.height).max(1) as f32 * 0.3
    }

    /// Which lamps gold was poured from since this was last asked, cleared by asking: bit `n`
    /// is the lamp numbered `n`. What each lamp's rumble answers to.
    pub fn take_strikes(&mut self) -> u32 {
        std::mem::take(&mut self.strikes)
    }

    /// Pours from `origin` (in pixels) in `rgb`, or gold: works out when it reaches every seam
    /// pixel. False when as many run as can, unless it `must`: then the one that has run the
    /// longest stops where it is, and what it poured goes on cooling.
    pub fn pour(&mut self, origin: [f32; 2], rgb: Option<[f32; 3]>, must: bool) -> bool {
        let free = self.pours.iter().position(|p| !p.running);
        let oldest = || {
            let by_age = |a: &usize, b: &usize| self.pours[*a].t.total_cmp(&self.pours[*b].t);
            (0..self.pours.len()).max_by(by_age)
        };
        let Some(k) = free.or_else(|| oldest().filter(|_| must)) else {
            return false;
        };
        let mut pour = std::mem::replace(&mut self.pours[k], blank_pour(0));
        pour.origin = origin;
        self.reach(&mut pour.arrival, origin);
        pour.last_arrival = pour.arrival.iter().copied().fold(0.0, f32::max);
        pour.t = 0.0;
        pour.rgb = rgb;
        pour.running = true;
        self.pours[k] = pour;
        self.since = 0.0;
        true
    }

    /// Fills `arrival` with the length of the way from `origin` to every seam pixel.
    fn reach(&mut self, arrival: &mut [f32], origin: [f32; 2]) {
        let w = self.width as usize;
        self.queue.clear();
        for (s, &i) in self.seams.iter().enumerate() {
            let (x, y) = ((i as usize % w) as f32 + 0.5, (i as usize / w) as f32 + 0.5);
            let leap = AIR * (x - origin[0]).hypot(y - origin[1]);
            arrival[s] = leap;
            self.queue.push(Reverse((leap.to_bits(), s as u32)));
        }
        let (wi, hi) = (i64::from(self.width), i64::from(self.height));
        while let Some(Reverse((bits, s))) = self.queue.pop() {
            let d = f32::from_bits(bits);
            if d > arrival[s as usize] {
                continue;
            }
            let i = self.seams[s as usize] as usize;
            let (x, y) = ((i % w) as i64, (i / w) as i64);
            for (dx, dy) in ROUND {
                let (nx, ny) = (x + dx, y + dy);
                if nx < 0 || ny < 0 || nx >= wi || ny >= hi {
                    continue;
                }
                let t = self.index[(ny * wi + nx) as usize];
                if t == NONE {
                    continue;
                }
                let slant = dx != 0 && dy != 0;
                let nd = d + if slant { std::f32::consts::SQRT_2 } else { 1.0 };
                if nd < arrival[t as usize] {
                    arrival[t as usize] = nd;
                    self.queue.push(Reverse((nd.to_bits(), t)));
                }
            }
        }
    }

    /// The next place the show itself pours from: the scan's anchors one after another, a few
    /// passed over so two in turn are far apart, else a seam pixel picked at random.
    fn next_origin(&mut self, fields: &RoomFields) -> [f32; 2] {
        let count = fields.anchors.points().count();
        if count > 0 && !self.bare {
            self.next_anchor = (self.next_anchor + 1 + count * 2 / 5) % count;
            if let Some(p) = fields.anchors.points().nth(self.next_anchor) {
                return p;
            }
        }
        let i = self.seams[self.rng.below(self.seams.len())] as usize;
        let w = self.width as usize;
        [(i % w) as f32 + 0.5, (i / w) as f32 + 0.5]
    }

    /// Starts what is due: each lamp's own pour, the show's, one on a beat, and the great one.
    fn start(&mut self, fields: &RoomFields, drive: &Drive<'_>, dt: f32) {
        let heard = self.ears.step(drive, dt);
        self.since += dt;
        self.wait -= dt;
        let lamps = drive.lamps.within(self.width, self.height);
        for (i, lamp) in lamps.iter().enumerate() {
            self.lamp_waits[i] -= dt;
            let pulled = heard.from(lamp.number);
            if !pulled && self.lamp_waits[i] > 0.0 {
                continue;
            }
            let rgb = lamp_tone(lamp.rgb, [1.0, 0.7, 0.2]);
            if self.pour(lamp.pos, Some(rgb), pulled) {
                self.strikes |= bit(lamp.number);
            }
            // One after another, and seldom enough that every one has room to run.
            let n = lamps.len() as f32;
            self.lamp_waits[i] = 4.0 + 1.3 * n + 1.5 * self.rng.unit();
        }
        let great = self.moments.step(dt, drive.hit());
        if great {
            for _ in 0..3 {
                let origin = self.next_origin(fields);
                self.pour(origin, None, true);
            }
        }
        // Only a few of its own at once, so a front always has dark gold to run into.
        let crowded = self.pours() >= if lamps.is_empty() { 4 } else { 2 };
        let beat = heard.beat && self.since > 1.8;
        let stray = heard.any && heard.pulled == 0;
        if stray || (!crowded && (beat || self.wait <= 0.0)) {
            let origin = self.next_origin(fields);
            self.pour(origin, None, stray);
            self.wait = 3.5 + 2.0 * self.rng.unit();
        }
    }

    /// Runs every pour on by `dt` seconds: heats what its front has reached, lets drops go and
    /// finds where two fronts meet.
    fn run(&mut self, dt: f32) {
        let short = self.width.min(self.height).max(1) as f32;
        let speed = self.speed();
        let lead = (speed * 0.05).max(2.0);
        let w = self.width as usize;
        for k in 0..self.pours.len() {
            if !self.pours[k].running {
                continue;
            }
            let before = self.pours[k].t * speed;
            self.pours[k].t += dt;
            let (others, rest) = self.pours.split_at(k);
            let Some((pour, later)) = rest.split_first() else {
                continue;
            };
            let crest = pour.t * speed;
            let mut met: Option<[f32; 2]> = None;
            let mut fresh: Option<usize> = None;
            for (s, &a) in pour.arrival.iter().enumerate() {
                if a > crest + lead {
                    continue;
                }
                if a > crest {
                    // The glow ahead of the front.
                    self.heat[s] = self.heat[s].max(0.8 * (1.0 - (a - crest) / lead));
                    continue;
                }
                if a <= before && before > 0.0 {
                    continue;
                }
                self.heat[s] = self.heat[s].max((-(crest - a) / speed / COOL).exp());
                // A lamp's own colour round the lamp, turning to gold as it runs on.
                let far = unit((a / short - 0.35) / 0.9);
                self.tone[s] = pour
                    .rgb
                    .filter(|_| far < 1.0)
                    .map(|c| mixed(c, GOLD, far * far * (3.0 - 2.0 * far)));
                if s % 13 == 0 {
                    fresh = Some(s);
                }
                let meets = |o: &Pour| {
                    o.running
                        && o.t > 0.4
                        && dist(pour.origin, o.origin) > 16.0
                        && (o.t * speed - o.arrival[s]).abs() < MEET
                };
                if met.is_none() && pour.t > 0.4 && others.iter().chain(later).any(meets) {
                    let i = self.seams[s] as usize;
                    met = Some([(i % w) as f32 + 0.5, (i / w) as f32 + 0.5]);
                }
            }
            let (rgb, over) = (pour.rgb, crest > pour.last_arrival + lead);
            self.pours[k].running = !over;
            if let Some(p) = met {
                let apart = |f: &Flash| dist(f.p, p) > 24.0 || f.age > 0.8;
                if self.flashes.len() < MOST_FLASHES && self.flashes.iter().all(apart) {
                    self.flashes.push(Flash { p, age: 0.0 });
                }
            }
            if let Some(s) = fresh.filter(|_| self.rng.unit() < 2.2 * dt) {
                self.drip(s, rgb);
            }
        }
    }

    /// Lets a drop go from seam pixel `s`, if it is the underside of something level.
    fn drip(&mut self, s: usize, rgb: Option<[f32; 3]>) {
        let i = self.seams[s];
        let (x, y) = (i64::from(i % self.width), i64::from(i / self.width));
        let dt = &self.lines.edge_dt;
        let level = dt.at(x - 3, y) < SEAM_REACH && dt.at(x + 3, y) < SEAM_REACH;
        if level && dt.at(x, y + 7) > 5.0 && self.drips.len() < MOST_DRIPS {
            self.drips.push(Drip {
                p: [x as f32 + 0.5, y as f32 + 1.0],
                v: 6.0 + 10.0 * self.rng.unit(),
                left: 1.4 + 1.6 * self.rng.unit(),
                rgb,
            });
        }
    }

    /// Moves the drops and the flashes on, laying the light they leave behind.
    fn spill(&mut self, drive: &Drive<'_>, dt: f32) {
        let strength = drive.strength();
        self.spill.fade(dt, 0.9);
        for d in &mut self.drips {
            d.left -= dt;
            // Gathers, runs, and thickens as it cools.
            d.v = (d.v + 55.0 * dt) * (-dt * 1.1).exp();
            let from = d.p[1];
            d.p[1] += d.v * dt;
            let a = strength * 0.8 * unit(d.left);
            let lit = light::tint(molten(0.55, d.rgb), a, 0.0);
            for y in from.floor() as i64..=d.p[1].floor() as i64 {
                self.spill.shine(d.p[0] as i64, y, lit);
            }
        }
        self.drips.retain(|d| d.left > 0.0);
        for f in &mut self.flashes {
            if f.age <= 0.0 {
                let gold = [1.0, 0.8, 0.4, strength];
                light_edges_near(&mut self.spill, &self.lines, f.p, gold, 60.0, 22.0);
            }
            f.age += dt.max(1e-3);
        }
        self.flashes.retain(|f| f.age < 1.0);
    }

    /// Draws the veins: each pixel as hot as its seam, a hot one swollen past the seam.
    fn draw_veins(&self, out: &mut Rgba, drive: &Drive<'_>) {
        let strength = drive.strength();
        let audio = unit(drive.audio);
        // The great pour gilds every vein, and lets it go slowly.
        let gild = 0.45 * swell(self.moments.since(), 1.2, 2.4);
        let t = (drive.clock() % 7200.0) as f32;
        let w = self.width;
        for g in &self.gold {
            let s = g.seam as usize;
            let own = self.heat[s];
            let swirl = 0.88 + 0.12 * (g.grain + t * 1.7).sin();
            let heat = unit((own * (1.0 + 0.6 * audio)).max(RESTING + gild + 0.18 * audio) * swirl);
            // A thread of leaf at rest, a bead of metal at the front.
            let half = 0.7 + 2.9 * heat * heat;
            let cover = unit(half - g.d + 0.5);
            if cover <= 0.0 {
                continue;
            }
            let poured = self.tone[s].filter(|_| own > 0.04);
            // A round bead: deep at its rims, the light along its ridge, rippling as it runs.
            let ridge = unit(1.0 - g.d / (half + 0.5));
            let ripple = 0.5 + 0.5 * (g.grain * 2.3 - t * 2.9).sin();
            let round = unit(heat * 2.2 - 0.5);
            let shade = 1.0 - round * (0.62 - 0.62 * ridge);
            let mut rgb = tinted(molten(heat, poured), drive.rgb(), 0.3).map(|c| c * shade);
            let shine = round * ridge * ridge * ripple * (0.12 + 0.5 * heat * heat);
            let shine_rgb = if poured.is_some() {
                [1.0, 0.98, 1.0]
            } else {
                [1.0, 0.93, 0.66]
            };
            rgb = mixed(rgb, shine_rgb, shine);
            let mut a = strength * cover * (0.36 + 0.64 * heat);
            if g.glint > 0.0 {
                let k = (t * (0.7 + 0.6 * g.glint) + g.glint * 40.0).sin().max(0.0);
                let k = k.powi(28);
                rgb = mixed(rgb, [1.0, 0.95, 0.8], k);
                a = a.max(strength * k);
            }
            let (x, y) = (i64::from(g.at % w), i64::from(g.at / w));
            light::blend(out, x, y, light::tint(rgb, a, 0.0));
        }
    }

    /// Moves one frame on and draws it into `out`.
    pub fn render(&mut self, out: &mut Rgba, fields: &RoomFields, drive: &Drive<'_>) {
        light::begin(out, self.width, self.height);
        if self.seams.is_empty() {
            return;
        }
        let dt = drive.step();
        let keep = (-dt / COOL).exp();
        for h in &mut self.heat {
            *h = if *h * keep < 0.004 { 0.0 } else { *h * keep };
        }
        self.start(fields, drive, dt);
        self.run(dt);
        if let Some(people) = drive.people_at(self.width, self.height) {
            // A hand on a seam melts it, and it stays molten a while after.
            for (s, &i) in self.seams.iter().enumerate() {
                if people.data[i as usize] > 0 {
                    self.heat[s] = self.heat[s].max(0.85);
                }
            }
        }
        self.spill(drive, dt);
        self.draw_veins(out, drive);
        self.spill.draw(out);
        let strength = drive.strength();
        for d in &self.drips {
            let at = Vec2::new(f64::from(d.p[0]), f64::from(d.p[1]));
            let a = strength * unit(d.left);
            light::radial_add(out, at, 4.0, |d2, _| {
                light::tint(molten(0.85, d.rgb), a * light::glow(d2, 1.7), 0.2)
            });
        }
        for f in &self.flashes {
            let at = Vec2::new(f64::from(f.p[0]), f64::from(f.p[1]));
            let a = strength * swell(f.age, 0.06, 0.28);
            light::radial_add(out, at, 24.0, |d, _| {
                let near = light::glow(d, 8.0);
                light::tint(blackbody(0.7), a * near, near)
            });
        }
        self.bloom.finish(out, 1.2);
        apply_clutter_mask(out, fields, drive.respect_clutter);
    }
}

/// The eight pixels round one.
const ROUND: [(i64, i64); 8] = [
    (1, 0),
    (-1, 0),
    (0, 1),
    (0, -1),
    (1, 1),
    (1, -1),
    (-1, 1),
    (-1, -1),
];

/// Every pixel gold can light: those near a line, each with the seam pixel it belongs to.
fn veins(lines: &RoomFields, index: &[u32], rng: &mut Rng) -> Vec<Gold> {
    let (w, h) = (i64::from(lines.width), i64::from(lines.height));
    let near = SWELL.ceil() as i64;
    let mut out = Vec::new();
    for y in 0..h {
        for x in 0..w {
            let i = (y * w + x) as usize;
            let d = lines.edge_dt.data[i];
            if d > SWELL {
                continue;
            }
            // The seam pixel nearest it.
            let mut best = (f32::MAX, index[i]);
            if best.1 == NONE {
                for ny in (y - near).max(0)..=(y + near).min(h - 1) {
                    for nx in (x - near).max(0)..=(x + near).min(w - 1) {
                        let s = index[(ny * w + nx) as usize];
                        let far = ((nx - x) as f32).hypot((ny - y) as f32);
                        if s != NONE && far < best.0 {
                            best = (far, s);
                        }
                    }
                }
            }
            if best.1 == NONE {
                continue;
            }
            let (fx, fy) = (x as f32, y as f32);
            // A line of pixels is a flight of steps; its distances evened out are not.
            let (mut sum, mut n) = (0.0, 0.0);
            for ny in (y - 1).max(0)..=(y + 1).min(h - 1) {
                for nx in (x - 1).max(0)..=(x + 1).min(w - 1) {
                    sum += lines.edge_dt.data[(ny * w + nx) as usize];
                    n += 1.0;
                }
            }
            let even = (sum / n - 0.45).max(0.0);
            let grain = 3.0 * (fx * 0.11).sin() + 3.0 * (fy * 0.13 + fx * 0.05).sin();
            let spark = d < 0.5 && rng.unit() < 0.03;
            out.push(Gold {
                at: i as u32,
                seam: best.1,
                d: even,
                grain,
                glint: if spark { 0.05 + 0.95 * rng.unit() } else { 0.0 },
            });
        }
    }
    out
}

/// The colour of gold at `heat`, 0 (dim leaf) to 1 (white-hot); of `poured`, a lamp's colour,
/// while it is warm, cooling to gold like the rest.
fn molten(heat: f32, poured: Option<[f32; 3]>) -> [f32; 3] {
    const STOPS: [(f32, [f32; 3]); 5] = [
        (0.0, [0.5, 0.29, 0.05]),
        (0.25, [0.78, 0.46, 0.09]),
        (0.55, [1.0, 0.6, 0.1]),
        (0.82, [1.0, 0.82, 0.32]),
        (1.0, [1.0, 0.97, 0.84]),
    ];
    let h = unit(heat);
    let mut out = STOPS[4].1;
    for pair in STOPS.windows(2) {
        let ((a, ca), (b, cb)) = (pair[0], pair[1]);
        if h <= b {
            out = mixed(ca, cb, (h - a) / (b - a));
            break;
        }
    }
    match poured {
        Some(rgb) => {
            // Its own colour from the front to where it is nearly cold, as a metal of that
            // colour: white-hot at the front, deeper as it cools, a little gold in it always.
            let metal = mixed(rgb, out, 0.16).map(|c| c * (0.5 + 0.6 * h).min(1.0));
            let hot = mixed(metal, [1.0, 0.98, 1.0], ((h - 0.78) * 3.0).min(0.65));
            mixed(out, hot, (h - 0.12) * 5.0)
        }
        None => out,
    }
}

#[cfg(test)]
#[path = "kintsugi_tests.rs"]
mod tests;
