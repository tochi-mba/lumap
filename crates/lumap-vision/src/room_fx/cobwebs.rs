//! Corner cobwebs: spiders have been busy in the room's real corners. In each corner the scan
//! found (and at the ends of its shelves) a web is spun: its threads run out from a hub to
//! wherever the real edges round it are (each one feels its way out until it meets one), and
//! its spiral is laid across them a ring at a time. Dew glints along the threads as a slow
//! light goes round, a beat makes every web tremble, and now and then the spider
//! drops from its hub on a thread, down to the shelf below if there is one, and climbs back.
//!
//! Every located controller is a light behind the webs: the silk near it lights up in its
//! light bar's colour. A trigger drops the spider from the web nearest its controller.
//!
//! The webs are spun once per scan; every few minutes one is taken down and spun again.

use super::light_kit::{fits, tinted, unit, Drive};
use super::wonder_kit::{bar_colour, ease, finish, Moments, Pulls, Wonder};
use super::Lamps;
use crate::image::Rgba;
use crate::paint::light;
use crate::room_fields::RoomFields;
use lumap_core::geom::Vec2;
use std::f32::consts::{PI, TAU};

/// The most webs spun.
pub const MOST: usize = 4;
/// How many threads a hub feels out with.
const FEELERS: usize = 16;
/// How many rings of spiral a web has.
const RINGS: usize = 6;
/// Seconds a web takes to spin: its threads, then each ring.
const SPIN_THREADS: f32 = 4.0;
const SPIN_RING: f32 = 1.2;
/// Seconds before a web is taken down and spun again.
const RESPIN: f32 = 300.0;
/// Seconds between the spider's drops, its drop, its hang and its climb.
const DROP_EVERY: f32 = 45.0;
const DROP: f32 = 2.0;
const HANG: f32 = 4.0;
const CLIMB: f32 = 3.0;
/// The colour of silk.
const SILK: [f32; 3] = [0.85, 0.9, 1.0];

/// One web: its hub, and where each of its threads meets a real edge.
#[derive(Debug, Clone)]
pub struct Web {
    /// The hub, in pixels.
    pub hub: [f32; 2],
    /// Where each thread meets an edge, round the hub in order.
    pub anchors: Vec<[f32; 2]>,
    /// How far the spider can drop from the hub before it lands on something, in pixels.
    pub drop: f32,
}

/// The webs in a room's corners. Made once per scan; a frame allocates nothing.
#[derive(Debug, Clone)]
pub struct Cobwebs {
    width: u32,
    height: u32,
    webs: Vec<Web>,
    /// The webs' own clock, in seconds.
    clock: f32,
    /// Seconds into the spider's drop, when it is dropping.
    spider: Option<f32>,
    /// The web the spider is on.
    on: usize,
    /// Seconds since the spider last climbed back.
    since_drop: f32,
    /// How hard the webs tremble, in pixels, dying away.
    tremble: f32,
    moments: Moments,
    pulls: Pulls,
}

/// Feels out from `hub` toward `dir` until it meets a real edge, at most `most` pixels; where.
fn feel(fields: &RoomFields, hub: [f32; 2], dir: [f32; 2], most: f32) -> Option<[f32; 2]> {
    let mut gone = 0.0;
    while gone < most {
        let p = [hub[0] + dir[0] * gone, hub[1] + dir[1] * gone];
        let d = fields.edge_dt.sample(p[0], p[1]);
        if d < 1.0 {
            return Some(p);
        }
        gone += d.max(1.0);
    }
    None
}

/// The web spun at `corner` with its way out `out`, if the edges round it hold one up: at
/// least three threads that meet an edge, spread over more than a third of a turn.
fn spin(fields: &RoomFields, corner: [f32; 2], out: [f32; 2]) -> Option<Web> {
    let short = fields.width.min(fields.height) as f32;
    // The hub hangs out of the corner, turned toward the open side if the way out given runs
    // too close along one of its edges.
    let hub = [0.0f32, 30.0, -30.0, 60.0, -60.0, 90.0, -90.0]
        .iter()
        .map(|deg: &f32| {
            let (s, c) = deg.to_radians().sin_cos();
            let dir = [out[0] * c - out[1] * s, out[0] * s + out[1] * c];
            [
                corner[0] + dir[0] * short * 0.07,
                corner[1] + dir[1] * short * 0.07,
            ]
        })
        .find(|p| fields.edge_dt.sample(p[0], p[1]) >= 2.5)?;
    let mut anchors = Vec::new();
    let mut angles = Vec::new();
    for k in 0..FEELERS {
        let a = k as f32 / FEELERS as f32 * TAU;
        if let Some(p) = feel(fields, hub, [a.cos(), a.sin()], short * 0.32) {
            anchors.push(p);
            angles.push(a);
        }
    }
    let spread = angles
        .last()
        .zip(angles.first())
        .map_or(0.0, |(l, f)| l - f);
    if anchors.len() < 3 || spread < TAU / 3.0 {
        return None;
    }
    // How far down the spider can go before it meets something.
    let drop = feel(fields, [hub[0], hub[1] + 2.0], [0.0, 1.0], short * 0.4)
        .map_or(short * 0.25, |p| p[1] - hub[1]);
    Some(Web { hub, anchors, drop })
}

/// Unit `v`, or the way from `p` to the middle of a `w` by `h` frame when it is zero.
fn way_out(v: [f32; 2], p: [f32; 2], w: u32, h: u32) -> [f32; 2] {
    let v = if v == [0.0, 0.0] {
        [w as f32 * 0.5 - p[0], h as f32 * 0.5 - p[1]]
    } else {
        v
    };
    let len = v[0].hypot(v[1]);
    if len > 1e-6 {
        [v[0] / len, v[1] / len]
    } else {
        [0.0, 1.0]
    }
}

impl Cobwebs {
    /// The webs of `fields`. They are the same every time, whatever the seed.
    #[must_use]
    pub fn new(fields: &RoomFields, _seed: u32) -> Self {
        let (w, h) = (fields.width, fields.height);
        let mut webs = Vec::new();
        if fits(fields, w, h) {
            // The corners, then the ends of the shelves: under the end, away from it.
            let mut spots: Vec<([f32; 2], [f32; 2])> = fields
                .anchors
                .corners
                .iter()
                .map(|c| (c.at, way_out(c.normal, c.at, w, h)))
                .collect();
            for r in fields.anchors.rails().filter(|r| r.is_level()) {
                spots.push((r.a, way_out([-0.5, 1.0], r.a, w, h)));
                spots.push((r.b, way_out([0.5, 1.0], r.b, w, h)));
            }
            for (at, out) in spots {
                if webs.len() == MOST {
                    break;
                }
                let near = |web: &Web| (web.hub[0] - at[0]).hypot(web.hub[1] - at[1]) < 8.0;
                if webs.iter().any(near) {
                    continue;
                }
                webs.extend(spin(fields, at, out));
            }
        }
        Self {
            width: w,
            height: h,
            webs,
            clock: 0.0,
            spider: None,
            on: 0,
            since_drop: DROP_EVERY - 12.0,
            tremble: 0.0,
            moments: Moments::default(),
            pulls: Pulls::default(),
        }
    }

    /// The webs spun.
    #[must_use]
    pub fn webs(&self) -> &[Web] {
        &self.webs
    }

    /// Where the spider is, hanging below the hub of the web it is on; `None` while it sits on it.
    #[must_use]
    pub fn spider(&self) -> Option<[f32; 2]> {
        let web = self.webs.get(self.on)?;
        let age = self.spider?;
        let down = if age < DROP {
            ease(0.0, DROP, age)
        } else if age < DROP + HANG {
            1.0 - 0.04 * ((age - DROP) * 2.5).sin().abs()
        } else {
            1.0 - ease(DROP + HANG, DROP + HANG + CLIMB, age)
        };
        Some([web.hub[0], web.hub[1] + web.drop * down])
    }

    /// How far web `k` is spun, 0 (not at all) to 1 (every ring), and how much of it shows
    /// (it fades before it is spun again).
    fn spun(&self, k: usize) -> (f32, f32) {
        let start = k as f32 * 2.0;
        if self.clock < start {
            return (0.0, 0.0);
        }
        let age = (self.clock - start).rem_euclid(RESPIN + k as f32 * 37.0);
        let whole = SPIN_THREADS + SPIN_RING * RINGS as f32;
        let showing = 1.0 - ease(RESPIN - 4.0, RESPIN, age);
        (unit(age / whole), showing)
    }

    /// Draws a thread from `a` to `b` with `a0` of light.
    fn thread(out: &mut Rgba, a: [f32; 2], b: [f32; 2], rgb: [f32; 3], a0: f32) {
        light::segment(
            out,
            Vec2::new(f64::from(a[0]), f64::from(a[1])),
            Vec2::new(f64::from(b[0]), f64::from(b[1])),
            1.0,
            false,
            |d, _| light::tint(rgb, a0 * light::glow(d, 0.55), 0.0),
        );
    }

    /// The colour and the light of the silk at `p`, `a` of `rgb` before the controllers shine
    /// through it from behind.
    fn lit_silk(&self, lamps: &Lamps, p: [f32; 2], rgb: [f32; 3], a: f32) -> ([f32; 3], f32) {
        let reach = self.width.min(self.height) as f32 * 0.16;
        let (mut mixed, mut sum) = (rgb.map(|v| v * a), a);
        for l in lamps.iter() {
            let d = (l.pos[0] - p[0]).hypot(l.pos[1] - p[1]) / reach;
            let shine = 0.8 * (-d * d).exp();
            if shine > 0.01 {
                let bar = bar_colour(l).unwrap_or(rgb);
                mixed = std::array::from_fn(|i| mixed[i] + bar[i] * shine);
                sum += shine;
            }
        }
        if sum > 0.0 {
            mixed = mixed.map(|v| v / sum);
        }
        (mixed, sum)
    }

    /// Draws web `k`, spun as far as it is, trembling, the dew catching a light that goes
    /// round.
    fn draw_web(&self, out: &mut Rgba, drive: &Drive<'_>, k: usize) {
        let (spun, showing) = self.spun(k);
        if spun <= 0.0 || showing <= 0.0 {
            return;
        }
        let web = &self.webs[k];
        let rgb = tinted(SILK, drive.rgb(), 0.5);
        let a0 = drive.strength() * showing;
        let whole = SPIN_THREADS + SPIN_RING * RINGS as f32;
        let lamps = drive.lamps.within(self.width, self.height);
        let threads = unit(spun * whole / SPIN_THREADS);
        let rings = ((spun * whole - SPIN_THREADS) / SPIN_RING).max(0.0);
        let t = self.clock;
        let sweep = (t * 0.5).rem_euclid(TAU);
        let shake = |p: [f32; 2], i: usize| {
            let s = self.tremble * (t * 31.0 + i as f32 * 1.7).sin();
            [p[0] + s * 0.6, p[1] + s]
        };
        let glint = |p: [f32; 2]| {
            let a = (p[1] - web.hub[1]).atan2(p[0] - web.hub[0]);
            let d = (a - sweep + PI).rem_euclid(TAU) - PI;
            (-d * d * 8.0).exp()
        };
        let n = web.anchors.len();
        for (i, &anchor) in web.anchors.iter().enumerate() {
            let tip = [
                web.hub[0] + (anchor[0] - web.hub[0]) * threads,
                web.hub[1] + (anchor[1] - web.hub[1]) * threads,
            ];
            let half = [(web.hub[0] + tip[0]) * 0.5, (web.hub[1] + tip[1]) * 0.5];
            let (silk, a) = self.lit_silk(&lamps, half, rgb, 0.4 + 0.5 * glint(anchor));
            Self::thread(out, web.hub, shake(tip, i), silk, unit(a0 * a));
        }
        // The spiral, a ring at a time, bridging only the threads that are close round.
        for ring in 0..RINGS {
            let laid = unit(rings - ring as f32);
            if laid <= 0.0 {
                break;
            }
            let f = (ring as f32 + 1.0) / (RINGS as f32 + 1.0) * 0.95;
            let at = |i: usize| {
                let p = web.anchors[i % n];
                [
                    web.hub[0] + (p[0] - web.hub[0]) * f,
                    web.hub[1] + (p[1] - web.hub[1]) * f,
                ]
            };
            for i in 0..n {
                let (p, q) = (at(i), at(i + 1));
                let gap = (q[0] - p[0]).hypot(q[1] - p[1]);
                let reach = (web.anchors[i][0] - web.hub[0]).hypot(web.anchors[i][1] - web.hub[1]);
                if gap > reach * f * 1.4 + 2.0 {
                    continue;
                }
                // The silk sags a little between threads; a drop of dew hangs in the middle.
                let mid = [(p[0] + q[0]) * 0.5, (p[1] + q[1]) * 0.5 + gap * 0.06];
                let (silk, a) = self.lit_silk(&lamps, mid, rgb, 0.36 + 0.6 * glint(mid));
                let a = unit(a0 * laid * a);
                Self::thread(out, shake(p, i), shake(mid, i + n), silk, a);
                Self::thread(out, shake(mid, i + n), shake(q, i + 1), silk, a);
                let dew = shake(mid, i + n);
                light::radial(
                    out,
                    Vec2::new(f64::from(dew[0]), f64::from(dew[1])),
                    1.5,
                    |d, _| light::tint(silk, unit(a * 1.6) * light::disc(d, 0.7), 0.6),
                );
            }
        }
    }

    /// Draws the spider on its thread.
    fn draw_spider(&self, out: &mut Rgba, drive: &Drive<'_>) {
        let (Some(web), Some(at)) = (self.webs.get(self.on), self.spider()) else {
            return;
        };
        let rgb = tinted(SILK, drive.rgb(), 0.5);
        let a0 = drive.strength();
        Self::thread(out, web.hub, at, rgb, a0 * 0.5);
        let body = Vec2::new(f64::from(at[0]), f64::from(at[1]) + 2.0);
        light::radial(out, body, 4.0, |d, _| {
            light::tint(rgb, a0 * light::disc(d, 2.2), 0.2)
        });
        let wiggle = (self.clock * 12.0).sin() * 0.4;
        for leg in 0..8 {
            let side = if leg < 4 { -1.0 } else { 1.0 };
            let k = (leg % 4) as f32;
            let angle = side * (0.5 + 0.35 * k) + wiggle * side;
            let from = [at[0], at[1] + 2.0];
            let knee = [from[0] + side * 2.5, from[1] - 1.5 + k];
            let foot = [knee[0] + angle.sin() * 2.0, knee[1] + 2.0 + k * 0.3];
            Self::thread(out, from, knee, rgb, a0 * 0.8);
            Self::thread(out, knee, foot, rgb, a0 * 0.8);
        }
    }
}

impl Wonder for Cobwebs {
    fn render(&mut self, out: &mut Rgba, fields: &RoomFields, drive: &Drive<'_>) {
        let (w, h) = (self.width, self.height);
        light::begin(out, w, h);
        if self.webs.is_empty() || !fits(fields, w, h) {
            finish(out, fields, drive);
            return;
        }
        let dt = drive.step();
        let now = self.moments.read(drive);
        if now.beat {
            self.tremble = (self.tremble + 1.5 * (0.5 + unit(drive.audio))).min(3.0);
        }
        self.tremble = (self.tremble - dt * 3.0).max(0.0);
        self.clock += dt;
        self.since_drop += dt;
        let fresh = self.pulls.fresh(&drive.lamps.within(w, h));
        if self.spider.is_none() {
            // The web nearest the controller whose trigger was pulled.
            if let Some(l) = fresh.first() {
                let far = |web: &Web| (web.hub[0] - l.pos[0]).hypot(web.hub[1] - l.pos[1]);
                let near = (0..self.webs.len())
                    .min_by(|a, b| far(&self.webs[*a]).total_cmp(&far(&self.webs[*b])));
                self.on = near.unwrap_or(0);
            }
        }
        self.spider = match self.spider {
            Some(age) if age + dt > DROP + HANG + CLIMB => {
                self.since_drop = 0.0;
                // Next time from another web.
                self.on = (self.on + 1) % self.webs.len();
                None
            }
            Some(age) => Some(age + dt),
            None if self.since_drop > DROP_EVERY || now.pulled || !fresh.is_empty() => Some(0.0),
            None => None,
        };
        for k in 0..self.webs.len() {
            self.draw_web(out, drive, k);
        }
        self.draw_spider(out, drive);
        finish(out, fields, drive);
    }
}

#[cfg(test)]
#[path = "cobwebs_tests.rs"]
mod tests;
