//! Shadow monsters: whoever stands in the light is one, with fur of light round their shadow,
//! horns, and one face that watches what moves, blinks, chatters and sings on the beat.
//!
//! Every twelve to twenty seconds they roar, one after another, and the roar runs out over
//! the wall. With nobody there a small choir of monsters hops about by itself, and each lamp
//! has one of its own colour, that roars at a pull of the trigger. All of them watch the
//! nearest lamp when there is one.

#![allow(clippy::needless_range_loop)]
use super::face::{self, Face};
use super::{ShadowPlay, WASH};
use crate::paint::light;
use crate::physics::rng::hash01;
use crate::room_fx::fx_kit::{ease_in_out, overshoot, swell};
use crate::room_fx::play_kit::{family, flow, toward};
use crate::room_fx::{LightDrive as Drive, MAX_LAMPS};
use crate::{Gray, Rgba};

/// How long a blink lasts, in seconds.
const BLINK: f64 = 0.17;
/// The monsters of an empty room.
const CHOIR: usize = 3;
/// How long a roar lasts, in seconds.
const ROAR: f32 = 1.5;
/// The most faces drawn at once.
const MOST_FACES: usize = CHOIR + MAX_LAMPS + 12;

/// How far monster `id` has its eyes shut at time `t`, 0 to 1: now and then, for [`BLINK`]
/// seconds, each to its own beat.
pub(super) fn blinking(id: u64, t: f64) -> f32 {
    let every = 2.4 + 2.0 * hash01(id, 1);
    let into = (t / every + hash01(id, 2)).rem_euclid(1.0) * every / BLINK;
    if into < 1.0 {
        (std::f64::consts::PI * into).sin().sqrt() as f32
    } else {
        0.0
    }
}

/// How far a roar begun `since` seconds ago has the mouth open.
fn roar(since: f32) -> f32 {
    if !(0.0..ROAR).contains(&since) {
        return 0.0;
    }
    let shake = 0.06 * (since * 46.0).sin();
    (swell(since, 0.12, 9.0) * (1.0 - ease_in_out((since - ROAR + 0.4) / 0.4)) + shake).max(0.0)
}

/// A monster that is no shadow: where it stands, how big it is and how squashed.
#[derive(Debug, Clone, Copy)]
struct Critter {
    at: [f32; 2],
    r: f32,
    /// How tall it is for how wide: 1 round, less when it lands.
    tall: f32,
    owner: u8,
    id: u64,
    roared: f32,
}

impl Critter {
    /// One that hops about `home` on its own clock, `size` pixels in radius.
    fn hopping(id: u64, home: [f32; 2], size: f32, g: f32) -> Self {
        let own = id as f32 * 0.37;
        let p = g * (0.42 + 0.07 * (id % 3) as f32) + own;
        let (n, u) = (p.floor(), p.fract());
        let place = |n: f32| (hash01(n as i64 as u64, id) as f32 - 0.5) * size * 1.7;
        let v = (u / 0.42).min(1.0);
        let up = 4.0 * v * (1.0 - v);
        let x = home[0] + place(n) + (place(n + 1.0) - place(n)) * v;
        // Stretched on its way, flat as it lands, then a wobble.
        let landed = (u - 0.42) / 0.58;
        let wobble = if landed > 0.0 {
            -0.3 * (-landed * 6.0).exp() * (landed * 17.0).cos()
        } else {
            0.12 * up
        };
        Self {
            at: [x, home[1] - up * size * 0.9 + size * -wobble * 0.6],
            r: size,
            tall: 1.0 + wobble,
            owner: 0,
            id,
            roared: f32::INFINITY,
        }
    }

    /// How much of the point `p` it covers, in a grid of cells `side` pixels.
    fn covers(&self, p: [f32; 2], side: f32) -> f32 {
        let (rx, ry) = (self.r / self.tall.sqrt(), self.r * self.tall);
        let (x, y) = ((p[0] - self.at[0]) / rx, (p[1] - self.at[1]) / ry);
        // Rounder than a circle toward its bottom, on two feet.
        let round = (x * x * x * x * 0.45 + x * x * 0.55 + y * y).sqrt();
        let foot = |s: f32| ((x - s * 0.45) / 0.34).hypot((y - 0.98) / 0.2);
        let d = (round - 1.0)
            .min((foot(-1.0) - 1.0) * 0.25)
            .min((foot(1.0) - 1.0) * 0.25);
        (0.5 - d * self.r / side).clamp(0.0, 1.0)
    }
}

impl ShadowPlay {
    /// Shadow monsters: `out` (resized to the frame) gets, over the backlight that lights
    /// `backdrop` (see [`ShadowPlay::fill`]), fur and a face for every person in `mask` (255 =
    /// shadow, the size of the frame), the face only where the shadow is.
    pub fn monsters(
        &mut self,
        out: &mut Rgba,
        mask: &Gray,
        backdrop: Option<&Gray>,
        drive: &Drive<'_>,
    ) {
        let now = self.clocks(drive);
        self.sense(mask, now.dt);
        self.notice(now.dt);
        self.own_people(drive);
        self.look_about(drive, now.dt);
        let (choir, count) = self.choir(drive);
        let critters = &choir[..count];
        for c in critters {
            self.stamp(c);
        }
        self.settle(now.dt);
        self.pulse(now, false, drive);
        self.backlight(backdrop, drive.clock() as f32);
        self.aura(backdrop, drive);
        self.fur(critters, backdrop, drive);
        self.hide(critters, backdrop, drive);
        self.lay(out);
        let alpha = drive.color[3].clamp(0.0, 1.0);
        let least = |x: u32, y: u32| self.least_at(backdrop, x, y);
        let mut faces = [Face::default(); MOST_FACES];
        let n = self.faces(critters, drive, &mut faces);
        for f in &faces[..n] {
            face::horns(out, f, alpha, &least);
        }
        for f in &faces[..n] {
            face::draw(out, f, alpha, &least, |x, y| self.coverage(x, y));
        }
        light::finish(out);
        super::prevent_pure_white(out);
    }

    /// How bright the lit wall reads at pixel `(x, y)`: nothing drawn over it is darker.
    fn least_at(&self, backdrop: Option<&Gray>, x: u32, y: u32) -> f32 {
        let Some(backdrop) = backdrop else {
            return 0.0;
        };
        let b = super::behind(backdrop, (x, y), (self.w, self.h));
        let c = self.cells;
        let cx = (x as usize / c.side).min(c.cols.saturating_sub(1));
        let cy = (y as usize / c.side).min(c.rows.saturating_sub(1));
        let reach = self.reach.get(cy * c.cols + cx).copied().unwrap_or(1.0);
        b.max(b + (WASH - b) * reach)
    }

    /// Where everybody looks, and what their mouths do.
    fn look_about(&mut self, drive: &Drive<'_>, dt: f32) {
        let h = self.h as f32;
        let t = drive.clock() as f32;
        let big = self.moments.since() <= 0.0;
        let moved = |i: usize| {
            let m = (self.target[i] - self.before[i]).abs();
            if m > 0.4 {
                m
            } else {
                0.0
            }
        };
        let music = self.since_beat < super::MUSIC_KEEPS;
        for k in 0..self.bodies.len() {
            let mut b = self.bodies[k];
            let to = if let Some(lamp) = drive.lamps.nearest(b.face) {
                Some(lamp.pos)
            } else {
                // Whatever moves that is not their own chest: somebody else, their own hand.
                let own = 1.3 * b.room;
                let (mut sum, mut all) = ([0.0f32; 2], 0.0f32);
                for i in 0..self.target.len() {
                    let m = moved(i);
                    if m > 0.0 {
                        let p = self.cells.middle(i);
                        if (p[0] - b.face[0]).hypot(p[1] - b.face[1]) > own {
                            sum = [sum[0] + p[0] * m, sum[1] + p[1] * m];
                            all += m;
                        }
                    }
                }
                (all > 6.0).then(|| sum.map(|s| s / all))
            };
            let id = b.id as f32;
            let want = to.map_or_else(
                // Nothing to see: a slow look round.
                || {
                    [
                        0.7 * (t * 0.7 + id * 2.1).sin(),
                        0.35 * (t * 0.43 + id).sin(),
                    ]
                },
                |p| {
                    let d = [p[0] - b.face[0], p[1] - b.face[1]];
                    let far = d[0].hypot(d[1]).max(1.0);
                    let much = (far / (0.18 * h)).min(1.0);
                    d.map(|v| v / far * much)
                },
            );
            let quick = toward(dt, 0.07);
            for a in 0..2 {
                b.gaze[a] += (want[a] - b.gaze[a]) * quick;
            }
            if big {
                b.roared = -0.18 * k as f32;
            }
            let run = b.speed[0].hypot(b.speed[1]) / h;
            let open = Self::voice(b.id, music, drive, t).max((run * 1.2).min(0.6));
            b.mouth += (open.max(roar(b.roared)) - b.mouth) * toward(dt, 0.05);
            self.bodies[k] = b;
        }
    }

    /// How far monster `id` has its mouth open for the music, or for something it mutters.
    fn voice(id: u64, music: bool, drive: &Drive<'_>, t: f32) -> f32 {
        if music {
            // A choir: high voices short, low ones long.
            let hold = 0.6 + 0.8 * hash01(id, 5) as f32;
            0.12 + (0.35 + 0.5 * drive.audio) * drive.hit().powf(hold)
        } else {
            let mood = flow(t * 0.31, id as f32 * 1.7, t * 0.8);
            let talk = (t * (9.0 + 3.0 * hash01(id, 6) as f32)).sin().abs();
            0.14 + 0.5 * talk * light::smoothstep(0.62, 0.78, f64::from(mood)) as f32
        }
    }

    /// The monsters that are nobody's shadow: a lamp's, or an empty room's.
    fn choir(&self, drive: &Drive<'_>) -> ([Critter; CHOIR + MAX_LAMPS], usize) {
        let (w, h) = (self.w as f32, self.h as f32);
        let blank = Critter::hopping(0, [0.0; 2], 1.0, 0.0);
        let mut out = [blank; CHOIR + MAX_LAMPS];
        let mut n = 0;
        if self.playing > 0.0 && drive.lamps.is_empty() {
            let on = overshoot(self.playing);
            for (id, x, y, r) in [
                (11u64, 0.27, 0.68, 0.135),
                (12, 0.52, 0.6, 0.19),
                (14, 0.76, 0.71, 0.115),
            ] {
                let mut c = Critter::hopping(id, [x * w, y * h], r * h * on, self.groove);
                c.roared = self.moments.since() - 0.2 * n as f32;
                out[n] = c;
                n += 1;
            }
        }
        for (i, lamp) in drive.lamps.iter().enumerate() {
            let r = 0.12 * h;
            let side = if lamp.pos[0] < 0.5 * w { 1.0 } else { -1.0 };
            let home = [
                lamp.pos[0] + side * r * 1.9,
                (lamp.pos[1] + r * 0.6).clamp(2.2 * r, h - 1.8 * r),
            ];
            let mut c = Critter::hopping(21 + u64::from(lamp.number), home, r, self.groove);
            c.owner = i as u8 + 1;
            c.roared = self.leapt[i].min(self.moments.since() - 0.18 * i as f32);
            out[n] = c;
            n += 1;
        }
        (out, n)
    }

    fn stamp(&mut self, c: &Critter) {
        let side = self.cells.side as f32;
        let (cols, rows) = (self.cells.cols, self.cells.rows);
        let far = c.r * 1.45;
        let from = |v: f32| (v / side).floor().max(0.0) as usize;
        let to = |v: f32, n: usize| ((v / side).ceil().max(0.0) as usize).min(n);
        for y in from(c.at[1] - far)..to(c.at[1] + far, rows) {
            for x in from(c.at[0] - far)..to(c.at[0] + far, cols) {
                let i = y * cols + x;
                let cover = c.covers(self.cells.middle(i), side);
                if cover > self.target[i] {
                    self.target[i] = cover;
                    self.owner[i] = c.owner;
                }
            }
        }
    }

    /// How hard anything roars now, 0 to 1.
    fn roaring(&self, critters: &[Critter]) -> f32 {
        let people = self.bodies.iter().map(|b| roar(b.roared));
        let choir = critters.iter().map(|c| roar(c.roared));
        people.chain(choir).fold(0.0, f32::max)
    }

    /// Fur of light on the wall round every silhouette, on end when something roars.
    fn fur(&mut self, critters: &[Critter], backdrop: Option<&Gray>, drive: &Drive<'_>) {
        if !self.any {
            return;
        }
        let h = self.h as f32;
        let t = drive.clock() as f32;
        let up = 1.0 + 0.9 * self.roaring(critters) + 0.6 * drive.audio;
        let long = 0.034 * h * up;
        let strand = std::f32::consts::TAU / (0.043 * h);
        let coats = self.hues.map(|c| [family(c, 0.0), family(c, 0.7)]);
        let strength = drive.strength();
        for i in 0..self.back.len() {
            let d = self.outside[i];
            if d <= 0.0 || d > long * 1.1 {
                continue;
            }
            let [x, y] = self.cells.middle(i);
            let bend = 0.8 * (t * 1.7 + x * 0.011 + y * 0.017).sin();
            let a = ((x + 0.55 * y) * strand + bend).sin();
            let b = ((x * 0.6 - y) * strand * 0.83 - bend).sin();
            let hair = long * (0.35 + 0.65 * (0.5 + 0.25 * (a + b)).powi(2) * 1.6).min(1.1);
            let k = 1.0 - d / hair;
            if k > 0.0 {
                let [root, tip] = coats[usize::from(self.owner[i]).min(coats.len() - 1)];
                let rgb = std::array::from_fn(|c| tip[c] + (root[c] - tip[c]) * k);
                // Never darker than the lit wall, or it would read as more shadow.
                let least = self.least(backdrop, i);
                let rgb = super::lifted(rgb, least);
                let cap = super::MONSTER_EYE_MAX.max(least);
                let lit_rgb = super::cap_white_tint(
                    rgb.map(|c| c + (super::MONSTER_EYE_MAX - c).max(0.0) * 0.12 * k),
                    cap,
                );
                let lit = light::tint(lit_rgb, strength * k.sqrt() * 0.95, 0.0);
                let cell = &mut self.back[i];
                *cell = std::array::from_fn(|c| (cell[c] * (1.0 - lit[3]) + lit[c]).min(1.0));
            }
        }
    }

    /// What is inside the silhouettes: a person's shadow stays dark but for the light on its
    /// rim, a monster of the choir has a coat of its colour.
    fn hide(&mut self, critters: &[Critter], backdrop: Option<&Gray>, drive: &Drive<'_>) {
        self.front.fill([0.0; 4]);
        if !self.any {
            return;
        }
        let h = self.h as f32;
        let alpha = drive.color[3].clamp(0.0, 1.0);
        let gain = 0.55 + 0.6 * drive.intensity.clamp(0.0, 1.0);
        let coats = self
            .hues
            .map(|c| [family(c, 0.0), family(c, -0.7), family(c, 0.8)]);
        let side = self.cells.side as f32;
        for i in 0..self.front.len() {
            if self.cover[i] <= 0.0 && !self.beside(i) {
                continue;
            }
            let p = self.cells.middle(i);
            let [coat, dark, spot] = coats[usize::from(self.owner[i]).min(coats.len() - 1)];
            let rim = (-self.inside[i] / (0.014 * h)).exp();
            let of = critters.iter().find(|c| c.covers(p, side * 3.0) > 0.0);
            if let Some(c) = of {
                let (x, y) = ((p[0] - c.at[0]) / c.r, (p[1] - c.at[1]) / c.r);
                let round = (1.0 - 0.55 * (x * x + y * y)).max(0.0);
                let own = c.id as f32;
                let spots = flow(x * 0.55 + own, y * 0.55, own * 3.0);
                let s = light::smoothstep(0.6, 0.68, f64::from(spots)) as f32;
                let k = gain * (0.35 + 0.65 * round) + 0.4 * rim;
                let rgb: [f32; 3] = std::array::from_fn(|c| {
                    let base = dark[c] + (coat[c] - dark[c]) * (0.65 - 0.5 * y).clamp(0.0, 1.0);
                    (base + (spot[c] - base) * 0.75 * s) * k.min(1.0)
                });
                let least = self.least(backdrop, i);
                let lit = super::cap_white_tint(
                    super::lifted(rgb, least),
                    super::MONSTER_EYE_MAX.max(least),
                );
                self.front[i] = [lit[0] * alpha, lit[1] * alpha, lit[2] * alpha, alpha];
            } else {
                let a = alpha * 0.85 * rim;
                let least = self.least(backdrop, i);
                let lit = super::cap_white_tint(
                    super::lifted(coat, least),
                    super::MONSTER_EYE_MAX.max(least),
                );
                self.front[i] = [lit[0] * a, lit[1] * a, lit[2] * a, a];
            }
        }
    }

    /// Every face to draw, into `out`: how many.
    fn faces(&self, critters: &[Critter], drive: &Drive<'_>, out: &mut [Face]) -> usize {
        let t = drive.clock();
        let music = self.music();
        let mut n = 0;
        let mut put = |f: Face| {
            if let Some(slot) = out.get_mut(n) {
                *slot = f;
                n += 1;
            }
        };
        for (k, c) in critters.iter().enumerate() {
            let to = drive.lamps.nearest(c.at).map(|l| l.pos).or_else(|| {
                // At one another, taking turns, and now and then at whoever watches.
                let turn = (self.groove * 0.4 + 0.3 * k as f32) as usize % 4;
                critters.get(turn).filter(|o| o.id != c.id).map(|o| o.at)
            });
            let gaze = to.map_or([0.0, 0.1], |p| {
                let d = [p[0] - c.at[0], p[1] - c.at[1]];
                let far = d[0].hypot(d[1]).max(1.0);
                d.map(|v| v / far * (far / (1.4 * c.r)).min(0.95))
            });
            let voice = Self::voice(c.id, music, drive, t as f32);
            put(Face {
                at: [c.at[0], c.at[1] - 0.08 * c.r * c.tall],
                r: c.r * 0.86,
                tall: c.tall,
                top: [c.at[0], c.at[1] - c.r * c.tall],
                id: c.id,
                shown: 1.0,
                gaze,
                mouth: voice.max(roar(c.roared)),
                wide: roar(c.roared),
                shut: blinking(c.id, t),
                rgb: self.hues[usize::from(c.owner)],
            });
        }
        for b in &self.bodies {
            let owner = drive.lamps.nearest(b.face).and_then(|l| {
                let near = (l.pos[0] - b.centre[0]).hypot(l.pos[1] - b.centre[1]);
                let i = drive.lamps.iter().position(|o| o.number == l.number)?;
                (near < 0.55 * self.h as f32).then_some(i + 1)
            });
            put(Face {
                at: b.face,
                r: (b.room * 0.92).max(3.0),
                tall: 1.0,
                top: b.top,
                id: b.id,
                shown: overshoot(b.shown),
                gaze: b.gaze,
                mouth: b.mouth,
                wide: roar(b.roared),
                shut: blinking(b.id, t),
                rgb: self.hues[owner.unwrap_or(0).min(MAX_LAMPS)],
            });
        }
        n
    }
}
