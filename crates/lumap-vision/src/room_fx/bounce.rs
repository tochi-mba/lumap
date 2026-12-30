//! Bouncing light: a dozen balls of light, each a colour of its own out of the tint's family,
//! that fly about the real room. What they strike lights up in their colour and the light runs
//! on along the edge; none ever lies still, and with music the beat throws them up.
//!
//! Every twelve to twenty seconds (on the bar, with music) they are wound together into one
//! point and burst out of it, and the burst runs across every edge in the room. Each lamp is
//! a bumper: it draws balls in, knocks them away in its own colour and feels each knock, and
//! its trigger blows them off. People push them, from a little way off, so that a camera that
//! sees late does not look it.

use super::fx_kit::{ease_out, light_edges_near, Afterglow, BigMoments, Canvas};
use super::light_kit::Drive;
use super::nature::{apply_clutter_mask, away};
use super::play_kit::{family, hump, lamp_light, mix, ring, EdgeWaves, Sparks, Wave};
use super::MAX_LAMPS;
use crate::image::{Gray, Rgba};
use crate::paint::light::{self, Bloom};
use crate::physics::balls::{Ball, Hit, BUMPER};
use crate::physics::rng::Rng;
use crate::physics::{Kind, World};
use crate::room_fields::RoomFields;
use lumap_core::geom::Vec2;

/// The least and most seconds between two bursts.
const BURST_EVERY: (f32, f32) = (12.0, 20.0);
/// How long the balls wind together before they burst, in seconds: the least and most while
/// a beat is waited for, and in silence.
const WIND: (f32, f32, f32) = (0.4, 1.7, 1.0);
/// How long a ball's tail lasts, in seconds.
const TAIL: f32 = 0.28;
/// How long after a beat the music is taken to go on, in seconds.
const MUSIC_KEEPS: f32 = 2.0;
/// How far off a person's shadow already pushes, as a share of the frame height.
const PERSONAL: f32 = 0.05;
/// How long a ripple in the air lasts, in seconds, and the most of them.
const RIPPLE: f32 = 0.55;
const MOST_RIPPLES: usize = 40;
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

/// A thin ring running out from a strike.
#[derive(Debug, Clone, Copy)]
struct Ripple {
    at: [f32; 2],
    rgb: [f32; 3],
    /// How big it gets, in pixels, and how bright it starts.
    size: f32,
    power: f32,
    age: f32,
    life: f32,
}

/// The Bouncing light simulation and its light. Made once per scan.
#[derive(Debug, Clone)]
pub struct Bounce {
    width: u32,
    height: u32,
    world: World,
    waves: EdgeWaves,
    sparks: Sparks,
    ripples: Vec<Ripple>,
    glow: Afterglow,
    bloom: Bloom,
    moments: BigMoments,
    rng: Rng,
    /// Where the balls are being wound together, and for how long so far.
    winding: Option<([f32; 2], f32)>,
    /// How lately each lamp was knocked, 1 dying away.
    knocked: [f32; MAX_LAMPS],
    pulled: [bool; MAX_LAMPS],
    trigger_cooldown: [f32; MAX_LAMPS],
    strikes: u32,
    on_beat: bool,
    since_beat: f32,
}

/// Where lamp `number` is kept.
fn known(number: u8) -> usize {
    usize::from(number).min(MAX_LAMPS - 1)
}

fn px(p: Vec2) -> [f32; 2] {
    [p.x as f32, p.y as f32]
}

/// The colour of a ball or marble in the family of `rgb`, or the one a lamp lent it.
pub(super) fn colour_of(rgb: [f32; 3], tone: f32, lent: Option<[f32; 3]>) -> [f32; 3] {
    lent.unwrap_or_else(|| family(rgb, tone))
}

impl Bounce {
    /// Balls for the frame of `fields`, against `solids` (the edges the scan vouches for; none
    /// with no scan).
    #[must_use]
    pub fn new(fields: &RoomFields, solids: Option<&Gray>, seed: u64) -> Self {
        let (w, h) = (fields.width.max(1), fields.height.max(1));
        let mut world = World::new(w, h, Kind::Bounce, seed);
        if let Some(solids) = solids {
            world.set_static(solids);
        }
        Self {
            width: w,
            height: h,
            world,
            waves: EdgeWaves::new(fields),
            sparks: Sparks::new(h),
            ripples: Vec::with_capacity(MOST_RIPPLES),
            glow: Afterglow::new(w, h),
            bloom: Bloom::default(),
            moments: BigMoments::new(seed ^ 0xb0, BURST_EVERY.0, BURST_EVERY.1),
            rng: Rng::new(seed ^ 0xb1),
            winding: None,
            knocked: [0.0; MAX_LAMPS],
            pulled: [false; MAX_LAMPS],
            trigger_cooldown: [0.0; MAX_LAMPS],
            strikes: 0,
            on_beat: false,
            since_beat: f32::INFINITY,
        }
    }

    /// The balls' centres, in pixels.
    pub fn positions(&self) -> impl Iterator<Item = [f32; 2]> + '_ {
        self.world.balls().iter().map(|b| px(b.p))
    }

    /// The colour each ball is now, in the family of `rgb` or a lamp's.
    pub fn colours(&self, rgb: [f32; 3]) -> impl Iterator<Item = [f32; 3]> + '_ {
        let of = move |b: &Ball| colour_of(rgb, b.tone, b.lent);
        self.world.balls().iter().map(of)
    }

    /// The lamps knocked since this was last asked, a bit each.
    pub fn take_strikes(&mut self) -> u32 {
        std::mem::take(&mut self.strikes)
    }

    /// Whether the balls are being wound together for a burst.
    #[must_use]
    pub fn winding(&self) -> bool {
        self.winding.is_some()
    }

    /// Moves one frame on and draws it into `out`.
    pub fn render(&mut self, out: &mut Rgba, fields: &RoomFields, drive: &Drive<'_>) {
        let dt = drive.step();
        let rgb = drive.rgb();
        self.glow.fade(dt, TAIL);
        self.waves.step(dt);
        self.sparks.step(dt);
        self.ripples.retain_mut(|r| {
            r.age += dt;
            r.age < r.life
        });
        for k in &mut self.knocked {
            *k *= (-dt / 0.18).exp();
        }
        for c in &mut self.trigger_cooldown {
            *c = (*c - dt).max(0.0);
        }
        self.happen(drive, dt);
        self.people(drive, dt);
        self.world.play_mut().lamps = drive.lamps;
        if let Some(people) = drive.people_at(self.width, self.height) {
            self.world.set_dynamic(people);
        }
        self.world.step(f64::from(dt));
        for i in 0..self.world.hits().len() {
            let hit = self.world.hits()[i];
            self.struck(fields, &hit, rgb, drive.strength());
        }
        self.world.forget_hits();
        self.draw(out, drive);
        self.bloom.finish(out, 1.0);
        cap_out_rgb(out);
        apply_clutter_mask(out, fields, drive.respect_clutter);
        super::fx_kit::clip_unreached(out, fields, drive.respect_clutter);
    }

    /// The beat, the triggers and the burst.
    fn happen(&mut self, drive: &Drive<'_>, dt: f32) {
        let h = self.height as f32;
        let over = drive.hit() > 0.6;
        let beat = over && !self.on_beat;
        self.on_beat = over;
        self.since_beat = if beat { 0.0 } else { self.since_beat + dt };
        let music = self.since_beat < MUSIC_KEEPS;
        self.world.play_mut().dancing = music;
        if beat && self.winding.is_none() {
            self.world.kick(f64::from(drive.audio));
        }
        for (i, lamp) in drive.lamps.iter().enumerate() {
            let pulled = lamp.trigger > 0.6;
            if pulled && !self.pulled[i] && self.trigger_cooldown[i] <= 0.0 {
                let at = Vec2::new(f64::from(lamp.pos[0]), f64::from(lamp.pos[1]));
                self.world
                    .shove(at, 2.2 * f64::from(h), 0.75 * f64::from(h));
                self.ripple(lamp.pos, lamp_light(lamp.rgb), 0.75 * h, 1.0, 0.8);
                self.wave(lamp.pos, lamp_light(lamp.rgb), 1.0, 1.4 * h);
                self.knocked[known(lamp.number)] = 1.0;
                self.trigger_cooldown[i] = MIN_TRIGGER_GAP;
            }
            self.pulled[i] = pulled;
        }
        if self.moments.step(dt, drive.hit()) && self.winding.is_none() {
            let turn = self.rng.next_u64() as usize;
            let any = [
                self.width as f32 * self.rng.range(0.3, 0.7) as f32,
                h * self.rng.range(0.34, 0.56) as f32,
            ];
            let at = drive.lamps.whose_turn(turn % 64).map_or(any, |l| l.pos);
            self.winding = Some((at, 0.0));
        }
        if let Some((at, age)) = &mut self.winding {
            *age += dt;
            let (at, age) = (*at, *age);
            let due = if music {
                (beat && age > WIND.0) || age > WIND.1
            } else {
                age > WIND.2
            };
            if due {
                self.winding = None;
                self.burst(at, drive);
            }
        }
        self.world.play_mut().gather = self
            .winding
            .map(|(at, _)| Vec2::new(f64::from(at[0]), f64::from(at[1])));
    }

    /// Everything flies apart, and the light of it runs through the whole room.
    fn burst(&mut self, at: [f32; 2], drive: &Drive<'_>) {
        let (w, h) = (self.width as f32, self.height as f32);
        let rgb = drive.rgb();
        self.world
            .burst(Vec2::new(f64::from(at[0]), f64::from(at[1])));
        for k in 0u8..3 {
            let late = f32::from(k) * 0.13;
            let tone = family(rgb, f32::from(k) - 1.0);
            self.waves.start(Wave {
                at,
                rgb: tone,
                power: 1.0,
                speed: 1.25 * h,
                reach: 1.15 * w,
                age: -late,
            });
            self.ripple(at, tone, (0.55 + 0.2 * f32::from(k)) * h, 1.0, 0.8 + late);
            self.sparks
                .throw(&mut self.rng, at, [0.0; 2], (26, 1.5 * h), tone);
        }
    }

    /// People's shadows push the balls near them away before they are touched.
    fn people(&mut self, drive: &Drive<'_>, dt: f32) {
        let Some(people) = drive.people_at(self.width, self.height) else {
            return;
        };
        let h = self.height as f32;
        for b in self.world.balls_mut() {
            if let Some(out) = away(people, px(b.p), PERSONAL * h + b.r as f32) {
                let push = f64::from(3.2 * h * dt);
                b.v = b.v + Vec2::new(f64::from(out[0]), f64::from(out[1])) * push;
            }
        }
    }

    fn wave(&mut self, at: [f32; 2], rgb: [f32; 3], power: f32, reach: f32) {
        let speed = 1.1 * self.height as f32;
        self.waves.start(Wave {
            at,
            rgb,
            power,
            speed,
            reach,
            age: 0.0,
        });
    }

    fn ripple(&mut self, at: [f32; 2], rgb: [f32; 3], size: f32, power: f32, life: f32) {
        if self.ripples.len() < MOST_RIPPLES {
            self.ripples.push(Ripple {
                at,
                rgb,
                size,
                power,
                age: 0.0,
                life,
            });
        }
    }

    /// What a strike does: the edge flashes in the ball's colour and passes it on.
    fn struck(&mut self, fields: &RoomFields, hit: &Hit, rgb: [f32; 3], strength: f32) {
        let h = self.height as f32;
        let at = px(hit.at);
        let tone = colour_of(rgb, hit.tone, hit.lent);
        let hard = (hit.speed as f32 * 0.95).clamp(0.25, 1.0);
        let lit = [tone[0], tone[1], tone[2], strength * hard];
        light_edges_near(
            &mut self.glow,
            &super::fx_kit::RoomEdges::new(fields),
            at,
            lit,
            0.3 * h,
            0.1 * h,
        );
        self.wave(at, tone, 0.8 * hard, (0.25 + 0.4 * hard) * h);
        self.ripple(at, tone, (0.05 + 0.09 * hard) * h, 0.75 * hard, RIPPLE);
        let n = (3.0 + 7.0 * hard) as usize;
        self.sparks
            .throw(&mut self.rng, at, px(hit.out), (n, 0.55 * h * hard), tone);
        if let Some(number) = hit.lamp {
            self.strikes |= 1u32.checked_shl(u32::from(number)).unwrap_or(0);
            self.knocked[known(number)] = 1.0;
        }
    }

    fn draw(&mut self, out: &mut Rgba, drive: &Drive<'_>) {
        let (rgb, strength) = (drive.rgb(), drive.strength());
        let t = drive.clock();
        light::begin(out, self.width, self.height);
        for b in self.world.balls_mut() {
            tail(&mut self.glow, b, colour_of(rgb, b.tone, b.lent), strength);
            b.drawn = b.p;
        }
        self.waves.shine(&mut self.glow);
        self.glow.draw(out);
        for r in &self.ripples {
            let grown = r.age / r.life;
            let a = strength * r.power * (1.0 - grown).powi(2);
            let half = 2.0 + self.height as f32 * 0.006 * (1.0 - grown);
            ring(out, r.at, r.size * ease_out(grown), half, |off| {
                light::tint(r.rgb, a * hump(off), 0.3 * a)
            });
        }
        for lamp in drive.lamps.iter() {
            let knock = self.knocked[known(lamp.number)];
            self.bumper(
                out,
                lamp.pos,
                lamp_light(lamp.rgb),
                knock,
                (strength, t as f32),
            );
        }
        self.sparks.draw(out, &mut self.glow, strength);
        let beat = drive.audio;
        for b in self.world.balls() {
            ball(out, b, colour_of(rgb, b.tone, b.lent), (strength, beat), t);
        }
    }

    /// A lamp's bumper: a ring of its colour with lights running round it, wide and white the
    /// moment it is struck.
    fn bumper(
        &self,
        out: &mut Rgba,
        at: [f32; 2],
        rgb: [f32; 3],
        knock: f32,
        (strength, t): (f32, f32),
    ) {
        let h = self.height as f32;
        let r = BUMPER as f32 * h * (1.0 + 0.18 * knock);
        let half = 2.5 + h * 0.008 * (0.6 + knock);
        ring(out, at, r, half, |off| {
            light::tint(rgb, strength * hump(off), 0.2 + 0.35 * knock)
        });
        ring(out, at, r * 0.55, half * 0.7, |off| {
            light::tint(
                rgb,
                strength * (0.4 + 0.6 * knock) * hump(off),
                0.45 * knock,
            )
        });
        for k in 0u8..8 {
            let a = f32::from(k) * std::f32::consts::FRAC_PI_4 + t * 1.4;
            let p = [at[0] + a.cos() * r * 1.32, at[1] + a.sin() * r * 1.32];
            let size = f64::from(h * 0.006 * (1.0 + knock)).max(1.2);
            let c = Vec2::new(f64::from(p[0]), f64::from(p[1]));
            light::radial_add(out, c, size * 2.0, |d, _| {
                light::tint(rgb, strength * light::glow(d, size), 0.4)
            });
        }
    }
}

/// Lays a ball's way since it was last drawn onto `glow`, softer toward its sides.
pub(super) fn tail(glow: &mut Afterglow, b: &Ball, rgb: [f32; 3], strength: f32) {
    let way = b.p - b.drawn;
    let far = way.length();
    let r = b.r * 0.8;
    let n = ((far / (r * 0.6)).ceil() as usize).clamp(1, 24);
    for k in 1..=n {
        let c = b.drawn + way * (k as f64 / n as f64);
        let (x0, x1) = ((c.x - r).floor() as i64, (c.x + r).ceil() as i64);
        let (y0, y1) = ((c.y - r).floor() as i64, (c.y + r).ceil() as i64);
        for y in y0..=y1 {
            for x in x0..=x1 {
                let d = (x as f64 + 0.5 - c.x).hypot(y as f64 + 0.5 - c.y) / r;
                if d < 1.0 {
                    let soft = hump(d as f32);
                    glow.shine(x, y, light::tint(rgb, strength * 0.62 * soft, 0.12 * soft));
                }
            }
        }
    }
}

/// A ball of light: a white-hot heart in a shell of its colour that swims, drawn out along its
/// way and pressed flat where it strikes.
fn ball(out: &mut Rgba, b: &Ball, rgb: [f32; 3], (strength, beat): (f32, f32), t: f64) {
    let r = b.r * (1.0 + 0.12 * f64::from(beat));
    let speed = b.v.length();
    let pressed = b.squash > 0.08;
    let (axis, long) = if pressed {
        (b.flat, 1.0 - 0.38 * b.squash)
    } else if speed > 1.0 {
        let stretch = (speed / (r * 90.0)).min(0.35);
        (b.v * (1.0 / speed), 1.0 + stretch)
    } else {
        (Vec2::new(0.0, 1.0), 1.0)
    };
    let wide = 1.0 / long.sqrt();
    let (il, iw) = (1.0 / (r * long), 1.0 / (r * wide));
    let hot = 0.35 * b.squash as f32;
    let other = family(rgb, 0.45);
    let spin = (t * 2.3 + b.phase) as f32;
    light::radial_add(out, b.p, r * 2.1, |_, o| {
        let (u, v) = (o.dot(axis) * il, o.cross(axis) * iw);
        let d = u.hypot(v) as f32;
        if d >= 1.0 {
            // The light round it.
            let k = (2.1 - d) / 1.1;
            return light::tint(rgb, strength * 0.4 * k * k * k, 0.0);
        }
        let deep = (1.0 - d * d).sqrt();
        let swim = 0.5
            + 0.5 * ((o.x * il) as f32 * 4.0 + spin).sin() * ((o.y * il) as f32 * 4.0 - spin).cos();
        let shell = 0.5 + 0.5 * (1.0 - deep) + 0.25 * swim;
        let heart = (-(d / 0.42) * (d / 0.42)).exp();
        let body = mix(rgb, other, 0.6 * swim).map(|c| c * shell.min(1.0));
        let soft = ((1.0 - d) * r as f32).min(1.0);
        let a = strength * (0.4 + 0.6 * soft);
        light::tint(body, a, (0.55 * heart + 0.25 * hot).min(0.6))
    });
}

#[cfg(test)]
#[path = "bounce_tests.rs"]
mod tests;
