//! Tesla arcs ("Tesla architecture"): lightning that jumps between the room's corners, the
//! ends of its ledges and lips, and the peaks of what stands off the wall, with every lamp as
//! a beacon the bolts reach for and, while the camera watches, the highest point of anyone
//! standing in the light (a raised hand).
//!
//! A strike is an event, not a flicker: the bolt swells in a tenth of a second, lights the
//! room's real edges near it, dies away over about half a second, and strikes once or twice
//! more, fainter, along the same path. However hard it is driven (intensity, sound, a held
//! trigger, a hammered *Big moment now*) the light goes up at most once every [`GAP`]
//! seconds, so the wall never flashes more than three times a second: more drive brings
//! brighter strikes and more of them, never faster ones. A source sped up brings its strikes
//! sooner too, and never closer together than that. A strike keeps the colour and the strength
//! it was struck with until the next one, so a slider or a message that jumps about cannot make
//! the light flicker either, and [`RoomArcs::render_when`] lets several of these on one wall
//! share one gap.
//!
//! Each bolt is a midpoint-displaced fractal five levels deep with a short fork, drawn
//! anti-aliased with a soft halo and a bloom, its core a tinted white that stops short of
//! full white.
//!
//! The places it jumps between are joined once per scan into one connected web (each joined
//! to its nearest neighbours, and the groups that leaves joined at their closest), so a bolt
//! only ever runs between two places that are next to each other. A room the scan named
//! nothing in falls back on points along its edges, and a room without edges on a ring.

use super::fx_kit::{light_edges_near, swell, Afterglow};
use super::light_kit::{fits, tinted, unit, Drive, Rng};
use super::nature::apply_clutter_mask;
use super::Lamps;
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
/// The points along a bolt's fork.
const FORK_POINTS: usize = (1 << 3) + 1;
/// How far the first midpoint may stray, as a share of the bolt's length; each level after
/// strays half as far as the one before.
pub const ROUGH: f32 = 0.18;
/// The longest a fork is, as a share of its bolt's length.
pub const FORK: f32 = 0.3;
/// The least time between two times the light goes up, in real seconds, whatever drives it: two
/// and a half a second at the very most, under the three a second that is safe to look at.
pub const GAP: f32 = 0.4;
/// How long a strike takes to swell, in seconds.
const RISE: f32 = 0.1;
/// How long a bolt takes to fall to a third of itself, in seconds.
const FALL: f32 = 0.2;
/// How long the room's edges a strike lit take to fall to a third, in seconds.
const EDGE_FALL: f32 = 0.3;
/// A bolt under this is gone.
const GONE: f32 = 1.0 / 255.0;
/// The bolts that may glow at once.
const BOLTS: usize = 4;
/// The bolts of a big moment, struck together as one flash.
const BURST: u8 = 3;
/// The most strikes a second, each with one fainter strike after it.
const MOST_A_SECOND: f32 = 1.25;
/// The most opaque a bolt's core is, and how far it is pushed toward white: together they
/// keep it a pale tint of the show's colour, never full white.
const CAP: f32 = 0.92;
const WHITE: f32 = 0.7;
/// How opaque the halo round the core is at its middle.
const HALO: f32 = 0.38;
/// How long a hand must be seen before a bolt goes to it, in seconds.
const HAND_SURE: f32 = 0.15;

/// One bolt: its path, and how bright it is now.
#[derive(Debug, Clone, Copy)]
struct Bolt {
    path: [[f32; 2]; POINTS],
    fork: [[f32; 2]; FORK_POINTS],
    forked: bool,
    /// How bright this strike gets, 0 to 1; 0 is no bolt.
    energy: f32,
    /// How bright the first strike got: the fork does not strike again.
    first: f32,
    /// What was left of the strike before when this one began.
    floor: f32,
    /// Seconds since this strike began, and since the first.
    since: f32,
    born: f32,
    /// How many more times it strikes along the same path.
    again: u8,
}

impl Bolt {
    const NONE: Self = Self {
        path: [[0.0; 2]; POINTS],
        fork: [[0.0; 2]; FORK_POINTS],
        forked: false,
        energy: 0.0,
        first: 0.0,
        floor: 0.0,
        since: 0.0,
        born: 0.0,
        again: 0,
    };

    /// How bright it is now, 0 to 1: up over [`RISE`], then dying away.
    fn level(&self) -> f32 {
        if self.energy <= 0.0 {
            return 0.0;
        }
        let left = self.floor * (-self.since / FALL).exp();
        left.max(self.energy * swell(self.since, RISE, FALL))
    }

    /// How bright its fork is now.
    fn fork_level(&self) -> f32 {
        if self.forked && self.energy > 0.0 {
            0.6 * self.first * swell(self.born, RISE, FALL)
        } else {
            0.0
        }
    }

    /// Whether it is still swelling: when the room's edges catch its light.
    fn rising(&self, dt: f32) -> bool {
        self.energy > 0.0 && self.since <= RISE + 0.5 * dt
    }
}

/// Lightning between a scan's anchors. Made once per scan; a frame allocates nothing.
#[derive(Debug, Clone)]
pub struct RoomArcs {
    width: u32,
    height: u32,
    nodes: Vec<[f32; 2]>,
    links: Vec<(usize, usize)>,
    bolts: [Bolt; BOLTS],
    /// The room's edges the strikes lit, cooling down.
    edges: Afterglow,
    bloom: Bloom,
    rng: Rng,
    /// Real seconds since the light last went up, and the effect's own since the last new
    /// bolt.
    since_rise: f32,
    since_strike: f32,
    /// The colour and the strength the light went up with last. The strength may fall once a
    /// strike has swelled, and never rises before the next.
    base: [f32; 3],
    strength: f32,
    /// How long the wait for the next bolt is, as a share of the mean wait.
    wait: f32,
    /// Bolts asked for this frame (a trigger, a big moment).
    asked: u8,
    /// The next strike is a full one: it was asked for while the gap had not passed.
    strong: bool,
    /// Last frame's trigger, and whether a beat was on.
    trigger: f32,
    on_beat: bool,
    /// The top of whoever stands in the light, smoothed, and for how long it has been seen.
    hand: Option<[f32; 2]>,
    hand_seen: f32,
    /// The lamps struck since they were last taken, a bit each.
    strikes: u32,
    /// Whose turn it is to be struck.
    turn: usize,
}

impl RoomArcs {
    /// The web of `fields`' anchors (see the module's notes), seeded with `seed`.
    #[must_use]
    pub fn new(fields: &RoomFields, seed: u32) -> Self {
        let (w, h) = (fields.width, fields.height);
        let nodes = places(fields);
        let links = web(&nodes);
        Self {
            width: w,
            height: h,
            nodes,
            links,
            bolts: [Bolt::NONE; BOLTS],
            edges: Afterglow::new(w, h),
            bloom: Bloom::default(),
            rng: Rng::new(seed),
            since_rise: f32::INFINITY,
            since_strike: f32::INFINITY,
            base: [0.0; 3],
            strength: 0.0,
            wait: 0.0,
            asked: 0,
            strong: false,
            trigger: 0.0,
            on_beat: false,
            hand: None,
            hand_seen: 0.0,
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

    /// The brightest any bolt is now, 0 to 1.
    #[must_use]
    pub fn glow(&self) -> f32 {
        self.bolts.iter().map(Bolt::level).fold(0.0, f32::max)
    }

    /// Which lamps bolts struck since this was last asked, cleared by asking: bit `n` is the
    /// lamp numbered `n`. What each lamp's rumble answers to.
    pub fn take_strikes(&mut self) -> u32 {
        std::mem::take(&mut self.strikes)
    }

    /// The raised hand a bolt may go to: the smoothed top of whoever stands in the light, once
    /// it has been there for [`HAND_SURE`] seconds.
    #[must_use]
    pub fn hand(&self) -> Option<[f32; 2]> {
        self.hand.filter(|_| self.hand_seen >= HAND_SURE)
    }

    /// Follows the top of the people's shadows: a new top far from the last starts over, a
    /// near one pulls the hand toward it, so camera noise neither makes a hand nor shakes one.
    fn watch(&mut self, drive: &Drive<'_>, dt: f32) {
        let seen = drive.people_at(self.width, self.height).and_then(top_of);
        let far = self.width.max(self.height) as f32 / 6.0;
        match (seen, self.hand) {
            (Some(p), Some(old)) if dist(p, old) <= far => {
                let k = 1.0 - (-dt / 0.12).exp();
                self.hand = Some([old[0] + (p[0] - old[0]) * k, old[1] + (p[1] - old[1]) * k]);
                self.hand_seen += dt;
            }
            (Some(p), _) => {
                self.hand = Some(p);
                self.hand_seen = 0.0;
            }
            (None, _) => {
                self.hand = None;
                self.hand_seen = 0.0;
            }
        }
    }

    /// The node nearest `p`.
    fn nearest(&self, p: [f32; 2]) -> Option<usize> {
        (0..self.nodes.len())
            .min_by(|a, b| dist(self.nodes[*a], p).total_cmp(&dist(self.nodes[*b], p)))
    }

    /// Strikes one new bolt at `energy`: along a link of the web, or from a lamp or a raised
    /// hand to the node nearest it. With any lamp in the picture, near half the bolts go to
    /// one: the lamps take turns, and one whose trigger was just pulled goes first
    /// ([`Lamps::whose_turn`]).
    fn strike(&mut self, lamps: &Lamps, hand: Option<[f32; 2]>, energy: f32, again: u8) {
        let pick = self.rng.unit();
        let lamp = lamps.whose_turn(self.turn).filter(|_| pick < 0.45);
        let (a, b, struck) = match (lamp, hand) {
            (Some(l), _) => match self.nearest(l.pos) {
                Some(n) => (l.pos, self.nodes[n], Some(l.number)),
                None => return,
            },
            (_, Some(p)) if pick > 0.6 => match self.nearest(p) {
                Some(n) => (p, self.nodes[n], None),
                None => return,
            },
            _ => {
                if self.links.is_empty() {
                    return;
                }
                let (i, j) = self.links[self.rng.below(self.links.len())];
                if self.rng.unit() < 0.5 {
                    (self.nodes[i], self.nodes[j], None)
                } else {
                    (self.nodes[j], self.nodes[i], None)
                }
            }
        };
        let mut bolt = Bolt {
            energy,
            first: energy,
            again,
            ..Bolt::NONE
        };
        displace(&mut self.rng, &mut bolt.path, a, b, ROUGH);
        let len = dist(a, b);
        if len > 12.0 && self.rng.unit() < 0.7 {
            // A fork: off a point of the middle half, to one side of the way the bolt runs.
            let from = bolt.path[POINTS / 4 + self.rng.below(POINTS / 2)];
            let turn = (0.4 + 0.5 * self.rng.unit()) * self.rng.signed().signum();
            let (sin, cos) = turn.sin_cos();
            let along = [(b[0] - a[0]) / len, (b[1] - a[1]) / len];
            let reach = len * FORK * (0.55 + 0.45 * self.rng.unit());
            let to = [
                from[0] + (along[0] * cos - along[1] * sin) * reach,
                from[1] + (along[0] * sin + along[1] * cos) * reach,
            ];
            displace(&mut self.rng, &mut bolt.fork, from, to, ROUGH);
            bolt.forked = true;
        }
        // In place of the faintest bolt there is, never of one struck this very frame.
        let worth = |b: &Bolt| match (b.energy > 0.0, b.since > 0.0) {
            (false, _) => -1.0,
            (true, false) => 2.0,
            (true, true) => b.level(),
        };
        let slot = (0..BOLTS)
            .min_by(|i, j| worth(&self.bolts[*i]).total_cmp(&worth(&self.bolts[*j])))
            .unwrap_or(0);
        self.bolts[slot] = bolt;
        if let Some(number) = struck {
            self.strikes |= 1u32.checked_shl(u32::from(number)).unwrap_or(0);
            self.turn = self.turn.wrapping_add(1);
        }
    }

    /// Decides whether the light goes up this frame: a new bolt (or the three of a big
    /// moment), or the bolts there are striking again. Never sooner than [`GAP`] after the
    /// last time, not at all at intensity 0 in a silent room with no trigger, and only when
    /// `may` says so, asked once and only when the light would go up. True when it does.
    fn strikes_due(&mut self, drive: &Drive<'_>, dt: f32, may: impl Fn() -> bool) -> bool {
        self.since_rise += dt;
        self.since_strike += drive.step();
        let audio = unit(drive.audio);
        let trigger = unit(drive.trigger);
        let pulled = trigger > self.trigger + 0.25;
        self.trigger = trigger;
        let hit = drive.hit();
        let called = hit > 1.0;
        let beat = !called && hit > 0.7 && !self.on_beat;
        if !called {
            self.on_beat = hit > 0.7;
        }
        if called {
            self.asked = BURST;
        } else if pulled {
            self.asked = self.asked.max(1);
        }
        let rate = (0.8 * unit(drive.intensity) * (1.0 + audio) + MOST_A_SECOND * trigger)
            .min(MOST_A_SECOND);
        if (rate <= 0.0 && self.asked == 0) || dt <= 0.0 {
            self.strong = false;
            return false;
        }
        // With music a bolt comes on the beat, once most of its wait is over.
        let waited = self.since_strike * rate;
        let due = self.asked > 0 || waited >= self.wait || (beat && waited >= 0.6);
        if self.since_rise < GAP {
            if std::mem::take(&mut self.asked) > 0 {
                // Asked for again so soon after the last: no bolt and no flash is added, the
                // one that is there gets brighter. While it still swells it swells to the
                // full; after that its next strike along the same path is a full one.
                self.strong = self.since_rise >= RISE;
                for bolt in self.bolts.iter_mut().filter(|b| b.energy > 0.0) {
                    if bolt.since < RISE {
                        bolt.energy = 1.0;
                        bolt.first = 1.0;
                    } else if bolt.since <= GAP {
                        bolt.again = bolt.again.max(1);
                    }
                }
            }
            return false;
        }
        if !due && !self.bolts.iter().any(|b| b.again > 0 && b.energy > 0.0) {
            self.strong = false;
            return false;
        }
        if !may() {
            // Not its turn: it asks again next frame.
            return false;
        }
        let strong = std::mem::take(&mut self.strong);
        if due {
            let lamps = drive.lamps.within(self.width, self.height);
            let hand = self.hand();
            let asked = std::mem::take(&mut self.asked);
            let energy = if asked > 0 || strong {
                1.0
            } else {
                (0.6 + 0.2 * self.rng.unit() + 0.4 * audio).min(1.0)
            };
            // The bolts before it are done striking: one path at a time strikes again.
            for bolt in &mut self.bolts {
                bolt.again = 0;
            }
            let again = 1 + u8::from(self.rng.unit() < 0.4);
            for _ in 0..asked.max(1) {
                self.strike(&lamps, hand, energy, again);
            }
            self.since_strike = 0.0;
            self.wait = 0.6 + 0.8 * self.rng.unit();
        } else {
            for bolt in self.bolts.iter_mut().filter(|b| b.again > 0) {
                bolt.floor = bolt.level();
                bolt.energy = if strong { 1.0 } else { bolt.energy * 0.6 };
                bolt.since = 0.0;
                bolt.again -= 1;
            }
        }
        self.since_rise = 0.0;
        true
    }

    /// Moves one frame on: what glows fades, the light goes up if it is time (more often and
    /// brighter the stronger the effect, the louder the room and the harder a trigger is
    /// pulled, never more than once in [`GAP`] seconds, and not at all at intensity 0 in a
    /// silent room), and the frame is drawn into `out`.
    pub fn render(&mut self, out: &mut Rgba, fields: &RoomFields, drive: &Drive<'_>) {
        self.render_when(out, fields, drive, || true);
    }

    /// [`RoomArcs::render`] for one of several on the same wall: the light goes up only when
    /// `may` says so. It is asked at most once a frame, and only when the light would go up, so
    /// a yes is a flash.
    pub fn render_when(
        &mut self,
        out: &mut Rgba,
        fields: &RoomFields,
        drive: &Drive<'_>,
        may: impl Fn() -> bool,
    ) {
        let (w, h) = (self.width, self.height);
        light::begin(out, w, h);
        if w == 0 || h == 0 {
            return;
        }
        // Real seconds: a source played fast must not flash faster than the eye can take.
        let dt = drive.real_step();
        self.edges.fade(dt, EDGE_FALL);
        self.watch(drive, dt);
        let strength = drive.strength();
        if self.strikes_due(drive, dt, may) {
            self.base = tinted([0.55, 0.72, 1.0], drive.rgb(), 0.6);
            self.strength = strength;
        } else if self.since_rise >= RISE {
            self.strength = self.strength.min(strength);
        }
        for bolt in &mut self.bolts {
            bolt.since += dt;
            bolt.born += dt;
            if bolt.since > RISE && bolt.level() < GONE {
                *bolt = Bolt::NONE;
            }
        }
        let (base, strength) = (self.base, self.strength);
        let scale = (h as f32 / 360.0).clamp(0.6, 3.0);
        if fits(fields, w, h) {
            for bolt in self.bolts.iter().filter(|b| b.rising(dt)) {
                let lit = [base[0], base[1], base[2], 0.85 * strength * bolt.level()];
                let ends = [bolt.path[0], bolt.path[POINTS - 1]];
                for p in ends {
                    light_edges_near(&mut self.edges, fields, p, lit, 46.0 * scale, 16.0 * scale);
                }
                let dim = [lit[0], lit[1], lit[2], 0.6 * lit[3]];
                for k in 1..4 {
                    let p = bolt.path[k * (POINTS - 1) / 4];
                    light_edges_near(&mut self.edges, fields, p, dim, 30.0 * scale, 10.0 * scale);
                }
            }
        }
        self.edges.draw(out);
        for bolt in &self.bolts {
            let level = bolt.level();
            if level < GONE {
                continue;
            }
            let look = Look {
                base,
                strength,
                scale: f64::from(scale),
            };
            look.line(out, &bolt.path, level, false);
            look.line(out, &bolt.fork, bolt.fork_level(), true);
            for p in [bolt.path[0], bolt.path[POINTS - 1]] {
                look.contact(out, p, level);
            }
        }
        self.bloom.finish(out, 1.0);
        apply_clutter_mask(out, fields, drive.respect_clutter);
    }
}

/// How a bolt is drawn this frame.
struct Look {
    base: [f32; 3],
    strength: f32,
    scale: f64,
}

impl Look {
    /// Draws the polyline `points` at `level`: an anti-aliased core that thins as it fades,
    /// in a tinted white under full white, with a soft halo round it. `taper` lets it die
    /// away toward its far end, as a fork does.
    fn line(&self, out: &mut Rgba, points: &[[f32; 2]], level: f32, taper: bool) {
        if level < GONE {
            return;
        }
        let radius = (0.7 + 0.6 * f64::from(level)) * self.scale.max(1.0);
        let soft = 2.2 * self.scale.max(0.8);
        let reach = radius + 0.5 + 2.0 * soft;
        let last = points.len() - 2;
        for (i, pair) in points.windows(2).enumerate() {
            let at = |p: [f32; 2]| Vec2::new(f64::from(p[0]), f64::from(p[1]));
            light::segment(out, at(pair[0]), at(pair[1]), reach, i == last, |d, u| {
                let along = if taper {
                    1.0 - (i as f32 + u as f32) / (last + 1) as f32
                } else {
                    1.0
                };
                let core = (radius - d + 0.5).clamp(0.0, 1.0) as f32;
                let cover = core.max(HALO * light::glow(d, soft));
                let alpha = self.strength * level * along * CAP * cover;
                light::tint(self.base, alpha, WHITE * core * level)
            });
        }
    }

    /// The glow where a bolt touches the room.
    fn contact(&self, out: &mut Rgba, p: [f32; 2], level: f32) {
        let sigma = (2.0 + 2.5 * f64::from(level)) * self.scale.max(0.8);
        let at = Vec2::new(f64::from(p[0]), f64::from(p[1]));
        light::radial(out, at, 2.2 * sigma, |d, _| {
            let alpha = 0.6 * self.strength * level * light::glow(d, sigma);
            light::tint(self.base, alpha, 0.3 * level)
        });
    }
}

/// The top of whoever stands in `people`: the highest place where the mask is solid, not its
/// first marked pixel, which camera noise can put anywhere. The mask is read in cells, a
/// cell counts when more than half of it is marked, and the top is the upper edge of the
/// first run of such cells from the top, at the middle of what is marked there.
fn top_of(people: &Gray) -> Option<[f32; 2]> {
    const MOST_COLS: usize = 128;
    let (w, h) = (people.width as usize, people.height as usize);
    let cell = (w / 80).max(6);
    let cols = (w / cell).min(MOST_COLS);
    let mut counts = [0usize; MOST_COLS];
    for cy in 0..h / cell {
        counts[..cols].fill(0);
        for y in cy * cell..(cy + 1) * cell {
            let row = &people.data[y * w..y * w + cols * cell];
            for (count, chunk) in counts.iter_mut().zip(row.chunks_exact(cell)) {
                *count += chunk.iter().filter(|v| **v > 0).count();
            }
        }
        let solid = |count: &usize| *count * 2 > cell * cell;
        let Some(first) = counts[..cols].iter().position(solid) else {
            continue;
        };
        let run = counts[first..cols].iter().take_while(|c| solid(c)).count();
        let (x0, x1) = (first * cell, (first + run) * cell);
        let marked = |y: usize| {
            let row = &people.data[y * w + x0..y * w + x1];
            row.iter().filter(|v| **v > 0).count()
        };
        // The edge itself is within a cell of here: up while the row above is marked, down
        // while this one is not.
        let mut y = cy * cell;
        let least = (cy * cell).saturating_sub(cell);
        while y > least && marked(y - 1) * 2 >= cell {
            y -= 1;
        }
        while y + 1 < (cy + 1) * cell && marked(y) * 2 < cell {
            y += 1;
        }
        let row = &people.data[y * w + x0..y * w + x1];
        let (sum, n) = row
            .iter()
            .enumerate()
            .filter(|(_, v)| **v > 0)
            .fold((0usize, 0usize), |(sum, n), (x, _)| (sum + x, n + 1));
        let x = if n > 0 {
            x0 as f32 + sum as f32 / n as f32
        } else {
            (x0 + x1) as f32 / 2.0 - 0.5
        };
        return Some([x + 0.5, y as f32 + 0.5]);
    }
    None
}

/// Lays a bolt from `a` to `b` into `points` (a power of two and one of them): midpoints
/// displaced across the line, the first by up to `rough` of its length, each level half as
/// far as the last.
fn displace(rng: &mut Rng, points: &mut [[f32; 2]], a: [f32; 2], b: [f32; 2], rough: f32) {
    let n = points.len();
    let len = dist(a, b);
    let across = if len > 1e-6 {
        [-(b[1] - a[1]) / len, (b[0] - a[0]) / len]
    } else {
        [0.0, 0.0]
    };
    points[0] = a;
    points[n - 1] = b;
    let mut step = n - 1;
    let mut reach = rough * len;
    while step > 1 {
        let half = step / 2;
        let mut i = half;
        while i < n {
            let (l, r) = (points[i - half], points[i + half]);
            let off = rng.signed() * reach;
            points[i] = [
                (l[0] + r[0]) * 0.5 + across[0] * off,
                (l[1] + r[1]) * 0.5 + across[1] * off,
            ];
            i += step;
        }
        step = half;
        reach *= 0.5;
    }
}

fn dist(a: [f32; 2], b: [f32; 2]) -> f32 {
    (a[0] - b[0]).hypot(a[1] - b[1])
}

/// The places a bolt may jump between: the scan's anchors in the frame, or points on its
/// edges, or a ring round the middle.
fn places(fields: &RoomFields) -> Vec<[f32; 2]> {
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
        let r = w.min(h) * 0.3;
        for k in 0..6 {
            let a = k as f32 * std::f32::consts::TAU / 6.0;
            add([w / 2.0 + r * a.cos(), h / 2.0 + r * a.sin()], &mut out);
        }
    }
    out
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
