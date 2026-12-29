//! Relief contours ("Living relief contours"): the wall as a glowing map of itself. Contour
//! lines ring whatever stands off the wall and spread out from every edge, each one pixel-true
//! however steep the ground (its width is worked out from how fast the height changes there,
//! the way a shader's `fwidth` does), coloured by height, deep in the valleys and hot on the
//! peaks, and shaded by a light that moves over the room.
//!
//! The land lives: the lines climb it slowly, and two low hills wander over it, bending every
//! line they pass. Each lamp raises a hill of its own under it, ringed in its own colour, and a
//! pull of its trigger sends a ring of light out from there; so does anyone standing in the
//! light. Each beat sends a pulse of light up every slope at once. Every ten to eighteen
//! seconds, on the bar when music plays, the land heaves and a great pulse climbs from the
//! lowest ground to the highest.
//!
//! On a wall with nothing on it the land is made of ranges of its own.

#![allow(clippy::unused_self)]
use super::fx_kit::{ease_in_out, swell, BigMoments};
use super::light_kit::{allowed, fits, unit, Drive, Rng};
use super::lines::{bit, dist, lamp_tone, mixed, turned, Ears};
use super::{apply_clutter_mask, Lamps, MAX_LAMPS};
use crate::image::{Gray, Rgba};
use crate::paint::light::{self, Bloom};
use crate::room_fields::{Field, RoomFields, VecField};

/// How many contour lines run from the lowest ground to the highest.
pub const LEVELS: f32 = 14.0;
/// How many levels the lines climb a second of the effect's clock.
const DRIFT: f64 = 0.11;
/// Every this many lines is an index line, drawn brighter and wider.
const INDEX_EVERY: i64 = 5;
/// Half a line's width on sharp ground, in pixels.
const HALF_WIDTH: f32 = 0.6;
/// The most a soft projector widens half a line, in pixels.
const BLUR_WIDEN: f32 = 2.0;
/// Relief under this (the scan's 0 to 1) counts as a flat wall.
const FLAT: f32 = 0.02;
/// How high the land rises along an edge beside what stands off the wall, 0 to 1, and how far
/// from the edge it falls to a third, as a share of the frame's shorter side.
const BANK: f32 = 0.42;
const BANK_REACH: f32 = 0.085;
/// How hard the shading exaggerates the slopes: a slope this many times the height rises in
/// a pixel tilts the surface 45 degrees.
const EXAGGERATE: f32 = 0.5;
/// How high and how wide a lamp's hill is, 0 to 1 and as a share of the frame's shorter side.
const HILL: f32 = 0.52;
const HILL_WIDE: f32 = 0.13;
/// The hills that wander by themselves.
const WANDER: f32 = 0.2;
const WANDER_WIDE: f32 = 0.2;
/// The least and most seconds between two heaves of the land.
const HEAVE_EVERY: (f32, f32) = (10.0, 18.0);
/// How long a great pulse takes to the top, and one on a beat, in seconds.
const GREAT_CLIMB: f32 = 2.6;
const BEAT_CLIMB: f32 = 0.95;
const MOST_PULSES: usize = 10;
/// Minimum seconds between two trigger pulses (<= 2.22/s, under D7 3 Hz).
const MIN_TRIGGER_GAP: f32 = 0.45;
/// Smoothing time constant for audio-driven contour width and glint, in seconds.
const AUDIO_TAU: f32 = 0.18;
/// Maximum white mix pushed into contour lines so highlights stay tinted.
const MAX_WHITE: f32 = 0.55;
/// Hard ceiling on output RGB channel (0..=255) so bright peaks never hit pure white.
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

/// What a [`Topography`]'s ground was made from.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Ground {
    /// The scan's relief: what stands off the wall, and banks along its edges.
    Relief,
    /// Ridges along the scan's edges, on a flat wall.
    Edges,
    /// Ranges of its own over the frame, with nothing else to go on.
    Ranges,
}

/// A round hill added to the ground this frame.
#[derive(Debug, Clone, Copy, Default)]
struct Hill {
    at: [f32; 2],
    high: f32,
    wide: f32,
}

/// Light on its way over the land.
#[derive(Debug, Clone, Copy)]
struct Pulse {
    /// Out from here, or with none up every slope at once.
    from: Option<[f32; 2]>,
    age: f32,
    climb: f32,
    strength: f32,
    rgb: Option<[f32; 3]>,
}

/// The land of a scan and what goes on over it. Made once per scan; a frame allocates nothing.
#[derive(Debug, Clone)]
pub struct Topography {
    width: u32,
    height: u32,
    /// The ground, 0 to 1.
    ground: Field,
    /// Which way the ground rises, and how steeply, per pixel.
    slope: VecField,
    /// What the ground was made from.
    from: Ground,
    /// The ground and its slope this frame, with every hill on it.
    now: Vec<f32>,
    lean: Vec<[f32; 2]>,
    /// The bell of a hill along its row and down its column.
    bell: Vec<f32>,
    /// How far each lamp's hill has risen, where, and in what colour, by its place in the list.
    raised: [(f32, [f32; 2], [f32; 3]); MAX_LAMPS],
    /// How far the hill under people has risen, and where.
    crowd: (f32, [f32; 2]),
    pulses: Vec<Pulse>,
    ears: Ears,
    moments: BigMoments,
    bloom: Bloom,
    trigger_cooldown: [f32; MAX_LAMPS],
    any_cooldown: f32,
    audio_env: f32,
    strikes: u32,
}

/// What a frame's lines are lit by.
struct Sky<'a> {
    lamps: Lamps,
    drift: f32,
    lift: f32,
    shades: [[f32; 3]; 4],
    people: Option<&'a Gray>,
    strength: f32,
    audio: f32,
    blur: bool,
}

impl Topography {
    /// The land of `fields` (see the module's notes for what it is made from), seeded with
    /// `seed`.
    #[must_use]
    pub fn new(fields: &RoomFields, seed: u32) -> Self {
        let (w, h) = (fields.width, fields.height);
        let short = w.min(h).max(1) as f32;
        let far = (w + h) as f32;
        let whole = fits(fields, w, h);
        let top = if whole { fields.relief.max() } else { 0.0 };
        let has_edges = whole && fields.edge_dt.data.iter().any(|d| *d < far);
        // Banks along the edges, a little rounded so a line never has a kink in it.
        let banks = |reach: f32| {
            let mut g = fields.edge_dt.clone();
            for v in &mut g.data {
                *v = if *v < far { (-*v / reach).exp() } else { 0.0 };
            }
            g.blurred(2)
        };
        let (ground, from) = if top >= FLAT {
            let mut g = if has_edges {
                banks(short * BANK_REACH)
            } else {
                Field::new(w, h)
            };
            // The scan's grain would make every line on a level face wander.
            let smooth = fields.relief.blurred(3);
            // Its highest faces are level: what is left of the grain up there is planed off.
            let top = (smooth.max() * 0.88).max(1e-6);
            for (v, r) in g.data.iter_mut().zip(&smooth.data) {
                // What stands off the wall, risen out of the banks round it.
                let r = unit(r / top);
                *v = 1.0 - (1.0 - r) * (1.0 - BANK * *v);
            }
            (g, Ground::Relief)
        } else if has_edges {
            (banks(short * 0.12), Ground::Edges)
        } else {
            (ranges(w, h, &mut Rng::new(seed)), Ground::Ranges)
        };
        let slope = ground.gradient();
        Self {
            width: w,
            height: h,
            now: ground.data.clone(),
            lean: slope.data.clone(),
            bell: vec![0.0; w.max(h) as usize],
            ground,
            slope,
            from,
            raised: [(0.0, [0.0; 2], [1.0; 3]); MAX_LAMPS],
            crowd: (0.0, [0.0; 2]),
            pulses: Vec::with_capacity(MOST_PULSES),
            ears: Ears::default(),
            moments: BigMoments::new(u64::from(seed) + 0x70, HEAVE_EVERY.0, HEAVE_EVERY.1),
            bloom: Bloom::default(),
            trigger_cooldown: [0.0; MAX_LAMPS],
            any_cooldown: 0.0,
            audio_env: 0.0,
            strikes: 0,
        }
    }

    /// The ground at pixel `(x, y)`, 0 to 1 (0 outside the frame).
    #[must_use]
    pub fn ground_at(&self, x: u32, y: u32) -> f32 {
        if x < self.width && y < self.height {
            self.ground.get(x, y)
        } else {
            0.0
        }
    }

    /// What the ground was made from.
    #[must_use]
    pub fn ground(&self) -> Ground {
        self.from
    }

    /// The level (in lines from the bottom, fractional) the lines have climbed by clock `t`. It
    /// comes round after as many lines as there are to an index line, so nothing jumps when it
    /// does.
    #[must_use]
    pub fn drift(t: f64) -> f32 {
        if t.is_finite() {
            (t * DRIFT).rem_euclid(INDEX_EVERY as f64) as f32
        } else {
            0.0
        }
    }

    /// Which lamps sent a ring of light out since this was last asked, cleared by asking: bit
    /// `n` is the lamp numbered `n`. What each lamp's rumble answers to.
    pub fn take_strikes(&mut self) -> u32 {
        std::mem::take(&mut self.strikes)
    }

    fn send(&mut self, pulse: Pulse) {
        if self.pulses.len() < MOST_PULSES {
            self.pulses.push(pulse);
        }
    }

    /// Moves the hills and the pulses on by `dt` seconds.
    fn step(&mut self, drive: &Drive<'_>, dt: f32) {
        let heard = self.ears.step(drive, dt);
        self.any_cooldown = (self.any_cooldown - dt).max(0.0);
        for c in &mut self.trigger_cooldown {
            *c = (*c - dt).max(0.0);
        }
        let follow = 1.0 - (-dt / AUDIO_TAU).exp();
        self.audio_env += (unit(drive.audio) - self.audio_env) * follow;
        for p in &mut self.pulses {
            p.age += dt;
        }
        self.pulses.retain(|p| p.age < p.climb * 1.5);
        let up = Pulse {
            from: None,
            age: 0.0,
            climb: GREAT_CLIMB,
            strength: 1.0,
            rgb: None,
        };
        let moment = self.moments.step(dt, drive.hit());
        let trigger_all = heard.any && heard.pulled == 0 && self.any_cooldown <= 0.0;
        if trigger_all {
            self.any_cooldown = MIN_TRIGGER_GAP;
        }
        if moment || trigger_all {
            self.send(up);
        } else if heard.beat {
            self.send(Pulse {
                climb: BEAT_CLIMB,
                strength: 0.35 + 0.65 * unit(drive.audio),
                ..up
            });
        }
        // Hills rise and sink; they never pop.
        let ease = 1.0 - (-dt * 4.0).exp();
        let lamps = drive.lamps.within(self.width, self.height);
        for i in 0..MAX_LAMPS {
            let (high, at, rgb) = &mut self.raised[i];
            if let Some(lamp) = lamps.get(i) {
                let tone = lamp_tone(lamp.rgb, drive.rgb());
                if *high < 0.02 {
                    *at = lamp.pos;
                }
                *at =
                    std::array::from_fn(|k| at[k] + (lamp.pos[k] - at[k]) * (3.0 * ease).min(1.0));
                *rgb = tone;
                let want = 1.0 + 0.45 * unit(lamp.trigger.max(lamp.held));
                *high += (want - *high) * ease;
                if heard.from(lamp.number) && self.trigger_cooldown[i] <= 0.0 {
                    self.trigger_cooldown[i] = MIN_TRIGGER_GAP;
                    self.strikes |= bit(lamp.number);
                    self.send(Pulse {
                        from: Some(lamp.pos),
                        climb: 1.3,
                        strength: 1.0,
                        rgb: Some(tone),
                        ..up
                    });
                }
            } else {
                *high += (0.0 - *high) * ease;
            }
        }
        let crowd = drive.people_at(self.width, self.height).and_then(middle);
        let (high, at) = &mut self.crowd;
        if let Some(p) = crowd {
            if *high < 0.02 {
                *at = p;
            }
            *at = std::array::from_fn(|k| at[k] + (p[k] - at[k]) * (3.0 * ease).min(1.0));
        }
        *high += (f32::from(crowd.is_some()) - *high) * ease;
    }

    /// Lays the hills on the ground: this frame's height and slope.
    fn raise(&mut self, clock: f64) {
        self.now.copy_from_slice(&self.ground.data);
        self.lean.copy_from_slice(&self.slope.data);
        let (w, h) = (self.width as f32, self.height as f32);
        let short = w.min(h);
        let t = clock % 86400.0;
        // Rhythms that never come round together, so the land is never twice the same.
        let wave = |rate: f64, from: f64| (t * rate + from).sin() as f32;
        let breath = |rate: f64| 1.0 + 0.35 * wave(rate, 0.7);
        for (k, a) in [(0.0, [0.071, 0.103]), (2.4, [0.0617, 0.0833])] {
            self.add(Hill {
                at: [
                    w * (0.5 + 0.3 * wave(a[0], k) + 0.17 * wave(a[0] * 2.7, k * 1.7)),
                    h * (0.5 + 0.28 * wave(a[1], k + 1.0) + 0.17 * wave(a[1] * 2.3, k)),
                ],
                high: WANDER * breath(a[0] * 3.1),
                wide: short * WANDER_WIDE,
            });
        }
        for (high, at, _) in self.raised {
            self.add(Hill {
                at,
                high: HILL * high,
                wide: short * HILL_WIDE,
            });
        }
        let (high, at) = self.crowd;
        self.add(Hill {
            at,
            high: 0.6 * high,
            wide: short * 0.16,
        });
    }

    /// Adds one hill to this frame's ground: a bell, cut off softly where it is all but flat.
    fn add(&mut self, hill: Hill) {
        const CUT: f32 = 0.0111;
        if hill.high < 0.004 || hill.wide <= 0.0 {
            return;
        }
        let reach = hill.wide * 3.0;
        let span = |c: f32, n: u32| {
            let from = (c - reach).clamp(0.0, n as f32) as usize;
            from..(c + reach + 1.0).clamp(0.0, n as f32) as usize
        };
        let (xs, ys) = (span(hill.at[0], self.width), span(hill.at[1], self.height));
        let two = 2.0 * hill.wide * hill.wide;
        let bell = |c: usize, mid: f32| {
            let d = c as f32 + 0.5 - mid;
            (-d * d / two).exp()
        };
        for x in xs.clone() {
            self.bell[x] = bell(x, hill.at[0]);
        }
        let row = self.width as usize;
        for y in ys {
            let down = hill.high * bell(y, hill.at[1]);
            let gy = -(y as f32 + 0.5 - hill.at[1]) * 2.0 / two;
            for x in xs.clone() {
                let k = down * self.bell[x];
                if k <= CUT * hill.high {
                    continue;
                }
                let i = y * row + x;
                self.now[i] += k - CUT * hill.high;
                let gx = -(x as f32 + 0.5 - hill.at[0]) * 2.0 / two;
                self.lean[i][0] += k * gx;
                self.lean[i][1] += k * gy;
            }
        }
    }

    /// What lights the relief at clock `t`, in pixels: the lamps in the frame, otherwise a
    /// light of its own on a slow figure of eight over the room.
    fn lamps(&self, drive: &Drive<'_>) -> Lamps {
        let lamps = drive.lamps.within(self.width, self.height);
        if !lamps.is_empty() {
            return lamps;
        }
        let (w, h) = (self.width as f32, self.height as f32);
        let t = drive.clock();
        let moving = [
            w * (0.5 + 0.4 * (t * 0.31).sin() as f32),
            h * (0.5 + 0.35 * (t * 0.23 + 1.0).sin() as f32),
        ];
        Lamps::one(moving, [1.0; 3])
    }

    /// Moves one frame on and draws it into `out` (resized to the frame), reading the clutter
    /// and the soft focus from `fields` (the same scan this was made from).
    pub fn render(&mut self, out: &mut Rgba, fields: &RoomFields, drive: &Drive<'_>) {
        let (w, h) = (self.width, self.height);
        light::begin(out, w, h);
        if w == 0 || h == 0 {
            return;
        }
        self.step(drive, drive.step());
        self.raise(drive.clock());
        let rgb = drive.rgb();
        let sky = Sky {
            lamps: self.lamps(drive),
            drift: Self::drift(drive.clock()),
            // The land heaves: every line rushes outward and sinks back.
            lift: 1.0 + 0.3 * swell(self.moments.since(), 0.9, 1.3),
            shades: [
                turned(rgb, 0.17).map(|c| c * 0.8),
                rgb,
                turned(rgb, -0.12),
                mixed(turned(rgb, -0.4), [1.0, 0.92, 0.75], 0.55),
            ],
            people: drive.people_at(w, h),
            strength: drive.strength(),
            audio: self.audio_env,
            blur: fields.blur_px.data.len() == w as usize * h as usize,
        };
        let wide = HALF_WIDTH + 0.5 * sky.audio;
        // The slopes themselves glow softly, shaded by a light going slowly round the room.
        let turn = (drive.clock() * 0.21).sin() * 2.2;
        let from = [turn.cos() as f32, turn.sin() as f32];
        let lift = w.min(h) as f32 * EXAGGERATE;
        let slopes: [[f32; 3]; 65] = std::array::from_fn(|k| {
            let step = (k as f32 / 64.0 * 3.0).min(2.999);
            let n = step as usize;
            mixed(sky.shades[n], sky.shades[n + 1], step - n as f32)
        });
        for i in 0..self.now.len() {
            let g = self.lean[i];
            let steep = LEVELS * sky.lift * g[0].hypot(g[1]);
            if steep < 1e-4 {
                // Flat ground has no contour through it.
                continue;
            }
            let shore = unit((self.now[i] - 0.03) / 0.2);
            let faced = unit(0.45 + 0.55 * lift * (g[0] * from[0] + g[1] * from[1]));
            let body = 0.24 * sky.strength * shore * unit(steep * 5.0) * faced;
            if body > 0.01 {
                let (x, y) = (i as u32 % w, i as u32 / w);
                let a = body * allowed(fields, x, y, drive.respect_clutter);
                let rgb = slopes[(unit(self.now[i]) * 64.0) as usize];
                light::blend(out, i64::from(x), i64::from(y), light::tint(rgb, a, 0.0));
            }
            let v = self.now[i] * LEVELS * sky.lift - sky.drift;
            let near = v.round();
            let index = (near as i64).rem_euclid(INDEX_EVERY) == 0;
            let blur = if sky.blur {
                fields.blur_px.data[i].clamp(0.0, 2.0 * BLUR_WIDEN) * 0.5
            } else {
                0.0
            };
            let half = wide + blur + if index { 0.5 } else { 0.0 };
            // Where lines crowd closer than they are wide they share the light, never a slab.
            let crowd = (1.0 / steep).min(1.0);
            let cover = (half + 0.5 - (v - near).abs() / steep).clamp(0.0, 1.0) * crowd;
            // Ground this level has no line, only a stain.
            let cover = cover * ((steep - 0.008) / 0.014).clamp(0.0, 1.0);
            if cover > 0.0 {
                let (x, y) = (i as u32 % w, i as u32 / w);
                let keep = allowed(fields, x, y, drive.respect_clutter);
                let lit = self.shade(&sky, i, index, cover * keep);
                light::blend(out, i64::from(x), i64::from(y), lit);
            }
        }
        self.bloom.finish(out, 1.3);
        cap_out_rgb(out);
        apply_clutter_mask(out, fields, drive.respect_clutter);
        super::fx_kit::clip_unreached(out, fields, drive.respect_clutter);
    }

    /// The light of a line at pixel `i`, which it covers by `cover`.
    fn shade(&self, sky: &Sky<'_>, i: usize, index: bool, cover: f32) -> light::Light {
        let w = self.width as usize;
        let p = [(i % w) as f32 + 0.5, (i / w) as f32 + 0.5];
        let short = self.width.min(self.height) as f32;
        let (lit, glint) = lighting(self.lean[i], short, &sky.lamps, p);
        let high = unit(self.now[i]);
        // Coloured by height: three steps from the valley to the peak.
        let step = (high * 3.0).min(2.999);
        let k = step as usize;
        let mut rgb = mixed(sky.shades[k], sky.shades[k + 1], step - k as f32);
        // Lines fade into the wall where the land runs out flat.
        let shore = unit((self.now[i] - 0.015) / 0.09);
        let mut bright = if index { 1.0 } else { 0.66 } * (0.55 + 0.45 * lit);
        let mut white = 0.45 * glint + 0.12 * sky.audio;
        for (rise, at, tone) in &self.raised {
            if *rise > 0.01 {
                let d = dist(*at, p) / (short * HILL_WIDE * 1.5);
                let own = (-d * d).exp() * rise.min(1.0);
                rgb = mixed(rgb, *tone, own * 1.6);
                bright += 0.35 * own;
            }
        }
        for pulse in &self.pulses {
            let k = pulse.strength * self.passing(pulse, high, p, short);
            if k > 0.01 {
                bright += 0.9 * k;
                if let Some(tone) = pulse.rgb {
                    rgb = mixed(rgb, tone, k * 1.4);
                }
                white = white.max(0.7 * k * k);
            }
        }
        if sky.people.is_some_and(|m| m.data[i] > 0) {
            // Someone standing in the light raises the lines they stand over.
            bright = bright.max(1.0);
            white += 0.35;
        }
        light::tint(
            rgb,
            sky.strength * unit(bright) * cover * shore,
            white.min(MAX_WHITE),
        )
    }

    /// How strongly `pulse` lights ground `high` up at `p`: full at its front, a wake behind.
    fn passing(&self, pulse: &Pulse, high: f32, p: [f32; 2], short: f32) -> f32 {
        let (behind, thick, wake) = match pulse.from {
            Some(from) => {
                let front = pulse.age / pulse.climb * short * 1.3;
                (front - dist(from, p), short * 0.07, short * 0.16)
            }
            None => (
                1.25 * ease_in_out(pulse.age / pulse.climb * 0.8) - high,
                0.045,
                0.24,
            ),
        };
        let fading = unit((1.5 - pulse.age / pulse.climb) * 2.5);
        let shape = if behind < 0.0 {
            let d = behind / thick;
            (-d * d).exp()
        } else {
            (-behind / wake).exp()
        };
        shape * fading
    }
}

/// How squarely the lamp that lights a surface leaning `g` at `p` best does, and how much of
/// its light comes straight back.
fn lighting(g: [f32; 2], short: f32, lamps: &Lamps, p: [f32; 2]) -> (f32, f32) {
    let lift = short * EXAGGERATE;
    let (nx, ny, nz) = (-g[0] * lift, -g[1] * lift, 1.0f32);
    let nl = (nx * nx + ny * ny + nz * nz).sqrt();
    let (mut lit, mut glint) = (0.0f32, 0.0f32);
    for lamp in lamps.iter() {
        let (lx, ly, lz) = (lamp.pos[0] - p[0], lamp.pos[1] - p[1], short * 0.45);
        let ll = (lx * lx + ly * ly + lz * lz).sqrt().max(1e-3);
        lit = lit.max((nx * lx + ny * ly + nz * lz) / (nl * ll));
        let (hx, hy, hz) = (lx / ll, ly / ll, lz / ll + 1.0);
        let hl = (hx * hx + hy * hy + hz * hz).sqrt().max(1e-3);
        glint = glint.max((nx * hx + ny * hy + nz * hz) / (nl * hl));
    }
    (lit, glint.powi(24))
}

/// The middle of whoever stands in the light; `None` for nobody, or no more than a speck.
fn middle(people: &Gray) -> Option<[f32; 2]> {
    let w = people.width as usize;
    let (mut n, mut x, mut y) = (0u32, 0.0f32, 0.0f32);
    for (j, row) in people.data.chunks_exact(w.max(1)).enumerate().step_by(3) {
        for (i, v) in row.iter().enumerate().step_by(3) {
            if *v > 0 {
                n += 1;
                x += i as f32;
                y += j as f32;
            }
        }
    }
    (n > 3).then(|| [x / n as f32, y / n as f32])
}

/// A land for a wall with nothing on it: ranges of round hills of every size, running out flat
/// before the border.
fn ranges(w: u32, h: u32, rng: &mut Rng) -> Field {
    let short = w.min(h) as f32;
    let hills: Vec<Hill> = (0..11)
        .map(|k| {
            let big = k < 4;
            Hill {
                at: [
                    w as f32 * (0.5 + 0.34 * rng.signed()),
                    h as f32 * (0.5 + 0.3 * rng.signed()),
                ],
                high: if big { 0.55 } else { 0.3 } * (0.7 + 0.5 * rng.unit()),
                wide: short * if big { 0.17 } else { 0.08 } * (0.7 + 0.6 * rng.unit()),
            }
        })
        .collect();
    let mut out = Field::from_fn(w, h, |x, y| {
        let p = [x as f32 + 0.5, y as f32 + 0.5];
        let one = |hill: &Hill| {
            let d = dist(p, hill.at) / hill.wide;
            hill.high * (-0.5 * d * d).exp()
        };
        hills.iter().map(one).sum()
    });
    let top = out.max().max(1e-3);
    for v in &mut out.data {
        *v /= top;
    }
    out
}

#[cfg(test)]
#[path = "topography_tests.rs"]
mod tests;
