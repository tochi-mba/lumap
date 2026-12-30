//! Shadow portals ("Abyssal shadow leaks"): the rims of the projector's cast shadows (where
//! its light never reached, behind whatever stands in front of the wall) burn with a moving
//! plasma of deep violet and cold teal that leaks into the shadow, and embers rise off them.
//!
//! Now and then (every twelve to twenty seconds, on the bar with music) a gate tears open on
//! the wall: a ring of sparks round a tunnel of light that things fly out of. It throws light
//! along the room's edges as it opens and as it snaps shut. Every lamp holds a gate of its own
//! colour open round it, and its trigger blows embers out of it.
//!
//! A scan that found no cast shadows lends the rims of its depth steps instead, and one with
//! neither the edges it found; on a bare wall there are always gates. While the show lets the
//! camera add to it, the borders of the shadows people cast burn too, and shed embers.

use super::fx_kit::{ease_in, light_edges_near, overshoot, swell, Afterglow, BigMoments, Canvas};
use super::light_kit::{abyss, fits, tinted, unit, Drive, Rng};
use super::nature::apply_clutter_mask;
use super::play_kit::{family, hump, lamp_light, mix, EdgeWaves, Wave};
use super::MAX_LAMPS;
use crate::image::{Gray, Rgba};
use crate::paint::light::{self, Bloom};
use crate::room_fields::{distance, RoomFields};
use lumap_core::geom::Vec2;
use std::f32::consts::TAU;

/// The most embers in the air in a frame of 640 by 360; fewer in a smaller one.
const MOST_EMBERS: usize = 520;
/// The fewest embers a frame of any size may hold.
const LEAST_EMBERS: usize = 32;
/// The longest an ember lives, in seconds.
pub const EMBER_LIFE: f32 = 2.4;
/// The fastest an ember rises, as a share of the frame's shorter side a second.
pub const EMBER_RISE: f32 = 0.3;
/// How far an ember sways side to side, at most, in pixels.
pub const EMBER_SWAY: f32 = 3.0;
/// Seconds an ember's tail and the fire on a moving shadow's border linger.
const LINGER: f32 = 0.22;
/// The least and most seconds between two great gates, and how long one stays open: with
/// burning rims about it, and on a wall with none.
const GATE_EVERY: (f32, f32) = (12.0, 20.0);
const GATE_STAYS: f32 = 6.5;
const GATE_STAYS_BARE: f32 = 13.0;
/// Seconds a gate takes to open and to snap shut.
const OPEN: f32 = 0.55;
const SHUT: f32 = 0.35;
/// How big gates are, as shares of the frame's shorter side: a great one, a small one on a
/// bare wall, a lamp's.
const GREAT: f32 = 0.24;
const SMALL: f32 = 0.09;
const LAMPS: f32 = 0.13;
/// The gates of an empty wall and the one great one.
const GATES: usize = 4;
/// How near a lamp the rims take its colour, as a share of the frame's shorter side.
const LAMP_REACH: f32 = 0.45;
/// Maximum per-channel brightness for an ember so it stays tinted and never pure white.
const EMBER_CAP: f32 = 0.88;
/// Maximum white blend mixed into a newly born ember.
const EMBER_WHITE: f32 = 0.18;

/// Caps an ember's colour while preserving its hue/tint.
fn ember_color(base: [f32; 3]) -> [f32; 3] {
    let peak = base[0].max(base[1]).max(base[2]);
    let scale = if peak > EMBER_CAP {
        EMBER_CAP / peak
    } else {
        1.0
    };
    base.map(|c| c * scale)
}

/// What the rims are made from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rims {
    /// The rims of the projector's cast shadows.
    Shadows,
    /// The rims of the depth steps, with no cast shadows.
    Steps,
    /// The scan's edges, with neither.
    Edges,
    /// Nothing at all.
    Nothing,
}

#[derive(Debug, Clone, Copy)]
struct Ember {
    x: f32,
    y: f32,
    /// Its throw, dying away, on top of its rise.
    push: [f32; 2],
    rise: f32,
    sway: f32,
    phase: f32,
    age: f32,
    life: f32,
    /// A lamp's colour, where it came out of one's gate.
    lent: Option<[f32; 3]>,
}

/// A gate in the wall that opens, stays a while and snaps shut.
#[derive(Debug, Clone, Copy)]
struct Gate {
    at: [f32; 2],
    size: f32,
    age: f32,
    stays: f32,
    /// Which of the abyss's colours it leans to, and which way it turns.
    tone: f32,
    turns: f32,
}

impl Gate {
    /// How far open it is, about 0 to 1.
    fn open(&self) -> f32 {
        let left = self.stays - self.age;
        if left < SHUT {
            1.0 - ease_in(1.0 - left / SHUT)
        } else {
            overshoot(self.age / OPEN)
        }
    }
}

/// How one gate is drawn.
struct Glimpse {
    at: [f32; 2],
    /// Its radius in pixels, and how bright.
    r: f32,
    strength: f32,
    /// The colours of its ring, and of the two arms of its tunnel.
    ring: [f32; 3],
    arms: [[f32; 3]; 2],
    /// How far it has turned, and how much it flares, 0 to 1.
    turn: f32,
    flare: f32,
}

/// Burning rims, gates and rising embers. Made once per scan; a frame allocates nothing.
#[derive(Debug, Clone)]
pub struct ShadowPortals {
    width: u32,
    height: u32,
    from: Rims,
    /// Pixels near a rim: index into the frame, how bright the glow is there (more on the
    /// shadow's side) and how white.
    band: Vec<(u32, f32, f32)>,
    /// The rim pixels embers rise from.
    rim: Vec<u32>,
    /// The borders of people's shadows this frame (kept, so finding them never allocates).
    live: Vec<u32>,
    /// The most border pixels `live` keeps.
    live_room: usize,
    embers: Vec<Ember>,
    /// The most embers in the air at once.
    room: usize,
    rng: Rng,
    /// Embers owed to the next frame.
    owed: f32,
    /// The plasma's waves, worked out once a frame along x, y and both diagonals.
    tables: [Vec<f32>; 4],
    gates: [Option<Gate>; GATES],
    /// Seconds until the small gate in each place opens again.
    reopen: [f32; GATES],
    moments: BigMoments,
    waves: EdgeWaves,
    glow: Afterglow,
    bloom: Bloom,
    /// How lately each lamp's trigger was pulled, 1 dying away.
    flare: [f32; MAX_LAMPS],
    /// How far each lamp's gate has opened, 0 to 1.
    held: [f32; MAX_LAMPS],
    pulled: [bool; MAX_LAMPS],
    strikes: u32,
}

/// Masks rendered light out of solid unreached occluder pixels (`1.0 - unreached_mask`).
fn mask_unreached(out: &mut Rgba, fields: &RoomFields) {
    let n = out.width as usize * out.height as usize;
    if n == 0 || (out.width, out.height) != (fields.width, fields.height) {
        return;
    }
    if fields.unreached_mask.data.len() != n || out.data.len() != n * 4 {
        return;
    }
    for (px, &u) in out
        .data
        .chunks_exact_mut(4)
        .zip(&fields.unreached_mask.data)
    {
        if px[3] == 0 || !u.is_finite() || u <= 0.0 {
            continue;
        }
        let a = (f32::from(px[3]) * (1.0 - u).clamp(0.0, 1.0)).round() as u8;
        if a == 0 {
            px.fill(0);
        } else {
            px[3] = a;
        }
    }
}

/// Where the rims are and what they were found from: the marks, and how far each pixel is.
fn rims_of(fields: &RoomFields) -> (Rims, Vec<(u32, f32, f32)>, Vec<u32>) {
    let (w, h) = (fields.width, fields.height);
    let n = w as usize * h as usize;
    let reach = ShadowPortals::reach(w.min(h));
    let (mut band, mut rim) = (Vec::new(), Vec::new());
    if n == 0 || !fits(fields, w, h) {
        return (Rims::Nothing, band, rim);
    }
    let mut put = |i: usize, d: f32, leak: f32, on: bool, rim: &mut Vec<u32>| {
        if d < reach {
            let fall = d / (reach * 0.42);
            // To nothing at the reach, with no rim of its own.
            let glow = (-fall).exp() * (1.0 - d / reach) * leak;
            let hot = hump(d / (reach * 0.16).max(1.6));
            band.push((i as u32, glow, hot));
        }
        if on {
            rim.push(i as u32);
        }
    };
    if fields.unreached_edges.data.iter().any(|v| *v > 0.5) {
        for i in 0..n {
            let within = fields.unreached_mask.data[i] > 0.5;
            let on = fields.unreached_edges.data[i] > 0.5;
            if within {
                if on {
                    rim.push(i as u32);
                }
            } else {
                put(i, fields.unreached_dt.data[i], 1.0, on, &mut rim);
            }
        }
        return (Rims::Shadows, band, rim);
    }
    let steps = fields.steps_proj.data.iter().any(|v| *v > 0.5);
    let mark = Gray::from_fn(w, h, |x, y| {
        let i = (y * w + x) as usize;
        let on = if steps {
            fields.steps_proj.data[i] > 0.5
        } else {
            fields.edge_dt.data[i] < 0.5
        };
        if on {
            255
        } else {
            0
        }
    });
    if mark.data.iter().all(|v| *v == 0) {
        return (Rims::Nothing, band, rim);
    }
    let dt = distance(&mark).dt;
    for i in 0..n {
        put(i, dt.data[i], 0.8, mark.data[i] > 0, &mut rim);
    }
    (if steps { Rims::Steps } else { Rims::Edges }, band, rim)
}

impl ShadowPortals {
    /// How far the glow reaches from a rim in a frame `short` pixels on its shorter side.
    #[must_use]
    pub fn reach(short: u32) -> f32 {
        (short as f32 * 0.07).max(5.0)
    }

    /// The rims of `fields` (see the module's notes), seeded with `seed`.
    #[must_use]
    pub fn new(fields: &RoomFields, seed: u32) -> Self {
        let (w, h) = (fields.width, fields.height);
        let n = w as usize * h as usize;
        let (from, band, rim) = rims_of(fields);
        let most = (MOST_EMBERS as f32 * n as f32 / (640.0 * 360.0)).round() as usize;
        let room = most.clamp(LEAST_EMBERS, MOST_EMBERS);
        let live_room = n.min(8192);
        Self {
            width: w,
            height: h,
            from,
            band,
            rim,
            live: Vec::with_capacity(live_room),
            live_room,
            embers: Vec::with_capacity(room),
            room,
            rng: Rng::new(seed),
            owed: 0.0,
            tables: [w, h, w + h, w + h].map(|n| vec![0.0; n as usize]),
            gates: [None; GATES],
            reopen: [1.6, 0.1, 2.3, 4.4],
            moments: BigMoments::new(u64::from(seed) ^ 0xd0, GATE_EVERY.0, GATE_EVERY.1),
            waves: EdgeWaves::new(fields),
            glow: Afterglow::new(w, h),
            bloom: Bloom::default(),
            flare: [0.0; MAX_LAMPS],
            held: [0.0; MAX_LAMPS],
            pulled: [false; MAX_LAMPS],
            strikes: 0,
        }
    }

    /// What the rims were made from.
    #[must_use]
    pub fn rims(&self) -> Rims {
        self.from
    }

    /// How many embers are in the air.
    #[must_use]
    pub fn ember_count(&self) -> usize {
        self.embers.len()
    }

    /// The most embers this frame size holds.
    #[must_use]
    pub fn ember_room(&self) -> usize {
        self.room
    }

    /// Where every ember is, in pixels.
    pub fn embers(&self) -> impl Iterator<Item = [f32; 2]> + '_ {
        self.embers.iter().map(|e| [e.x, e.y])
    }

    /// The gates open in the wall, not counting the lamps': the middle and radius of each.
    pub fn gates(&self) -> impl Iterator<Item = ([f32; 2], f32)> + '_ {
        self.gates.iter().flatten().map(|g| (g.at, g.size))
    }

    /// The lamps whose gate blew since this was last asked, a bit each.
    pub fn take_strikes(&mut self) -> u32 {
        std::mem::take(&mut self.strikes)
    }

    /// The borders of the shadows people cast this frame, into `self.live`.
    fn find_live(&mut self, people: Option<&Gray>) {
        self.live.clear();
        let Some(p) = people else {
            return;
        };
        let (w, h) = (p.width as usize, p.height as usize);
        for y in 0..h {
            for x in 0..w {
                let i = y * w + x;
                if p.data[i] == 0 {
                    continue;
                }
                let open = (x > 0 && p.data[i - 1] == 0)
                    || (x + 1 < w && p.data[i + 1] == 0)
                    || (y > 0 && p.data[i - w] == 0)
                    || (y + 1 < h && p.data[i + w] == 0);
                if open && self.live.len() < self.live_room {
                    self.live.push(i as u32);
                }
            }
        }
    }

    /// Puts an ember at `(x, y)`, thrown by `push`.
    fn ember(&mut self, at: [f32; 2], push: [f32; 2], lent: Option<[f32; 3]>) {
        if self.embers.len() >= self.room {
            return;
        }
        let short = self.width.min(self.height) as f32;
        let ember = Ember {
            x: at[0],
            y: at[1],
            push,
            rise: short * EMBER_RISE * (0.3 + 0.7 * self.rng.unit()),
            sway: EMBER_SWAY * self.rng.unit(),
            phase: self.rng.unit() * TAU,
            age: 0.0,
            life: EMBER_LIFE * (0.4 + 0.6 * self.rng.unit()),
            lent: lent.map(ember_color),
        };
        self.embers.push(ember);
    }

    /// Throws `n` embers off a gate's ring, the way it turns and outward.
    fn spit(&mut self, (at, r): ([f32; 2], f32), n: usize, speed: f32, lent: Option<[f32; 3]>) {
        for _ in 0..n {
            let a = self.rng.unit() * TAU;
            let (sin, cos) = a.sin_cos();
            let go = speed * (0.3 + 0.7 * self.rng.unit());
            let push = [(cos - sin) * go, (sin + cos) * go];
            self.ember([at[0] + cos * r, at[1] + sin * r], push, lent);
        }
    }

    /// Lets the embers rise and burn out, and new ones rise off the rims.
    fn step_embers(&mut self, drive: &Drive<'_>, dt: f32) {
        let slow = (-dt / 0.4).exp();
        self.embers.retain_mut(|e| {
            e.age += dt;
            e.x += e.push[0] * dt;
            e.y += (e.push[1] - e.rise) * dt;
            e.push = e.push.map(|v| v * slow);
            e.age < e.life && e.y > -2.0
        });
        // Room is left for what the gates throw.
        let wanted = self.room as f32 * 0.7 * (0.2 + 0.8 * unit(drive.intensity));
        // Enough a second to keep `wanted` in the air, lives being 1.7 s on average.
        self.owed += wanted / 1.7 * (0.6 + unit(drive.audio)) * dt;
        let sources = self.rim.len() + self.live.len();
        while self.owed >= 1.0 {
            self.owed -= 1.0;
            if sources == 0 {
                continue;
            }
            // Somebody in the light gets a good share of them.
            let live = !self.live.is_empty() && self.rng.unit() < 0.45;
            let i = if live || self.rim.is_empty() {
                self.live[self.rng.below(self.live.len())]
            } else {
                self.rim[self.rng.below(self.rim.len())]
            };
            let (x, y) = (i % self.width, i / self.width);
            self.ember([x as f32 + 0.5, y as f32 + 0.5], [0.0; 2], None);
        }
        self.owed = self.owed.min(self.room as f32);
    }

    /// A clear stretch of wall for a gate `r` pixels round, off the clutter and off the other
    /// gates.
    fn clearing(&mut self, fields: &RoomFields, r: f32) -> [f32; 2] {
        let (w, h) = (self.width as f32, self.height as f32);
        let mut best = (f32::MIN, [w * 0.5, h * 0.45]);
        for _ in 0..16 {
            let p = [
                r + (w - 2.0 * r).max(0.0) * self.rng.unit(),
                r + (h - 2.0 * r).max(0.0) * (0.05 + 0.85 * self.rng.unit()),
            ];
            let (x, y) = (p[0].max(0.0) as u32, p[1].max(0.0) as u32);
            if x >= self.width || y >= self.height {
                continue;
            }
            let clear = if self.from == Rims::Nothing {
                0.0
            } else {
                fields.edge_dt.get(x, y).min(1.5 * r)
            };
            let apart = self
                .gates
                .iter()
                .flatten()
                .map(|g| (g.at[0] - p[0]).hypot(g.at[1] - p[1]) - g.size - r)
                .fold(r, f32::min);
            let keep = if fields.unreached_mask.data.is_empty() {
                1.0
            } else {
                (1.0 - fields.unreached_mask.sample(p[0], p[1])).clamp(0.0, 1.0)
            };
            let score = clear + 2.0 * apart + r * fields.light_allowed(p, true) * keep;
            if score > best.0 {
                best = (score, p);
            }
        }
        best.1
    }

    /// The light a gate throws along the room's edges as it opens or shuts.
    fn flash(&mut self, fields: &RoomFields, at: [f32; 2], r: f32, rgb: [f32; 3], strength: f32) {
        let h = self.height as f32;
        let lit = [rgb[0], rgb[1], rgb[2], strength];
        light_edges_near(&mut self.glow, fields, at, lit, 2.2 * r, 0.8 * r);
        self.waves.start(Wave {
            at,
            rgb,
            power: strength,
            speed: 1.1 * h,
            reach: 5.0 * r,
            age: 0.0,
        });
    }

    /// Opens and shuts the gates, and answers the lamps' triggers and the beat.
    fn step_gates(&mut self, fields: &RoomFields, drive: &Drive<'_>, dt: f32) {
        let short = self.width.min(self.height) as f32;
        let bare = self.from == Rims::Nothing;
        let strength = drive.strength();
        let due = self.moments.step(dt, drive.hit()) || drive.trigger > 0.5;
        if drive.trigger > 0.5 {
            if let Some(g) = self.gates[0] {
                let rgb = tinted(abyss(g.tone), drive.rgb(), 0.5);
                self.flash(fields, g.at, g.size, rgb, strength);
                self.spit((g.at, g.size), 10, 1.4 * g.size, None);
            }
        }
        for k in 0..GATES {
            if let Some(g) = &mut self.gates[k] {
                g.age += dt;
                if g.age >= g.stays {
                    let g = *g;
                    self.gates[k] = None;
                    self.reopen[k] = if k == 0 && !bare {
                        f32::MAX
                    } else {
                        0.8 + g.tone
                    };
                    let rgb = tinted(abyss(g.tone), drive.rgb(), 0.5);
                    self.flash(fields, g.at, g.size, rgb, strength);
                    self.spit((g.at, 0.2 * g.size), 24, 1.6 * g.size, None);
                }
                continue;
            }
            self.reopen[k] -= dt;
            // The great one at its moments; small ones over and over where there is no rim.
            let opens = if k == 0 {
                due || self.reopen[0] <= 0.0
            } else {
                bare && self.reopen[k] <= 0.0
            };
            if !opens {
                continue;
            }
            let (size, stays) = match (k, bare) {
                (0, false) => (GREAT, GATE_STAYS),
                (0, true) => (GREAT, GATE_STAYS_BARE),
                _ => (
                    SMALL * (0.8 + 0.6 * self.rng.unit()),
                    4.0 + 4.0 * self.rng.unit(),
                ),
            };
            self.reopen[k] = f32::MAX;
            let size = size * short;
            let at = self.clearing(fields, size);
            let tone = self.rng.unit();
            self.gates[k] = Some(Gate {
                at,
                size,
                age: 0.0,
                stays,
                tone,
                turns: if self.rng.unit() < 0.5 { -1.0 } else { 1.0 },
            });
            let rgb = tinted(abyss(tone), drive.rgb(), 0.5);
            self.flash(fields, at, size, rgb, strength);
            let n = if k == 0 { 60 } else { 14 };
            self.spit((at, 0.5 * size), n, 2.2 * size, None);
        }
        for (i, lamp) in drive.lamps.iter().enumerate() {
            self.held[i] = (self.held[i] + dt / OPEN).min(1.0);
            self.flare[i] *= (-dt / 0.3).exp();
            let pulled = lamp.trigger > 0.6;
            let rgb = lamp_light(lamp.rgb);
            let r = LAMPS * short;
            if pulled && !self.pulled[i] {
                self.flare[i] = 1.0;
                self.strikes |= 1u32.checked_shl(u32::from(lamp.number)).unwrap_or(0);
                self.flash(fields, lamp.pos, 1.6 * r, rgb, strength);
                self.spit((lamp.pos, r), 46, 3.4 * r, Some(rgb));
            }
            self.pulled[i] = pulled;
            // A few come out of it all the time.
            if self.rng.unit() < 14.0 * dt {
                self.spit((lamp.pos, r), 1, 0.8 * r, Some(rgb));
            }
        }
        for i in drive.lamps.len()..MAX_LAMPS {
            self.held[i] = 0.0;
        }
        if self.rng.unit() < 20.0 * dt {
            if let Some(g) = self.gates[0] {
                self.spit((g.at, g.size * g.open()), 1, 0.7 * g.size, None);
            }
        }
    }

    /// Works out this frame's plasma along each axis.
    fn plasma_tables(&mut self, t: f32) {
        // Slow enough at any size that its folds are a hand wide, not a hair.
        let k = 360.0 / self.width.min(self.height).max(1) as f32;
        let off = self.height as f32;
        let waves = [
            (0.105, 1.7, 0.0),
            (0.085, -1.3, 0.0),
            (0.052, 0.9, 0.0),
            (0.061, -2.1, off),
        ];
        for (table, (step, pace, from)) in self.tables.iter_mut().zip(waves) {
            for (i, v) in table.iter_mut().enumerate() {
                *v = ((i as f32 - from) * step * k + t * pace).sin();
            }
        }
    }

    /// The plasma at `(x, y)`, 0 to 1.
    #[inline]
    fn plasma(&self, x: u32, y: u32) -> f32 {
        let [a, b, c, d] = &self.tables;
        let across = (x + self.height - y) as usize;
        let s = a[x as usize] + b[y as usize] + c[(x + y) as usize] + d[across];
        // A fold in place of a sine: 0 at -4 and up, there and back.
        let u = (s * 0.32).rem_euclid(2.0) - 1.0;
        1.0 - u * u
    }

    /// Moves one frame on and draws it into `out`.
    pub fn render(&mut self, out: &mut Rgba, fields: &RoomFields, drive: &Drive<'_>) {
        let (w, h) = (self.width, self.height);
        light::begin(out, w, h);
        if w == 0 || h == 0 {
            return;
        }
        let dt = drive.step();
        let t = drive.clock() as f32;
        self.glow.fade(dt, LINGER);
        self.waves.step(dt);
        self.find_live(drive.people_at(w, h));
        self.step_gates(fields, drive, dt);
        self.step_embers(drive, dt);
        self.plasma_tables(t);
        self.burn(out, drive);
        self.waves.shine(&mut self.glow);
        self.trail(drive);
        self.glow.draw(out);
        self.draw_gates(out, drive, t);
        self.draw_embers(out, drive);
        self.bloom.finish(out, 0.9);
        mask_unreached(out, fields);
        super::wonder_kit::cap_out_rgb(out);
        apply_clutter_mask(out, fields, drive.respect_clutter);
    }

    /// The burning rims, in the colour of a lamp near by.
    fn burn(&self, out: &mut Rgba, drive: &Drive<'_>) {
        let strength = drive.strength();
        let rgb = drive.rgb();
        let loud = 0.75 + 0.5 * unit(drive.audio);
        let reach = LAMP_REACH * self.width.min(self.height) as f32;
        let ends = [abyss(0.0), abyss(1.0)].map(|c| tinted(c, rgb, 0.5));
        for &(i, glow, hot) in &self.band {
            let (x, y) = (i % self.width, i / self.width);
            let p = self.plasma(x, y);
            let mut colour = mix(ends[0], ends[1], p);
            for lamp in drive.lamps.iter() {
                let d = (x as f32 - lamp.pos[0]).hypot(y as f32 - lamp.pos[1]);
                let near = 1.0 - d / reach;
                if near > 0.0 {
                    colour = mix(colour, lamp_light(lamp.rgb), (1.6 * near).min(1.0));
                }
            }
            let a = strength * loud * (glow * (0.25 + 0.95 * p) + 0.45 * hot * (0.4 + 0.6 * p));
            let white = hot * (0.12 + 0.18 * p);
            light::blend(
                out,
                i64::from(x),
                i64::from(y),
                light::tint(colour.map(|c| c.min(0.92)), a.min(0.92), white),
            );
        }
    }

    /// Fire on the borders of people's shadows, and the embers' tails, onto the afterglow.
    fn trail(&mut self, drive: &Drive<'_>) {
        let strength = drive.strength();
        let ends = [abyss(0.0), abyss(1.0)].map(|c| tinted(c, drive.rgb(), 0.5));
        let thick = i64::from((self.height / 180).max(1));
        for k in 0..self.live.len() {
            let i = self.live[k];
            let (x, y) = (i % self.width, i / self.width);
            let p = self.plasma(x, y);
            let colour = ember_color(mix(ends[0], ends[1], p));
            let lit = light::tint(colour, strength * (0.65 + 0.35 * p), 0.15);
            for dy in -thick..=thick {
                for dx in -thick..=thick {
                    self.glow.shine(i64::from(x) + dx, i64::from(y) + dy, lit);
                }
            }
        }
        for e in &self.embers {
            let left = 1.0 - e.age / e.life.max(1e-3);
            let colour = ember_color(e.lent.unwrap_or_else(|| mix(ends[0], ends[1], left)));
            let lit = light::tint(colour, 0.6 * strength * left, 0.0);
            let x = e.x + e.sway * (e.age * 3.0 + e.phase).sin();
            self.glow.shine(x.floor() as i64, e.y.floor() as i64, lit);
        }
    }

    fn draw_embers(&self, out: &mut Rgba, drive: &Drive<'_>) {
        let strength = drive.strength();
        let ends = [abyss(0.0), abyss(1.0)].map(|c| tinted(c, drive.rgb(), 0.5));
        let size = (f64::from(self.height) / 260.0).max(0.9);
        for e in &self.embers {
            let left = 1.0 - e.age / e.life.max(1e-3);
            let x = e.x + e.sway * (e.age * 3.0 + e.phase).sin();
            let colour = ember_color(e.lent.unwrap_or_else(|| mix(ends[0], ends[1], left)));
            // They gutter as they go.
            let flicker = 0.75 + 0.25 * (e.age * 21.0 + e.phase * 3.0).sin();
            let a = (strength * left.sqrt() * flicker).min(0.92);
            let r = size * (0.5 + 0.8 * f64::from(left));
            let at = Vec2::new(f64::from(x), f64::from(e.y));
            light::radial(out, at, (r * 2.0).max(1.4), |d, _| {
                light::tint(colour, a * light::glow(d, r), EMBER_WHITE * left)
            });
        }
    }

    fn draw_gates(&self, out: &mut Rgba, drive: &Drive<'_>, t: f32) {
        let strength = drive.strength();
        let short = self.width.min(self.height) as f32;
        let beat = unit(drive.audio);
        let gold = tinted([1.0, 0.6, 0.18], drive.rgb(), 0.5);
        for g in self.gates.iter().flatten() {
            let first = tinted(abyss(g.tone), drive.rgb(), 0.5);
            let second = tinted(abyss(1.0 - g.tone), drive.rgb(), 0.5);
            gate(
                out,
                &Glimpse {
                    at: g.at,
                    r: g.size * g.open() * (1.0 + 0.06 * beat),
                    strength,
                    ring: gold,
                    arms: [first, second],
                    turn: t * g.turns,
                    flare: swell(g.age, 0.05, 0.4).max(0.6 * beat),
                },
            );
        }
        for (i, lamp) in drive.lamps.iter().enumerate() {
            let rgb = lamp_light(lamp.rgb);
            let flare = self.flare[i];
            let open = overshoot(self.held[i]);
            gate(
                out,
                &Glimpse {
                    at: lamp.pos,
                    r: LAMPS * short * open * (1.0 + 0.45 * flare + 0.06 * beat),
                    strength,
                    ring: mix(rgb, [0.92; 3], 0.22),
                    arms: [family(rgb, 0.5), family(rgb, -0.5)],
                    turn: t * if i % 2 == 0 { 1.2 } else { -1.2 },
                    flare: flare.max(0.5 * beat),
                },
            );
        }
    }
}

/// Draws one gate: a ring of sparks chasing round, and inside it a tunnel of two arms of light
/// winding down into the dark, with a point of light at its far end.
fn gate(out: &mut Rgba, g: &Glimpse) {
    if g.r < 2.0 {
        return;
    }
    let ir = 1.0 / g.r;
    let thick = (0.055 + 0.03 * g.flare).max(1.6 * ir);
    let at = Vec2::new(f64::from(g.at[0]), f64::from(g.at[1]));
    light::radial(out, at, f64::from(g.r) * 1.45, |d, o| {
        let d = d as f32 * ir;
        let angle = (o.y as f32).atan2(o.x as f32);
        // Sparks in the ring: three runs of them at their own pace, that never line up twice.
        let run = |n: f32, pace: f32| 0.5 + 0.5 * (angle * n - g.turn * pace).sin();
        let sparks = run(3.0, 4.1) * run(7.0, -5.3) + 0.55 * run(13.0, 9.7);
        let ragged = 0.03 * (angle * 9.0 - g.turn * 6.0).sin() * run(2.0, 2.3);
        let off = (d - 1.0 - ragged) / thick;
        let ring = hump(off) * (0.5 + 0.7 * sparks);
        let halo = 0.45 * hump((d - 1.0) / 0.42) * (0.6 + 0.6 * g.flare);
        let a = (ring + halo).min(0.94);
        let mut lit = light::tint(
            g.ring.map(|c| c.min(0.94)),
            g.strength * a,
            0.20 * ring.min(1.0),
        );
        if d < 1.0 {
            let depth = d.max(0.02).ln();
            // Two arms that wind, and rings that come up the tunnel.
            let arm = (2.0 * angle + 4.2 * depth - 2.6 * g.turn.abs() - g.turn).sin();
            let rung = (9.0 * depth - 5.0 * g.turn.abs()).sin();
            let k = 0.5 + 0.5 * arm;
            let body = (0.12 + 0.75 * k * k + 0.22 * rung.max(0.0)) * (0.15 + 0.85 * d);
            let heart = (-(d * d) / 0.012).exp();
            let body = (body * (0.75 + 0.5 * g.flare) + heart).min(0.94);
            let deep = light::tint(
                mix(g.arms[1], g.arms[0], k).map(|c| c.min(0.94)),
                g.strength * body * ((1.0 - d) / 0.06).min(1.0),
                (0.22 * heart).max(0.10 * k * k * k),
            );
            lit = std::array::from_fn(|c| lit[c].max(deep[c]));
        }
        lit
    });
}

#[cfg(test)]
#[path = "portals_tests.rs"]
pub(super) mod tests;

#[cfg(test)]
mod pops_and_whites_tests {
    use super::*;

    #[test]
    fn fresh_embers_are_tinted_and_capped() {
        let none = Gray::new(160, 90);
        let fields = tests::scan(160, 90, &none, &none, &none);
        let mut portals = ShadowPortals::new(&fields, 7);
        // Spawn both abyss and white-lamp-lent embers at age 0.
        portals.ember([40.0, 45.0], [0.0, 0.0], None);
        portals.ember([120.0, 45.0], [0.0, 0.0], Some([1.0, 1.0, 1.0]));
        portals.ember([80.0, 45.0], [0.0, 0.0], Some([1.0, 0.4, 0.1]));
        let lent = portals.embers[1].lent.unwrap_or([1.0; 3]);
        assert!(
            lent.iter().all(|&c| c <= EMBER_CAP + 1e-5),
            "stored lent color must be capped: {lent:?}"
        );

        let mut out = Rgba::default();
        light::begin(&mut out, 160, 90);
        let drive = Drive {
            intensity: 1.0,
            color: [1.0, 1.0, 1.0, 1.0],
            ..Drive::default()
        };
        portals.draw_embers(&mut out, &drive);
        light::finish(&mut out);

        // The abyss ember at (40, 45) must be visibly lit, tinted, and strictly below pure white.
        let abyss_px = out.get(40, 45);
        assert!(abyss_px[3] > 0, "fresh abyss ember should be drawn");
        assert_ne!((abyss_px[0], abyss_px[1], abyss_px[2]), (255, 255, 255));
        assert!(
            abyss_px[0] != abyss_px[1] || abyss_px[1] != abyss_px[2],
            "fresh abyss ember should be tinted: {abyss_px:?}"
        );
        // No ember pixel anywhere may reach pure white [255, 255, 255].
        for p in out.data.chunks_exact(4) {
            assert_ne!(
                (p[0], p[1], p[2]),
                (255, 255, 255),
                "pure white ember: {p:?}"
            );
            if p[3] > 0 {
                assert!(
                    p[0].max(p[1]).max(p[2]) <= 240,
                    "fresh ember exceeded cap: {p:?}"
                );
            }
        }
    }

    #[test]
    fn full_drive_portals_never_emit_pure_white() {
        let shadow = Gray::from_fn(160, 90, |x, y| {
            if (60..100).contains(&x) && (30..60).contains(&y) {
                255
            } else {
                0
            }
        });
        let none = Gray::new(160, 90);
        let fields = tests::scan(160, 90, &none, &none, &shadow);
        let mut portals = ShadowPortals::new(&fields, 4);
        let mut out = Rgba::default();
        for i in 0..90 {
            let d = Drive {
                intensity: 1.0,
                audio: 1.0,
                raw_beat: if i == 10 { 1.0 } else { 0.0 },
                trigger: if i == 15 { 1.0 } else { 0.0 },
                t: f64::from(i) / 30.0,
                dt: 1.0 / 30.0,
                ..Drive::default()
            };
            portals.render(&mut out, &fields, &d);
            for p in out.data.chunks_exact(4) {
                assert_ne!(
                    (p[0], p[1], p[2]),
                    (255, 255, 255),
                    "pure white pixel at frame {i}: {p:?}"
                );
            }
        }
    }
}
