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

#![allow(clippy::float_cmp)]
use super::fx_kit::{ease_out, light_edges_near, swell, Afterglow, BigMoments, Canvas, SteadyMask};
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
/// Smooth rise time after the leader connects, in seconds.
const STRIKE_RISE: f32 = 0.055;
/// Decay time constant for the main bolt body, in seconds.
const BOLT_TAU: f32 = 0.24;
/// Minimum seconds between two strike events (<= 2.22 events/s, safely under D7 3 Hz limit).
const MIN_STRIKE_GAP: f32 = 0.45;
/// Maximum colour channel brightness (0..=1) so no pixel blows out to pure white.
const MAX_CHANNEL: f32 = 0.88;
/// Maximum white mix pushed into a bolt core so cores remain softly tinted.
const CORE_WHITE: f32 = 0.38;
/// Hard ceiling on output RGB channel (0..=255) so additive crossings never hit pure white.
const MAX_OUT: u8 = 236;
/// How long the afterglow takes to fall to a third of itself, in seconds.
const TAU: f32 = 0.34;
/// The most bolts at once.
const MOST_BOLTS: usize = 64;
/// The least and most seconds between two chains of lightning, and the time from one of its
/// bolts to the next.
const CHAIN_EVERY: (f32, f32) = (11.0, 18.0);
const CHAIN_STEP: f32 = 0.085;
/// How long the web of a chain stays up once it is whole, in seconds.
const CHAIN_HOLDS: f32 = 0.55;
/// How far a bolt's light reaches round it, in pixels.
const HALO: f64 = 9.0;
/// Room round the middle of a globe, as a share of the frame's shorter side.
const GLOBE: f32 = 0.38;

/// Caps a colour so no channel hits pure white; neutral white tints shift softly to cool
/// electric blue-violet.
#[inline]
fn capped_tint(rgb: [f32; 3]) -> [f32; 3] {
    let spread = rgb[0].max(rgb[1]).max(rgb[2]) - rgb[0].min(rgb[1]).min(rgb[2]);
    let base = if spread < 0.08 && rgb[0].max(rgb[1]).max(rgb[2]) > 0.7 {
        [0.74 * rgb[0], 0.80 * rgb[1], 0.88 * rgb[2]]
    } else {
        rgb
    };
    let peak = base[0].max(base[1]).max(base[2]);
    let scale = if peak > MAX_CHANNEL {
        MAX_CHANNEL / peak
    } else {
        1.0
    };
    base.map(|c| (c * scale).clamp(0.0, MAX_CHANNEL))
}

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
    /// How bright it is now, 0 to ~0.82: an eased rise, soft re-strike echoes that never
    /// snap above the photosensitivity flash threshold, and a smooth decay over ~0.6 s.
    fn bright(&self) -> f32 {
        if self.age < 0.0 {
            return 0.0;
        }
        if self.age < LEADER {
            return 0.22 * ease_out(self.age / LEADER);
        }
        let since = self.age - LEADER;
        let main = if since < STRIKE_RISE {
            0.22 + 0.58 * ease_out(since / STRIKE_RISE)
        } else {
            0.80 * (-(since - STRIKE_RISE) / BOLT_TAU).exp()
        };
        // Soft eased re-strike shoulder along the same ionised path (no sharp jump).
        let mut out = main;
        for &at in &self.again {
            let s = self.age - at;
            if s > 0.0 {
                let echo = 0.30 * (-since / 0.28).exp() * swell(s, 0.045, 0.14);
                out = out.max(echo);
            }
        }
        if self.hold > 0.0 {
            if since < self.hold {
                // Slow, calm plasma drift during chain holds (never raw per-frame flicker).
                let drift = 0.03 * (self.age * 4.5 + self.energy * 6.0).sin();
                out = out.max(0.46 + drift);
            } else {
                let tail = since - self.hold;
                out = out.max(0.46 * (-tail / 0.26).exp());
            }
        }
        out.min(0.82)
    }

    /// Whether nothing of it is left to see.
    fn over(&self) -> bool {
        self.age > LEADER + self.hold.max(self.again[1]) + 0.65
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
    steady_mask: SteadyMask,
    rng: Rng,
    /// Seconds until the next bolt of the room's own, and of each lamp's.
    wait: f32,
    /// Seconds since the last strike event started (enforces <= 3 Hz flash limit).
    since_strike: f32,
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
            steady_mask: SteadyMask::new(w, h),
            rng: Rng::new(seed),
            wait: 0.0,
            since_strike: MIN_STRIKE_GAP,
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

    /// The highest point of a smoothed mask that has local support (at least 3 marked pixels
    /// in its 3x3 neighbourhood), so isolated camera noise never draws a bolt.
    fn top_of_smoothed(people: &Gray, w: u32, h: u32) -> Option<[f32; 2]> {
        if people.width != w || people.height != h || !people.is_consistent() {
            return None;
        }
        let wu = w as usize;
        let hu = h as usize;
        for y in 0..hu {
            let y0 = y.saturating_sub(1);
            let y1 = (y + 1).min(hu - 1);
            for x in 0..wu {
                if people.data[y * wu + x] == 0 {
                    continue;
                }
                let x0 = x.saturating_sub(1);
                let x1 = (x + 1).min(wu - 1);
                let mut support = 0u8;
                for ny in y0..=y1 {
                    for nx in x0..=x1 {
                        if people.data[ny * wu + nx] > 0 {
                            support += 1;
                        }
                    }
                }
                if support >= 3 {
                    return Some([x as f32 + 0.5, y as f32 + 0.5]);
                }
            }
        }
        None
    }

    /// The highest point of anyone standing in the light: top of the smoothed mask with local
    /// support so isolated noise specks never attract bolts.
    #[cfg(test)]
    fn hand(drive: &Drive<'_>, w: u32, h: u32) -> Option<[f32; 2]> {
        let people = drive.people_at(w, h)?;
        Self::top_of_smoothed(people, w, h)
    }

    /// Gently brightens any running bolts instead of adding a new flash within the 3 Hz guard.
    fn brighten_running(&mut self, boost: f32) {
        for bolt in &mut self.bolts {
            if bolt.age >= 0.0 && !bolt.over() {
                bolt.energy = (bolt.energy + boost).min(1.0);
            }
        }
    }

    /// The node `rank` places from the nearest to `p`.
    fn near(&self, p: [f32; 2], rank: usize) -> Option<[f32; 2]> {
        let mut last = (-1.0f32, usize::MAX);
        for _ in 0..=rank.min(self.nodes.len().saturating_sub(1)) {
            let mut best: Option<(f32, usize)> = None;
            for (i, n) in self.nodes.iter().enumerate() {
                let d = dist(*n, p);
                let after = d > last.0 || (d == last.0 && i > last.1);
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
        if let Some(p) = hand.filter(|_| self.rng.unit() < 0.65) {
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
    /// them when its trigger is pulled. Returns `true` when at least one new strike event began.
    fn lamp_strikes(
        &mut self,
        lamps: &Lamps,
        pulled: u32,
        rate: f32,
        spare: [f32; 3],
        dt: f32,
        can_strike: bool,
    ) -> bool {
        let mut fired = false;
        let start = self.turn % lamps.len().max(1);
        for (i, lamp) in lamps.iter().enumerate() {
            let own = bit(lamp.number);
            if pulled & own == 0 {
                self.lamp_waits[i] -= dt * rate.max(0.2);
            }
        }
        for step in 0..lamps.len() {
            let i = (start + step) % lamps.len();
            let lamp = &lamps[i];
            let rgb = lamp_tone(lamp.rgb, spare);
            let others = lamps.iter().filter(|o| o.number != lamp.number);
            let own = bit(lamp.number);
            if pulled & own != 0 {
                if !can_strike || fired {
                    self.brighten_running(0.05);
                    continue;
                }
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
                            delay: 0.0,
                            lamps: own,
                            ..Plan::of([rgb, mixed(rgb, spare, 0.4)])
                        };
                        self.strike(lamp.pos, n, plan);
                    }
                }
                fired = true;
                continue;
            }
            if self.lamp_waits[i] > 0.0 || rate <= 0.0 || !can_strike || fired {
                continue;
            }
            self.lamp_waits[i] = 0.85 + 0.9 * self.rng.unit();
            self.turn = self.turn.wrapping_add(1);
            let count = lamps.len() - 1;
            let at_lamp = count > 0 && self.rng.unit() < 0.55;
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
                fired = true;
            } else if let Some(n) = self.near(lamp.pos, rank) {
                let plan = Plan {
                    lamps: own,
                    ..Plan::of([rgb, mixed(rgb, spare, 0.4)])
                };
                self.strike(lamp.pos, n, plan);
                fired = true;
            }
        }
        fired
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
                let c = capped_tint([r, g, b]);
                let lit = [c[0], c[1], c[2], 0.72 * strength * bolt.energy];
                light_edges_near(&mut self.glow, &self.lines, end, lit, reach, fall);
            }
            // The channel goes on glowing, a shade deeper.
            for (seg, pair) in bolt.path.windows(2).enumerate() {
                let along = seg as f32 / (POINTS - 1) as f32;
                let deep = capped_tint(turned(mixed(bolt.rgb[0], bolt.rgb[1], along), 0.06));
                let lit = light::tint(deep, 0.42 * strength * bolt.energy, 0.0);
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

    /// Draws one bolt: a soft, bloomed, capped-and-tinted core in a halo of its colour, with
    /// anti-aliased thinner forks. Never outputs pure white.
    fn draw(out: &mut Rgba, bolt: &Bolt, strength: f32) {
        let bright = (bolt.bright() * bolt.energy * strength).min(0.84);
        if bolt.age < 0.0 || bright < 0.015 {
            return;
        }
        let shown = if bolt.age < LEADER {
            ((bolt.age / LEADER) * (POINTS - 1) as f32) as usize
        } else {
            POINTS - 1
        };
        let point = |p: [f32; 2]| Vec2::new(f64::from(p[0]), f64::from(p[1]));
        // A chain fills the frame: its bolts keep their light closer.
        let halo = if bolt.hold > 0.3 { HALO * 0.75 } else { HALO };
        for seg in 0..shown {
            let along = seg as f32 / (POINTS - 1) as f32;
            let rgb = capped_tint(mixed(bolt.rgb[0], bolt.rgb[1], along));
            let (a, b) = (point(bolt.path[seg]), point(bolt.path[seg + 1]));
            light::segment(out, a, b, halo, seg + 1 == shown, |d, _| {
                let core = light::disc(d, 1.35);
                let near = 0.42 * light::glow(d, halo * 0.45) * (1.0 - (d / halo) as f32);
                light::tint(rgb, bright * core.max(near), CORE_WHITE * core * bright)
            });
        }
        for fork in bolt.forks.iter().take(bolt.branches) {
            if fork.from >= shown {
                continue;
            }
            let rgb = capped_tint(mixed(
                bolt.rgb[0],
                bolt.rgb[1],
                fork.from as f32 / POINTS as f32,
            ));
            for (k, pair) in fork.path.windows(2).enumerate() {
                let thin = 1.0 - k as f32 / FORK_POINTS as f32;
                let a = 0.68 * bright * thin;
                light::segment(out, point(pair[0]), point(pair[1]), 4.0, true, |d, _| {
                    let core = light::disc(d, 0.5 + 0.45 * f64::from(thin));
                    let near = 0.3 * light::glow(d, 1.9) * (1.0 - (d / 4.0) as f32);
                    light::tint(rgb, a * core.max(near), 0.28 * core * bright)
                });
            }
        }
    }

    /// Between bolts the web is never quite dark: a soft thread of plasma drifts along each
    /// link, coming and going gently in its own time.
    fn threads(&self, out: &mut Rgba, rgb: [f32; 3], clock: f64, strength: f32) {
        const LEGS: usize = 14;
        let t = (clock % 3600.0) as f32;
        for (k, &(i, j)) in self.links.iter().enumerate() {
            let own = k as f32 * 2.399;
            let there = (t * (0.65 + 0.08 * (k % 7) as f32) + own).sin();
            let a = (strength * (0.16 + 0.28 * there.max(0.0) * there.max(0.0))).min(0.44);
            let tone = capped_tint(turned(rgb, 0.05 * (own + t * 0.35).sin()));
            let (from, to) = (self.nodes[i], self.nodes[j]);
            let len = dist(from, to).max(1.0);
            let across = [-(to[1] - from[1]) / len, (to[0] - from[0]) / len];
            let at = |leg: usize| {
                let u = leg as f32 / LEGS as f32;
                let bow = (u * std::f32::consts::PI).sin();
                let wave = 0.55 * (u * 7.0 + t * 1.4 + own).sin()
                    + 0.3 * (u * 13.0 - t * 2.0 + own * 1.7).sin()
                    + 0.15 * (u * 21.0 + t * 2.6).sin();
                let off = bow * wave * len.min(160.0) * 0.09;
                let x = from[0] + (to[0] - from[0]) * u + across[0] * off;
                let y = from[1] + (to[1] - from[1]) * u + across[1] * off;
                Vec2::new(f64::from(x), f64::from(y))
            };
            for leg in 0..LEGS {
                light::segment(out, at(leg), at(leg + 1), 4.2, leg + 1 == LEGS, |d, _| {
                    let core = light::disc(d, 0.65);
                    let near = 0.36 * light::glow(d, 1.9) * (1.0 - (d / 4.2) as f32);
                    light::tint(tone, a * core.max(near), 0.15 * core)
                });
            }
        }
    }

    /// Calm breathing glow at every node between bolts (no per-frame random strobe).
    fn crackle(&self, out: &mut Rgba, rgb: [f32; 3], clock: f64, strength: f32) {
        let t = (clock % 3600.0) as f32;
        let tone = capped_tint(rgb);
        for (i, &at) in self.nodes.iter().enumerate() {
            let phase = i as f32 * 1.91;
            let k = 0.32 + 0.18 * (t * 2.2 + phase).sin();
            let p = Vec2::new(f64::from(at[0]), f64::from(at[1]));
            light::radial_add(out, p, 6.5, |d, _| {
                light::tint(
                    tone,
                    (strength * k * light::glow(d, 2.4)).min(0.55),
                    0.18 * k,
                )
            });
            let mut a = p;
            let mut way = phase + 0.7 * (t * 1.2 + phase).sin();
            let reach = 0.45 + 0.55 * (0.5 + 0.5 * (t * 1.7 + phase * 1.3).sin());
            for leg in 0..3 {
                way += 0.45 * (t * 1.9 + phase + leg as f32).sin();
                let long = (2.2 + 2.2 * reach) * (1.0 - 0.15 * leg as f32);
                let b = a + Vec2::new(f64::from(long * way.cos()), f64::from(long * way.sin()));
                let lit = (strength * 0.32 * reach * (1.0 - 0.25 * leg as f32)).min(0.42);
                light::segment(out, a, b, 1.8, true, |d, _| {
                    light::tint(tone, lit * light::disc(d, 0.6), 0.14)
                });
                a = b;
            }
        }
    }

    /// Moves one frame on: eased strike events never exceed three flashes a second whatever
    /// the intensity, audio or trigger drive. Pressing a trigger or big moment within a third
    /// of a second brightens the running strike instead of adding another flash.
    pub fn render(&mut self, out: &mut Rgba, fields: &RoomFields, drive: &Drive<'_>) {
        let (w, h) = (self.width, self.height);
        light::begin(out, w, h);
        if w == 0 || h == 0 {
            return;
        }
        let dt = drive.step();
        let (audio, power) = (unit(drive.audio), unit(drive.intensity));
        let rgb = capped_tint(drive.rgb());
        let strength = drive.strength();
        let heard = self.ears.step(drive, dt);
        let lamps = drive.lamps.within(w, h);
        let hand = if let Some(people) = drive.people_at(w, h) {
            let settled = self.steady_mask.settle(people, drive.people_step());
            Self::top_of_smoothed(settled, w, h)
        } else {
            self.steady_mask.clear();
            None
        };
        self.since_strike += dt;
        let chain_active = self
            .bolts
            .iter()
            .any(|b| b.hold > 0.3 && b.age >= 0.0 && !b.over());
        let mut can_strike = self.since_strike >= MIN_STRIKE_GAP && !chain_active;
        if power > 0.0 {
            let moment_due = self.moments.step(dt, drive.hit());
            self.wait -= dt;
            if moment_due && can_strike {
                self.chain(&lamps, rgb);
                self.since_strike = 0.0;
                can_strike = false;
            } else if heard.beat {
                if can_strike {
                    // One simultaneous beat strike event across the web.
                    let count = 5 + usize::from(audio > 0.7);
                    for _ in 0..count {
                        self.own_strike(hand, rgb);
                    }
                    self.since_strike = 0.0;
                    can_strike = false;
                } else {
                    self.brighten_running(0.05);
                }
            } else if self.wait <= 0.0 && dt > 0.0 {
                if can_strike {
                    self.own_strike(hand, rgb);
                    self.since_strike = 0.0;
                    can_strike = false;
                    let base = 0.65 + 0.9 * (1.0 - power) + 0.45 * (1.0 - audio);
                    let wait = base + 0.45 * self.rng.unit();
                    self.wait = if lamps.is_empty() { wait } else { wait * 1.4 };
                } else {
                    self.wait = (MIN_STRIKE_GAP - self.since_strike).max(0.05);
                }
            }
        }
        if heard.any && heard.pulled == 0 {
            if can_strike {
                // Pulled on a controller nobody has located: one strike event answers for it.
                for _ in 0..3 {
                    self.own_strike(hand, rgb);
                }
                self.since_strike = 0.0;
                can_strike = false;
            } else {
                self.brighten_running(0.05);
            }
        }
        if self.lamp_strikes(&lamps, heard.pulled, 1.0 * power, rgb, dt, can_strike) {
            self.since_strike = 0.0;
        }
        self.step(strength, dt);
        if power > 0.0 {
            self.threads(out, rgb, drive.clock(), strength * (0.35 + 0.45 * power));
        }
        self.glow.draw(out);
        for bolt in &self.bolts {
            Self::draw(out, bolt, strength);
        }
        if power > 0.0 {
            self.crackle(out, rgb, drive.clock(), strength * (0.4 + 0.35 * audio));
        }
        self.bloom.finish(out, 1.25);
        // Hard hue-preserving cap so additive spark/bolt crossings never hit pure white.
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
        apply_clutter_mask(out, fields, drive.respect_clutter);
        super::fx_kit::clip_unreached(out, fields, drive.respect_clutter);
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
    if out.len() < MOST_NODES {
        for a in fields.occluder_anchors(w.min(h) * 0.05, MOST_NODES) {
            add(a.at, &mut out);
        }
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
#[path = "arcs_safety_tests.rs"]
mod safety_tests;
#[cfg(test)]
#[path = "arcs_tests.rs"]
mod tests;
