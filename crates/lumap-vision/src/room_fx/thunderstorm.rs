//! Thunderstorm: a storm outside a room lit only by its lightning. Between strikes it is
//! never just black: clouds roll along the top of the picture with lightning flickering far
//! behind them, moonlight lies on the room's edges, and rain falls down the wall, breaks on
//! everything the scan saw stand out from it and drips from the undersides of the shelves.
//!
//! Then lightning strikes, by itself every 12 to 30 seconds: a white-hot bolt with its
//! branches comes down on something real in the room. The flash runs through the room from
//! front to back (what stands furthest off the wall lights first, the wall behind it last),
//! comes a second time fainter, throws every real thing's shadow across the wall away from
//! the bolt, and leaves the bolt and the room's edges burnt on the eye in violet, fading.
//!
//! With controllers located, lightning strikes them, one after another, a pulled trigger
//! first, and every shadow is thrown away from the controller it hit.
//!
//! **Flashing light.** Two flashes of the whole picture are never less than [`APART`] seconds
//! apart by the real clock, whatever the show's speed, the music and the triggers do.
//!
//! How far forward each pixel is comes from the scan once (its relief, its depth steps, and
//! its edges where it saw no relief). A strike's shadows are worked out over the few frames
//! before it falls.

mod rain;

use super::fx_kit::FadeEnvelope;
use super::light_kit::{fits, tinted, unit, Drive, Rng};
use super::wonder_kit::{
    ease, finish, finish_glowing_faded, hash01, hot_line, lit_at, lit_rows, lit_start, noise,
    occluders, soften, Due, Hot, Moments, Sun, Wonder,
};
use super::Lamps;
use crate::image::Rgba;
use crate::paint::light::{self, Bloom};
use crate::room_fields::{Field, RoomFields};
use rain::Rain;
use std::f32::consts::{FRAC_PI_2, PI, TAU};

/// The least real seconds between two flashes of the whole picture. Three flashes in a second
/// is the limit for people who react to flashing light; this keeps to two.
pub const APART: f32 = 0.6;
/// Seconds the flash takes to run from the front of the room to the back (over 1/3 s so
/// D7 brightness transitions stay smooth).
const SWEEP: f32 = 0.55;
/// Seconds a strike lasts, after-image and all.
const STRIKE: f32 = 4.0;
/// The shadow grid's cells, in pixels, and how many frames a strike's shadows are spread over.
const CELL: u32 = 4;
const FRAMES: u32 = 5;
/// How far down the picture the clouds hang, and the cells they are drawn in.
const CLOUDS: f32 = 0.42;
const PUFF: u32 = 4;
/// The colours of lightning, of its glow and after-image, and of moonlight.
const BOLT: [f32; 3] = [0.72, 0.8, 1.0];
const AFTER: [f32; 3] = [0.5, 0.22, 1.0];
const MOON: [f32; 3] = [0.32, 0.5, 0.95];

/// Where a strike comes down, and the shape of its bolt.
#[derive(Debug, Clone, Copy)]
struct Target {
    hit: [f32; 2],
    sun: Sun,
    shape: u32,
}

/// A strike on its way, its shadows being worked out.
#[derive(Debug, Clone, Copy)]
struct Coming {
    target: Target,
    /// The rows of the shadow grid that are done.
    row: u32,
    /// Whether it falls as soon as it is ready.
    go: bool,
}

/// One strike: how long ago it fell, and when in it each of its two flashes came and how
/// bright (the second once it has come).
#[derive(Debug, Clone, Copy)]
struct Strike {
    age: f32,
    first: f32,
    second: Option<(f32, f32)>,
    target: Target,
}

/// A flicker far behind the clouds.
#[derive(Debug, Clone, Copy)]
struct Flicker {
    at: [f32; 2],
    age: f32,
}

/// A storm lighting a room. Made once per scan.
#[derive(Debug, Clone)]
pub struct Thunderstorm {
    width: u32,
    height: u32,
    /// How far forward each pixel stands, 0 (the wall) to 1 (the front of the room).
    depth: Vec<f32>,
    /// The pixels on an edge or a depth step.
    lines: Vec<u32>,
    /// The places in the room lightning comes down on.
    marks: Vec<[f32; 2]>,
    occ: Field,
    rain: Rain,
    /// How much of the current strike's light reaches each cell, the same for the one coming,
    /// and scratch.
    lit: Field,
    next: Field,
    spare: Vec<f32>,
    coming: Option<Coming>,
    strike: Option<Strike>,
    /// How many have fallen: whose turn it is to be struck.
    strikes: usize,
    /// Real seconds since the whole picture last flashed, and since the last frame when told.
    dark: f32,
    passed: Option<f32>,
    /// Flashes of the whole picture so far.
    flashes: u32,
    /// Seconds since the last strike ended.
    quiet: f32,
    flicker: Option<Flicker>,
    clock: f32,
    rng: Rng,
    due: Due,
    moments: Moments,
    bloom: Bloom,
    fade: FadeEnvelope,
    seed: u32,
}

impl Thunderstorm {
    /// The storm over `fields`, seeded with `seed`.
    #[must_use]
    pub fn new(fields: &RoomFields, seed: u32) -> Self {
        let (w, h) = (fields.width, fields.height);
        let mut out = Self {
            width: w,
            height: h,
            depth: Vec::new(),
            lines: Vec::new(),
            marks: Vec::new(),
            occ: Field::new(w, h),
            rain: Rain::default(),
            lit: Field::default(),
            next: Field::default(),
            spare: Vec::new(),
            coming: None,
            strike: None,
            strikes: 0,
            dark: APART,
            passed: None,
            flashes: 0,
            quiet: 0.0,
            flicker: None,
            clock: 0.0,
            rng: Rng::new(seed),
            due: Due::new(seed, 5.0, 12.0, 30.0),
            moments: Moments::default(),
            bloom: Bloom::default(),
            fade: FadeEnvelope::started(),
            seed,
        };
        if !fits(fields, w, h) {
            return out;
        }
        out.occ = occluders(fields);
        out.rain = Rain::new(fields, &out.occ);
        let top = out.occ.max().max(0.05);
        let n = w as usize * h as usize;
        out.depth = (0..n)
            .map(|i| {
                let relief = out.occ.data[i] / top;
                let step = fields.steps_proj.data[i] * 0.6;
                let edge = 0.45 * (-fields.edge_dt.data[i] / 2.0).exp();
                unit(relief.max(step).max(edge))
            })
            .collect();
        out.lines = (0..n as u32)
            .filter(|&i| {
                fields.edge_dt.data[i as usize] < 0.75 || fields.steps_proj.data[i as usize] > 0.5
            })
            .collect();
        for rail in fields.anchors.rails().filter(|r| r.is_level()) {
            out.marks.extend([0.12, 0.5, 0.88].map(|k| rail.at(k)));
        }
        out
    }

    /// Whether lightning is striking now.
    #[must_use]
    pub fn striking(&self) -> bool {
        self.strike.is_some()
    }

    /// How many times the whole picture has flashed.
    #[must_use]
    pub fn flashes(&self) -> u32 {
        self.flashes
    }

    /// Where the next strike comes down: on the controller whose turn it is, else on something
    /// in the room, else, on a bare wall, low down.
    fn aim(&mut self, lamps: &Lamps) -> Target {
        let (w, h) = (self.width as f32, self.height as f32);
        let shape = self.rng.bits();
        if let Some(l) = lamps.whose_turn(self.strikes) {
            let sun = Sun::At {
                at: l.pos,
                height: 1.0,
            };
            return Target {
                hit: l.pos,
                sun,
                shape,
            };
        }
        let pick = self.rng.unit();
        let hit = if self.marks.is_empty() {
            [w * (0.2 + 0.6 * pick), h * 0.86]
        } else {
            let i = (pick * self.marks.len() as f32) as usize;
            self.marks[i.min(self.marks.len() - 1)]
        };
        // The bolt itself throws the light: from half way up it, well off the wall.
        let sun = Sun::At {
            at: [hit[0], hit[1] * 0.45],
            height: 0.9,
        };
        Target { hit, sun, shape }
    }

    /// Works out the next strike and a share of its shadows, and lets it fall when it is asked
    /// for, ready and allowed.
    fn prepare(&mut self, lamps: &Lamps, asked: bool) {
        // One asked for falls where the controllers are now.
        let stale = asked && !lamps.is_empty() && self.coming.is_none_or(|c| !c.go);
        if stale || self.coming.is_none() {
            let target = self.aim(lamps);
            lit_start(&self.occ, CELL, &mut self.next);
            self.coming = Some(Coming {
                target,
                row: 0,
                go: false,
            });
        }
        let Some(mut c) = self.coming else { return };
        c.go |= asked;
        let rows = self.next.height;
        if c.row < rows {
            let to = c.row + rows.div_ceil(FRAMES);
            let reach = (self.width + self.height) as f32;
            let sun = c.target.sun;
            lit_rows(&self.occ, sun, CELL, reach, c.row..to, &mut self.next);
            c.row = to.min(rows);
            if c.row == rows {
                soften(&mut self.next, &mut self.spare);
            }
        }
        self.coming = Some(c);
        if c.go && c.row >= rows && self.flash_now() {
            std::mem::swap(&mut self.lit, &mut self.next);
            self.coming = None;
            self.strikes = self.strikes.wrapping_add(1);
            self.strike = Some(Strike {
                age: 0.0,
                first: 0.5 + 0.35 * self.rng.unit(),
                second: None,
                target: c.target,
            });
        }
    }

    /// Whether the whole picture may flash now, by the real clock; if so, it does.
    fn flash_now(&mut self) -> bool {
        let may = self.dark >= APART;
        if may {
            self.dark = 0.0;
            self.flashes += 1;
        }
        may
    }

    /// Moves the storm on by `dt`: strikes, flickers behind the clouds, quiet.
    fn advance(&mut self, drive: &Drive<'_>, dt: f32) {
        let now = self.moments.read(drive);
        self.clock += dt;
        self.dark += self.passed.take().unwrap_or(dt);
        let lamps = drive.lamps.within(self.width, self.height);
        self.quiet += dt;
        if let Some(mut s) = self.strike {
            self.quiet = 0.0;
            s.age += dt;
            if s.second.is_none() && s.age >= s.first && s.age < 2.0 && self.flash_now() {
                s.second = Some((s.age, 0.5 + 0.3 * self.rng.unit()));
            }
            self.strike = (s.age <= STRIKE).then_some(s);
        } else {
            let due = self.due.step(dt, drive);
            let waiting = self.coming.is_some_and(|c| c.go);
            let loud = now.loud && self.quiet > 8.0;
            self.prepare(&lamps, now.pulled || due || loud || waiting);
        }
        self.flicker = match self.flicker {
            Some(f) if f.age + dt < 0.7 => Some(Flicker {
                age: f.age + dt,
                ..f
            }),
            Some(_) => None,
            None => {
                // One in most slots of a second and a half, somewhere in the clouds.
                let slot = (self.clock / 1.5) as u32;
                let fresh = (self.clock - dt) / 1.5 < slot as f32;
                let some = hash01(slot, 11, self.seed) < 0.7;
                (fresh && some && self.strike.is_none_or(|s| s.age > 1.5)).then(|| Flicker {
                    at: [
                        hash01(slot, 12, self.seed) * self.width as f32,
                        (0.05 + 0.2 * hash01(slot, 13, self.seed)) * self.height as f32,
                    ],
                    age: 0.0,
                })
            }
        };
    }

    /// The clouds, with their undersides in moonlight, what flickers behind them, and the
    /// strike's light on them.
    fn draw_clouds(&self, out: &mut Rgba, strength: f32, (moon, bolt): ([f32; 3], [f32; 3])) {
        let (w, h) = (self.width, self.height);
        let short = w.min(h) as f32;
        let bottom = (h as f32 * CLOUDS) as u32;
        let flash = self
            .strike
            .map_or(0.0, |s| s.light() * ease(0.0, 0.12, s.age));
        // Up and down softly, twice, never a hard flash.
        let far = self.flicker.map(|f| {
            let k = f.age / 0.7;
            (f.at, (k * PI).sin() * (0.65 + 0.35 * (k * 2.0 * TAU).cos()))
        });
        let scale = short * 0.2;
        let drift = self.clock * 0.05;
        let cell = |cx: u32, cy: u32| -> [f32; 2] {
            let (x, y) = ((cx * PUFF) as f32, (cy * PUFF) as f32);
            let (u, v) = (x / scale + drift, y / scale * 1.7);
            let thick = 0.6 * noise(u, v + drift * 0.6, self.seed)
                + 0.28 * noise(u * 2.3, v * 2.3, self.seed ^ 5)
                + 0.12 * noise(u * 5.1, v * 5.1, self.seed ^ 9);
            let hang = 1.0 - ease(0.25, 1.0, y / (h as f32 * CLOUDS));
            let cloud = unit((thick - 0.3) * 2.2) * hang;
            let mut light = 0.0;
            if let Some((at, power)) = far {
                let d = (x - at[0]).hypot((y - at[1]) * 1.6) / (short * 0.34);
                // Thin cloud lets more through than thick.
                light = power * (-d * d).exp() * (1.25 - 0.8 * thick);
            }
            [cloud, light + flash * 0.5]
        };
        let size = PUFF as f32;
        let across = w.div_ceil(PUFF) + 1;
        for cy in 0..bottom.div_ceil(PUFF) {
            let mut left = [cell(0, cy), cell(0, cy + 1)];
            for cx in 0..across - 1 {
                let right = [cell(cx + 1, cy), cell(cx + 1, cy + 1)];
                for y in cy * PUFF..((cy + 1) * PUFF).min(h) {
                    let ty = ((y - cy * PUFF) as f32 + 0.5) / size;
                    for x in cx * PUFF..((cx + 1) * PUFF).min(w) {
                        let tx = ((x - cx * PUFF) as f32 + 0.5) / size;
                        let [cloud, light]: [f32; 2] = std::array::from_fn(|k| {
                            let a = left[0][k] + (right[0][k] - left[0][k]) * tx;
                            let b = left[1][k] + (right[1][k] - left[1][k]) * tx;
                            a + (b - a) * ty
                        });
                        // The room stands dark in front of them.
                        let front = 1.0 - 0.75 * self.depth[(y * w + x) as usize];
                        let a = unit(strength * cloud * front * (0.17 + light));
                        if a > 0.01 {
                            let k = unit(light * 1.6);
                            let rgb = std::array::from_fn(|i| moon[i] + (bolt[i] - moon[i]) * k);
                            let lit = light::tint(rgb, a, 0.0);
                            light::blend(out, i64::from(x), i64::from(y), lit);
                        }
                    }
                }
                left = right;
            }
        }
    }

    /// The strike's flash on every pixel it has reached.
    fn draw_flash(&self, out: &mut Rgba, strike: &Strike, bolt: [f32; 3], strength: f32) {
        if strike.light() < 0.004 && strike.age > 1.0 {
            return;
        }
        let (w, h) = (self.width, self.height);
        let wide = w.min(h) as f32 * 0.9;
        let hit = strike.target.hit;
        for y in 0..h {
            for x in 0..w {
                let i = (y * w + x) as usize;
                let b = strike.flash(self.depth[i]);
                if b < 0.01 {
                    continue;
                }
                let (dx, dy) = ((x as f32 - hit[0]) / wide, (y as f32 - hit[1] * 0.6) / wide);
                let near = 1.0 / (1.0 + dx * dx + dy * dy);
                let shade = 0.1 + 0.9 * lit_at(&self.lit, CELL, x, y);
                let a = unit(b * shade * strength * (0.45 + 0.75 * near));
                let lit = light::tint(bolt, a, 0.5 * b * near * shade);
                light::blend(out, i64::from(x), i64::from(y), lit);
            }
        }
    }
}

impl Strike {
    /// How long since each flash that has come, and how bright it is.
    fn flashes(&self) -> impl Iterator<Item = (f32, f32)> + '_ {
        let all = std::iter::once((0.0, 1.0)).chain(self.second);
        all.map(move |(at, power)| (self.age - at, power))
    }

    /// How bright the flash is at depth `z` now.
    fn flash(&self, z: f32) -> f32 {
        let mut b = 0.0f32;
        for (tau, power) in self.flashes() {
            if !(0.0..1.1).contains(&tau) {
                continue;
            }
            let front = 1.0 - tau / SWEEP;
            let crest = (-((z - front) / 0.42).powi(2)).exp();
            // Once the front has passed, the room stays lit a moment, easing smoothly across
            // the crest and attack so the wall never pops on a single frame.
            let fill = 0.75 * ease(0.0, 0.25, z - front) * (-tau * 4.0).exp();
            let attack = ease(0.0, 0.12, tau);
            b = b.max(power * attack * crest.max(fill));
        }
        b
    }

    /// How strongly the bolt and the edges are still burnt on the eye.
    fn burn(&self) -> f32 {
        if self.age > 0.25 {
            (-(self.age - 0.25) / 1.0).exp()
        } else {
            0.0
        }
    }

    /// How bright its bolt is now.
    fn light(&self) -> f32 {
        self.flashes()
            .map(|(tau, power)| power * (-tau * 5.0).exp())
            .fold(0.0, f32::max)
    }
}

/// How a bolt is drawn: the colours of its light and its glow, how bright each is, and how
/// far down it has come (0 to 1).
#[derive(Clone, Copy)]
struct Ink {
    bolt: [f32; 3],
    after: [f32; 3],
    light: f32,
    burn: f32,
    down: f32,
}

/// The bolt down onto `target`, from the top of the picture, crooked, with its branches.
fn draw_bolt(out: &mut Rgba, target: &Target, short: f32, ink: Ink) {
    const JOINTS: u32 = 26;
    if ink.light < 0.02 && ink.burn < 0.02 {
        return;
    }
    let px = (short / 360.0).max(0.4);
    let (hit, shape) = (target.hit, target.shape);
    let mut stroke = |a: [f32; 2], b: [f32; 2], thick: f32| {
        // The glow first and wide, then the white-hot core over it.
        let (light, burn) = (ink.light, ink.burn);
        let halo = Hot {
            core: 0.0,
            halo: (13.0 * light + 3.0) * px * thick.sqrt(),
            light: unit(1.6 * light.max(0.7 * burn)),
        };
        hot_line(out, a, b, ink.after, halo);
        let core = Hot {
            core: (2.6 * light + 0.5) * px * thick,
            halo: 4.0 * px * thick,
            light: light.max(0.0),
        };
        hot_line(out, a, b, ink.bolt, core);
    };
    let joint = |k: u32| {
        let down = k as f32 / JOINTS as f32;
        // Crooked at the top, straight onto what it hits at the end.
        let bends = noise(down * 5.0, 0.5, shape) - 0.5;
        let kinks = hash01(k, 5, shape) - 0.5;
        let off =
            short * (1.0 - down) * (0.6 * bends) + short * 0.075 * kinks * (1.0 - down * down);
        [hit[0] + off, hit[1] * down]
    };
    let shown = (ink.down * JOINTS as f32).ceil() as u32;
    for k in 0..JOINTS.min(shown) {
        stroke(joint(k), joint(k + 1), 1.0);
    }
    for b in 0..6u32 {
        let from = 3 + (hash01(b, 21, shape) * 17.0) as u32;
        if from >= shown {
            continue;
        }
        let side = if b % 2 == 0 { 1.0 } else { -1.0 };
        let mut angle = FRAC_PI_2 - side * (0.45 + 0.5 * hash01(b, 22, shape));
        let mut p = joint(from);
        let count = 5 + (hash01(b, 23, shape) * 5.0) as u32;
        for k in 0..count {
            angle += (hash01(k, 24 + b, shape) - 0.5) * 0.9;
            let long = short * (0.022 + 0.03 * hash01(k, 34 + b, shape));
            let q = [p[0] + angle.cos() * long, p[1] + angle.sin() * long];
            let thin = 0.55 * (1.0 - k as f32 / count as f32) + 0.12;
            stroke(p, q, thin);
            p = q;
        }
    }
}

impl Wonder for Thunderstorm {
    fn render(&mut self, out: &mut Rgba, fields: &RoomFields, drive: &Drive<'_>) {
        let (w, h) = (self.width, self.height);
        light::begin(out, w, h);
        if self.depth.is_empty() || !fits(fields, w, h) {
            finish(out, fields, drive);
            return;
        }
        let dt = drive.step();
        self.fade.step(dt, true);
        self.advance(drive, dt);
        let strength = drive.strength();
        let short = w.min(h) as f32;
        let bolt = tinted(BOLT, drive.rgb(), 0.5);
        let after = tinted(AFTER, drive.rgb(), 0.3);
        let moon = tinted(MOON, drive.rgb(), 0.4);
        self.draw_clouds(out, strength, (moon, bolt));
        if let Some(strike) = &self.strike {
            self.draw_flash(out, strike, bolt, strength);
        }
        let flash = self
            .strike
            .map_or(0.0, |s| s.light() * ease(0.0, 0.12, s.age));
        let wet = strength * (0.6 + 0.6 * flash);
        self.rain.draw(out, self.clock, self.seed, (moon, wet));
        // Moonlight on the edges, and the after-image a strike burns on them.
        let burn = self.strike.map_or(0.0, |s| s.burn());
        let sway = 0.85 + 0.15 * (self.clock * 0.3 * TAU).sin();
        for &i in &self.lines {
            let (x, y) = (i64::from(i % w), i64::from(i / w));
            let a = (0.26 * sway).max(0.95 * burn);
            let k = unit(burn * 3.0);
            let rgb = std::array::from_fn(|c| moon[c] + (after[c] - moon[c]) * k);
            light::blend(out, x, y, light::tint(rgb, unit(a * strength), 0.0));
        }
        let mut ink = Ink {
            bolt,
            after,
            light: 0.0,
            burn: 0.0,
            down: 1.0,
        };
        if let Some(s) = &self.strike {
            ink.light = unit(1.25 * s.light() * strength);
            ink.burn = burn * strength;
            draw_bolt(out, &s.target, short, ink);
        } else if let Some(c) = self.coming.filter(|c| c.go) {
            // Its leader feels its way down while the shadows are worked out.
            ink.light = 0.12 * strength;
            ink.down = c.row as f32 / self.next.height.max(1) as f32;
            draw_bolt(out, &c.target, short, ink);
        }
        finish_glowing_faded(
            out,
            fields,
            drive,
            &mut self.bloom,
            0.9 + 0.7 * flash,
            &self.fade,
        );
        super::fx_kit::clip_unreached(out, fields, drive.respect_clutter);
    }

    fn real_time(&mut self, seconds: f32) {
        self.passed = Some(seconds);
    }
}

#[cfg(test)]
#[path = "thunderstorm_tests.rs"]
mod tests;
