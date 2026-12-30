//! Trace the room: electric comets race along the room's real edges.
//!
//! The edges are cut into chains (see `chains`) and joined where they meet, so a comet that
//! comes to the end of one leaps to the next. It sprints down the straights, brakes for a
//! corner and throws sparks off it, and trails a tail as long as it is fast. Under the comets
//! a faint current flows in every line.
//!
//! On each beat whole pieces of the room flash and the comets surge. Every twelve to twenty
//! seconds, on the bar when music plays, a front of light runs over the whole room and every
//! edge it passes blazes up. A lamp sends comets of its own colour out from the edge nearest
//! it, and a pull of its trigger sends such a front. With no edge to run on, the comets race
//! round the tracks of a circuit board.

mod chains;
#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests;

use crate::paint::light::{self, Bloom};
use crate::room_fields::RoomFields;
use crate::room_fx::fx_kit::{
    ease_in_out, light_edges_near, swell, Afterglow, BigMoments, Canvas, FadeEnvelope,
};
use crate::room_fx::light_kit::{unit, Drive, Rng};
use crate::room_fx::lines::{
    bit, circuit, dist, lamp_tone, mixed, room_lines, turned, Ears, Heard,
};
use crate::room_fx::{apply_clutter_mask, MAX_LAMPS};
use crate::{Gray, Rgba};
use chains::{chains, Chain};
use lumap_core::geom::Vec2;

/// How fast a comet runs, in frame heights a second, before straights and corners.
const PACE: f32 = 0.85;
/// How long a comet's tail takes to fall to a third, in seconds.
const TAIL: f32 = 0.3;
/// Chains this near each other, in pixels, are joined.
const JOINED: f64 = 8.0;
/// The most comets, sparks and fronts at once.
const MOST_COMETS: usize = 72;
const MOST_SPARKS: usize = 200;
const MOST_FRONTS: usize = 8;
/// The least and most seconds between two fronts of light.
const FRONT_EVERY: (f32, f32) = (12.0, 20.0);
/// How bright a line is where nothing runs.
const REST: f32 = 0.13;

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

/// A pixel of a resting line.
#[derive(Debug, Clone, Copy)]
struct Rest {
    at: u32,
    chain: u32,
    along: f32,
    cover: f32,
}

#[derive(Debug, Clone, Copy)]
struct Comet {
    chain: usize,
    s: f32,
    /// Which way it runs: 1 or -1.
    way: f32,
    pace: f32,
    rgb: [f32; 3],
    left: f32,
    age: f32,
    /// A lamp sent it.
    sent: bool,
}

#[derive(Debug, Clone, Copy)]
struct Spark {
    p: [f32; 2],
    v: [f32; 2],
    rgb: [f32; 3],
    left: f32,
}

/// The shape of a front of light.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Shape {
    /// Out from a place.
    Out,
    /// In to a place from as far as the frame goes.
    In,
    /// Across the frame, this way.
    Across([f32; 2]),
}

#[derive(Debug, Clone, Copy)]
struct Front {
    from: [f32; 2],
    shape: Shape,
    age: f32,
    rgb: [f32; 3],
    strength: f32,
}

impl Front {
    /// How long after it began it reaches `p`, at `speed` pixels a second.
    fn reaches(&self, p: [f32; 2], speed: f32, size: (f32, f32)) -> f32 {
        let run = match self.shape {
            Shape::Out => dist(p, self.from),
            Shape::In => {
                let far = self.from[0].max(size.0 - self.from[0]);
                (far.hypot(self.from[1].max(size.1 - self.from[1])) - dist(p, self.from)).max(0.0)
            }
            Shape::Across([x, y]) => {
                let start = x.min(0.0) * size.0 + y.min(0.0) * size.1;
                p[0] * x + p[1] * y - start
            }
        };
        run / speed
    }
}

/// The room's edges as chains, and the light that runs along them. Made once per scan; a frame
/// allocates nothing.
#[derive(Debug, Clone)]
pub struct Trace {
    w: u32,
    h: u32,
    lines: RoomFields,
    bare: bool,
    chains: Vec<Chain>,
    /// Where each chain's start and end lead: a chain and how far along it.
    leads: Vec<[Vec<(usize, f32)>; 2]>,
    rest: Vec<Rest>,
    /// Every corner in the room.
    corners: Vec<[f32; 2]>,
    /// How brightly each whole chain flashes.
    flash: Vec<f32>,
    comets: Vec<Comet>,
    sparks: Vec<Spark>,
    fronts: Vec<Front>,
    /// What is left of the last surge.
    rush: f32,
    waits: [f32; MAX_LAMPS],
    ears: Ears,
    moments: BigMoments,
    trail: Afterglow,
    bloom: Bloom,
    fade: FadeEnvelope,
    strikes: u32,
    clock: f32,
    rng: Rng,
}

impl Trace {
    /// Cuts the edges of `fields` into chains, seeded with `seed`.
    #[must_use]
    pub fn new(fields: &RoomFields, seed: u32) -> Self {
        let (mut lines, mut bare) = room_lines(fields, circuit, seed);
        let mut chains = chains(&edges_of(&lines));
        if chains.is_empty() {
            // Nothing but scraps: as good as a bare wall.
            let bare_wall = RoomFields {
                width: fields.width,
                height: fields.height,
                ..RoomFields::default()
            };
            (lines, bare) = room_lines(&bare_wall, circuit, seed);
            chains = chains::chains(&edges_of(&lines));
        }
        let (w, h) = (lines.width, lines.height);
        let corners = chains
            .iter()
            .flat_map(|c| c.corners.iter().map(|s| place(c.at(*s))))
            .collect();
        Self {
            w,
            h,
            bare,
            leads: leads(&chains),
            rest: resting(&chains, (w, h)),
            corners,
            flash: vec![0.0; chains.len()],
            chains,
            lines,
            comets: Vec::with_capacity(MOST_COMETS),
            sparks: Vec::with_capacity(MOST_SPARKS),
            fronts: Vec::with_capacity(MOST_FRONTS),
            rush: 0.0,
            waits: [0.0; MAX_LAMPS],
            ears: Ears::default(),
            moments: BigMoments::new(u64::from(seed) + 0x7ace, FRONT_EVERY.0, FRONT_EVERY.1),
            trail: Afterglow::new(w, h),
            bloom: Bloom::default(),
            fade: FadeEnvelope::started(),
            strikes: 0,
            clock: 0.0,
            rng: Rng::new(seed),
        }
    }

    /// How many chains there are.
    #[must_use]
    pub fn chains(&self) -> usize {
        self.chains.len()
    }

    /// The length of chain `chain` in pixels.
    #[must_use]
    pub fn length(&self, chain: usize) -> Option<f64> {
        self.chains.get(chain).map(Chain::length)
    }

    /// Whether the wall gave no line to run on, so the comets race round tracks of their own.
    #[must_use]
    pub fn on_its_own(&self) -> bool {
        self.bare
    }

    /// Where every comet's head is, in pixels, and its colour.
    pub fn heads(&self) -> impl Iterator<Item = ([f32; 2], [f32; 3])> + '_ {
        self.comets
            .iter()
            .map(|c| (place(self.chains[c.chain].at(f64::from(c.s))), c.rgb))
    }

    /// Which lamps sent a front of light since this was last asked, cleared by asking: bit `n`
    /// is the lamp numbered `n`. What each lamp's rumble answers to.
    pub fn take_strikes(&mut self) -> u32 {
        std::mem::take(&mut self.strikes)
    }

    /// Switches the 2 s way-in / way-out envelope without jumping.
    pub fn set_active(&mut self, active: bool) {
        self.fade.set_active(active);
    }

    /// Instant bypass for Blackout: drops the output to dark immediately.
    pub fn cut_black(&mut self) {
        self.fade.cut_black();
    }

    fn short(&self) -> f32 {
        self.w.min(self.h) as f32
    }

    /// A shade of the show's colour for one comet.
    fn shade(&mut self, rgb: [f32; 3]) -> [f32; 3] {
        let turn = 0.11 * self.rng.signed();
        turned(rgb, turn)
    }

    /// Sends a comet off from `s` along `chain`.
    fn send(&mut self, (chain, s): (usize, f32), way: f32, rgb: [f32; 3], life: f32, sent: bool) {
        if self.comets.len() < MOST_COMETS {
            self.comets.push(Comet {
                chain,
                s,
                way,
                pace: 0.8 + 0.5 * self.rng.unit(),
                rgb,
                left: life,
                age: 0.0,
                sent,
            });
        }
    }

    /// A chain picked by its length, so long lines are not left empty.
    fn some_chain(&mut self) -> Option<usize> {
        let total: f64 = self.chains.iter().map(Chain::length).sum();
        let mut left = f64::from(self.rng.unit()) * total;
        for (i, c) in self.chains.iter().enumerate() {
            left -= c.length();
            if left <= 0.0 {
                return Some(i);
            }
        }
        self.chains.len().checked_sub(1)
    }

    /// Keeps as many of the show's own comets running as the room has line for.
    fn keep_running(&mut self, drive: &Drive<'_>, lamps: bool) {
        let total: f64 = self.chains.iter().map(Chain::length).sum();
        let mut want = (total as f32 / (self.short() * 0.9)).clamp(5.0, 22.0);
        want *= 0.5 + 0.7 * unit(drive.intensity);
        if lamps {
            want *= 0.4;
        }
        let have = self.comets.iter().filter(|c| !c.sent).count();
        for _ in have..want.round() as usize {
            let Some(chain) = self.some_chain() else {
                return;
            };
            let s = self.rng.unit() * self.chains[chain].length() as f32;
            let way = if self.rng.unit() < 0.5 { 1.0 } else { -1.0 };
            let rgb = self.shade(drive.rgb());
            let life = 3.0 + 6.0 * self.rng.unit();
            self.send((chain, s), way, rgb, life, false);
        }
    }

    /// Answers the lamps: comets out of the two edges nearest each, and its front on a pull.
    fn lamps(&mut self, drive: &Drive<'_>, heard: Heard, dt: f32) {
        let short = self.short();
        for (i, lamp) in drive.lamps.within(self.w, self.h).iter().enumerate() {
            let rgb = lamp_tone(lamp.rgb, drive.rgb());
            let a = 0.55 * drive.strength();
            let lit = [rgb[0], rgb[1], rgb[2], a];
            let (reach, fall) = (short * 0.2, short * 0.07);
            light_edges_near(
                &mut self.trail,
                &crate::room_fx::fx_kit::RoomEdges::new(&self.lines),
                lamp.pos,
                lit,
                reach,
                fall,
            );
            let pulled = heard.from(lamp.number);
            if pulled {
                self.strikes |= bit(lamp.number);
                self.front(lamp.pos, Shape::Out, rgb, 0.85);
            }
            self.waits[i] -= dt;
            if self.waits[i] > 0.0 && !pulled {
                continue;
            }
            self.waits[i] = 0.7 * (1.0 - 0.6 * unit(lamp.held)) * (0.8 + 0.4 * self.rng.unit());
            let at = Vec2::new(f64::from(lamp.pos[0]), f64::from(lamp.pos[1]));
            let mut near = [(usize::MAX, 0.0f32, f64::MAX); 2];
            for (k, c) in self.chains.iter().enumerate() {
                let (s, d) = c.nearest(at);
                if d < near[0].2 {
                    near = [(k, s as f32, d), near[0]];
                } else if d < near[1].2 {
                    near[1] = (k, s as f32, d);
                }
            }
            for (chain, s, _) in near.into_iter().filter(|n| n.0 != usize::MAX) {
                for way in [1.0, -1.0] {
                    self.send((chain, s), way, rgb, 2.6, true);
                }
            }
        }
    }

    /// Starts a front of light.
    fn front(&mut self, from: [f32; 2], shape: Shape, rgb: [f32; 3], strength: f32) {
        if self.fronts.len() < MOST_FRONTS {
            self.fronts.push(Front {
                from,
                shape,
                age: 0.0,
                rgb,
                strength,
            });
        }
    }

    /// The big moment: a front over the whole room, of a shape and from a place of its own.
    fn blaze(&mut self, drive: &Drive<'_>) {
        let from = if self.corners.is_empty() {
            [self.w as f32 / 2.0, self.h as f32 / 2.0]
        } else {
            self.corners[self.rng.below(self.corners.len())]
        };
        let shape = match self.rng.below(3) {
            0 => Shape::Out,
            1 => Shape::In,
            _ => {
                let a = self.rng.unit() * std::f32::consts::TAU;
                Shape::Across([a.cos(), a.sin()])
            }
        };
        let rgb = self.shade(drive.rgb());
        self.front(from, shape, rgb, 1.0);
        self.rush = 1.6;
    }

    /// Throws `count` sparks from `p`.
    fn spray(&mut self, p: [f32; 2], rgb: [f32; 3], count: usize) {
        let fast = self.short() * 0.32;
        for _ in 0..count {
            if self.sparks.len() >= MOST_SPARKS {
                return;
            }
            let a = self.rng.unit() * std::f32::consts::TAU;
            let v = fast * (0.3 + 0.7 * self.rng.unit());
            self.sparks.push(Spark {
                p,
                v: [v * a.cos(), v * a.sin() - fast * 0.25],
                rgb,
                left: 0.18 + 0.35 * self.rng.unit(),
            });
        }
    }

    /// Moves comet `i` on; false when it is done.
    fn run(&mut self, i: usize, dt: f32, strength: f32) -> bool {
        let mut c = self.comets[i];
        c.left -= dt;
        c.age += dt;
        let from_corner = self.chains[c.chain].from_corner(f64::from(c.s)) as f32;
        // Brakes into a corner, and lets go down a straight.
        let bend = ease_in_out(from_corner / 20.0);
        let open = ease_in_out((from_corner - 20.0) / 70.0);
        let speed = self.short() * PACE * c.pace * (0.45 + 0.55 * bend + 0.45 * open);
        let mut run = speed * (1.0 + self.rush) * dt;
        let bright = strength * unit(c.left / 0.5) * unit(0.3 + c.age * 5.0);
        while run > 0.0 {
            let step = run.min(1.0);
            run -= step;
            let was = c.s;
            c.s += step * c.way;
            let length = self.chains[c.chain].length() as f32;
            let p = place(self.chains[c.chain].at(f64::from(c.s.clamp(0.0, length))));
            self.stamp(p, c.rgb, bright);
            let (lo, hi) = (was.min(c.s), was.max(c.s));
            let turns = &self.chains[c.chain].corners;
            if turns.iter().any(|k| (lo..hi).contains(&(*k as f32))) {
                self.spray(p, c.rgb, 3);
            }
            if c.s >= 0.0 && c.s <= length {
                continue;
            }
            if self.chains[c.chain].closed {
                c.s = c.s.rem_euclid(length.max(1.0));
                continue;
            }
            // The end of the line: on to one that meets it, or back with a spray of sparks.
            let end = usize::from(c.s > length);
            let ways = &self.leads[c.chain][end];
            if ways.is_empty() {
                c.s = c.s.clamp(0.0, length);
                c.way = -c.way;
                self.spray(p, c.rgb, 5);
            } else {
                let (next, s) = ways[self.rng.below(ways.len())];
                let whole = self.chains[next].length() as f32;
                c.way = if s < 1.0 {
                    1.0
                } else if s > whole - 1.0 || self.rng.unit() < 0.5 {
                    -1.0
                } else {
                    1.0
                };
                (c.chain, c.s) = (next, s);
            }
        }
        self.comets[i] = c;
        c.left > 0.0
    }

    /// Lays a dot of a comet's tail.
    fn stamp(&mut self, p: [f32; 2], rgb: [f32; 3], bright: f32) {
        let (x, y) = (p[0].floor() as i64, p[1].floor() as i64);
        for dy in -3..=3 {
            for dx in -3..=3 {
                let at = [(x + dx) as f32 + 0.5, (y + dy) as f32 + 0.5];
                let d = dist(at, p);
                let core = unit(1.5 - d);
                let a = bright * core.max(0.42 * (-(d / 1.9) * (d / 1.9)).exp());
                self.trail
                    .shine(x + dx, y + dy, light::tint(rgb, a, 0.35 * core));
            }
        }
    }

    /// Moves everything on by `dt` seconds.
    fn step(&mut self, drive: &Drive<'_>, dt: f32) {
        self.clock = (self.clock + dt) % 3600.0;
        self.fade.step(dt, self.fade.is_active());
        self.trail.fade(dt, TAIL);
        let heard = self.ears.step(drive, dt);
        let audio = unit(drive.audio);
        self.rush *= (-dt / 0.3).exp();
        for f in &mut self.flash {
            *f *= (-dt / 0.24).exp();
        }
        if heard.beat {
            self.rush = self.rush.max(0.5 + 1.2 * audio);
            for _ in 0..=((audio * 7.0) as usize) {
                self.light_up(0.5 + 0.5 * audio);
            }
        } else if self.rng.unit() < 0.35 * dt {
            // In silence a piece of the room crackles by itself now and then.
            self.light_up(0.45);
        }
        let lamps = !drive.lamps.within(self.w, self.h).is_empty();
        self.lamps(drive, heard, dt);
        if self.moments.step(dt, drive.hit()) || (heard.any && !lamps) {
            self.blaze(drive);
        }
        let speed = self.front_speed();
        let size = (self.w as f32, self.h as f32);
        for k in 0..self.fronts.len() {
            let before = self.fronts[k].age;
            self.fronts[k].age += dt;
            let front = self.fronts[k];
            for c in 0..self.corners.len() {
                let p = self.corners[c];
                let due = front.reaches(p, speed, size);
                if (before..front.age).contains(&due) {
                    self.spray(p, front.rgb, 4);
                }
            }
        }
        self.fronts.retain(|f| f.age < 3.5);
        self.keep_running(drive, lamps);
        let strength = drive.strength();
        let mut i = 0;
        while i < self.comets.len() {
            if dt > 0.0 && !self.run(i, dt, strength) {
                self.comets.swap_remove(i);
            } else {
                i += 1;
            }
        }
        for s in &mut self.sparks {
            s.left -= dt;
            s.v[1] += 260.0 * dt;
            let far = [s.v[0] * dt, s.v[1] * dt];
            let lit = light::tint(s.rgb, 0.8 * strength * unit(s.left * 5.0), 0.4);
            // A streak from where it was, not a row of dots.
            let steps = far[0].abs().max(far[1].abs()).ceil().clamp(1.0, 24.0);
            for k in 1..=steps as usize {
                let u = k as f32 / steps;
                let p = [s.p[0] + far[0] * u, s.p[1] + far[1] * u];
                self.trail
                    .shine(p[0].floor() as i64, p[1].floor() as i64, lit);
            }
            s.p = [s.p[0] + far[0], s.p[1] + far[1]];
        }
        self.sparks.retain(|s| s.left > 0.0);
    }

    /// Flashes one whole piece of the room.
    fn light_up(&mut self, bright: f32) {
        if let Some(chain) = self.some_chain() {
            self.flash[chain] = self.flash[chain].max(bright);
        }
    }

    fn front_speed(&self) -> f32 {
        self.short() * 2.4
    }

    /// Draws the resting lines, what flashes and what the fronts have passed.
    fn draw_lines(&self, out: &mut Rgba, drive: &Drive<'_>) {
        let strength = drive.strength();
        let speed = self.front_speed();
        let size = (self.w as f32, self.h as f32);
        let tones = [-0.05f32, 0.0, 0.05].map(|t| turned(drive.rgb(), t));
        for r in &self.rest {
            let (x, y) = (r.at % self.w, r.at / self.w);
            let own = tones[r.chain as usize % tones.len()];
            let current = (r.along * 0.045 - self.clock * 2.6 + r.chain as f32).sin();
            let flash = self.flash[r.chain as usize];
            let mut level = REST + 0.07 * current + flash;
            let mut rgb = own;
            let mut white = 0.55 * flash;
            for f in &self.fronts {
                let p = [x as f32 + 0.5, y as f32 + 0.5];
                let since = f.age - f.reaches(p, speed, size);
                if since < 0.0 {
                    continue;
                }
                let k = f.strength * swell(since, 0.04, 0.5);
                level += k;
                rgb = mixed(rgb, f.rgb, k * 2.0);
                white = white.max(0.75 * f.strength * swell(since, 0.04, 0.12));
            }
            let lit = light::tint(rgb, strength * r.cover * unit(level), white);
            light::blend(out, i64::from(x), i64::from(y), lit);
        }
    }

    /// Moves one frame on and draws it into `out`: the lines, the tails and the comets' heads.
    /// `fields` is the scan this was made from (its clutter is what stays dark).
    pub fn render(&mut self, out: &mut Rgba, fields: &RoomFields, drive: &Drive<'_>) {
        light::begin(out, self.w, self.h);
        if self.chains.is_empty() {
            return;
        }
        self.step(drive, drive.step());
        self.draw_lines(out, drive);
        self.trail.draw(out);
        let strength = drive.strength();
        for c in &self.comets {
            let p = self.chains[c.chain].at(f64::from(c.s));
            let a = strength * unit(c.left / 0.5);
            light::radial_add(out, p, 6.5, |d, _| {
                let core = light::disc(d, 1.6);
                light::tint(c.rgb, a * core.max(0.55 * light::glow(d, 2.8)), core)
            });
        }
        self.bloom.finish(out, 1.15);
        cap_out_rgb(out);
        apply_clutter_mask(out, fields, drive.respect_clutter);
        self.fade.apply(out);
    }
}

fn place(p: Vec2) -> [f32; 2] {
    [p.x as f32, p.y as f32]
}

/// The pixels of `lines` that are on a line.
fn edges_of(lines: &RoomFields) -> Gray {
    Gray {
        width: lines.width,
        height: lines.height,
        data: lines
            .edge_dt
            .data
            .iter()
            .map(|d| if *d < 0.5 { 255 } else { 0 })
            .collect(),
    }
}

/// Where the start and the end of every chain lead: the places on other chains beside them.
fn leads(chains: &[Chain]) -> Vec<[Vec<(usize, f32)>; 2]> {
    chains
        .iter()
        .enumerate()
        .map(|(i, c)| {
            [0.0, c.length()].map(|s| {
                let end = c.at(s);
                chains
                    .iter()
                    .enumerate()
                    .filter(|(k, _)| *k != i)
                    .map(|(k, other)| (k, other.nearest(end)))
                    .filter(|(_, (_, d))| *d < JOINED)
                    .map(|(k, (s, _))| (k, s as f32))
                    .collect()
            })
        })
        .collect()
}

/// Every pixel the resting lines cover, each once, with the chain it is brightest on.
fn resting(chains: &[Chain], size: (u32, u32)) -> Vec<Rest> {
    let mut best: Vec<Option<Rest>> = vec![None; size.0 as usize * size.1 as usize];
    for (k, chain) in chains.iter().enumerate() {
        chain.cover(size, 1.6, |i, d, s| {
            let cover = light::smoothstep(1.6, 0.3, d) as f32;
            if cover > 0.01 && best[i].is_none_or(|b| b.cover < cover) {
                best[i] = Some(Rest {
                    at: i as u32,
                    chain: k as u32,
                    along: s as f32,
                    cover,
                });
            }
        });
    }
    best.into_iter().flatten().collect()
}
