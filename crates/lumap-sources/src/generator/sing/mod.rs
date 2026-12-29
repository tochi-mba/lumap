//! *Sing to the door*: thousands of grains of light gather into the pattern of the note that is
//! sung in the room, and burst into the next one when it changes (Chladni's figures; see
//! [`plate`] for how a note becomes a figure).
//!
//! What it plays to, first to last: the note the microphone hears ([`crate::room_note`]), when
//! somebody has said yes to that; the music that plays; and with neither, a quiet melody of its
//! own, so it is never a dead door. A held note draws its figure slowly to perfect sharpness,
//! and then a ring of light runs out over it. When the singing stops the last figure settles
//! and dims, and after a while the melody takes over until somebody sings again.
//!
//! Every grain flies on a curve that is known when it starts, so where it is depends on the
//! time alone and never on how many frames were drawn. Told nothing, the picture is a function
//! of the time ([`render`]), as every look's is. A new note costs a few milliseconds, spread
//! over a few frames, and a frame allocates nothing.
//!
//! How much light there is hardly changes, whatever the grains do, and notes come at most
//! [`FASTEST`] apart, so the picture never flashes.

mod plate;
#[doc(hidden)]
pub mod sheet;

use super::{canvas::smoothstep, hash, scratch};
use crate::bands::{band_centre, Bands};
use crate::room_note::{Ear, Told};
use crate::{room_note, AudioPulse, Frame};
use plate::{step_of, Plate};
use std::f32::consts::TAU;
use std::time::{Duration, Instant};

/// The side of the square with as many pixels as the look is drawn with: 960 by 540.
pub(super) const SIDE: u32 = 720;
/// Grains to a picture that size.
const GRAINS: f32 = 27_000.0;
/// How many of them are fine powder, which gathers where the plate moves.
const POWDER: f64 = 0.22;
/// How many grains are sent off in one frame.
const SENT_A_FRAME: usize = 9_000;

/// The melody it hums to itself, in keys, and how long each note lasts in seconds.
const MELODY: [i32; 16] = [
    57, 64, 69, 60, 72, 67, 76, 64, 81, 74, 69, 62, 79, 71, 64, 52,
];
const HUMS: f64 = 6.4;
/// How long the melody lasts. Whatever sways or glints does so a whole number of times in it.
const ROUND: f64 = HUMS * MELODY.len() as f64;
/// The least time between two figures, in seconds: under three a second whoever sings.
const FASTEST: f64 = 0.36;
/// The least time between two figures that music makes.
const MUSIC: f64 = 1.3;
/// How long music without a beat holds a figure.
const NO_BEAT: f64 = 3.2;
/// How long a pluck keeps its figure from the music and the melody.
const PLUCK_HOLDS: f64 = 3.0;
/// How long after the last note the melody takes over again.
const ALONE_AFTER: f64 = 45.0;
/// How long a note is held until the ring of light runs out over its figure, and how long
/// after a big moment.
const RINGS_AFTER: f64 = 4.2;
const RINGS_AFTER_MOMENT: f64 = 1.25;
/// A big moment asked for longer ago than this is over.
const LATE: Duration = Duration::from_secs(1);

/// The colours of the notes, low to high: embers, gold, rose, violet, ice.
const INKS: [[f32; 3]; 8] = [
    [1.0, 0.30, 0.10],
    [1.0, 0.55, 0.13],
    [1.0, 0.78, 0.30],
    [1.0, 0.42, 0.48],
    [0.86, 0.36, 1.0],
    [0.42, 0.45, 1.0],
    [0.22, 0.78, 1.0],
    [0.45, 1.0, 0.85],
];

/// The colour at `x`, `0..=1` from the lowest note to the highest.
fn ink(x: f32) -> [f32; 3] {
    let at = x.clamp(0.0, 1.0) * (INKS.len() - 1) as f32;
    let i = (at as usize).min(INKS.len() - 2);
    mix(INKS[i], INKS[i + 1], at - i as f32)
}

fn mix(a: [f32; 3], b: [f32; 3], t: f32) -> [f32; 3] {
    std::array::from_fn(|k| a[k] + (b[k] - a[k]) * t)
}

/// One grain: its flight from where it was to where it lies, and how it looks.
#[derive(Debug, Clone, Copy, Default)]
struct Grain {
    from: [f32; 2],
    over: [f32; 2],
    to: [f32; 2],
    /// Across the line it lies on, or out from the heap of powder it lies in.
    across: [f32; 2],
    /// How far across, when the figure is sharp.
    off: f32,
    starts: f64,
    takes: f32,
    ink: [f32; 3],
    was: [f32; 3],
    /// How lit its side of the ridge is.
    lit: f32,
    /// Its own share, `0..1`, for whatever differs from grain to grain.
    own: f32,
    powder: bool,
}

/// The look on one surface.
pub(super) struct Sing {
    size: (u32, u32),
    plate: Plate,
    grains: Vec<Grain>,
    /// Grains already on their way to the figure that is up.
    sent: usize,
    step: i32,
    /// When the figure changed, and how sharp the one before had become.
    turned: f64,
    sharp_before: f32,
    /// Where the burst starts, how hard it is, and the colour a controller gave it.
    origin: [f32; 2],
    kick: f32,
    given: Option<[f32; 3]>,
    rings_after: f64,
    loud: f32,
    dim: f32,
    last: Option<f64>,
    /// Since when nobody sings (`None`: nobody has yet).
    quiet: Option<f64>,
    /// The note of the melody that was hummed last.
    hummed: Option<i64>,
    held_until: f64,
    beat_was: f32,
    beats: usize,
    pluck_seen: Option<u64>,
    moment_seen: Option<Instant>,
    /// The light of the frame being drawn, and its glow, one to a block of pixels.
    light: Vec<[f32; 3]>,
    glow: Vec<[f32; 3]>,
    soft: Vec<[f32; 3]>,
}

/// Pixels to a side of a block of glow.
const BLOCK: usize = 8;

impl Sing {
    /// The look for a picture of this size, on a round plate or a rectangle, its first figure
    /// lying there already.
    pub(super) fn new(size: (u32, u32), round: bool) -> Self {
        let size = (size.0.max(2), size.1.max(2));
        let (w, h) = (size.0 as f32, size.1 as f32);
        let short = w.min(h);
        let area = w * h / (SIDE * SIDE) as f32;
        let count = ((GRAINS * area) as usize).clamp(500, 40_000);
        let grains = (0..count)
            .map(|i| Grain {
                own: hash(i as i64, 11, 3) as f32,
                powder: hash(i as i64, 5, 17) < POWDER,
                ..Grain::default()
            })
            .collect();
        let blocks = (size.0 as usize).div_ceil(BLOCK) * (size.1 as usize).div_ceil(BLOCK);
        Self {
            size,
            plate: Plate::new(w / short, h / short, round),
            grains,
            sent: 0,
            step: i32::MIN,
            turned: 0.0,
            sharp_before: 0.0,
            origin: [0.0; 2],
            kick: 1.0,
            given: None,
            rings_after: RINGS_AFTER,
            loud: 0.0,
            dim: 1.0,
            last: None,
            quiet: None,
            hummed: None,
            held_until: f64::NEG_INFINITY,
            beat_was: 0.0,
            beats: 0,
            pluck_seen: None,
            moment_seen: None,
            light: vec![[0.0; 3]; size.0 as usize * size.1 as usize],
            glow: vec![[0.0; 3]; blocks],
            soft: vec![[0.0; 3]; blocks],
        }
    }

    /// Whether it was made for a picture of this size on a plate like this.
    pub(super) fn fits(&self, size: (u32, u32), round: bool) -> bool {
        self.size == size && self.plate.round == round
    }

    /// The note it draws now, as a step of [`plate::STEPS`].
    #[cfg(test)]
    pub(super) fn step(&self) -> i32 {
        self.step
    }

    /// How sharp the figure is at `t`: the old one shivers apart, the new one draws together
    /// for as long as the note is held.
    fn sharp(&self, t: f64) -> f32 {
        let since = (t - self.turned) as f32;
        if since < 0.6 {
            self.sharp_before * (-since / 0.12).exp()
        } else {
            1.0 - (-(since - 0.6) / 1.6).exp()
        }
    }

    /// Starts the change to `step` at `t`.
    fn turn(&mut self, step: i32, t: f64) {
        // Whatever was not sent off yet goes from where it lies.
        self.sharp_before = self.sharp(t);
        let sharp = self.sharp_before;
        for i in 0..self.grains.len() {
            let (at, _) = self.place(&self.grains[i], t, sharp);
            let g = &mut self.grains[i];
            (g.from, g.to, g.over) = (at, at, at);
            (g.off, g.takes, g.starts) = (0.0, 1.0, t);
            g.was = g.ink;
        }
        self.plate.sing(step);
        (self.step, self.turned, self.sent) = (step, t, 0);
        (self.origin, self.kick, self.given) = ([0.0; 2], 1.0, None);
        self.rings_after = RINGS_AFTER;
    }

    /// Sends the next `count` grains off to the figure that is up.
    fn send(&mut self, t: f64, count: usize) {
        let step = i64::from(self.step);
        let gap = self.plate.gap;
        let reach = 0.5 * self.plate.ax.max(self.plate.ay);
        let to = (self.sent + count).min(self.grains.len());
        let mut last_good = None;
        for i in self.sent..to {
            let share = |k: i64| hash(i as i64, step * 31 + k, 7 + k) as f32;
            let g = &self.grains[i];
            let (from, own) = (g.from, g.own);
            let landed = (0..4).find_map(|k| {
                let p = self.plate.anywhere(share(k * 2), share(k * 2 + 1));
                if g.powder {
                    let (sin, cos) = (share(9) * TAU).sin_cos();
                    let heap = gap * 0.16 * share(10).sqrt();
                    self.plate.powder(p).map(|p| (p, [cos, sin], heap, 0.0))
                } else {
                    // Three shares make a bell: most of the sand lies in the middle of its line.
                    let bell = share(9) + share(10) + share(11) - 1.5;
                    self.plate
                        .sand(p)
                        .map(|(p, n, broad)| (p, n, bell * gap * 0.078 * broad, bell))
                }
            });
            let Some((to, across, off, bell)) = landed.or(last_good) else {
                continue;
            };
            last_good = Some((to, across, off, bell));
            let away = [from[0] - self.origin[0], from[1] - self.origin[1]];
            let far = away[0].hypot(away[1]).max(1e-4);
            let push = self.kick * (0.07 + 0.17 * own) / far;
            let (sin, cos) = (share(12) * TAU).sin_cos();
            let stray = 0.15 * self.kick * share(13).sqrt();
            let middle = to[0].hypot(to[1]) / reach.hypot(0.5);
            let note = if g.powder {
                (self.step + 17).rem_euclid(52)
            } else {
                self.step
            };
            let own_ink = ink(note as f32 / 51.0 + 0.10 * (middle - 0.4) + 0.05 * (own - 0.5));
            let ridge = (bell * 1.6).clamp(-1.0, 1.0);
            let lit = if g.powder {
                0.40
            } else {
                (0.72 - 0.42 * ridge * (0.6 * across[0] + 0.8 * across[1])).max(0.2)
            };
            let g = &mut self.grains[i];
            g.over = [
                0.5 * (from[0] + to[0]) + away[0] * push + stray * cos,
                0.5 * (from[1] + to[1]) + away[1] * push + stray * sin,
            ];
            (g.to, g.across, g.off, g.lit) = (to, across, off, lit);
            g.ink = match self.given {
                Some(given) if far < 0.55 => mix(own_ink, given, 0.9),
                _ => own_ink,
            };
            g.takes = 0.50 + 0.55 * own;
            g.starts = t.max(self.turned + f64::from(0.18 * far / reach));
        }
        self.sent = to;
    }

    /// Where a grain is at `t`, and how much it is in flight, `0..=1`.
    #[inline]
    fn place(&self, g: &Grain, t: f64, sharp: f32) -> ([f32; 2], f32) {
        let gone = if g.takes > 0.0 {
            (((t - g.starts) as f32) / g.takes).clamp(0.0, 1.0)
        } else {
            1.0
        };
        let left = 1.0 - gone;
        // Off with a jump, down softly.
        let e = 1.0 - left * left * left.sqrt();
        let loose = 1.0 - sharp;
        let spread = if g.powder {
            1.0 + 0.7 * loose
        } else {
            1.0 + 2.2 * loose
        };
        let mut off = g.off * spread * e;
        if self.loud > 0.01 {
            // The sand dances on a plate that is sung to loudly.
            let times = f64::from((920.0 + 720.0 * g.own).floor());
            let beat = (t / ROUND * times + f64::from(g.own) * 40.0).fract() as f32;
            off += self.loud * self.plate.gap * 0.055 * e * (beat * TAU).sin();
        }
        let (a, b, c) = (left_of(e), 2.0 * e * (1.0 - e), e * e);
        let at = std::array::from_fn(|k| {
            a * g.from[k] + b * g.over[k] + c * g.to[k] + g.across[k] * off
        });
        let fly = if gone > 0.0 { left } else { 0.0 };
        (at, fly)
    }

    /// Draws what is up at `t`, tinted with `color`.
    fn draw(&mut self, t: f64, color: [f32; 4]) -> Frame {
        self.light.fill([0.0; 3]);
        self.glow.fill([0.0; 3]);
        let (w, h) = (self.size.0 as f32, self.size.1 as f32);
        let short = w.min(h);
        let size = ((w * h).sqrt() / SIDE as f32).max(0.5);
        let sharp = self.sharp(t);
        let since = t - self.turned;
        let ring = (since > self.rings_after && self.loud > 0.02)
            .then_some((since - self.rings_after) as f32 * 1.1);
        let gain = self.dim * (0.85 + 0.3 * self.loud);
        for i in 0..self.grains.len() {
            let g = self.grains[i];
            let (p, fly) = self.place(&g, t, sharp);
            let bright = 0.45 + 0.55 * g.own * g.own.sqrt();
            let gone = if g.takes > 0.0 {
                (((t - g.starts) as f32) / g.takes).clamp(0.0, 1.0)
            } else {
                1.0
            };
            let mut light = mix(g.was, g.ink, gone);
            let times = f64::from((11.0 + 21.0 * bright).floor());
            let turn = (f64::from(g.own) * 991.0 + t / ROUND * times).fract();
            let face = (turn as f32 * TAU).cos();
            let mut glint = if face > 0.93 { face.powi(60) } else { 0.0 };
            let mut shine = bright * g.lit;
            if let Some(ring) = ring {
                let near = 1.0 - ((p[0].hypot(p[1]) - ring) / 0.09).abs();
                if near > 0.0 {
                    shine *= 1.0 + 1.1 * near;
                    glint += 0.25 * near * bright;
                }
            }
            let hot = 0.17 * fly;
            let white = [1.0, 0.97, 0.90];
            for (l, white) in light.iter_mut().zip(white) {
                *l = gain * (*l * shine * (1.0 - 0.3 * fly) + (hot + glint) * white);
            }
            let r = size * (0.95 + 0.6 * g.own) * if g.powder { 0.85 } else { 1.0 };
            let to_px = |p: [f32; 2]| [p[0] * short + 0.5 * w - 0.5, p[1] * short + 0.5 * h - 0.5];
            let at = to_px(p);
            if fly > 0.02 {
                // A streak behind it, as the eye and a film camera see it.
                let (behind, _) = self.place(&g, t - 0.03, sharp);
                let back = to_px(behind);
                for (k, much) in [(0.0, 0.72), (0.34, 0.42), (0.68, 0.22)] {
                    let q = [at[0] + (back[0] - at[0]) * k, at[1] + (back[1] - at[1]) * k];
                    self.dot(q, r, light.map(|l| l * much));
                }
            } else {
                self.dot(at, r, light);
            }
        }
        self.blur();
        self.bytes(color)
    }

    /// Adds a round grain of light `r` pixels wide from its middle at `at`.
    #[inline]
    fn dot(&mut self, at: [f32; 2], r: f32, light: [f32; 3]) {
        let (w, h) = (self.size.0 as usize, self.size.1 as usize);
        let reach = r + 0.5;
        let (left, top) = ((at[0] - reach).ceil(), (at[1] - reach).ceil());
        let (right, low) = ((at[0] + reach).floor(), (at[1] + reach).floor());
        if left < 0.0 || top < 0.0 || right >= w as f32 || low >= h as f32 {
            // On the picture's edge: the plate ends inside it, so only a flight crosses this.
            return;
        }
        for y in top as usize..=low as usize {
            let dy = y as f32 - at[1];
            for x in left as usize..=right as usize {
                let dx = x as f32 - at[0];
                let cover = (reach - (dx * dx + dy * dy).sqrt()).min(1.0);
                if cover > 0.0 {
                    let p = &mut self.light[y * w + x];
                    for (p, l) in p.iter_mut().zip(light) {
                        *p += l * cover;
                    }
                }
            }
        }
        let block =
            at[1].max(0.0) as usize / BLOCK * w.div_ceil(BLOCK) + at[0].max(0.0) as usize / BLOCK;
        let share = r * r * 3.0 / (BLOCK * BLOCK) as f32;
        for (g, l) in self.glow[block].iter_mut().zip(light) {
            *g += l * share;
        }
    }

    /// Softens the glow, twice over the blocks next to each.
    fn blur(&mut self) {
        let wide = (self.size.0 as usize).div_ceil(BLOCK);
        let tall = self.glow.len() / wide;
        for _ in 0..2 {
            for y in 0..tall {
                let rows = [y.saturating_sub(1), y, (y + 1).min(tall - 1)];
                for x in 0..wide {
                    let columns = [x.saturating_sub(1), x, (x + 1).min(wide - 1)];
                    let mut sum = [0.0; 3];
                    for row in rows {
                        for column in columns {
                            let from = self.glow[row * wide + column];
                            for (s, v) in sum.iter_mut().zip(from) {
                                *s += v;
                            }
                        }
                    }
                    self.soft[y * wide + x] = sum.map(|s| s / 9.0);
                }
            }
            std::mem::swap(&mut self.glow, &mut self.soft);
        }
        // A trace too faint to see would grey the dark: none of it.
        for g in &mut self.glow {
            *g = g.map(|v| 0.15 * (v - 0.035).max(0.0));
        }
    }

    /// The light as bytes: bright places bend towards full and never clip, black is black.
    fn bytes(&self, color: [f32; 4]) -> Frame {
        let (w, h) = (self.size.0 as usize, self.size.1 as usize);
        let wide = w.div_ceil(BLOCK);
        let tall = self.glow.len() / wide;
        let tint: [f32; 3] = std::array::from_fn(|k| color[k].clamp(0.0, 1.0) * 255.0);
        let alpha = (color[3].clamp(0.0, 1.0) * 255.0).round() as u8;
        let mut rgba = scratch::rgba();
        rgba.clear();
        rgba.resize(w * h * 4, 0);
        for (y, row) in rgba.chunks_exact_mut(w * 4).enumerate() {
            let down = ((y as f32 + 0.5) / BLOCK as f32 - 0.5).clamp(0.0, (tall - 1) as f32);
            let (up, fy) = (down as usize, down.fract());
            let next = (up + 1).min(tall - 1);
            for (x, px) in row.chunks_exact_mut(4).enumerate() {
                px[3] = alpha;
                let along = ((x as f32 + 0.5) / BLOCK as f32 - 0.5).clamp(0.0, (wide - 1) as f32);
                let (l, fx) = (along as usize, along.fract());
                let r = (l + 1).min(wide - 1);
                let own = self.light[y * w + x];
                let four = [
                    self.glow[up * wide + l],
                    self.glow[up * wide + r],
                    self.glow[next * wide + l],
                    self.glow[next * wide + r],
                ];
                for k in 0..3 {
                    let top = four[0][k] + (four[1][k] - four[0][k]) * fx;
                    let low = four[2][k] + (four[3][k] - four[2][k]) * fx;
                    let v = own[k] + top + (low - top) * fy;
                    if v > 0.0 {
                        let v = 1.25 * v;
                        // Close to 1 - exp(-v), and far cheaper.
                        let bent = 1.0 - 1.0 / (1.0 + v * (1.0 + v * (0.5 + 0.2 * v)));
                        px[k] = (bent * tint[k]).round() as u8;
                    }
                }
            }
        }
        Frame {
            width: self.size.0,
            height: self.size.1,
            rgba,
        }
    }
}

/// `(1 - e)^2`: how much of a flight's start is left in it.
#[inline]
fn left_of(e: f32) -> f32 {
    (1.0 - e) * (1.0 - e)
}

/// The key the melody hums as its `n`th note.
fn hum(n: i64) -> i32 {
    MELODY[n.rem_euclid(MELODY.len() as i64) as usize]
}

/// The look at `t` with nobody singing and nothing playing: its own melody, the same picture
/// for the same time, and the same again when the melody comes round.
pub(super) fn render(t: f64, size: (u32, u32), color: [f32; 4]) -> Frame {
    let mut look = Sing::new(size, false);
    look.begin(t);
    look.draw(t, color)
}

/// What a source keeps for the look: what it is told, where it is shown, and its grains.
#[derive(Default)]
pub(super) struct Singer {
    id: String,
    round: bool,
    pub(super) bands: Option<Bands>,
    look: Option<Box<Sing>>,
}

impl Singer {
    /// Told its source's id and whether the place it is shown in is round.
    pub(super) fn set_place(&mut self, id: &str, round: bool) {
        if self.id != id {
            self.id = id.to_string();
        }
        self.round = round;
    }

    /// The frame at `t`, on the look's own clock running at `speed`.
    pub(super) fn frame(
        &mut self,
        t: f64,
        speed: f32,
        pulse: AudioPulse,
        size: (u32, u32),
        color: [f32; 4],
    ) -> Frame {
        let round = self.round;
        if !self.look.as_ref().is_some_and(|l| l.fits(size, round)) {
            self.look = Some(Box::new(Sing::new(size, round)));
        }
        let told = room_note::told(&self.id);
        let now = Now {
            t,
            speed,
            told: &told,
            pulse: pulse.clamped(),
            bands: self.bands,
        };
        match &mut self.look {
            Some(look) => look.frame(&now, color),
            None => Frame::solid(2, 2, [0, 0, 0, 255]),
        }
    }
}

/// What the look is told each frame.
pub(super) struct Now<'a> {
    /// The look's own time, in seconds, and how fast that runs.
    pub(super) t: f64,
    pub(super) speed: f32,
    pub(super) told: &'a Told,
    /// What the music does ([`AudioPulse::QUIET`] when the look does not move with it).
    pub(super) pulse: AudioPulse,
    pub(super) bands: Option<Bands>,
}

impl Sing {
    /// The next frame of a running show.
    pub(super) fn frame(&mut self, now: &Now<'_>, color: [f32; 4]) -> Frame {
        let t = now.t;
        if self.last.is_some_and(|last| t < last) {
            // Time went back: begin again from there.
            *self = Self::new(self.size, self.plate.round);
        }
        let dt = self.last.map_or(0.0, |last| (t - last).min(0.25));
        self.last = Some(t);
        if self.step == i32::MIN {
            self.begin(t);
        }
        if self.pluck_seen.is_none() {
            // What happened before it was on the wall is over.
            self.pluck_seen = Some(now.told.pluck.map_or(0, |p| p.count));
        }
        self.follow(now, dt);
        self.answer_a_pluck(now);
        self.answer_a_moment(now, Instant::now());
        self.send(t, SENT_A_FRAME);
        self.draw(t, color)
    }

    /// Lays out what the melody shows at `t`: the note before this one, and the flight to it.
    fn begin(&mut self, t: f64) {
        let n = (t / HUMS).floor();
        let all = self.grains.len();
        self.loud = 0.18;
        for back in [1.0, 0.0] {
            let due = (n - back) * HUMS;
            self.turn(step_of(hum((n - back) as i64)), due);
            self.send(due, all);
        }
        self.hummed = Some(n as i64);
    }

    /// The least time between two figures, in the look's own time.
    fn fastest(now: &Now<'_>) -> f64 {
        FASTEST * f64::from(now.speed.abs()).max(1.0)
    }

    /// Goes with whoever leads: the singer, the music, or its own melody.
    fn follow(&mut self, now: &Now<'_>, dt: f64) {
        let t = now.t;
        let since = t - self.turned;
        let sung = now.told.note.filter(|_| now.told.ear == Ear::Open);
        let mut dim = 1.0;
        let loud;
        if let Some(note) = sung {
            self.quiet = Some(t);
            loud = 0.12 + 0.88 * note.loud;
            let step = step_of(note.key);
            if step != self.step && since >= Self::fastest(now) {
                self.turn(step, t);
            }
        } else if let Some(alone) = self.quiet.map(|at| t - at).filter(|s| *s < ALONE_AFTER) {
            // Somebody was singing: their last figure stays, settling, for a while.
            loud = 0.0;
            dim = 1.0 - 0.45 * smoothstep(3.0, 14.0, alone) as f32;
        } else if t < self.held_until {
            loud = 0.3;
        } else if now.pulse.is_quiet() {
            loud = 0.18;
            let n = (t / HUMS).floor() as i64;
            if self.hummed != Some(n) && since >= Self::fastest(now) {
                // On the melody's own beat, so a slow computer draws what a fast one does.
                let due = n as f64 * HUMS;
                self.turn(step_of(hum(n)), if t - due < 0.1 { due } else { t });
                self.hummed = Some(n);
            }
        } else {
            loud = 0.15 + 0.7 * now.pulse.env;
            self.play_along(now, since);
        }
        self.beat_was = now.pulse.beat_hit;
        let ease = |seconds: f64| (1.0 - (-dt / seconds).exp()) as f32;
        self.loud += (loud - self.loud) * ease(0.12);
        self.dim += (dim - self.dim) * ease(0.5);
    }

    /// A new figure on a beat of the music, for the strongest tones in it.
    fn play_along(&mut self, now: &Now<'_>, since: f64) {
        let beat = now.pulse.beat_hit > self.beat_was + 0.3;
        let pace = f64::from(now.speed.abs()).max(1.0);
        let due = if beat { MUSIC } else { NO_BEAT };
        if since < due * pace {
            return;
        }
        self.beats += 1;
        let strongest = now.bands.and_then(|bands| {
            // From a bass's low notes to a soprano's top ones.
            (2..=10)
                .filter(|&i| bands[i] > 0.05)
                .max_by(|&a, &b| bands[a].total_cmp(&bands[b]))
        });
        let key = strongest.map_or_else(
            || hum(self.beats as i64),
            |i| {
                const SWAY: [i32; 6] = [0, 3, -2, 5, 2, -4];
                let middle = 69.0 + 12.0 * (band_centre(i) / 440.0).log2();
                middle.round() as i32 + SWAY[self.beats % SWAY.len()]
            },
        );
        let step = step_of(key);
        self.turn(
            if step == self.step {
                (step + 5) % 52
            } else {
                step
            },
            now.t,
        );
        // When the music stops the melody goes on with its next note, not in the middle of one.
        self.hummed = Some((now.t / HUMS).floor() as i64);
    }

    /// A string plucked with a controller: the higher on the door the higher the note, and the
    /// burst runs out from there in the colour of its lamp.
    fn answer_a_pluck(&mut self, now: &Now<'_>) {
        let Some(pluck) = now.told.pluck.filter(|p| self.pluck_seen != Some(p.count)) else {
            return;
        };
        self.pluck_seen = Some(pluck.count);
        if now.t - self.turned < Self::fastest(now) {
            return;
        }
        let at = pluck.at.map(|v| {
            if v.is_finite() {
                v.clamp(0.0, 1.0)
            } else {
                0.5
            }
        });
        let step = (4.0 + 44.0 * (1.0 - at[1])).round() as i32;
        self.turn(if step == self.step { step + 1 } else { step }, now.t);
        self.origin = [(at[0] - 0.5) * self.plate.ax, (at[1] - 0.5) * self.plate.ay];
        (self.kick, self.given) = (1.35, Some(pluck.ink));
        self.loud = self.loud.max(0.7);
        self.held_until = now.t + PLUCK_HOLDS;
    }

    /// The big moment: every grain leaps up at once and falls back into the figure, and a ring
    /// of light runs out over it.
    fn answer_a_moment(&mut self, now: &Now<'_>, clock: Instant) {
        let Some(at) = now.told.moment.filter(|at| *at <= clock) else {
            return;
        };
        if self.moment_seen == Some(at) {
            return;
        }
        self.moment_seen = Some(at);
        if clock.duration_since(at) > LATE || now.t - self.turned < Self::fastest(now) {
            return;
        }
        let step = self.step;
        self.turn(step, now.t);
        self.kick = 2.6;
        self.rings_after = RINGS_AFTER_MOMENT;
        self.loud = 0.9;
        self.held_until = now.t + PLUCK_HOLDS;
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
#[path = "tests.rs"]
mod tests;
