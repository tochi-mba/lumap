//! Tesla arcs ("Tesla architecture"): forked lightning that jumps between the room's corners,
//! the ends of its ledges and lips, and the peaks of what stands off the wall. A bolt feels its
//! way across, strikes back white-hot, flickers along the same channel and leaves a violet
//! afterglow; the edges at both its ends light up as it strikes, and between bolts every place
//! it jumps from crackles.
//!
//! Each lamp throws lightning of its own colour, in turn at the other lamps and at the corners
//! near it; a pull of its trigger throws it at all of them at once. While the camera watches,
//! the highest point of anyone standing in the light (a raised hand) draws bolts too. On a
//! beat several strike together, and every eleven to eighteen seconds, on the bar when music
//! plays, one bolt sets off the next until the whole room is one web of lightning.
//!
//! The places it jumps between are joined once per scan into one connected web (each joined
//! to its nearest neighbours, and the groups that leaves joined at their closest), so a bolt
//! only ever runs between two places that are next to each other. A room the scan named
//! nothing in falls back on points along its edges, and a room without edges on a ring round
//! a ball in the middle, like a plasma globe.

use super::fx_kit::{light_edges_near, Afterglow, BigMoments, Canvas};
use super::light_kit::{fits, unit, Drive, Rng};
use super::lines::{bit, dist, lamp_tone, mixed, room_lines, turned, Ears};
use super::{apply_clutter_mask, Lamp, Lamps, MAX_LAMPS};
use crate::image::{Gray, Rgba};
use crate::paint::light::{self, Bloom};
use crate::room_fields::RoomFields;
use lumap_core::geom::Vec2;

/// The most places the web joins.
const MOST_NODES: usize = 24;
/// Places closer than this, in pixels, are one place.
const SAME_PLACE: f32 = 4.0;
/// How many levels deep a bolt's midpoints are displaced.
pub const DEPTH: usize = 5;
/// The points along a bolt.
const POINTS: usize = (1 << DEPTH) + 1;
/// How far the first midpoint may stray, as a share of the bolt's length; each level after
/// strays half as far as the one before.
pub const ROUGH: f32 = 0.18;
/// How far a fork reaches from its bolt at most, as a share of the bolt's length.
pub const FORK: f32 = 0.32;
/// The points along a fork, and the most forks a bolt has.
const FORK_POINTS: usize = 7;
const MOST_FORKS: usize = 4;
/// How long a bolt takes to feel its way across, in seconds.
const LEADER: f32 = 0.06;
/// How long the afterglow takes to fall to a third of itself, in seconds.
const TAU: f32 = 0.38;
/// The most bolts at once.
const MOST_BOLTS: usize = 96;
/// The least and most seconds between two chains of lightning, and the time from one of its
/// bolts to the next.
const CHAIN_EVERY: (f32, f32) = (11.0, 18.0);
const CHAIN_STEP: f32 = 0.085;
/// How long the web of a chain stays up once it is whole, in seconds.
const CHAIN_HOLDS: f32 = 0.55;
/// How far a bolt's light reaches round it, in pixels.
const HALO: f64 = 8.0;
/// Room round the middle of a globe, as a share of the frame's shorter side.
const GLOBE: f32 = 0.38;

/// A side branch of a bolt.
#[derive(Debug, Clone, Copy)]
struct Fork {
    path: [[f32; 2]; FORK_POINTS],
    /// The point of the bolt it leaves from.
    from: usize,
}

/// One bolt of lightning.
#[derive(Debug, Clone, Copy)]
struct Bolt {
    path: [[f32; 2]; POINTS],
    forks: [Fork; MOST_FORKS],
    branches: usize,
    /// Seconds since it set off; less than 0 while it waits its turn.
    age: f32,
    /// How long it stays up after it has struck, before its last flash.
    hold: f32,
    /// When it flickers again along the same channel, in seconds of its age.
    again: [f32; 2],
    energy: f32,
    /// Its colour at each end.
    rgb: [[f32; 3]; 2],
    /// The lamps at its ends, a bit each.
    lamps: u32,
    struck: bool,
}

impl Bolt {
    /// How bright it is now, 0 to 1.
    fn bright(&self) -> f32 {
        let since = self.age - LEADER;
        if since < 0.0 {
            return 0.3;
        }
        let fall = |from: f32, size: f32, tau: f32| {
            let s = self.age - from;
            if s < 0.0 {
                0.0
            } else {
                size * (-s / tau).exp()
            }
        };
        let mut out = fall(LEADER, 1.0, 0.13);
        for at in self.again {
            out = out.max(fall(at, 0.8, 0.1));
        }
        if self.hold > 0.0 {
            if since < self.hold {
                let flicker = (self.age * 61.0 + self.energy * 40.0).sin();
                out = out.max(0.5 + 0.1 * flicker);
            } else {
                out = out.max(fall(LEADER + self.hold, 1.0, 0.16));
            }
        }
        out
    }

    /// Whether nothing of it is left to see.
    fn over(&self) -> bool {
        self.age > LEADER + self.hold.max(self.again[1]) + 0.45
    }
}

/// Lightning between a scan's anchors. Made once per scan; a frame allocates nothing.
#[derive(Debug, Clone)]
pub struct RoomArcs {
    width: u32,
    height: u32,
    nodes: Vec<[f32; 2]>,
    links: Vec<(usize, usize)>,
    /// The room's lines, for the light a strike puts on them.
    lines: RoomFields,
    bolts: Vec<Bolt>,
    /// How far each node is from the start of a chain, in links.
    steps: Vec<usize>,
    glow: Afterglow,
    bloom: Bloom,
    ears: Ears,
    moments: BigMoments,
    rng: Rng,
    /// Seconds until the next bolt of the room's own, and of each lamp's.
    wait: f32,
    lamp_waits: [f32; MAX_LAMPS],
    /// The lamps struck since they were last taken, a bit each.
    strikes: u32,
    /// What each lamp throws at next.
    turn: usize,
}

impl RoomArcs {
    /// The web of `fields`' anchors (see the module's notes), seeded with `seed`.
    #[must_use]
    pub fn new(fields: &RoomFields, seed: u32) -> Self {
        let (w, h) = (fields.width, fields.height);
        let (nodes, globe) = places(fields);
        let links = if globe {
            let last = nodes.len() - 1;
            (0..last).map(|i| (i, last)).collect()
        } else {
            web(&nodes)
        };
        Self {
            width: w,
            height: h,
            steps: vec![usize::MAX; nodes.len()],
            nodes,
            links,
            lines: room_lines(fields, |w, h, _| Gray::new(w, h), seed).0,
            bolts: Vec::with_capacity(MOST_BOLTS),
            glow: Afterglow::new(w, h),
            bloom: Bloom::default(),
            ears: Ears::default(),
            moments: BigMoments::new(u64::from(seed) + 0xa2c, CHAIN_EVERY.0, CHAIN_EVERY.1),
            rng: Rng::new(seed),
            wait: 0.0,
            lamp_waits: [0.0; MAX_LAMPS],
            strikes: 0,
            turn: 0,
        }
    }

    /// The places the web joins, in pixels.
    #[must_use]
    pub fn nodes(&self) -> &[[f32; 2]] {
        &self.nodes
    }

    /// The web's links, as pairs of indices into [`RoomArcs::nodes`].
    #[must_use]
    pub fn links(&self) -> &[(usize, usize)] {
        &self.links
    }

    /// How many bolts are up.
    #[must_use]
    pub fn bolts(&self) -> usize {
        self.bolts.iter().filter(|b| b.age >= 0.0).count()
    }

    /// Which lamps bolts struck since this was last asked, cleared by asking: bit `n` is the
    /// lamp numbered `n`. What each lamp's rumble answers to.
    pub fn take_strikes(&mut self) -> u32 {
        std::mem::take(&mut self.strikes)
    }

    /// The highest point of anyone standing in the light: the first marked pixel from the top.
    fn hand(drive: &Drive<'_>, w: u32, h: u32) -> Option<[f32; 2]> {
        let people = drive.people_at(w, h)?;
        let i = people.data.iter().position(|v| *v > 0)?;
        let w = w as usize;
        Some([(i % w) as f32 + 0.5, (i / w) as f32 + 0.5])
    }

    /// The node `rank` places from the nearest to `p`.
    fn near(&self, p: [f32; 2], rank: usize) -> Option<[f32; 2]> {
        let mut last = (-1.0f32, usize::MAX);
        for _ in 0..=rank.min(self.nodes.len().saturating_sub(1)) {
            let mut best: Option<(f32, usize)> = None;
            for (i, n) in self.nodes.iter().enumerate() {
                let d = dist(*n, p);
                let after = d > last.0 || (d <= last.0 && d >= last.0 && i > last.1);
                if i != last.1 && after && best.is_none_or(|b| d < b.0) {
                    best = Some((d, i));
                }
            }
            last = best?;
        }
        self.nodes.get(last.1).copied()
    }

    /// Lets a bolt go from `a` to `b` after `delay` seconds.
    fn strike(&mut self, a: [f32; 2], b: [f32; 2], plan: Plan) {
        if self.bolts.len() >= MOST_BOLTS {
            return;
        }
        let mut path = [[0.0; 2]; POINTS];
        displace(&mut self.rng, &mut path, a, b);
        let mut bolt = Bolt {
            path,
            forks: [Fork {
                path: [a; FORK_POINTS],
                from: 0,
            }; MOST_FORKS],
            branches: 1 + self.rng.below(MOST_FORKS),
            age: -plan.delay,
            hold: plan.hold,
            again: [
                LEADER + 0.07 + 0.08 * self.rng.unit(),
                LEADER + 0.17 + 0.16 * self.rng.unit(),
            ],
            energy: 0.75 + 0.25 * self.rng.unit(),
            rgb: plan.rgb,
            lamps: plan.lamps,
            struck: false,
        };
        let len = dist(a, b);
        let along = (b[1] - a[1]).atan2(b[0] - a[0]);
        for k in 0..bolt.branches {
            let from = 4 + self.rng.below(POINTS - 10);
            let side = if self.rng.unit() < 0.5 { 1.0 } else { -1.0 };
            let mut way = along + side * (0.45 + 0.6 * self.rng.unit());
            let leg = len * FORK * (0.45 + 0.55 * self.rng.unit()) / (FORK_POINTS - 1) as f32;
            let mut at = bolt.path[from];
            let mut path = [at; FORK_POINTS];
            for p in path.iter_mut().skip(1) {
                way += 0.55 * self.rng.signed();
                at = [at[0] + leg * way.cos(), at[1] + leg * way.sin()];
                *p = at;
            }
            bolt.forks[k] = Fork { path, from };
        }
        self.bolts.push(bolt);
    }

    /// A bolt of the room's own: along a link of the web, or from a raised hand to the place
    /// nearest it.
    fn own_strike(&mut self, hand: Option<[f32; 2]>, rgb: [f32; 3]) {
        let rgb = turned(rgb, 0.07 * self.rng.signed());
        let mut plan = Plan {
            hold: 0.45 * self.rng.unit() * self.rng.unit(),
            ..Plan::of([rgb, rgb])
        };
        if let Some(p) = hand.filter(|_| self.rng.unit() < 0.5) {
            let rank = self.rng.below(2);
            if let Some(n) = self.near(p, rank) {
                self.strike(p, n, plan);
            }
        } else if !self.links.is_empty() {
            // The longer of two links, so the great leaps are not lost among the small ones.
            let long = |k: usize| {
                let (i, j) = self.links[k];
                dist(self.nodes[i], self.nodes[j])
            };
            let (p, q) = (
                self.rng.below(self.links.len()),
                self.rng.below(self.links.len()),
            );
            let mut k = if long(p) >= long(q) { p } else { q };
            let (mut a, mut b) = self.links[k];
            if self.rng.unit() < 0.5 {
                (a, b) = (b, a);
            }
            // Often it leaps on from where it struck, to a second and a third place.
            for _ in 0..3 {
                self.strike(self.nodes[a], self.nodes[b], plan);
                if self.rng.unit() < 0.45 {
                    break;
                }
                plan.delay += CHAIN_STEP;
                let from = self.rng.below(self.links.len());
                let on = (0..self.links.len())
                    .map(|n| (n + from) % self.links.len())
                    .find(|n| *n != k && (self.links[*n].0 == b || self.links[*n].1 == b));
                let Some(next) = on else { break };
                k = next;
                let (i, j) = self.links[k];
                (a, b) = (b, if i == b { j } else { i });
            }
        }
    }

    /// Lightning from every lamp: in turn at another lamp and at a corner near it, at all of
    /// them when its trigger is pulled.
    fn lamp_strikes(&mut self, lamps: &Lamps, pulled: u32, rate: f32, spare: [f32; 3], dt: f32) {
        for (i, lamp) in lamps.iter().enumerate() {
            let rgb = lamp_tone(lamp.rgb, spare);
            let others = lamps.iter().filter(|o| o.number != lamp.number);
            let own = bit(lamp.number);
            if pulled & own != 0 {
                for other in others.take(4) {
                    let plan = Plan {
                        hold: 0.2,
                        lamps: own | bit(other.number),
                        ..Plan::of([rgb, lamp_tone(other.rgb, spare)])
                    };
                    self.strike(lamp.pos, other.pos, plan);
                }
                for rank in 0..5 {
                    if let Some(n) = self.near(lamp.pos, rank) {
                        let plan = Plan {
                            hold: 0.12,
                            delay: 0.02 * rank as f32,
                            lamps: own,
                            ..Plan::of([rgb, mixed(rgb, spare, 0.4)])
                        };
                        self.strike(lamp.pos, n, plan);
                    }
                }
                continue;
            }
            self.lamp_waits[i] -= dt * rate * (1.0 + 2.0 * unit(lamp.held));
            if self.lamp_waits[i] > 0.0 || rate <= 0.0 {
                continue;
            }
            self.lamp_waits[i] = 0.45 + 0.5 * self.rng.unit();
            self.turn = self.turn.wrapping_add(1);
            let count = lamps.len() - 1;
            let at_lamp = count > 0 && self.rng.unit() < 0.45;
            let other: Option<&Lamp> = others
                .cycle()
                .nth(self.turn % count.max(1))
                .filter(|_| at_lamp);
            let rank = self.rng.below(3);
            if let Some(o) = other {
                let plan = Plan {
                    lamps: own | bit(o.number),
                    ..Plan::of([rgb, lamp_tone(o.rgb, spare)])
                };
                self.strike(lamp.pos, o.pos, plan);
            } else if let Some(n) = self.near(lamp.pos, rank) {
                let plan = Plan {
                    lamps: own,
                    ..Plan::of([rgb, mixed(rgb, spare, 0.4)])
                };
                self.strike(lamp.pos, n, plan);
            }
        }
    }

    /// The chain: from one place, link after link, until the whole web is lightning.
    fn chain(&mut self, lamps: &Lamps, rgb: [f32; 3]) {
        if self.links.is_empty() {
            return;
        }
        // From the place nearest a lamp, else any.
        let mut start = self.rng.below(self.nodes.len());
        if !lamps.is_empty() {
            let lamp = lamps[self.rng.below(lamps.len())];
            let near = |a: &usize, b: &usize| {
                dist(self.nodes[*a], lamp.pos).total_cmp(&dist(self.nodes[*b], lamp.pos))
            };
            start = (0..self.nodes.len()).min_by(near).unwrap_or(start);
        }
        self.steps.fill(usize::MAX);
        self.steps[start] = 0;
        // As many rounds as there are places reach the farthest one.
        for _ in 0..self.nodes.len() {
            for &(a, b) in &self.links {
                let (da, db) = (self.steps[a], self.steps[b]);
                self.steps[b] = db.min(da.saturating_add(1));
                self.steps[a] = da.min(self.steps[b].saturating_add(1));
            }
        }
        let far = self.steps.iter().filter(|s| **s != usize::MAX).max();
        let whole = *far.unwrap_or(&0) as f32 * CHAIN_STEP + CHAIN_HOLDS;
        for k in 0..self.links.len() {
            let (mut a, mut b) = self.links[k];
            if self.steps[b] < self.steps[a] {
                (a, b) = (b, a);
            }
            if self.steps[a] == usize::MAX {
                continue;
            }
            let delay = self.steps[a] as f32 * CHAIN_STEP + 0.03 * self.rng.unit();
            let tone = turned(rgb, 0.1 * self.rng.signed());
            let plan = Plan {
                delay,
                hold: whole - delay,
                ..Plan::of([tone, tone])
            };
            self.strike(self.nodes[a], self.nodes[b], plan);
        }
    }

    /// Moves the bolts on and lights the edges where one strikes.
    fn step(&mut self, strength: f32, dt: f32) {
        self.glow.fade(dt, TAU);
        let short = self.width.min(self.height) as f32;
        let (reach, fall) = (short * 0.3, short * 0.1);
        for k in 0..self.bolts.len() {
            self.bolts[k].age += dt;
            let bolt = self.bolts[k];
            if bolt.struck || bolt.age < LEADER {
                continue;
            }
            self.bolts[k].struck = true;
            self.strikes |= bolt.lamps;
            for (end, [r, g, b]) in [bolt.path[0], bolt.path[POINTS - 1]]
                .into_iter()
                .zip(bolt.rgb)
            {
                let lit = [r, g, b, 0.95 * strength * bolt.energy];
                light_edges_near(&mut self.glow, &super::fx_kit::RoomEdges::new(&self.lines), end, lit, reach, fall);
            }
            // The channel goes on glowing, a shade deeper.
            for (seg, pair) in bolt.path.windows(2).enumerate() {
                let along = seg as f32 / (POINTS - 1) as f32;
                let deep = turned(mixed(bolt.rgb[0], bolt.rgb[1], along), 0.06);
                let lit = light::tint(deep, 0.5 * strength * bolt.energy, 0.0);
                let n = dist(pair[0], pair[1]).ceil().max(1.0);
                for s in 0..n as usize {
                    let u = s as f32 / n;
                    let x = pair[0][0] + (pair[1][0] - pair[0][0]) * u;
                    let y = pair[0][1] + (pair[1][1] - pair[0][1]) * u;
                    self.glow.shine(x.floor() as i64, y.floor() as i64, lit);
                }
            }
        }
        self.bolts.retain(|b| !b.over());
    }

    /// Draws one bolt: a white core in a halo of its colour, thinner forks.
    fn draw(out: &mut Rgba, bolt: &Bolt, strength: f32) {
        let bright = bolt.bright() * bolt.energy * strength;
        if bolt.age < 0.0 || bright < 0.02 {
            return;
        }
        let shown = if bolt.age < LEADER {
            ((bolt.age / LEADER) * (POINTS - 1) as f32) as usize
        } else {
            POINTS - 1
        };
        let point = |p: [f32; 2]| Vec2::new(f64::from(p[0]), f64::from(p[1]));
        // A chain fills the frame: its bolts keep their light closer.
        let halo = if bolt.hold > 0.3 { HALO * 0.7 } else { HALO };
        for seg in 0..shown {
            let along = seg as f32 / (POINTS - 1) as f32;
            let rgb = mixed(bolt.rgb[0], bolt.rgb[1], along);
            let (a, b) = (point(bolt.path[seg]), point(bolt.path[seg + 1]));
            light::segment(out, a, b, halo, seg + 1 == shown, |d, _| {
                let core = light::disc(d, 1.25);
                let near = 0.42 * light::glow(d, halo * 0.42) * (1.0 - (d / halo) as f32);
                light::tint(rgb, bright * core.max(near), core * bright)
            });
        }
        for fork in bolt.forks.iter().take(bolt.branches) {
            if fork.from >= shown {
                continue;
            }
            let rgb = mixed(bolt.rgb[0], bolt.rgb[1], fork.from as f32 / POINTS as f32);
            for (k, pair) in fork.path.windows(2).enumerate() {
                let thin = 1.0 - k as f32 / FORK_POINTS as f32;
                let a = 0.75 * bright * thin;
                light::segment(out, point(pair[0]), point(pair[1]), 3.5, true, |d, _| {
                    let core = light::disc(d, 0.45 + 0.45 * f64::from(thin));
                    let near = 0.3 * light::glow(d, 1.7) * (1.0 - (d / 3.5) as f32);
                    light::tint(rgb, a * core.max(near), 0.6 * core * bright)
                });
            }
        }
    }

    /// Between bolts the web is never quite dark: a thread of plasma writhes along each link,
    /// coming and going in its own time.
    fn threads(&self, out: &mut Rgba, rgb: [f32; 3], clock: f64, strength: f32) {
        const LEGS: usize = 14;
        let t = (clock % 3600.0) as f32;
        for (k, &(i, j)) in self.links.iter().enumerate() {
            let own = k as f32 * 2.399;
            let there = (t * (0.9 + 0.13 * (k % 7) as f32) + own).sin();
            let a = strength * (0.2 + 0.5 * there.max(0.0) * there.max(0.0));
            let tone = turned(rgb, 0.05 * (own + t * 0.4).sin());
            let (from, to) = (self.nodes[i], self.nodes[j]);
            let len = dist(from, to).max(1.0);
            let across = [-(to[1] - from[1]) / len, (to[0] - from[0]) / len];
            let at = |leg: usize| {
                let u = leg as f32 / LEGS as f32;
                let bow = (u * std::f32::consts::PI).sin();
                let wave = 0.55 * (u * 7.0 + t * 2.3 + own).sin()
                    + 0.3 * (u * 15.0 - t * 4.1 + own * 1.7).sin()
                    + 0.15 * (u * 31.0 + t * 9.0).sin();
                let off = bow * wave * len.min(160.0) * 0.1;
                let x = from[0] + (to[0] - from[0]) * u + across[0] * off;
                let y = from[1] + (to[1] - from[1]) * u + across[1] * off;
                Vec2::new(f64::from(x), f64::from(y))
            };
            for leg in 0..LEGS {
                light::segment(out, at(leg), at(leg + 1), 4.0, leg + 1 == LEGS, |d, _| {
                    let core = light::disc(d, 0.6);
                    let near = 0.4 * light::glow(d, 1.8) * (1.0 - (d / 4.0) as f32);
                    light::tint(tone, a * core.max(near), 0.25 * core)
                });
            }
        }
    }

    /// The crackle at every place between bolts: a spark that dances and short feelers.
    fn crackle(&mut self, out: &mut Rgba, rgb: [f32; 3], strength: f32) {
        for k in 0..self.nodes.len() {
            let at = self.nodes[k];
            let k = 0.25 + 0.75 * self.rng.unit() * self.rng.unit();
            let p = Vec2::new(f64::from(at[0]), f64::from(at[1]));
            light::radial_add(out, p, 6.0, |d, _| {
                light::tint(rgb, strength * k * light::glow(d, 2.2), 0.5 * k)
            });
            if self.rng.unit() < 0.35 {
                let mut a = p;
                let mut way = self.rng.unit() * std::f32::consts::TAU;
                for leg in 0..3 {
                    way += 0.9 * self.rng.signed();
                    let long = 2.0 + 3.5 * self.rng.unit();
                    let b = a + Vec2::new(f64::from(long * way.cos()), f64::from(long * way.sin()));
                    let lit = strength * (0.55 - 0.15 * leg as f32);
                    light::segment(out, a, b, 1.6, true, |d, _| {
                        light::tint(rgb, lit * light::disc(d, 0.6), 0.3)
                    });
                    a = b;
                }
            }
        }
    }

    /// Moves one frame on: bolts strike (more of them the stronger the effect and the louder
    /// the room, several at once on a beat; none at all at intensity 0 in a silent room unless
    /// a trigger is pulled), and the frame is drawn into `out`.
    pub fn render(&mut self, out: &mut Rgba, fields: &RoomFields, drive: &Drive<'_>) {
        let (w, h) = (self.width, self.height);
        light::begin(out, w, h);
        if w == 0 || h == 0 {
            return;
        }
        let dt = drive.step();
        let (audio, power) = (unit(drive.audio), unit(drive.intensity));
        let rgb = drive.rgb();
        let strength = drive.strength();
        let heard = self.ears.step(drive, dt);
        let lamps = drive.lamps.within(w, h);
        let hand = Self::hand(drive, w, h);
        if power > 0.0 {
            let mut now = 0;
            if heard.beat {
                now = 2 + (6.0 * audio) as usize;
            }
            // Waits between bolts are random, as lightning's are. With lamps about, most of
            // the lightning is theirs.
            let rate = 9.0 * power * (1.0 + audio) * if lamps.is_empty() { 1.0 } else { 0.4 };
            self.wait -= dt;
            if self.wait <= 0.0 && dt > 0.0 {
                now += 1;
                self.wait = -self.rng.unit().max(1e-3).ln() / rate;
            }
            for _ in 0..now {
                self.own_strike(hand, rgb);
            }
            if self.moments.step(dt, drive.hit()) {
                self.chain(&lamps, rgb);
            }
        }
        if heard.any && heard.pulled == 0 {
            // Pulled on a controller nobody has located: the room answers for it.
            for _ in 0..6 {
                self.own_strike(hand, rgb);
            }
        }
        self.lamp_strikes(&lamps, heard.pulled, 1.4 * power, rgb, dt);
        self.step(strength, dt);
        if power > 0.0 {
            self.threads(out, rgb, drive.clock(), strength * (0.4 + 0.6 * power));
        }
        self.glow.draw(out);
        for bolt in &self.bolts {
            Self::draw(out, bolt, strength);
        }
        if power > 0.0 {
            self.crackle(out, rgb, strength * (0.5 + 0.5 * audio));
        }
        self.bloom.finish(out, 1.3);
        apply_clutter_mask(out, fields, drive.respect_clutter);
    }
}

/// How a bolt is let go.
#[derive(Debug, Clone, Copy)]
struct Plan {
    delay: f32,
    hold: f32,
    rgb: [[f32; 3]; 2],
    lamps: u32,
}

impl Plan {
    /// At once, for a moment, in these colours at its two ends.
    fn of(rgb: [[f32; 3]; 2]) -> Self {
        Self {
            delay: 0.0,
            hold: 0.0,
            rgb,
            lamps: 0,
        }
    }
}

/// Lays a bolt from `a` to `b` into `path`: midpoints displaced across the line, each level
/// half as far as the last.
fn displace(rng: &mut Rng, path: &mut [[f32; 2]; POINTS], a: [f32; 2], b: [f32; 2]) {
    let len = dist(a, b);
    let across = if len > 1e-6 {
        [-(b[1] - a[1]) / len, (b[0] - a[0]) / len]
    } else {
        [0.0, 0.0]
    };
    path[0] = a;
    path[POINTS - 1] = b;
    let mut step = POINTS - 1;
    let mut reach = ROUGH * len;
    while step > 1 {
        let half = step / 2;
        let mut i = half;
        while i < POINTS {
            let (l, r) = (path[i - half], path[i + half]);
            let off = rng.signed() * reach;
            path[i] = [
                (l[0] + r[0]) * 0.5 + across[0] * off,
                (l[1] + r[1]) * 0.5 + across[1] * off,
            ];
            i += step;
        }
        step = half;
        reach *= 0.5;
    }
}

/// The places a bolt may jump between: the scan's anchors in the frame, or points on its
/// edges, or (the second value true) a ring round the middle, which comes last.
fn places(fields: &RoomFields) -> (Vec<[f32; 2]>, bool) {
    let (w, h) = (fields.width as f32, fields.height as f32);
    let inside = |p: &[f32; 2]| {
        p[0].is_finite() && p[1].is_finite() && (0.0..w).contains(&p[0]) && (0.0..h).contains(&p[1])
    };
    let mut out: Vec<[f32; 2]> = Vec::new();
    let add = |p: [f32; 2], out: &mut Vec<[f32; 2]>| {
        if out.len() < MOST_NODES && inside(&p) && out.iter().all(|q| dist(*q, p) >= SAME_PLACE) {
            out.push(p);
        }
    };
    for p in fields.anchors.points() {
        add(p, &mut out);
    }
    if out.len() < 2 && fits(fields, fields.width, fields.height) {
        // Points on the edges: in each cell of a coarse grid, the edge nearest its middle.
        let cell = (w.min(h) / 4.0).max(4.0);
        let (cols, rows) = ((w / cell).ceil() as u32, (h / cell).ceil() as u32);
        for r in 0..rows {
            for c in 0..cols {
                let mid = [(c as f32 + 0.5) * cell, (r as f32 + 0.5) * cell];
                if let Some((at, d)) = fields.nearest_edge(mid) {
                    if d <= cell * 0.75 {
                        add(at, &mut out);
                    }
                }
            }
        }
    }
    if out.len() < 2 {
        let r = w.min(h) * GLOBE;
        for k in 0..12 {
            let a = k as f32 * std::f32::consts::TAU / 12.0;
            let p = [w / 2.0 + r * a.cos(), h / 2.0 + r * a.sin()];
            if inside(&p) {
                out.push(p);
            }
        }
        if out.len() >= 2 {
            out.push([w / 2.0, h / 2.0]);
            return (out, true);
        }
    }
    (out, false)
}

/// One connected web over `nodes`: each joined to its two nearest, then the groups that
/// leaves joined at their two closest nodes until there is one.
fn web(nodes: &[[f32; 2]]) -> Vec<(usize, usize)> {
    let n = nodes.len();
    let mut links: Vec<(usize, usize)> = Vec::new();
    let join = |a: usize, b: usize, links: &mut Vec<(usize, usize)>| {
        let pair = (a.min(b), a.max(b));
        if a != b && !links.contains(&pair) {
            links.push(pair);
        }
    };
    for i in 0..n {
        let mut order: Vec<usize> = (0..n).filter(|j| *j != i).collect();
        order.sort_by(|a, b| dist(nodes[i], nodes[*a]).total_cmp(&dist(nodes[i], nodes[*b])));
        for j in order.into_iter().take(2) {
            join(i, j, &mut links);
        }
    }
    // Groups, by following links; join the closest pair across any two until one is left.
    let mut group: Vec<usize> = (0..n).collect();
    let find = |group: &mut Vec<usize>, mut i: usize| {
        while group[i] != i {
            group[i] = group[group[i]];
            i = group[i];
        }
        i
    };
    for &(a, b) in &links {
        let (ra, rb) = (find(&mut group, a), find(&mut group, b));
        group[ra] = rb;
    }
    loop {
        let mut best: Option<(f32, usize, usize)> = None;
        for a in 0..n {
            for b in a + 1..n {
                if find(&mut group, a) != find(&mut group, b) {
                    let d = dist(nodes[a], nodes[b]);
                    if best.is_none_or(|(bd, _, _)| d < bd) {
                        best = Some((d, a, b));
                    }
                }
            }
        }
        let Some((_, a, b)) = best else {
            break;
        };
        join(a, b, &mut links);
        let (ra, rb) = (find(&mut group, a), find(&mut group, b));
        group[ra] = rb;
    }
    links
}

#[cfg(test)]
#[path = "arcs_tests.rs"]
mod tests;
