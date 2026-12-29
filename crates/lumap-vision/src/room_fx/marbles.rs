//! Marble run: glass marbles, lit from inside, that roll along the room's real edges, light
//! the ledge under them as they go and send light along it where they land.
//!
//! Every twelve to twenty seconds (on the bar, with music) a marble sets off a cascade: a
//! fountain of them springs from the ledge it is on. On the beat the ones that roll hop. Each
//! lamp shoots marbles of its own colour, and a handful at a pull of its trigger. A wall with
//! next to nothing to roll along gets a run of its own, drawn in light.

use super::bounce::{colour_of, tail};
use super::fx_kit::{ease_out, light_edges_near, Afterglow, BigMoments};
use super::light_kit::Drive;
use super::nature::apply_clutter_mask;
use super::play_kit::{family, hump, lamp_light, mix, ring, EdgeWaves, Sparks, Wave};
use super::MAX_LAMPS;
use crate::image::{Gray, Rgba};
use crate::paint::light::{self, Bloom};
use crate::physics::balls::{Ball, Hit};
use crate::physics::rng::Rng;
use crate::physics::{Kind, World};
use crate::room_fields::{distance, RoomFields};
use lumap_core::geom::Vec2;

/// The least and most seconds between two cascades.
const CASCADE_EVERY: (f32, f32) = (12.0, 20.0);
/// The marbles in a cascade, and in a lamp's handful.
const CASCADE: usize = 18;
const HANDFUL: usize = 6;
/// Seconds between two marbles a lamp shoots.
const SHOOT_EVERY: f32 = 1.1;
/// How long the light on a ledge lingers behind a marble, in seconds.
const LINGER: f32 = 0.55;
/// A room with less level edge than this share of the frame's width gets a run of its own.
const TOO_BARE: f32 = 0.35;
/// Minimum seconds between two trigger pulses on the same lamp (<= 2.22/s, under D7 3 Hz).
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

/// The Marble run simulation and its light. Made once per scan.
#[derive(Debug, Clone)]
pub struct MarbleRun {
    width: u32,
    height: u32,
    world: World,
    /// The distance to the nearest edge and the like, with the run it drew itself, if it did.
    own: Option<Box<RoomFields>>,
    /// The pixels of that run.
    track: Vec<u32>,
    waves: EdgeWaves,
    sparks: Sparks,
    glow: Afterglow,
    bloom: Bloom,
    moments: BigMoments,
    rng: Rng,
    /// A cascade waits for a marble to set it off.
    due: bool,
    cascades: u32,
    /// Seconds until each lamp shoots its next, and how lately it did, 1 dying away.
    reload: [f32; MAX_LAMPS],
    shot: [f32; MAX_LAMPS],
    pulled: [bool; MAX_LAMPS],
    trigger_cooldown: [f32; MAX_LAMPS],
    strikes: u32,
    on_beat: bool,
}

/// The columns of `solids` something could land on: those of its level stretches.
fn landings(solids: &Gray) -> Vec<f64> {
    let (w, h) = (solids.width, solids.height);
    let mut out = Vec::new();
    // Eight pixels of ledge at least.
    for y in 1..h {
        let mut run = 0u32;
        for x in 0..w {
            // The top of something: open above.
            let on = solids.get(x, y) > 0 && solids.get(x, y - 1) == 0;
            run = if on { run + 1 } else { 0 };
            if run >= 8 {
                out.push(f64::from(x) - 3.5);
            }
        }
    }
    out
}

/// A run of ramps down a wall with nothing on it, each ending over the next, two pixels thick.
fn ramps(w: u32, h: u32) -> Gray {
    let mut out = Gray::new(w, h);
    let (fw, fh) = (w as f32, h as f32);
    for i in 0u8..5 {
        let y0 = fh * (0.17 + 0.145 * f32::from(i));
        let (from, to) = match i {
            0 => (0.16, 0.62),
            1 => (0.8, 0.3),
            2 => (0.14, 0.6),
            3 => (0.86, 0.42),
            _ => (0.2, 0.74),
        };
        let n = (fw * f32::abs(to - from)) as u32;
        for k in 0..=n {
            let s = k as f32 / n.max(1) as f32;
            let x = fw * (from + (to - from) * s);
            // Steeper at the top, level at the end: a marble leaves it flying.
            let y = y0 + fh * 0.075 * (1.0 - (1.0 - s) * (1.0 - s));
            for d in 0..2 {
                let (x, y) = (x as u32, y as u32 + d);
                if x < w && y < h {
                    out.set(x, y, 255);
                }
            }
        }
    }
    out
}

impl MarbleRun {
    /// Marbles for the frame of `fields`, over `solids` (the edges the scan vouches for; none
    /// with no scan).
    #[must_use]
    pub fn new(fields: &RoomFields, solids: Option<&Gray>, seed: u64) -> Self {
        let (w, h) = (fields.width.max(1), fields.height.max(1));
        let mut world = World::new(w, h, Kind::Marble, seed);
        let mut drops = solids.map(landings).unwrap_or_default();
        let mut own = None;
        let mut track = Vec::new();
        let bare = (drops.len() as f32) < TOO_BARE * w as f32;
        if bare {
            let mut ground = ramps(w, h);
            drops = landings(&ground);
            track = (0u32..)
                .zip(&ground.data)
                .filter(|(_, v)| **v > 0)
                .map(|(i, _)| i)
                .collect();
            if let Some(s) = solids.filter(|s| (s.width, s.height) == (w, h)) {
                for (g, v) in ground.data.iter_mut().zip(&s.data) {
                    *g = (*g).max(*v);
                }
            }
            world.set_static(&ground);
            own = Some(Box::new(RoomFields {
                width: w,
                height: h,
                edge_dt: distance(&ground).dt,
                ..fields.clone()
            }));
        } else if let Some(solids) = solids {
            world.set_static(solids);
        }
        world.play_mut().drops = drops;
        Self {
            width: w,
            height: h,
            world,
            waves: EdgeWaves::new(own.as_deref().unwrap_or(fields)),
            own,
            track,
            sparks: Sparks::new(h),
            glow: Afterglow::new(w, h),
            bloom: Bloom::default(),
            moments: BigMoments::new(seed ^ 0xc0, CASCADE_EVERY.0, CASCADE_EVERY.1),
            rng: Rng::new(seed ^ 0xc1),
            due: false,
            cascades: 0,
            reload: std::array::from_fn(|i| 0.3 + 0.37 * i as f32 % SHOOT_EVERY),
            shot: [0.0; MAX_LAMPS],
            pulled: [false; MAX_LAMPS],
            trigger_cooldown: [0.0; MAX_LAMPS],
            strikes: 0,
            on_beat: false,
        }
    }

    /// The marbles' centres, in pixels.
    pub fn positions(&self) -> impl Iterator<Item = [f32; 2]> + '_ {
        let at = |b: &Ball| [b.p.x as f32, b.p.y as f32];
        self.world.balls().iter().map(at)
    }

    /// The colour of each marble, in the family of `rgb` or a lamp's.
    pub fn colours(&self, rgb: [f32; 3]) -> impl Iterator<Item = [f32; 3]> + '_ {
        let of = move |b: &Ball| colour_of(rgb, b.tone, b.lent);
        self.world.balls().iter().map(of)
    }

    /// How many cascades there have been.
    #[must_use]
    pub fn cascades(&self) -> u32 {
        self.cascades
    }

    /// Whether the wall was so bare that it drew a run of its own.
    #[must_use]
    pub fn drew_its_own_run(&self) -> bool {
        self.own.is_some()
    }

    /// The lamps that shot a handful since this was last asked, a bit each.
    pub fn take_strikes(&mut self) -> u32 {
        std::mem::take(&mut self.strikes)
    }

    /// Moves one frame on and draws it into `out`.
    pub fn render(&mut self, out: &mut Rgba, fields: &RoomFields, drive: &Drive<'_>) {
        let dt = drive.step();
        self.glow.fade(dt, LINGER);
        self.waves.step(dt);
        self.sparks.step(dt);
        for c in &mut self.trigger_cooldown {
            *c = (*c - dt).max(0.0);
        }
        self.happen(drive, dt);
        if let Some(people) = drive.people_at(self.width, self.height) {
            self.world.set_dynamic(people);
        }
        self.world.step(f64::from(dt));
        let own = self.own.take();
        let edges = own.as_deref().unwrap_or(fields);
        for i in 0..self.world.hits().len() {
            let hit = self.world.hits()[i];
            self.landed(edges, &hit, drive);
        }
        self.world.forget_hits();
        self.draw(out, edges, drive);
        self.own = own;
        self.bloom.finish(out, 1.0);
        cap_out_rgb(out);
        apply_clutter_mask(out, fields, drive.respect_clutter);
        super::fx_kit::clip_unreached(out, fields, drive.respect_clutter);
    }

    /// The beat, the cascades and what the lamps shoot.
    fn happen(&mut self, drive: &Drive<'_>, dt: f32) {
        let h = f64::from(self.height);
        let over = drive.hit() > 0.6;
        if over && !self.on_beat {
            self.world.kick(f64::from(drive.audio));
        }
        self.on_beat = over;
        self.due |= self.moments.step(dt, drive.hit());
        if self.due {
            // From the marble that rolls highest up: the most room to fall.
            let from = self
                .world
                .balls()
                .iter()
                .filter(|b| b.since < 0.1 && b.p.y > 0.08 * h && b.p.y < 0.8 * h)
                .min_by(|a, b| a.p.y.total_cmp(&b.p.y))
                .map(|b| (b.p, b.r));
            if let Some((at, r)) = from {
                self.cascade(at - Vec2::new(0.0, r * 1.5), drive);
            }
        }
        for (i, lamp) in drive.lamps.iter().enumerate() {
            self.shot[i] *= (-dt / 0.2).exp();
            self.reload[i] -= dt;
            let at = Vec2::new(f64::from(lamp.pos[0]), f64::from(lamp.pos[1]));
            let rgb = lamp_light(lamp.rgb);
            // Away from the nearest wall, else to one side and then the other.
            let w = self.width as f32;
            let side = if lamp.pos[0] < 0.25 * w {
                1.0
            } else if lamp.pos[0] > 0.75 * w || self.rng.unit() < 0.5 {
                -1.0
            } else {
                1.0
            };
            let pulled = lamp.trigger > 0.6;
            if pulled && !self.pulled[i] && self.trigger_cooldown[i] <= 0.0 {
                let v = Vec2::new(side * 0.3 * h, -0.85 * h);
                self.world.pour(HANDFUL, at, v, Some(rgb));
                self.shot[i] = 1.0;
                self.reload[i] = SHOOT_EVERY;
                self.trigger_cooldown[i] = MIN_TRIGGER_GAP;
                self.strikes |= 1u32.checked_shl(u32::from(lamp.number)).unwrap_or(0);
                self.wave(lamp.pos, rgb, 1.0, 0.8 * self.height as f32);
            } else if self.reload[i] <= 0.0 {
                let aside = side * self.rng.range(0.12, 0.4) * h;
                let up = -self.rng.range(0.45, 0.75) * h;
                self.world.pour(1, at, Vec2::new(aside, up), Some(rgb));
                self.shot[i] = 0.7;
                self.reload[i] = SHOOT_EVERY;
            }
            self.pulled[i] = pulled;
        }
    }

    /// A fountain of marbles from `at`, and light along every edge from there.
    fn cascade(&mut self, at: Vec2, drive: &Drive<'_>) {
        let h = self.height as f32;
        self.due = false;
        self.cascades = self.cascades.wrapping_add(1);
        let big = f64::from(h) * (0.62 + 0.15 * f64::from(drive.audio));
        for side in [-1.0, 1.0] {
            let v = Vec2::new(side * 0.24 * f64::from(h), -big);
            self.world.pour(CASCADE / 2, at, v, None);
        }
        let from = [at.x as f32, at.y as f32];
        for k in 0u8..3 {
            let rgb = family(drive.rgb(), 1.0 - f32::from(k));
            self.waves.start(Wave {
                at: from,
                rgb,
                power: 1.0,
                speed: 0.9 * h,
                reach: 1.1 * self.width as f32,
                age: -0.16 * f32::from(k),
            });
            self.sparks
                .throw(&mut self.rng, from, [0.0, -0.9], (18, 1.1 * h), rgb);
        }
    }

    fn wave(&mut self, at: [f32; 2], rgb: [f32; 3], power: f32, reach: f32) {
        self.waves.start(Wave {
            at,
            rgb,
            power,
            speed: 0.85 * self.height as f32,
            reach,
            age: 0.0,
        });
    }

    /// A marble lands: sparks, and light runs along the ledge both ways.
    fn landed(&mut self, edges: &RoomFields, hit: &Hit, drive: &Drive<'_>) {
        let h = self.height as f32;
        let at = [hit.at.x as f32, hit.at.y as f32];
        let rgb = colour_of(drive.rgb(), hit.tone, hit.lent);
        let hard = (hit.speed as f32 * 1.5).clamp(0.3, 1.0);
        let lit = [rgb[0], rgb[1], rgb[2], drive.strength() * hard];
        light_edges_near(
            &mut self.glow,
            &super::fx_kit::RoomEdges::new(edges),
            at,
            lit,
            0.2 * h,
            0.07 * h,
        );
        self.wave(at, rgb, 0.75 * hard, (0.2 + 0.5 * hard) * h);
        let out = [hit.out.x as f32, hit.out.y as f32];
        let n = (3.0 + 6.0 * hard) as usize;
        self.sparks
            .throw(&mut self.rng, at, out, (n, 0.4 * h * hard), rgb);
    }

    fn draw(&mut self, out: &mut Rgba, edges: &RoomFields, drive: &Drive<'_>) {
        let (rgb, strength) = (drive.rgb(), drive.strength());
        let h = self.height as f32;
        light::begin(out, self.width, self.height);
        for &i in &self.track {
            let (x, y) = (i64::from(i % self.width), i64::from(i / self.width));
            light::blend(out, x, y, light::tint(rgb, 0.3 * strength, 0.0));
        }
        for b in self.world.balls_mut() {
            let tone = colour_of(rgb, b.tone, b.lent);
            if b.since < 0.1 {
                let at = [b.p.x as f32, b.p.y as f32];
                let lit = [tone[0], tone[1], tone[2], 0.95 * strength];
                light_edges_near(
                    &mut self.glow,
                    &super::fx_kit::RoomEdges::new(edges),
                    at,
                    lit,
                    0.13 * h,
                    0.05 * h,
                );
            } else {
                tail(&mut self.glow, b, tone, 0.55 * strength);
            }
            b.drawn = b.p;
        }
        self.waves.shine(&mut self.glow);
        self.glow.draw(out);
        for (i, lamp) in drive.lamps.iter().enumerate() {
            let tone = lamp_light(lamp.rgb);
            let shot = self.shot[i];
            let r = h * (0.032 + 0.05 * ease_out(1.0 - shot) * shot.sqrt());
            ring(out, lamp.pos, r, 2.0 + 0.008 * h, |off| {
                light::tint(tone, strength * (0.6 + 0.4 * shot) * hump(off), 0.5 * shot)
            });
        }
        self.sparks.draw(out, &mut self.glow, strength);
        for b in self.world.balls() {
            glass(out, b, colour_of(rgb, b.tone, b.lent), strength);
        }
    }
}

/// A glass marble lit from inside: a cat's eye of two colours turning as it rolls, a bright
/// rim, a window's shine at the top left and the light it gathers at the bottom right.
fn glass(out: &mut Rgba, b: &Ball, rgb: [f32; 3], strength: f32) {
    let r = b.r;
    let ir = 1.0 / r;
    let other = family(rgb, 0.7);
    let (sin, cos) = (b.turn.sin() as f32, b.turn.cos() as f32);
    light::radial_add(out, b.p, r * 1.7, |d, o| {
        let d = (d * ir) as f32;
        if d >= 1.0 {
            let k = (1.7 - d) / 0.7;
            return light::tint(rgb, strength * 0.35 * k * k, 0.0);
        }
        let (x, y) = ((o.x * ir) as f32, (o.y * ir) as f32);
        // The eye turns with the marble.
        let (u, v) = (x * cos + y * sin, y * cos - x * sin);
        let eye = hump((v + 0.35 * (u * 3.0).sin()) / 0.42);
        let rim = d * d * d * d;
        let shine = hump(((x + 0.36).hypot(y + 0.42)) / 0.3);
        let gathered = hump(((x - 0.34).hypot(y - 0.4)) / 0.5);
        let body = mix(rgb, other, eye);
        let k = 0.3 + 0.55 * eye + 0.5 * rim + 0.5 * gathered;
        let soft = ((1.0 - d) * r as f32 + 0.3).min(1.0);
        light::tint(
            body.map(|c| c * k.min(1.0)),
            strength * soft * (0.55 + 0.45 * k.min(1.0)),
            (0.55 * shine + 0.25 * eye * (1.0 - d) + 0.18 * gathered).min(0.6),
        )
    });
}

#[cfg(test)]
#[path = "marbles_tests.rs"]
mod tests;
