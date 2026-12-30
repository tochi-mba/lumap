//! Perching fireflies: a swarm that flits about the room, settles on the tops of its real
//! ledges and lips and in its corners (the darker the wall, the more they like it), and
//! flashes: each firefly's flashing clock pulls toward its neighbours' (Kuramoto coupling), so
//! a swarm that starts flashing at random comes to flash together, tighter on the beat. A
//! located lamp is a lantern, and half of them circle the lanterns; a hand or a shadow among them
//! scatters them.
//!
//! The flash runs across the room rather than coming everywhere at once, each perched firefly
//! lights the ledge under it, and every fifteen to twenty-odd seconds (on the bar, with music)
//! a ring of light goes out from one place: every edge of the room it passes lights up and
//! cools down behind it, and every firefly on its way blazes.
//!
//! [`FLIES`] boids, their neighbours found through a spatial hash rebuilt every step with a
//! counting sort into fixed buffers: nothing is allocated once it runs.

use super::fx_kit::{
    light_edges_near, light_edges_passed, swell, Afterglow, BigMoments, Bloom, Canvas, RoomEdges,
};
use super::nature::{share, wrap_angle, Drive};
use super::Lamp;
use crate::image::Rgba;
use crate::paint::light;
use crate::physics::rng::Rng;
use crate::room_fields::RoomFields;
use lumap_core::geom::Vec2;
use std::f32::consts::TAU;

/// How many fireflies there are at most (at full intensity).
pub const FLIES: usize = 260;
/// The hash's cell, and how far a firefly sees its neighbours, in pixels.
const SEE: f32 = 24.0;
/// The most places to perch.
const SLOTS: usize = 512;
/// How far apart the perches on a rail are, in pixels.
const SLOT_GAP: f32 = 6.0;
/// The flashing rhythm, in turns a second, and how far one firefly's is off it at most.
const RHYTHM: f32 = 0.7;
const RHYTHM_SPREAD: f32 = 0.1;
/// How hard a firefly's clock pulls toward its neighbours', and toward the whole swarm's.
const K_NEAR: f32 = 1.0;
const K_SWARM: f32 = 1.5;
/// Flying speed, and the speed a scare throws them at, in pixels a second.
const FLY: f32 = 45.0;
const SCATTER: f32 = 80.0;
/// How long a scare lasts, in seconds.
const SCARED: f32 = 1.5;
/// How far the lantern's circle is from it, in pixels.
const ORBIT: f32 = 18.0;
/// How far a perch is off its place on the ledge at most, to either side and up, in pixels:
/// insects never sit in a row.
const PERCH_JITTER: f32 = 3.0;
/// How far behind the flash is on the far side of the room, in radians of the rhythm.
const SWEEP: f32 = 2.6;
/// How long the light on the ledges and behind a flying one lingers, in seconds.
const LINGER: f32 = 0.45;
/// The least and most seconds between two rings of light, and how fast one runs, in frame
/// heights a second.
const RING_EVERY: (f32, f32) = (15.0, 22.0);
const RING_SPEED: f32 = 1.3;
/// How fast they circle a lantern, in radians a second.
const ORBIT_PACE: f32 = 1.2;
/// How hard a firefly wanders: the push it gets in a frame at [`WANDER_RATE`] frames a
/// second is up to this, either way along each axis, in pixels a second squared.
const WANDER: f32 = 20.0;
const WANDER_RATE: f32 = 30.0;
/// How deep the ring's front is on the room's edges, in frame heights.
const RING_WIDTH: f32 = 0.12;
/// No perch.
const NONE: u32 = u32::MAX;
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

#[derive(Debug, Clone, Copy)]
struct Fly {
    p: [f32; 2],
    v: [f32; 2],
    phase: f32,
    omega: f32,
    /// The perch it is heading for or sitting on.
    slot: u32,
    perched: bool,
    /// How long it stays perched.
    rest: f32,
    scared: f32,
}

/// The Perching fireflies simulation.
#[derive(Debug, Clone)]
pub struct Fireflies {
    width: u32,
    height: u32,
    flies: Vec<Fly>,
    slots: Vec<[f32; 2]>,
    taken: Vec<bool>,
    cols: usize,
    rows: usize,
    /// Where each hash cell's flies start in `items` (one more than there are cells).
    starts: Vec<u32>,
    items: Vec<u16>,
    cell_of: Vec<u32>,
    turn: Vec<f32>,
    rng: Rng,
    /// How long the swarm has flown, in seconds: an f64, which still counts single frames
    /// after centuries (an f32 counts double from the sixth day and stops on the twelfth).
    time: f64,
    active: usize,
    work: usize,
    /// Where the flash and the ring of light start from.
    centre: [f32; 2],
    moments: BigMoments,
    edges: RoomEdges,
    glow: Afterglow,
    bloom: Bloom,
}

/// This frame's wandering push on one firefly, across and down. A random push in every
/// frame adds up like a random walk, so it is scaled by the square root of the frame rate:
/// what a second of it does to a firefly's speed is then the same at 30 frames a second
/// (where it is what it always was, across) and at 60 or 144.
fn wander(rng: &mut Rng, dt: f32) -> [f32; 2] {
    let k = 2.0 * WANDER / (WANDER_RATE * dt.max(1e-4)).sqrt();
    [(rng.unit() as f32 - 0.5) * k, (rng.unit() as f32 - 0.5) * k]
}

/// `v` at unit length, or zero.
fn unit(v: [f32; 2]) -> [f32; 2] {
    let len = v[0].hypot(v[1]);
    if len.is_finite() && len > 1e-6 {
        [v[0] / len, v[1] / len]
    } else {
        [0.0; 2]
    }
}

/// The perches in `fields`: along the top of every level rail and in every corner; failing
/// those along the room's edges; failing those a line across the lower wall. Those on a rail
/// sit a little unevenly.
fn perches(fields: &RoomFields, rng: &mut Rng) -> Vec<[f32; 2]> {
    let (w, h) = (fields.width, fields.height);
    let mut out = Vec::with_capacity(SLOTS);
    for rail in fields.anchors.rails().filter(|r| r.is_level()) {
        let n = (rail.length() / SLOT_GAP).floor() as usize;
        for k in 0..=n {
            if out.len() < SLOTS {
                let p = rail.at(k as f32 / n.max(1) as f32);
                let aside = PERCH_JITTER * (2.0 * rng.unit() as f32 - 1.0);
                let up = PERCH_JITTER * rng.unit() as f32;
                let x = (p[0] + aside).clamp(0.0, (w as f32 - 0.5).max(0.0));
                out.push([x, (p[1] - 1.5 - up).max(0.0)]);
            }
        }
    }
    for c in &fields.anchors.corners {
        if out.len() < SLOTS {
            out.push(c.at);
        }
    }
    for crease in &fields.anchors.creases {
        let len = (crease.b[0] - crease.a[0]).hypot(crease.b[1] - crease.a[1]);
        if (crease.b[0] - crease.a[0]).abs() >= (crease.b[1] - crease.a[1]).abs() && len > 1.0 {
            let n = (len / SLOT_GAP).floor() as usize;
            for k in 0..=n {
                if out.len() < SLOTS {
                    let t = k as f32 / n.max(1) as f32;
                    let x = crease.a[0] + (crease.b[0] - crease.a[0]) * t;
                    let y = crease.a[1] + (crease.b[1] - crease.a[1]) * t;
                    out.push([x.clamp(0.0, (w as f32 - 0.5).max(0.0)), (y - 1.5).max(0.0)]);
                }
            }
        }
    }
    for a in fields.occluder_anchors(SLOT_GAP.max(6.0), 32) {
        if out.len() < SLOTS {
            out.push([
                (a.at[0] + a.out[0] * 1.5).clamp(0.0, (w as f32 - 0.5).max(0.0)),
                (a.at[1] + a.out[1] * 1.5).clamp(0.0, (h as f32 - 0.5).max(0.0)),
            ]);
        }
    }
    if out.is_empty() {
        let step = (SLOT_GAP as u32).max(1);
        for y in (0..h).step_by(step as usize) {
            for x in (0..w).step_by(step as usize) {
                if out.len() < SLOTS / 4 && fields.edge_dt.get(x, y) < 1.5 {
                    out.push([x as f32 + 0.5, y as f32 + 0.5]);
                }
            }
        }
    }
    if out.is_empty() && w > 0 {
        let n = ((w as f32 / SLOT_GAP) as usize).clamp(1, SLOTS);
        out.extend((0..n).map(|k| [(k as f32 + 0.5) * SLOT_GAP, h as f32 * 0.75]));
    }
    out
}

impl Fireflies {
    /// A swarm scattered over `fields`' frame, each flashing at its own moment.
    #[must_use]
    pub fn new(fields: &RoomFields, seed: u64) -> Self {
        let (w, h) = (fields.width.max(1), fields.height.max(1));
        let mut rng = Rng::new(seed);
        let flies = (0..FLIES)
            .map(|_| Fly {
                p: [rng.unit() as f32 * w as f32, rng.unit() as f32 * h as f32],
                v: [0.0; 2],
                phase: rng.unit() as f32 * TAU,
                omega: TAU * RHYTHM * (1.0 + RHYTHM_SPREAD * (2.0 * rng.unit() as f32 - 1.0)),
                slot: NONE,
                perched: false,
                rest: 0.0,
                scared: 0.0,
            })
            .collect();
        let mut own = Rng::new(seed ^ 0x9e7c);
        let slots = perches(fields, &mut own);
        let centre = slots
            .get((own.next_u64() % slots.len().max(1) as u64) as usize)
            .copied()
            .unwrap_or_default();
        let (cols, rows) = (
            (w as f32 / SEE).ceil() as usize,
            (h as f32 / SEE).ceil() as usize,
        );
        Self {
            width: w,
            height: h,
            flies,
            taken: vec![false; slots.len()],
            slots,
            cols,
            rows,
            starts: vec![0; cols * rows + 1],
            items: vec![0; FLIES],
            cell_of: vec![0; FLIES],
            turn: vec![0.0; FLIES],
            rng,
            time: 0.0,
            active: FLIES,
            work: 0,
            centre,
            moments: BigMoments::new(seed, RING_EVERY.0, RING_EVERY.1),
            edges: RoomEdges::new(fields),
            glow: Afterglow::new(w, h),
            bloom: Bloom::default(),
        }
    }

    /// The hash cell `p` is in.
    fn cell(&self, p: [f32; 2]) -> (usize, usize) {
        (
            ((p[0] / SEE).max(0.0) as usize).min(self.cols - 1),
            ((p[1] / SEE).max(0.0) as usize).min(self.rows - 1),
        )
    }

    /// Sorts the active flies into the hash's cells.
    fn hash(&mut self) {
        self.starts.fill(0);
        for i in 0..self.active {
            let (cx, cy) = self.cell(self.flies[i].p);
            let c = cy * self.cols + cx;
            self.cell_of[i] = c as u32;
            self.starts[c + 1] += 1;
        }
        for c in 0..self.cols * self.rows {
            self.starts[c + 1] += self.starts[c];
        }
        // Fill each cell from its end, so `starts` is left pointing at each cell's start.
        for i in (0..self.active).rev() {
            let c = self.cell_of[i] as usize + 1;
            self.starts[c] -= 1;
            self.items[self.starts[c] as usize] = i as u16;
        }
        // `starts[c + 1]` now holds cell c's start; shift back so `starts[c]` does.
        for c in 0..self.cols * self.rows {
            self.starts[c] = self.starts[c + 1];
        }
        self.starts[self.cols * self.rows] = self.active as u32;
    }

    /// Calls `f(j)` for every active fly in the cells round `p` (itself included).
    fn near(&self, p: [f32; 2], mut f: impl FnMut(usize)) -> usize {
        let (cx, cy) = self.cell(p);
        let mut seen = 0;
        for y in cy.saturating_sub(1)..=(cy + 1).min(self.rows - 1) {
            for x in cx.saturating_sub(1)..=(cx + 1).min(self.cols - 1) {
                let c = y * self.cols + x;
                for k in self.starts[c]..self.starts[c + 1] {
                    f(self.items[k as usize] as usize);
                    seen += 1;
                }
            }
        }
        seen
    }

    /// Moves the swarm on by `dt` seconds.
    pub fn step(&mut self, drive: &Drive<'_>, dt: f32) {
        self.work = 0;
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        let dt = dt.min(0.1);
        self.time += f64::from(dt);
        self.glow.fade(dt, LINGER);
        if self.moments.step(dt, drive.hit()) {
            self.start_ring(drive);
        }
        let wanted = ((FLIES as f32 * (0.3 + 0.7 * drive.strength())).round() as usize).min(FLIES);
        for i in wanted..self.active {
            self.land_off(i);
        }
        self.active = wanted.max(1);
        self.hash();
        self.sync(drive, dt);
        for i in 0..self.active {
            self.fly(i, drive, dt);
        }
    }

    /// A ring of light is due: from the next lantern, or one of the perches.
    fn start_ring(&mut self, drive: &Drive<'_>) {
        let k = self.rng.next_u64() as usize;
        let lamp = drive.lamps.whose_turn(k % drive.lamps.len().max(1));
        if let Some(at) = lamp.map(|l| l.pos).or_else(|| {
            let n = self.slots.len().max(1);
            self.slots.get(k % n).copied()
        }) {
            self.centre = at;
        }
    }

    /// How bright firefly `f` is, 0 to 1: its own flash, later the farther it is from the
    /// centre, and the ring of light as it passes.
    fn flash(&self, f: &Fly) -> (f32, f32) {
        let tall = self.height as f32;
        let d = (f.p[0] - self.centre[0]).hypot(f.p[1] - self.centre[1]);
        let across = d / tall.max(self.width as f32);
        let own = (f.phase - SWEEP * across).cos().max(0.0).powi(6);
        let ring = swell(self.moments.since() - d / (tall * RING_SPEED), 0.06, 0.5);
        (own, ring)
    }

    /// Pulls every flashing clock toward its neighbours' and the swarm's (Kuramoto).
    fn sync(&mut self, drive: &Drive<'_>, dt: f32) {
        let n = self.active;
        let (mut c, mut s) = (0.0f32, 0.0f32);
        for f in &self.flies[..n] {
            c += f.phase.cos();
            s += f.phase.sin();
        }
        let (c, s) = (c / n as f32, s / n as f32);
        let urge = 1.0 + 2.0 * share(drive.beat);
        let mut work = 0;
        for i in 0..n {
            let me = self.flies[i];
            let (mut pull, mut count) = (0.0f32, 0u32);
            work += self.near(me.p, |j| {
                let o = &self.flies[j];
                if j != i && (o.p[0] - me.p[0]).hypot(o.p[1] - me.p[1]) < SEE {
                    pull += (o.phase - me.phase).sin();
                    count += 1;
                }
            });
            let near = if count > 0 {
                K_NEAR * pull / count as f32
            } else {
                0.0
            };
            let swarm = K_SWARM * (s * me.phase.cos() - c * me.phase.sin());
            let perched = if me.perched { 1.5 } else { 1.0 };
            self.turn[i] = me.omega + urge * perched * (near + swarm);
        }
        for i in 0..n {
            self.flies[i].phase = wrap_angle(self.flies[i].phase + self.turn[i] * dt);
        }
        self.work = work;
    }

    /// Lets fly `i` go of its perch.
    fn land_off(&mut self, i: usize) {
        let f = &mut self.flies[i];
        if f.slot != NONE {
            if let Some(t) = self.taken.get_mut(f.slot as usize) {
                *t = false;
            }
        }
        f.slot = NONE;
        f.perched = false;
    }

    /// A free perch out of the people's way, the darker the better of a few tried.
    fn pick(&mut self, drive: &Drive<'_>) -> u32 {
        let mut best = (NONE, f32::MIN);
        if self.slots.is_empty() {
            return NONE;
        }
        for _ in 0..8 {
            let k = (self.rng.next_u64() % self.slots.len() as u64) as usize;
            let at = self.slots[k];
            if self.taken[k] || drive.person_at(at) || !drive.open(at) {
                continue;
            }
            let dark = drive.fields.darkness_pref.sample(at[0], at[1]);
            if dark > best.1 {
                best = (k as u32, dark);
            }
        }
        if best.0 != NONE {
            self.taken[best.0 as usize] = true;
        }
        best.0
    }

    /// One firefly's flight: scattered by people, circling the lantern, sitting on its
    /// perch, or flocking toward it.
    fn fly(&mut self, i: usize, drive: &Drive<'_>, dt: f32) {
        let mut f = self.flies[i];
        f.scared = (f.scared - dt).max(0.0);
        if let Some(out) = drive.away_from_people(f.p, 4.0) {
            self.land_off(i);
            f.slot = NONE;
            f.perched = false;
            f.v = [out[0] * SCATTER, out[1] * SCATTER];
            f.scared = SCARED;
        } else if f.perched {
            f.rest -= dt;
            if f.rest <= 0.0 {
                self.land_off(i);
                f.slot = NONE;
                f.perched = false;
                f.v = [(self.rng.unit() as f32 - 0.5) * 20.0, -20.0];
            }
        } else {
            let acc = self.steer(i, &mut f, drive, dt);
            let top = if f.scared > 0.0 { SCATTER } else { FLY };
            f.v = [f.v[0] + acc[0] * dt, f.v[1] + acc[1] * dt];
            let speed = f.v[0].hypot(f.v[1]);
            if speed > top {
                f.v = [f.v[0] * top / speed, f.v[1] * top / speed];
            }
        }
        if !f.perched {
            f.p = [f.p[0] + f.v[0] * dt, f.p[1] + f.v[1] * dt];
            let (w, h) = (self.width as f32, self.height as f32);
            if f.p[0] < 0.0 || f.p[0] >= w {
                f.v[0] = -f.v[0];
                f.p[0] = f.p[0].clamp(0.0, w - 0.01);
            }
            if f.p[1] < 0.0 || f.p[1] >= h {
                f.v[1] = -f.v[1];
                f.p[1] = f.p[1].clamp(0.0, h - 0.01);
            }
        }
        self.flies[i] = f;
    }

    /// Where a flying firefly wants to go: its perch (or the lantern's circle), clear of its
    /// neighbours, along with them, toward darker wall and away from clutter.
    fn steer(&mut self, i: usize, f: &mut Fly, drive: &Drive<'_>, dt: f32) -> [f32; 2] {
        let mut acc = [0.0f32; 2];
        if let Some(Lamp { pos: c, .. }) = lantern_of(i, drive) {
            if f.slot != NONE {
                self.land_off(i);
                f.slot = NONE;
            }
            // The circle's angle, wrapped on its turn before it is cut to an f32.
            let round = (self.time * f64::from(ORBIT_PACE)).rem_euclid(std::f64::consts::TAU);
            let a = round as f32 + i as f32 * 2.399;
            let goal = [c[0] + ORBIT * a.cos(), c[1] + ORBIT * a.sin()];
            let to = [goal[0] - f.p[0], goal[1] - f.p[1]];
            acc = [to[0] * 4.0 - f.v[0] * 1.5, to[1] * 4.0 - f.v[1] * 1.5];
        } else if f.scared <= 0.0 {
            if f.slot == NONE {
                f.slot = self.pick(drive);
            }
            if let Some(&at) = self.slots.get(f.slot as usize) {
                let to = [at[0] - f.p[0], at[1] - f.p[1]];
                let dist = to[0].hypot(to[1]);
                if dist < 2.0 {
                    f.p = at;
                    f.v = [0.0; 2];
                    f.perched = true;
                    f.rest = 4.0 + 8.0 * self.rng.unit() as f32;
                    return [0.0; 2];
                }
                let want = unit(to);
                let speed = FLY.min(dist * 2.0);
                acc = [
                    (want[0] * speed - f.v[0]) * 2.0,
                    (want[1] * speed - f.v[1]) * 2.0,
                ];
            }
        }
        let (mut apart, mut along, mut n) = ([0.0f32; 2], [0.0f32; 2], 0.0f32);
        let me = f.p;
        self.near(me, |j| {
            let o = &self.flies[j];
            let d = [me[0] - o.p[0], me[1] - o.p[1]];
            let dist = d[0].hypot(d[1]);
            if j != i && dist < SEE && !o.perched {
                if dist < 6.0 && dist > 1e-3 {
                    apart = [apart[0] + d[0] / dist, apart[1] + d[1] / dist];
                }
                along = [along[0] + o.v[0], along[1] + o.v[1]];
                n += 1.0;
            }
        });
        acc = [acc[0] + apart[0] * 30.0, acc[1] + apart[1] * 30.0];
        if n > 0.0 {
            acc = [
                acc[0] + (along[0] / n - f.v[0]) * 0.3,
                acc[1] + (along[1] / n - f.v[1]) * 0.3,
            ];
        }
        let dark = &drive.fields.darkness_pref;
        let g = [
            dark.sample(me[0] + 4.0, me[1]) - dark.sample(me[0] - 4.0, me[1]),
            dark.sample(me[0], me[1] + 4.0) - dark.sample(me[0], me[1] - 4.0),
        ];
        let wander = wander(&mut self.rng, dt);
        acc = [
            acc[0] + g[0] * 30.0 + wander[0],
            acc[1] + g[1] * 30.0 + wander[1],
        ];
        let ahead = [me[0] + f.v[0] * 0.2, me[1] + f.v[1] * 0.2];
        if !drive.open(ahead) {
            let k = &drive.fields.clutter_keep;
            let up = unit([
                k.sample(ahead[0] + 2.0, ahead[1]) - k.sample(ahead[0] - 2.0, ahead[1]),
                k.sample(ahead[0], ahead[1] + 2.0) - k.sample(ahead[0], ahead[1] - 2.0),
            ]);
            acc = [acc[0] + up[0] * 120.0, acc[1] + up[1] * 120.0];
        }
        acc
    }

    /// Draws the swarm in `color` onto true black: each firefly a warm body that flares as
    /// its clock comes round, with the ledge under it lit, the lantern's circle in the light
    /// bar's colour.
    pub fn render(&mut self, out: &mut Rgba, color: [f32; 4], drive: &Drive<'_>) {
        light::begin(out, self.width, self.height);
        let (rgb, alpha) = light::split(color);
        let alpha = alpha * (0.5 + 0.5 * drive.strength());
        let beat = share(drive.beat);
        for i in 0..self.active {
            let f = self.flies[i];
            let (own, ring) = self.flash(&f);
            let flash = own.max(ring);
            let tone = lantern_of(i, drive).map_or(rgb, |l| l.rgb.map(|c| c.max(0.2)));
            if f.perched && flash > 0.1 {
                // The ledge under it; a ring's blaze reaches farther.
                let [r, g, b] = tone;
                let lit = [r, g, b, alpha * (0.45 * own).max(0.9 * ring)];
                let (radius, decay) = (14.0 + 20.0 * ring, 6.0 + 8.0 * ring);
                light_edges_near(&mut self.glow, &self.edges, f.p, lit, radius, decay);
            } else if !f.perched {
                // A thread of light behind it as it flies.
                let trail = light::tint(tone, alpha * (0.22 + 0.4 * flash), 0.0);
                self.glow.shine(f.p[0] as i64, f.p[1] as i64, trail);
            }
        }
        // The big ring lights the room itself as it runs, not only the fireflies.
        let tall = self.height as f32;
        let reach = self.moments.since() * tall * RING_SPEED;
        if reach < 2.0 * tall.max(self.width as f32) {
            let [r, g, b] = rgb;
            let front = [r, g, b, alpha];
            let width = tall * RING_WIDTH;
            light_edges_passed(
                &mut self.glow,
                &self.edges,
                self.centre,
                front,
                reach,
                width,
            );
        }
        self.glow.draw(out);
        for i in 0..self.active {
            let f = self.flies[i];
            let (own, ring) = self.flash(&f);
            let flash = own.max(ring);
            let glow = alpha * (0.2 + 0.15 * beat + 0.8 * flash).min(1.0);
            let tone = lantern_of(i, drive).map_or(rgb, |l| l.rgb.map(|c| c.max(0.2)));
            let r = 1.2 + 1.3 * f64::from(own) + 2.2 * f64::from(ring);
            let at = Vec2::new(f64::from(f.p[0]), f64::from(f.p[1]));
            light::radial_add(out, at, r + 2.0, |d, _| {
                light::tint(tone, glow * light::glow(d, r), 0.45 * flash)
            });
        }
        self.bloom.finish(out, 1.0);
        cap_out_rgb(out);
        super::fx_kit::clip_unreached(out, drive.fields, drive.respect_clutter);
    }

    /// How together the swarm flashes: the Kuramoto order parameter, 0 (at random) to 1 (as
    /// one).
    #[must_use]
    pub fn order(&self) -> f32 {
        let n = self.active.max(1) as f32;
        let (c, s) = self.flies[..self.active]
            .iter()
            .fold((0.0f32, 0.0f32), |(c, s), f| {
                (c + f.phase.cos(), s + f.phase.sin())
            });
        (c / n).hypot(s / n)
    }

    /// How many fireflies are flying about.
    #[must_use]
    pub fn active(&self) -> usize {
        self.active
    }

    /// How many are sitting on a perch.
    #[must_use]
    pub fn perched(&self) -> usize {
        self.flies[..self.active]
            .iter()
            .filter(|f| f.perched)
            .count()
    }

    /// Where every active firefly is, and whether it is perched.
    pub fn positions(&self) -> impl Iterator<Item = ([f32; 2], bool)> + '_ {
        self.flies[..self.active].iter().map(|f| (f.p, f.perched))
    }

    /// The perches.
    #[must_use]
    pub fn perches(&self) -> &[[f32; 2]] {
        &self.slots
    }

    /// Sets how long the swarm has flown, for a test of a room left running for weeks.
    #[cfg(test)]
    pub(crate) fn set_clock(&mut self, seconds: f64) {
        self.time = seconds;
    }

    /// How many neighbour pairs the last step looked at.
    #[must_use]
    pub fn work(&self) -> usize {
        self.work
    }

    /// The capacities of every buffer: unchanged from one frame to the next once running.
    #[must_use]
    pub fn capacities(&self) -> [usize; 9] {
        [
            self.flies.capacity(),
            self.slots.capacity(),
            self.taken.capacity(),
            self.starts.capacity(),
            self.items.capacity(),
            self.cell_of.capacity(),
            self.turn.capacity(),
            self.glow.capacity(),
            self.bloom.capacity(),
        ]
    }
}

/// The lantern firefly `i` circles: every second one has one, and they share the lamps out.
fn lantern_of<'a>(i: usize, drive: &'a Drive<'_>) -> Option<&'a Lamp> {
    if !i.is_multiple_of(2) || drive.lamps.is_empty() {
        return None;
    }
    drive.lamps.get((i / 2) % drive.lamps.len())
}

#[cfg(test)]
#[path = "fireflies_tests.rs"]
mod tests;
