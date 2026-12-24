//! Keep your shadow: the wall is glow-in-the-dark paint. A ring of light closes round whoever
//! stands there, the wall fills with light for a moment, and when it goes their shadows stay.
//! Later each one scratches its head, turns sideways and walks off to stand in line with
//! everybody who posed before.
//!
//! **What it takes.** While the wall is lit it takes the live camera's masks as paint takes
//! light: a place somebody stood in for most of the last second stays dark. So a person who
//! holds still is kept sharp, one who walks through leaves nothing, and a waving arm is kept
//! where it was the longest. The light stays on until the camera, as late as it is, has shown
//! it. A camera that has stopped takes nobody.
//!
//! **What the camera is told.** Everything drawn here depends on shapes already taken and
//! never on the mask of the moment, so the whole picture counts as what the camera should see
//! (`lumap-session` leaves it in), and a dark shape on the wall is never found again as a
//! person. Before the wall is lit every shape washes out in the light, so somebody may stand
//! where another one's shadow was.
//!
//! **What it keeps.** Dark shapes, in memory only: nothing of a camera's picture, and all of
//! it gone with the effect.
//!
//! **How much light.** One slow rise and fall, two of them never less than [`APART_LEAST`]
//! seconds from start to start, and never white.
//!
//! With no camera the room's own shadows stay: a lamp crosses the wall now and then and charges
//! it, the controllers charge it in their colours from where they stand, and a held trigger or a
//! torch writes on it.

mod crowd;
mod draw;
mod figures;
mod paint;

use super::fx_kit::{ease_in_out, ease_out, BigMoments};
use super::nature::{share, Drive};
use super::MAX_LAMPS;
use crate::image::Gray;
use crate::paint::light::smoothstep;
use crate::physics::rng::hash01;
use crate::room_fields::RoomFields;
use crowd::{Crowd, APART, MOST_KEPT, MOST_POSED, STANDS};
use figures::{Bounds, Who, MOST_SHAPES};
use paint::{Glow, Lit, Shades};

/// The least seconds from one filling of the wall with light to the next.
pub const APART_LEAST: f32 = 8.0;
/// Seconds the ring takes to close at a speed of 1, and the least and most at any other.
const CLOSES: f32 = 4.0;
/// Seconds the light takes to fill the wall, and to leave it.
const RISES: f32 = 0.8;
const FALLS: f32 = 1.3;
/// Seconds of the camera's masks a shape is made from, once the camera has seen the light.
const LOOKS: f32 = 1.15;
/// The longest the wall stays lit, however late the camera is.
const LIT_MOST: f32 = 4.6;
/// Seconds after which a mask counts for a third.
const FORGETS: f32 = 0.35;
/// More of the picture in shadow than this is a camera that has not caught up, not people...
const TOO_MUCH: f32 = 0.6;
/// ...and less than this is nobody.
const TOO_LITTLE: f32 = 0.004;
/// Seconds somebody stands there before the ring comes for them by itself.
const STEPS_IN: f32 = 1.5;
/// Seconds the shapes of one pose are left alone before the next ring by itself.
const LEFT_ALONE: f32 = 22.0;
/// Seconds after somebody was last there that the ring still comes instead of the lamp.
const GONE: f32 = 45.0;
/// Seconds the lamp takes across the wall.
const CROSSES: f32 = 9.0;
/// The lamps whose light the room's edges throw shadows in.
const SHADED: usize = 4;
/// What is left of a shape's darkness once the figure in it has got up.
const LEFT: f32 = 0.32;

/// What the effect is told of the live camera and the torch each frame, before it is stepped.
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct Watch {
    /// A camera watches this wall and its picture still moves.
    pub camera: bool,
    /// How many seconds behind it is.
    pub delay: f32,
    /// Where a torch shines on the wall, in the frame's pixels.
    pub torch: Option<[f32; 2]>,
    /// Real seconds since the last frame, whatever the effect's speed (`None`: as many as the
    /// step is told). The light keeps to these, so no speed brings it closer together.
    pub real: Option<f32>,
}

/// Where the closing of the ring and the light have got to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Phase {
    Rest,
    Ring,
    Rise,
    Hold,
    Fall,
}

/// A place on the wall and how far round it.
#[derive(Debug, Clone, Copy)]
struct Round {
    at: [f32; 2],
    r: f32,
}

/// The lamp that crosses the wall: how far it is, from which side, and how high.
#[derive(Debug, Clone, Copy)]
struct Crossing {
    along: f32,
    back: bool,
    high: f32,
}

/// The effect. Made once for a scan; a frame allocates nothing.
#[derive(Debug, Clone)]
pub struct KeepShadow {
    w: u32,
    h: u32,
    glow: Glow,
    /// How thick the paint is, 0 to 255.
    paint: Vec<u8>,
    /// How dark the shapes of the last pose are, and what is left of those before them.
    stand: Vec<u8>,
    old: Vec<u8>,
    old_left: f32,
    /// Who each cell of the last pose belongs to, and how dark each of them still is.
    who: Who,
    level: [f32; MOST_SHAPES],
    /// Seconds after the pose that each of them gets up.
    ups: [f32; MOST_SHAPES],
    bounds: [Bounds; MOST_SHAPES],
    /// How long each pixel has been in shadow while the wall is lit, 0 to 1.
    expo: Vec<f32>,
    looked: f32,
    /// How far the taking of a pose is: spread over some frames, 0 when there is none.
    taking: usize,
    posed: f32,
    /// The light that gathers round fresh shapes, on the grid.
    halo: Vec<f32>,
    crowd: Crowd,
    phase: Phase,
    at: f32,
    waited: f32,
    ring: Round,
    /// Seconds since the wall last began to fill with light, and since it began at all.
    since: f32,
    age: f32,
    /// Seconds somebody has been there, and since somebody was.
    there: f32,
    gone: f32,
    crossing: Option<Crossing>,
    crossed: u64,
    moments: BigMoments,
    on_beat: bool,
    beat: f32,
    called: f32,
    surge: f32,
    /// A moment that came while the wall was lit waits for it.
    due: bool,
    /// Each lamp's splash, and where it and the torch last wrote.
    splash: [f32; MAX_LAMPS],
    pens: [Option<[f32; 2]>; MAX_LAMPS + 1],
    rakes: Vec<Vec<f32>>,
    raked: [Option<[f32; 2]>; SHADED],
    turn: usize,
    watch: Watch,
    seed: u64,
    shades: Shades,
    draw: draw::Rows,
}

fn step(a: f32, b: f32, v: f32) -> f32 {
    smoothstep(f64::from(a), f64::from(b), f64::from(v)) as f32
}

impl KeepShadow {
    /// The effect for the scan in `fields`. The same seed gives the same wall.
    #[must_use]
    pub fn new(fields: &RoomFields, seed: u64) -> Self {
        let (w, h) = (fields.width, fields.height);
        let n = w as usize * h as usize;
        let glow = Glow::new(fields);
        let cells = glow.held.len();
        Self {
            w,
            h,
            paint: paint::thickness(fields, seed),
            stand: vec![0; n],
            old: vec![0; n],
            old_left: 1.0,
            who: Who::new(cells, glow.cols),
            level: [1.0; MOST_SHAPES],
            ups: [STANDS; MOST_SHAPES],
            bounds: [Bounds::default(); MOST_SHAPES],
            expo: vec![0.0; n],
            looked: 0.0,
            taking: 0,
            posed: 0.0,
            halo: vec![0.0; cells],
            crowd: Crowd::new(fields, &glow),
            phase: Phase::Rest,
            at: 0.0,
            waited: 0.0,
            ring: Round {
                at: [w as f32 * 0.5, h as f32 * 0.5],
                r: h as f32 * 0.33,
            },
            since: f32::INFINITY,
            age: 0.0,
            there: 0.0,
            gone: f32::INFINITY,
            crossing: None,
            crossed: 0,
            moments: BigMoments::new(seed, 28.0, 42.0),
            on_beat: false,
            beat: f32::INFINITY,
            called: f32::INFINITY,
            surge: 0.0,
            due: false,
            splash: [0.0; MAX_LAMPS],
            pens: [None; MAX_LAMPS + 1],
            rakes: vec![vec![1.0; cells]; SHADED],
            raked: [None; SHADED],
            turn: 0,
            watch: Watch::default(),
            seed,
            shades: Shades::default(),
            draw: draw::Rows::new(w, &glow),
            glow,
        }
    }

    /// Tells it what the camera and a torch do, before [`Self::step`].
    pub fn watch(&mut self, watch: Watch) {
        self.watch = watch;
    }

    /// Moves it on by `dt` seconds of its own time.
    pub fn step(&mut self, drive: &Drive<'_>, dt: f32) {
        let sane = |v: f32, most: f32| {
            if v.is_finite() {
                v.clamp(0.0, most)
            } else {
                0.0
            }
        };
        let dt = sane(dt, 1.0);
        let real = sane(self.watch.real.unwrap_or(dt), 0.25);
        if dt <= 0.0 || self.w == 0 || self.h == 0 {
            return;
        }
        for clock in [
            &mut self.since,
            &mut self.age,
            &mut self.gone,
            &mut self.beat,
            &mut self.called,
        ] {
            *clock += real;
        }
        self.surge *= (-real / 1.5).exp();
        let hit = drive.hit();
        let over = hit > 0.6 && hit <= 1.0;
        let on = over && !self.on_beat;
        self.on_beat = over;
        if on {
            self.beat = 0.0;
        }
        if hit > 1.0 {
            self.called = 0.0;
        }
        if self.moments.step(real, hit) && self.phase != Phase::Ring {
            self.due = true;
        }
        self.glow.give(dt);
        self.old_left *= (-dt / 90.0).exp();
        let seen = if self.watch.camera {
            look(drive.people, self.w, self.h)
        } else {
            None
        };
        self.meet(seen, real);
        self.light(drive, dt);
        self.cross(dt);
        let quick = if real > 0.0 {
            (dt / real).clamp(0.5, 2.0)
        } else {
            1.0
        };
        match self.phase {
            Phase::Rest => self.rest(on, drive.lamps.is_empty()),
            Phase::Ring => self.close(seen, real * quick, on),
            Phase::Rise => {
                self.at += real;
                if self.at >= RISES {
                    self.go(Phase::Hold);
                    let how = [0.34, 0.24 * self.h as f32];
                    self.glow.shade(None, &mut [], self.ring.at, how);
                }
            }
            Phase::Hold => self.hold(drive.people, seen, real),
            Phase::Fall => {
                self.at += real;
                if self.at >= FALLS {
                    self.go(Phase::Rest);
                }
            }
        }
        self.take();
        self.posed += dt;
        self.fade_shapes();
        self.crowd.step(dt);
    }

    fn go(&mut self, phase: Phase) {
        self.phase = phase;
        self.at = 0.0;
    }

    /// Counts how long somebody has been there, or has not.
    fn meet(&mut self, seen: Option<Round>, real: f32) {
        if seen.is_some() {
            self.there += real;
            self.gone = 0.0;
        } else {
            self.there = (self.there - 2.0 * real).max(0.0);
        }
    }

    /// Between two poses: starts the ring when it is asked for, when somebody has stepped in,
    /// or when it is time and people are about; else the lamp crosses the room.
    fn rest(&mut self, on: bool, no_lamps: bool) {
        let due = std::mem::take(&mut self.due);
        let asked = due && self.called < LIT_MOST + CLOSES;
        let about = self.watch.camera && self.gone < GONE;
        // With music the ring starts on a beat, if one comes soon.
        let ready =
            self.there >= STEPS_IN && (on || self.beat > 2.0 || self.there > STEPS_IN + 1.0);
        let stepped_in = ready && self.age >= 4.0 && self.since >= LEFT_ALONE;
        if asked || stepped_in || (due && about) {
            if self.gone > 1.0 {
                let (w, h) = (self.w as f32, self.h as f32);
                self.ring = Round {
                    at: [w * 0.5, h * 0.5],
                    r: h * 0.33,
                };
            }
            self.waited = 0.0;
            self.go(Phase::Ring);
            if let Some(c) = &mut self.crossing {
                c.along = c.along.max(0.86);
            }
            return;
        }
        let first = self.crossed == 0 && self.age > 1.0 && self.gone > self.age;
        if self.crossing.is_none() && (due || first) {
            if no_lamps {
                self.crossed += 1;
                self.crossing = Some(Crossing {
                    along: 0.0,
                    back: self.crossed.is_multiple_of(2),
                    high: 0.22 + 0.3 * hash01(self.seed, self.crossed) as f32,
                });
            } else {
                // The controllers are the lamps: they come up together instead.
                self.crossed += 1;
                self.surge = 1.0;
            }
        }
    }

    /// The ring closes round whoever is there; then the wall fills with light, on the beat when
    /// there is one, and never too soon after the last time.
    fn close(&mut self, seen: Option<Round>, real: f32, on: bool) {
        self.at += real;
        if let Some(s) = seen {
            let near = 1.0 - (-real / 0.5).exp();
            for (at, want) in self.ring.at.iter_mut().zip(s.at) {
                *at += (want - *at) * near;
            }
            self.ring.r += (s.r - self.ring.r) * near;
        }
        // The paint it has just passed is charged.
        let (r, tail) = (self.ring_radius(), 0.11 * self.w as f32);
        let power = 0.35 + 0.4 * (self.at / CLOSES).min(1.0);
        for cy in 0..self.glow.rows {
            for cx in 0..self.glow.cols {
                let m = self.glow.middle(cx, cy);
                let d = (m[0] - self.ring.at[0]).hypot(m[1] - self.ring.at[1]) - r;
                if (0.0..tail * 2.0).contains(&d) {
                    let light = (1.0 - d / (tail * 2.0)).powi(3) * power;
                    let held = &mut self.glow.held[cy * self.glow.cols + cx];
                    *held = held.max((*held + real * 2.0).min(paint::REST + light));
                }
            }
        }
        if self.at < CLOSES || self.since < APART_LEAST {
            return;
        }
        self.waited += real;
        let music = self.beat < 2.0;
        if on || !music || self.waited > 0.7 {
            self.since = 0.0;
            self.looked = 0.0;
            self.crowd.stir();
            self.go(Phase::Rise);
        }
    }

    /// How wide the ring is now.
    fn ring_radius(&self) -> f32 {
        let from = 0.62 * self.w as f32;
        from + (self.ring.r - from) * ease_out(self.at / CLOSES)
    }

    /// The wall is lit: the camera's masks are gathered once it has seen the light, and the
    /// shapes taken when enough of them are.
    fn hold(&mut self, people: &Gray, seen: Option<Round>, real: f32) {
        self.at += real;
        for (held, open) in self.glow.held.iter_mut().zip(&self.glow.open) {
            *held = held.max(*open);
        }
        let delay = if self.watch.camera {
            share(self.watch.delay / LIT_MOST) * LIT_MOST
        } else {
            0.0
        };
        if self.at >= delay && seen.is_some() {
            // The first whole, then each a little: what most of the last second says.
            let near = if self.looked > 0.0 {
                1.0 - (-real / FORGETS).exp()
            } else {
                1.0
            };
            self.looked += real;
            for (e, p) in self.expo.iter_mut().zip(&people.data) {
                let dark = if *p > 0 { 1.0 } else { 0.0 };
                *e += (dark - *e) * near;
            }
        } else if self.looked > 0.0 && self.watch.camera && self.at >= delay {
            // Nobody there any more: they fade from it as they came.
            let keep = (-real / FORGETS).exp();
            self.looked += real;
            for e in &mut self.expo {
                *e *= keep;
            }
        }
        let long = (delay + LOOKS).min(LIT_MOST);
        // A camera that has not shown the light yet is waited for.
        let late = self.watch.camera && self.looked <= 0.0 && self.there > 0.0;
        if self.at >= long && (!late || self.at >= LIT_MOST) {
            self.taking = 1;
            self.go(Phase::Fall);
        }
    }

    /// Takes the pose, a little each frame while the wall is still bright: the shapes, who is
    /// who, and then each one's outline.
    fn take(&mut self) {
        match self.taking {
            0 => return,
            1 => self.print(),
            2 => self.name(),
            n => {
                let k = n - 2;
                if k >= MOST_SHAPES || k > self.who.count {
                    self.taking = 0;
                    return;
                }
                self.keep(k);
            }
        }
        self.taking += 1;
    }

    /// Lays what is left of the last pose over those before it, and prints the new one.
    fn print(&mut self) {
        let (w, h) = (self.w as usize, self.h as usize);
        let left = (self.old_left * 0.6).min(1.0);
        for (i, (old, stand)) in self.old.iter_mut().zip(&mut self.stand).enumerate() {
            let cell = i / w / self.glow.cell * self.glow.cols + i % w / self.glow.cell;
            let level = self.level[usize::from(self.who.of[cell]).min(MOST_SHAPES - 1)];
            let was = f32::from(*old) * left;
            let is = f32::from(*stand) * level * 0.8;
            *old = was.max(is) as u8;
            *stand = 0;
        }
        self.old_left = 1.0;
        self.who.clear();
        self.level = [1.0; MOST_SHAPES];
        self.ups = [f32::INFINITY; MOST_SHAPES];
        // Specks that are nobody's go with the first of them.
        self.ups[0] = STANDS;
        self.posed = 0.0;
        // Enough of a second to be sure of: less is a camera that came and went.
        if self.looked < 0.3 || w < 3 || h < 3 {
            return;
        }
        for y in 1..h - 1 {
            let [up, here, down] = [y - 1, y, y + 1].map(|r| &self.expo[r * w..(r + 1) * w]);
            let row = &mut self.stand[y * w + 1..(y + 1) * w - 1];
            for (x, s) in row.iter_mut().enumerate() {
                let three = |r: &[f32]| r[x] + 2.0 * r[x + 1] + r[x + 2];
                let soft = (three(up) + 2.0 * three(here) + three(down)) / 16.0;
                let t = ((soft - 0.3) / 0.4).clamp(0.0, 1.0);
                *s = (t * t * (3.0 - 2.0 * t) * 255.0) as u8;
            }
        }
    }

    /// Works out who is who in the pose, and the light that gathers round them.
    fn name(&mut self) {
        let (w, h) = (self.w as usize, self.h as usize);
        let (cell, cols) = (self.glow.cell, self.glow.cols);
        let stand = &self.stand;
        let dark = |i: usize| {
            let x = (i % cols * cell + cell / 2).min(w - 1);
            let y = (i / cols * cell + cell / 2).min(h - 1);
            stand[y * w + x] > 127
        };
        self.who.tell(&self.glow, dark);
        for (i, halo) in self.halo.iter_mut().enumerate() {
            *halo = if dark(i) { 1.0 } else { 0.0 };
        }
        for _ in 0..8 {
            self.glow.soften(&mut self.halo);
        }
        self.bounds = [Bounds::default(); MOST_SHAPES];
        for (i, _) in stand.iter().enumerate().filter(|(_, s)| **s > 127) {
            let (x, y) = (i % w, i / w);
            let k = usize::from(self.who.of[y / cell * cols + x / cell]);
            self.bounds[k.min(MOST_SHAPES - 1)].add(x, y);
        }
    }

    /// Keeps shape `k` of the pose: one big enough to be somebody gets up in its turn, any
    /// other only fades.
    fn keep(&mut self, k: usize) {
        let w = self.w as usize;
        let n = self.stand.len();
        let bounds = self.bounds[k];
        let before = self.ups.iter().skip(1).filter(|u| u.is_finite()).count();
        let person = bounds.count as f32 >= TOO_LITTLE * n as f32 && before < MOST_POSED;
        if !person {
            self.ups[k] = if bounds.count > 0 {
                STANDS * 2.0
            } else {
                f32::INFINITY
            };
            return;
        }
        let up = STANDS + APART * before as f32;
        self.ups[k] = up;
        let (stand, who, glow) = (&self.stand, &self.who, &self.glow);
        let dark = |x: usize, y: usize| {
            let i = y * w + x;
            i < n
                && stand[i] > 127
                && usize::from(who.of[y / glow.cell * glow.cols + x / glow.cell]) == k
        };
        self.crowd.join(&bounds, dark, up - self.posed, glow);
    }

    /// How dark each shape of the last pose still is.
    fn fade_shapes(&mut self) {
        for (level, up) in self.level.iter_mut().zip(self.ups) {
            let t = self.posed - up;
            if up.is_finite() && t > 0.0 {
                *level =
                    (1.0 - (1.0 - LEFT) * step(0.1, 0.9, t)) / (1.0 + 0.03 * (t - 6.0).max(0.0));
            }
        }
    }

    /// The controllers charge the wall in their colours from where they stand, and a held
    /// trigger or a torch writes on it.
    fn light(&mut self, drive: &Drive<'_>, dt: f32) {
        let (w, h) = (self.w as f32, self.h as f32);
        let lamps = drive.lamps.within(self.w, self.h);
        let wide = 0.0075 * w;
        let mut wrote = [false; MAX_LAMPS + 1];
        // One lamp that has moved gets its shadows anew each frame.
        let moved = |k: usize, at: [f32; 2]| match self.raked[k] {
            Some(was) => (was[0] - at[0]).hypot(was[1] - at[1]) > self.glow.cell as f32,
            None => true,
        };
        let new = (0..SHADED)
            .map(|k| (self.turn + k) % SHADED)
            .find(|&k| lamps.get(k).is_some_and(|l| moved(k, l.pos)));
        if let Some((k, l)) = new.and_then(|k| Some((k, lamps.get(k)?))) {
            self.glow
                .shade(Some(k), &mut self.rakes, l.pos, [0.62, 0.34 * h]);
            self.raked[k] = Some(l.pos);
            self.turn = k + 1;
        }
        for (k, l) in lamps.iter().enumerate() {
            let id = usize::from(l.number) % MAX_LAMPS;
            let most = l.rgb[0].max(l.rgb[1]).max(l.rgb[2]);
            let rgb = if most > 0.02 {
                l.rgb.map(|c| share(c / most))
            } else {
                self.shades.hot
            };
            let held = share(l.held);
            self.splash[id] = (self.splash[id] * (-dt / 0.7).exp()).max(share(l.trigger) * 0.8);
            let power =
                0.74 + 0.16 * share(drive.audio) + 0.35 * self.splash[id] + 0.3 * self.surge;
            let lit = Lit {
                at: l.pos,
                reach: w * (0.24 + 0.08 * self.splash[id] + 0.08 * self.surge),
                power,
                rgb,
            };
            let past = self
                .raked
                .get(k)
                .and_then(|r| r.map(|_| self.rakes[k].as_slice()));
            self.glow.lamp(lit, past, dt);
            if held > 0.15 {
                wrote[id] = true;
                self.pen(id, l.pos, wide, rgb.map(|c| c * 0.8 + 0.2));
            }
        }
        // While the wall is lit, and until the camera has seen that it is not, no light on it
        // is a torch.
        let dark = self.phase == Phase::Rest && self.since > 6.0 + self.watch.delay.max(0.0);
        if let Some(at) = self.watch.torch.filter(|_| dark) {
            wrote[MAX_LAMPS] = true;
            self.pen(MAX_LAMPS, at, wide, self.shades.hot);
        }
        for (pen, wrote) in self.pens.iter_mut().zip(wrote) {
            if !wrote {
                *pen = None;
            }
        }
    }

    /// Writes on from where pen `id` last was to `at`.
    fn pen(&mut self, id: usize, at: [f32; 2], wide: f32, rgb: [f32; 3]) {
        let near = |p: &[f32; 2]| (p[0] - at[0]).hypot(p[1] - at[1]) < 0.25 * self.w as f32;
        let from = self.pens[id].filter(near).unwrap_or(at);
        self.glow
            .write(from, at, wide.max(self.glow.cell as f32), rgb);
        self.pens[id] = Some(at);
    }

    /// The lamp that crosses the wall, stops for a while and goes out: the shadows it threw
    /// from there stay in the paint.
    fn cross(&mut self, dt: f32) {
        let Some(mut c) = self.crossing else {
            return;
        };
        c.along += dt / CROSSES;
        self.crossing = (c.along < 1.0).then_some(c);
        let go = ease_in_out(c.along / 0.62);
        let (w, h) = (self.w as f32, self.h as f32);
        let x = (-0.1 + 0.72 * go) * w;
        let at = [
            if c.back { w - x } else { x },
            (c.high + 0.12 * (go * 3.0).sin()) * h,
        ];
        self.glow.shade(None, &mut [], at, [0.62, 0.40 * h]);
        let lit = Lit {
            at,
            reach: 0.42 * w,
            power: 1.12 * step(0.0, 0.12, c.along) * (1.0 - step(0.86, 1.0, c.along)),
            rgb: [1.0; 3],
        };
        self.glow.sweep(lit, dt);
    }

    /// How far the wall is filled with light, 0 to 1.
    #[must_use]
    pub fn lit(&self) -> f32 {
        match self.phase {
            Phase::Rest | Phase::Ring => 0.0,
            Phase::Rise => step(0.0, 1.0, self.at / RISES),
            Phase::Hold => 1.0,
            Phase::Fall => 1.0 - step(0.0, FALLS, self.at),
        }
    }

    /// Whether the ring is closing.
    #[must_use]
    pub fn closing(&self) -> bool {
        self.phase == Phase::Ring
    }

    /// Whether the last pose is in the paint at `(x, y)`.
    #[must_use]
    pub fn kept(&self, x: u32, y: u32) -> bool {
        let at = y as usize * self.w as usize + x as usize;
        x < self.w && self.stand.get(at).is_some_and(|s| *s > 127)
    }

    /// How many people it has kept, and how many of them stand in line.
    #[must_use]
    pub fn crowd(&self) -> (usize, usize) {
        (self.crowd.len(), self.crowd.in_line())
    }

    /// The most people it keeps.
    #[must_use]
    pub const fn most() -> usize {
        MOST_KEPT
    }

    /// How much room its buffers have: unchanged once made.
    #[must_use]
    pub fn capacity(&self) -> usize {
        let pixels = self.paint.capacity() + self.stand.capacity() + self.old.capacity();
        let cells = self.glow.held.capacity() + self.halo.capacity() + self.who.capacity();
        pixels + cells + self.expo.capacity() + self.crowd.capacity() + self.shades.capacity()
    }
}

/// A circle round the people in a mask of the frame's size.
/// `None` for nobody, or for more than people could be.
fn look(mask: &Gray, w: u32, h: u32) -> Option<Round> {
    const EVERY: usize = 4;
    if (mask.width, mask.height) != (w, h) || !mask.is_consistent() || w == 0 {
        return None;
    }
    let (mut lo, mut hi, mut count, mut of) = ([f32::MAX; 2], [f32::MIN; 2], 0u32, 0u32);
    for (y, row) in mask
        .data
        .chunks_exact(w as usize)
        .enumerate()
        .step_by(EVERY)
    {
        for (x, _) in row
            .iter()
            .enumerate()
            .step_by(EVERY)
            .filter(|(_, m)| **m > 0)
        {
            count += 1;
            for (i, v) in [x as f32, y as f32].into_iter().enumerate() {
                lo[i] = lo[i].min(v);
                hi[i] = hi[i].max(v);
            }
        }
        of += w.div_ceil(EVERY as u32);
    }
    let share = count as f32 / of.max(1) as f32;
    if !(TOO_LITTLE..TOO_MUCH).contains(&share) {
        return None;
    }
    let h = h as f32;
    let far = 0.5 * (hi[0] - lo[0]).hypot(hi[1] - lo[1]) + 0.05 * h;
    Some(Round {
        at: [0.5 * (lo[0] + hi[0]), 0.5 * (lo[1] + hi[1])],
        r: far.clamp(0.2 * h, 0.55 * h),
    })
}

#[cfg(test)]
mod tests;
