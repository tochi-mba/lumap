//! Room wave tank: the wall becomes the surface of a tank of water, lit from within. Waves
//! spread from drops, from the beat (at the room's corners, rail ends and peaks), from every
//! located lamp and from people moving through the light; they bounce off the room's real edges
//! and ledges, which flare where a wave strikes them, slow down over what stands proud of the
//! wall (and so bend round it), and die away in the patches the projector's light never reached.
//! Still water is true black.
//!
//! Every fifteen to twenty-odd seconds (on the bar, with music) a wave closes in from a wide
//! ring onto one place, piles up there and bursts back out. A lamp stirs the water in its own
//! colour, each in a pattern of its own (rings, a spiral, a double spiral, a spiral the other
//! way), its trigger is a splash, and that splash is felt by the other lamps when it gets there.
//!
//! The wave equation is solved on a grid at most [`GRID_W`] cells across, once for each of red,
//! green and blue, so waves carry the colour of what made them and add up where they cross. An
//! edge takes a share of a wave and the finest ripples die first, so what has bounced for a
//! while is calm water and not a scribble. The scheme is the explicit leapfrog finite-difference one; the square of the
//! Courant number stays under the two-dimensional limit of one half, so it is stable. Edges and
//! ledges are walls (the water is held still there: a hard reflection); the unreached patches
//! and the frame's rim are a sponge.

use super::fx_kit::BigMoments;
use super::nature::{share, Drive};
use super::nature_kit::{bit, lamp_tone, turned, Pulls};
use super::MAX_LAMPS;
use crate::image::{Gray, Rgba};
use crate::paint::light::{self, Bloom};
use crate::physics::rng::Rng;
use crate::room_fields::RoomFields;
use std::f32::consts::{PI, TAU};

/// The most cells across the grid.
pub const GRID_W: u32 = 320;
/// The Courant number on open, flat wall: this much of a cell a step.
const COURANT: f32 = 0.63;
/// How much slower waves run over the highest relief, as a share.
const RELIEF_SLOW: f32 = 0.5;
/// Simulation steps a second.
const STEPS_PER_SECOND: f32 = 90.0;
/// The most steps one frame takes, so a slow frame never takes long.
const MAX_STEPS: usize = 6;
/// What a step takes of the water's height on open wall...
const DAMP_OPEN: f32 = 0.008;
/// ...right beside a wall...
const DAMP_WALL: f32 = 0.05;
/// ...in an unreached patch...
const DAMP_SHADOW: f32 = 0.08;
/// ...and at most in the sponge round the frame's rim.
const DAMP_RIM: f32 = 0.12;
/// How much of its neighbours' height a cell takes on each frame: it calms the finest ripples.
const CALM: f32 = 0.12;
/// How many cells deep the rim's sponge is.
const RIM: usize = 6;
/// The water never stands higher or lower than this.
const CLAMP: f32 = 3.0;
/// Water that shines less than this is mostly left dark.
const FAINT: f32 = 0.22;
/// The most places the beat drops water.
const BEAT_SPOTS: usize = 32;
/// The most drops ringing at once.
const RINGS: usize = 48;
/// The least and most seconds between two closing waves, and how wide one starts, in cells.
const CLOSING_EVERY: (f32, f32) = (14.0, 21.0);
const CLOSING_WIDE: [f32; 2] = [62.0, 38.0];
/// How long an edge a wave struck glows, in seconds.
const STRUCK: f32 = 0.4;
/// The most splashes on their way to a lamp.
const FELT: usize = 64;
/// Seconds over which a closing wave builds up (at least 1/3 s for D7 photosafety).
const CLOSING_RISE: f32 = 0.45;
/// Minimum seconds between two trigger splashes or beat bumps (<= 2.22/s, under D7 3 Hz).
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

/// A closing wave ramping smoothly in over [`CLOSING_RISE`] seconds.
#[derive(Debug, Clone, Copy)]
struct Closing {
    at: [f32; 2],
    tones: [[f32; 3]; 2],
    age: f32,
    done: f32,
}

/// A drop that rings: the water under it is held to a swell for a few beats of its own.
#[derive(Debug, Clone, Copy)]
struct Ring {
    /// Where, in cells.
    at: [f32; 2],
    rgb: [f32; 3],
    amp: f32,
    /// Swells a second.
    hz: f32,
    /// Seconds since it fell; under 0 for one that has yet to.
    age: f32,
}

/// The Room wave tank simulation.
#[derive(Debug, Clone)]
pub struct AcousticRipples {
    width: u32,
    height: u32,
    gw: usize,
    gh: usize,
    /// Source pixels to a cell.
    scale: f32,
    /// The water's height in red, green and blue, now and a step ago.
    u: [Vec<f32>; 3],
    prev: [Vec<f32>; 3],
    /// The squared Courant number of every cell.
    c2: Vec<f32>,
    /// What a step keeps of every cell's height: nothing in a wall.
    keep: Vec<f32>,
    /// The walls.
    solid: Vec<bool>,
    /// Who stood over each cell last frame, and the push their moving gives.
    people_was: Vec<bool>,
    push: Vec<f32>,
    spare: Vec<f32>,
    /// Whether anybody was in the light last frame.
    peopled: bool,
    /// The walls' cells that show, and how each glows.
    struck: Vec<(u32, [f32; 3])>,
    /// The pixels of the walls: which, which of `struck` it shows, and how much of it.
    edges: Vec<(u32, u32, f32)>,
    /// Each column of the frame: its cell to the left and how far past it, for drawing.
    cols: Vec<(usize, f32)>,
    /// Each row of the frame: its cell above and how far past it.
    rows: Vec<(usize, f32)>,
    /// The light of every cell, and of one row of pixels between two rows of them.
    lit: Vec<[f32; 4]>,
    row: Vec<[f32; 4]>,
    spots: Vec<[f32; 2]>,
    rings: Vec<Ring>,
    /// Splashes on their way to a lamp: when they get there, and its bit.
    felt: Vec<(f32, u32)>,
    touched: u32,
    pulls: Pulls,
    trigger_cooldown: [f32; MAX_LAMPS],
    lamp_glow: [f32; MAX_LAMPS],
    beat_cooldown: f32,
    audio_level: f32,
    closing: Option<Closing>,
    moments: BigMoments,
    bloom: Bloom,
    /// The tint, as last drawn: what the drops are made of.
    tint: [f32; 3],
    rng: Rng,
    time: f32,
    drop_owed: f32,
    /// Until the next stone skips across.
    stone_in: f32,
    beat_was: f32,
    cursor: usize,
    steps_taken: usize,
}

/// Where a pixel centre falls between the cell centres of a grid of `n` cells, `scale`
/// pixels each: the cell before it and how far past that cell's centre.
fn between(pixel: u32, scale: f32, n: usize) -> (usize, f32) {
    let g = ((pixel as f32 + 0.5) / scale - 0.5).max(0.0);
    let i = (g.floor() as usize).min(n.saturating_sub(1));
    (i, (g - i as f32).clamp(0.0, 1.0))
}

/// Prefers `structural_edge_dt` when populated so flat posters do not reflect waves.
fn barrier_dt(fields: &RoomFields) -> &crate::room_fields::Field {
    let n = fields.width as usize * fields.height as usize;
    if n > 0 && fields.structural_edge_dt.data.len() == n {
        &fields.structural_edge_dt
    } else {
        &fields.edge_dt
    }
}

/// The walls of a grid `gw` by `gh`: cells a structural edge, geometric crease, or level rail
/// runs through.
fn walls(fields: &RoomFields, gw: usize, gh: usize, scale: f32) -> Vec<bool> {
    let wall = scale * 0.5 + 0.5;
    let dt = barrier_dt(fields);
    let mut solid: Vec<bool> = (0..gw * gh)
        .map(|i| {
            let p = centre(i, gw, scale);
            let on_struct = !dt.data.is_empty() && dt.sample(p[0], p[1]) < wall;
            let on_crease =
                !fields.crease_dt.data.is_empty() && fields.crease_dt.sample(p[0], p[1]) < wall;
            on_struct || on_crease
        })
        .collect();
    for rail in fields.anchors.rails().filter(|r| r.is_level()) {
        let cells = (rail.length() / scale * 2.0).ceil().max(1.0) as usize;
        for k in 0..=cells {
            let p = rail.at(k as f32 / cells as f32);
            let (x, y) = ((p[0] / scale) as usize, (p[1] / scale) as usize);
            if x < gw && y < gh {
                solid[y * gw + x] = true;
            }
        }
    }
    solid
}

/// The middle of cell `i`, in pixels.
fn centre(i: usize, gw: usize, scale: f32) -> [f32; 2] {
    [
        ((i % gw) as f32 + 0.5) * scale,
        ((i / gw) as f32 + 0.5) * scale,
    ]
}

/// The pixels of the room's edges and level rails, each with the wall's cell it shows.
type Edges = (Vec<(u32, [f32; 3])>, Vec<(u32, u32, f32)>);

fn edges_of(fields: &RoomFields, solid: &[bool], gw: usize, gh: usize, scale: f32) -> Edges {
    const NONE: u32 = u32::MAX;
    let (w, h) = (fields.width as usize, fields.height as usize);
    let mut cover = vec![0.0f32; w * h];
    let dt = barrier_dt(fields);
    if dt.data.len() == w * h {
        for (c, d) in cover.iter_mut().zip(&dt.data) {
            *c = share(1.7 - d);
        }
    }
    if fields.crease_dt.data.len() == w * h {
        for (c, d) in cover.iter_mut().zip(&fields.crease_dt.data) {
            *c = (*c).max(share(1.7 - d));
        }
    }
    for rail in fields.anchors.rails().filter(|r| r.is_level()) {
        let n = rail.length().ceil().max(1.0) as usize;
        for k in 0..=n {
            let p = rail.at(k as f32 / n as f32);
            let (x, y) = (p[0] as usize, p[1] as usize);
            if x < w && y < h {
                cover[y * w + x] = 1.0;
            }
        }
    }
    let mut index = vec![NONE; solid.len()];
    let (mut struck, mut edges) = (Vec::new(), Vec::new());
    for (i, k) in cover.into_iter().enumerate().filter(|(_, k)| *k > 0.0) {
        let cell = |v: usize, n: usize| (((v as f32 + 0.5) / scale) as usize).min(n - 1);
        let c = cell(i / w, gh) * gw + cell(i % w, gw);
        if index[c] == NONE {
            index[c] = struck.len() as u32;
            struck.push((c as u32, [0.0; 3]));
        }
        edges.push((i as u32, index[c], k));
    }
    (struck, edges)
}

impl AcousticRipples {
    /// Still water over `fields`, with its walls, its depths and its sponge worked out.
    #[must_use]
    pub fn new(fields: &RoomFields, seed: u64) -> Self {
        let (w, h) = (fields.width.max(1), fields.height.max(1));
        let gw = w.min(GRID_W) as usize;
        let scale = w as f32 / gw as f32;
        let gh = ((h as f32 / scale).round() as usize).max(1);
        let n = gw * gh;
        let solid = walls(fields, gw, gh, scale);
        let c2 = (0..n)
            .map(|i| {
                let p = centre(i, gw, scale);
                let c = COURANT * (1.0 - RELIEF_SLOW * share(fields.relief.sample(p[0], p[1])));
                c * c
            })
            .collect();
        let keep = (0..n)
            .map(|i| {
                let (x, y) = (i % gw, i / gw);
                let rim = x.min(y).min(gw - 1 - x).min(gh - 1 - y);
                let p = centre(i, gw, scale);
                let mut sigma = DAMP_OPEN;
                if fields.unreached_mask.sample(p[0], p[1]) >= 0.5 {
                    sigma = sigma.max(DAMP_SHADOW);
                }
                let beside = [i.wrapping_sub(1), i + 1, i.wrapping_sub(gw), i + gw];
                if beside.iter().any(|j| solid.get(*j) == Some(&true)) {
                    sigma = sigma.max(DAMP_WALL);
                }
                if rim < RIM {
                    sigma = sigma.max(DAMP_RIM * (RIM - rim) as f32 / RIM as f32);
                }
                if solid[i] {
                    0.0
                } else {
                    1.0 - sigma
                }
            })
            .collect();
        let (struck, edges) = edges_of(fields, &solid, gw, gh, scale);
        let field = || std::array::from_fn(|_| vec![0.0; n]);
        Self {
            width: w,
            height: h,
            gw,
            gh,
            scale,
            u: field(),
            prev: field(),
            c2,
            keep,
            solid,
            people_was: vec![false; n],
            push: vec![0.0; n],
            spare: vec![0.0; n],
            peopled: false,
            struck,
            edges,
            cols: (0..w).map(|x| between(x, scale, gw)).collect(),
            rows: (0..h).map(|y| between(y, scale, gh)).collect(),
            lit: vec![[0.0; 4]; n],
            row: vec![[0.0; 4]; gw],
            spots: fields.anchors.points().take(BEAT_SPOTS).collect(),
            rings: Vec::with_capacity(RINGS),
            felt: Vec::with_capacity(FELT),
            touched: 0,
            pulls: Pulls::default(),
            trigger_cooldown: [0.0; MAX_LAMPS],
            lamp_glow: [0.0; MAX_LAMPS],
            beat_cooldown: 0.0,
            audio_level: 0.0,
            closing: None,
            moments: BigMoments::new(seed, CLOSING_EVERY.0, CLOSING_EVERY.1),
            bloom: Bloom::default(),
            tint: [1.0; 3],
            rng: Rng::new(seed),
            time: 0.0,
            // The first drop falls a third of a second in.
            drop_owed: 0.6,
            stone_in: 5.0,
            beat_was: 0.0,
            cursor: 0,
            steps_taken: 0,
        }
    }

    /// Drops white water at `p` (source pixels): a round bump `amp` high, still at first.
    pub fn drop_at(&mut self, p: [f32; 2], amp: f32) {
        if p[0].is_finite() && p[1].is_finite() && amp.is_finite() {
            let at = [p[0] / self.scale - 0.5, p[1] / self.scale - 0.5];
            self.bump(at, amp, [1.0; 3]);
        }
    }

    /// Calls `f(cell, distance)` for the open cells within `reach` cells of `at` (in cells).
    fn round(&self, at: [f32; 2], reach: f32, mut f: impl FnMut(usize, [f32; 2])) {
        let span = |c: f32, n: usize| {
            let from = (c - reach).ceil().max(0.0) as usize;
            let to = ((c + reach).floor() + 1.0).clamp(0.0, n as f32) as usize;
            from..to
        };
        for y in span(at[1], self.gh) {
            for x in span(at[0], self.gw) {
                let i = y * self.gw + x;
                if !self.solid[i] {
                    f(i, [x as f32 - at[0], y as f32 - at[1]]);
                }
            }
        }
    }

    /// Raises a round bump `amp` high in the colour `rgb` at `at` (in cells).
    fn bump(&mut self, at: [f32; 2], amp: f32, rgb: [f32; 3]) {
        let (mut u, mut prev) = (std::mem::take(&mut self.u), std::mem::take(&mut self.prev));
        self.round(at, 9.0, |i, d| {
            let high = amp * (-(d[0] * d[0] + d[1] * d[1]) / 10.0).exp();
            for c in 0..3 {
                for field in [&mut u[c][i], &mut prev[c][i]] {
                    *field = (*field + high * rgb[c]).clamp(-CLAMP, CLAMP);
                }
            }
        });
        (self.u, self.prev) = (u, prev);
    }

    /// Moves the water on by `dt` seconds.
    pub fn step(&mut self, drive: &Drive<'_>, dt: f32) {
        self.steps_taken = 0;
        if !dt.is_finite() || dt <= 0.0 {
            return;
        }
        let dt = dt.min(0.1);
        let smooth = (3.0 * dt).min(1.0);
        self.audio_level += (share(drive.audio) - self.audio_level) * smooth;
        self.beat_cooldown = (self.beat_cooldown - dt).max(0.0);
        for (i, glow) in self.lamp_glow.iter_mut().enumerate() {
            let target = drive
                .lamps
                .iter()
                .filter(|l| usize::from(l.number) % MAX_LAMPS == i)
                .map(|l| share(l.trigger))
                .fold(0.0, f32::max);
            *glow += (target - *glow) * smooth;
        }
        self.drops(drive, dt);
        self.beat(drive);
        self.pulled(drive, dt);
        if self.moments.step(dt, drive.hit()) {
            self.close_in(drive);
        }
        self.step_closing(dt);
        self.people(drive.people);
        let steps = ((dt * STEPS_PER_SECOND).round() as usize).clamp(1, MAX_STEPS);
        for _ in 0..steps {
            self.time += 1.0 / STEPS_PER_SECOND;
            self.stir(drive);
            for (u, prev) in self.u.iter().zip(&mut self.prev) {
                leapfrog(u, prev, (&self.c2, &self.keep), (self.gw, self.gh));
            }
            std::mem::swap(&mut self.u, &mut self.prev);
        }
        for field in self.u.iter_mut().chain(&mut self.prev) {
            calm(field, &mut self.spare, &self.solid, self.gw);
        }
        self.strike(dt);
        self.steps_taken = steps;
    }

    /// One of the colours that go with the tint: itself, one toward green, one toward violet.
    fn tone(&mut self) -> [f32; 3] {
        let turn = [0.0, -0.09, 0.0, 0.13][(self.rng.next_u64() % 4) as usize];
        turned(self.tint, turn)
    }

    /// A drop that rings, `amp` high, falling at `p` (source pixels) `later` seconds from now.
    fn ring(&mut self, p: [f32; 2], amp: f32, rgb: [f32; 3], later: f32) {
        if self.rings.len() < RINGS {
            self.rings.push(Ring {
                at: [p[0] / self.scale - 0.5, p[1] / self.scale - 0.5],
                rgb,
                amp,
                hz: 2.1 + 3.6 * (self.rng.unit() as f32).powi(2),
                age: -later,
            });
        }
    }

    /// Somewhere in the frame.
    fn somewhere(&mut self) -> [f32; 2] {
        [
            (0.08 + 0.84 * self.rng.unit() as f32) * self.width as f32,
            (0.08 + 0.84 * self.rng.unit() as f32) * self.height as f32,
        ]
    }

    /// Raindrops now and then, and every so often a stone that skips across.
    fn drops(&mut self, drive: &Drive<'_>, dt: f32) {
        let s = drive.strength();
        self.drop_owed = (self.drop_owed + 2.0 * s * (1.0 + share(drive.audio)) * dt).min(4.0);
        while self.drop_owed >= 1.0 {
            // Uneven, as drops are.
            self.drop_owed -= 0.5 + self.rng.unit() as f32;
            let (p, rgb) = (self.somewhere(), self.tone());
            let amp = (0.6 + 0.7 * self.rng.unit() as f32) * (0.6 + 0.4 * s);
            self.ring(p, amp, rgb, 0.0);
        }
        self.stone_in -= dt * s;
        if self.stone_in <= 0.0 {
            self.stone_in = 6.0 + 5.0 * self.rng.unit() as f32;
            let (mut p, rgb) = (self.somewhere(), self.tone());
            let side = if p[0] < 0.5 * self.width as f32 {
                1.0
            } else {
                -1.0
            };
            let mut hop = 0.17 * self.width as f32;
            let slope = (self.rng.unit() as f32 - 0.5) * 0.5;
            let mut later = 0.0;
            for k in 0..5 {
                self.ring(p, 1.3 - 0.18 * k as f32, rgb, later);
                p = [p[0] + side * hop, p[1] + slope * hop];
                later += 0.12 + 0.0009 * hop * 360.0 / self.height as f32;
                hop *= 0.78;
            }
        }
    }

    /// A drop on the beat at the next of the room's places, and one across the room from it.
    fn beat(&mut self, drive: &Drive<'_>) {
        if drive.hit() > 0.6 && self.beat_was <= 0.6 && self.beat_cooldown <= 0.0 {
            self.beat_cooldown = MIN_TRIGGER_GAP;
            let size = 0.9 + 1.7 * share(drive.beat);
            let p = if self.spots.is_empty() {
                self.somewhere()
            } else {
                self.cursor = (self.cursor + 1) % self.spots.len();
                self.spots[self.cursor]
            };
            let rgb = self.tone();
            // Beside the edge the place is on, where there is water.
            let open = [p[0], p[1] - 4.0 * self.scale];
            let at = [open[0] / self.scale - 0.5, open[1] / self.scale - 0.5];
            self.bump(at, size, rgb);
            self.ring(open, 0.7 * size, rgb, 0.0);
            let across = [self.width as f32 - p[0], self.height as f32 - p[1]];
            let rgb = self.tone();
            self.ring(across, 0.55 * size, rgb, 0.0);
        }
        self.beat_was = drive.hit();
    }

    /// A pulled trigger is a splash; the other lamps feel it when it gets there.
    fn pulled(&mut self, drive: &Drive<'_>, dt: f32) {
        let now = self.time;
        let touched = &mut self.touched;
        self.felt.retain(|(when, who)| {
            if *when <= now {
                *touched |= who;
            }
            *when > now
        });
        let pulled = self.pulls.step(&drive.lamps);
        for c in &mut self.trigger_cooldown {
            *c = (*c - dt).max(0.0);
        }
        for (i, lamp) in drive.lamps.iter().enumerate().filter(|(i, _)| pulled[*i]) {
            let n = usize::from(lamp.number) % MAX_LAMPS;
            if self.trigger_cooldown[n] > 0.0 {
                continue;
            }
            self.trigger_cooldown[n] = MIN_TRIGGER_GAP;
            let at = [
                lamp.pos[0] / self.scale - 0.5,
                lamp.pos[1] / self.scale - 0.5,
            ];
            let rgb = lamp_tone(lamp);
            self.bump(at, 2.6, rgb);
            self.ring(lamp.pos, 1.8, rgb, dt);
            self.touched |= bit(lamp);
            for (_, other) in drive.lamps.iter().enumerate().filter(|(j, _)| *j != i) {
                let far = (other.pos[0] - lamp.pos[0]).hypot(other.pos[1] - lamp.pos[1]);
                let takes = far / self.scale / (COURANT * STEPS_PER_SECOND);
                if self.felt.len() < FELT {
                    self.felt.push((now + takes, bit(other)));
                }
            }
        }
    }

    /// The big moment: two rings that close in on one place, one after the other.
    fn close_in(&mut self, drive: &Drive<'_>) {
        let turn = self.rng.next_u64() as usize;
        let lamp = drive.lamps.whose_turn(turn % drive.lamps.len().max(1));
        let p = lamp.map_or_else(
            || {
                let (w, h) = (self.width as f32, self.height as f32);
                let (a, b) = (self.rng.unit() as f32, self.rng.unit() as f32);
                [w * (0.3 + 0.4 * a), h * (0.35 + 0.3 * b)]
            },
            |l| l.pos,
        );
        let at = [p[0] / self.scale - 0.5, p[1] / self.scale - 0.5];
        let own = lamp.map_or(self.tint, lamp_tone);
        let tones = [own, turned(own, 0.13)];
        self.closing = Some(Closing {
            at,
            tones,
            age: 0.0,
            done: 0.0,
        });
        if let Some(lamp) = lamp {
            let takes = CLOSING_WIDE[0] / (COURANT * STEPS_PER_SECOND);
            if self.felt.len() < FELT {
                self.felt.push((self.time + takes, bit(lamp)));
            }
        }
    }

    /// Feeds the active closing wave smoothly into the grid over [`CLOSING_RISE`] seconds.
    fn step_closing(&mut self, dt: f32) {
        let Some(mut c) = self.closing else {
            return;
        };
        c.age += dt;
        let t = share(c.age / CLOSING_RISE);
        let eased = t * t * (3.0 - 2.0 * t);
        let delta = (eased - c.done).max(0.0);
        c.done = eased;
        if delta > 0.0 {
            let (mut u, mut prev) = (std::mem::take(&mut self.u), std::mem::take(&mut self.prev));
            for (wide, rgb) in CLOSING_WIDE.into_iter().zip(c.tones) {
                self.round(c.at, wide + 6.0, |i, d| {
                    let off = d[0].hypot(d[1]) - wide;
                    let high = 1.15 * delta * (-off * off / 5.0).exp();
                    if high > 0.005 {
                        for ch in 0..3 {
                            for field in [&mut u[ch][i], &mut prev[ch][i]] {
                                *field = (*field + high * rgb[ch]).clamp(-CLAMP, CLAMP);
                            }
                        }
                    }
                });
            }
            (self.u, self.prev) = (u, prev);
        }
        self.closing = if t >= 1.0 { None } else { Some(c) };
    }

    /// People stepping into or out of the light push the water, softly round their outline.
    fn people(&mut self, people: &Gray) {
        let (w, h) = (self.width as usize, self.height as usize);
        let there = people.width as usize == w
            && people.data.len() == w * h
            && people.data.iter().any(|v| *v > 0);
        if !there && !self.peopled {
            return;
        }
        self.peopled = there;
        let mut moved = false;
        for i in 0..self.push.len() {
            let [x, y] = centre(i, self.gw, self.scale);
            let (x, y) = ((x as usize).min(w - 1), (y as usize).min(h - 1));
            let here = there && people.data[y * w + x] > 0;
            // A push of the water's height, not its speed: a speed given to a whole shadow's
            // worth of cells would carry on rising.
            self.push[i] = match (here, self.people_was[i]) {
                (true, false) => 0.55,
                (false, true) => -0.4,
                _ => 0.0,
            };
            moved |= here != self.people_was[i];
            self.people_was[i] = here;
        }
        if !moved {
            return;
        }
        soften(&mut self.push, &mut self.spare, self.gw);
        soften(&mut self.push, &mut self.spare, self.gw);
        for c in 0..3 {
            for (i, push) in self.push.iter().enumerate() {
                if *push != 0.0 && !self.solid[i] {
                    let by = push * self.tint[c];
                    self.u[c][i] = (self.u[c][i] + by).clamp(-CLAMP, CLAMP);
                    self.prev[c][i] = (self.prev[c][i] + by).clamp(-CLAMP, CLAMP);
                }
            }
        }
    }

    /// Holds the water under each ringing drop and round each lamp to its swell: a driven
    /// source, so it never builds up past its height.
    fn stir(&mut self, drive: &Drive<'_>) {
        let (mut u, mut rings) = (std::mem::take(&mut self.u), std::mem::take(&mut self.rings));
        let mut hold = |i: usize, grip: f32, high: f32, rgb: [f32; 3]| {
            for c in 0..3 {
                let v = &mut u[c][i];
                *v = (*v + (high * rgb[c] - *v) * grip).clamp(-CLAMP, CLAMP);
            }
        };
        for ring in &mut rings {
            ring.age += 1.0 / STEPS_PER_SECOND;
            if ring.age < 0.0 {
                continue;
            }
            let along = share(ring.age * ring.hz / 3.0);
            let high = ring.amp * (TAU * ring.hz * ring.age).sin() * (PI * along).sin();
            // A slow drop is a big one, and makes wide waves.
            let wide = 8.0 / ring.hz;
            self.round(ring.at, 2.2 * wide, |i, d| {
                let near = (-(d[0] * d[0] + d[1] * d[1]) / (wide * wide)).exp();
                hold(i, 0.5 * near, high, ring.rgb);
            });
        }
        rings.retain(|r| r.age * r.hz < 3.0);
        let loud = 0.35 * self.audio_level;
        for lamp in drive.lamps.iter() {
            let n = usize::from(lamp.number) % MAX_LAMPS;
            // Rings, a spiral of one arm, one of two, and one that turns the other way.
            let arms = [0.0, 1.0, 2.0, -1.0][n % 4];
            let hz = 2.3 + 0.3 * (n % 5) as f32;
            let wide = 1.5 + 2.0 * f32::abs(arms);
            let amp = 0.5 + 0.9 * self.lamp_glow[n] + loud;
            let at = [
                lamp.pos[0] / self.scale - 0.5,
                lamp.pos[1] / self.scale - 0.5,
            ];
            let (rgb, turn) = (lamp_tone(lamp), TAU * hz * self.time);
            self.round(at, wide + 2.0, |i, d| {
                let off = d[0].hypot(d[1]) - wide * arms.abs().min(1.0);
                let angle = if arms == 0.0 {
                    0.0
                } else {
                    arms * d[1].atan2(d[0])
                };
                let near = (-off * off / 2.5).exp();
                hold(i, 0.6 * near, amp * (turn - angle).sin(), rgb);
            });
        }
        self.u = u;
        self.rings = rings;
    }

    /// The walls glow where the water beside them moves, and cool.
    fn strike(&mut self, dt: f32) {
        let cool = (-dt / STRUCK).exp();
        let (gw, n) = (self.gw, self.solid.len());
        for (cell, heat) in &mut self.struck {
            let i = *cell as usize;
            // Two cells out on every side: a wall is up to three cells thick.
            let beside = [i.wrapping_sub(2), i + 2, i.wrapping_sub(2 * gw), i + 2 * gw];
            for (c, h) in heat.iter_mut().enumerate() {
                let hit = beside
                    .iter()
                    .filter(|j| **j < n)
                    .fold(0.0f32, |m, j| m.max(self.u[c][*j].abs()));
                *h = (*h * cool).max((hit - 0.02) * 2.6);
            }
        }
    }

    /// Draws the water in `color` onto true black: still water is clear. The waves are drawn in
    /// the colours they were made with; `color` is what new ones are made of, and how opaque.
    pub fn render(&mut self, out: &mut Rgba, color: [f32; 4], drive: &Drive<'_>) {
        light::begin(out, self.width, self.height);
        let (rgb, alpha) = light::split(color);
        self.tint = rgb;
        let alpha = alpha * (0.45 + 0.55 * drive.strength());
        self.shine(alpha);
        self.lay(out);
        for (pixel, struck, cover) in &self.edges {
            let heat = self.struck[*struck as usize].1;
            let top = heat[0].max(heat[1]).max(heat[2]);
            if top <= 0.01 {
                continue;
            }
            let k = alpha * cover * share(top);
            let lit = light::tint(heat.map(|h| h / top), k, 0.55 * share(top - 0.35));
            let (x, y) = (pixel % self.width, pixel / self.width);
            light::add(out, i64::from(x), i64::from(y), lit);
        }
        self.bloom.finish(out, 0.9);
        cap_out_rgb(out);
        super::fx_kit::clip_unreached(out, drive.fields, drive.respect_clutter);
    }

    /// The light of every cell: a soft glow in the crests, a bright line where the water bends
    /// the light together (as on the floor of a pool), and a glint on the side of a wave that
    /// faces a light which wanders round.
    fn shine(&mut self, alpha: f32) {
        let (gw, gh) = (self.gw, self.gh);
        let (sun_y, sun_x) = (self.time * 0.11).sin_cos();
        for y in 0..gh {
            let (up, down) = (y.saturating_sub(1) * gw, (y + 1).min(gh - 1) * gw);
            let row = y * gw;
            for x in 0..gw {
                let (left, right) = (x.saturating_sub(1), (x + 1).min(gw - 1));
                let mut lit = [0.0f32; 4];
                let mut slope = [0.0f32; 2];
                for (c, u) in self.u.iter().enumerate() {
                    let v = u[row + x];
                    let (l, r) = (u[row + left], u[row + right]);
                    let (t, b) = (u[up + x], u[down + x]);
                    let bend = 4.0 * v - l - r - t - b;
                    lit[c] = 1.7 * v.max(0.0) + 5.0 * bend.max(0.0);
                    slope = [slope[0] + r - l, slope[1] + b - t];
                }
                let glint = (slope[0] * sun_x + slope[1] * sun_y).max(0.0);
                let glint = (0.55 * glint * glint).min(1.0);
                // Faint water stays dark, and bright water keeps its hue: all three colours are
                // held back by the same share.
                let top = lit[0].max(lit[1]).max(lit[2]);
                let quiet = top / (top + FAINT);
                let held = quiet / (top + glint + 0.75);
                for v in &mut lit[..3] {
                    *v = alpha * (*v * held + quiet * glint / (glint + 0.75));
                }
                lit[3] = lit[0].max(lit[1]).max(lit[2]);
                self.lit[row + x] = if self.solid[row + x] { [0.0; 4] } else { lit };
            }
        }
    }

    /// Lays the cells' light into the frame, blended between them.
    fn lay(&mut self, out: &mut Rgba) {
        /// The least light that changes a pixel of 8 bits.
        const SEEN: f32 = 0.5 / 255.0;
        let gw = self.gw;
        let stride = self.width as usize * 4;
        for (line, &(gy, ty)) in out.data.chunks_exact_mut(stride).zip(&self.rows) {
            let top = &self.lit[gy * gw..][..gw];
            let bottom = &self.lit[(gy + 1).min(self.gh - 1) * gw..][..gw];
            for ((mixed, a), b) in self.row.iter_mut().zip(top).zip(bottom) {
                *mixed = std::array::from_fn(|c| a[c] + (b[c] - a[c]) * ty);
            }
            for (px, &(gx, tx)) in line.chunks_exact_mut(4).zip(&self.cols) {
                let (a, b) = (&self.row[gx], &self.row[(gx + 1).min(gw - 1)]);
                if a[3].max(b[3]) < SEEN {
                    continue;
                }
                for (c, dst) in px.iter_mut().enumerate() {
                    *dst = ((a[c] + (b[c] - a[c]) * tx) * 255.0 + 0.5) as u8;
                }
            }
        }
    }

    /// The lamps something happened to since this was last asked, a bit each by their number:
    /// what a rumble answers to. Here, a splash of its own or another's that got there.
    pub fn take_touches(&mut self) -> u32 {
        std::mem::take(&mut self.touched)
    }

    /// The grid's size in cells.
    #[must_use]
    pub fn grid(&self) -> (usize, usize) {
        (self.gw, self.gh)
    }

    /// The sum of the squared heights of the cells whose centres lie in `[x0, x1) x [y0, y1)`
    /// (source pixels), in red, green and blue.
    #[must_use]
    pub fn energy_of(&self, area: [f32; 4]) -> [f32; 3] {
        let [x0, y0, x1, y1] = area;
        std::array::from_fn(|c| {
            let inside = |(i, _): &(usize, &f32)| {
                let [x, y] = centre(*i, self.gw, self.scale);
                x >= x0 && x < x1 && y >= y0 && y < y1
            };
            let there = self.u[c].iter().enumerate().filter(inside);
            there.map(|(_, v)| v * v).sum()
        })
    }

    /// The mean of [`Self::energy_of`] over the three colours.
    #[must_use]
    pub fn energy_in(&self, area: [f32; 4]) -> f32 {
        self.energy_of(area).iter().sum::<f32>() / 3.0
    }

    /// The highest crest or deepest trough.
    #[must_use]
    pub fn peak(&self) -> f32 {
        self.u.iter().flatten().fold(0.0, |m, v| m.max(v.abs()))
    }

    /// Whether every height is a number within the clamp.
    #[must_use]
    pub fn is_sane(&self) -> bool {
        self.u
            .iter()
            .chain(&self.prev)
            .flatten()
            .all(|v| v.is_finite() && v.abs() <= CLAMP)
    }

    /// How brightly the walls glow where waves strike them, at most.
    #[must_use]
    pub fn struck(&self) -> f32 {
        let heat = self.struck.iter().flat_map(|(_, h)| h);
        heat.fold(0.0, |m, v| m.max(*v))
    }

    /// How many steps the last frame took.
    #[must_use]
    pub fn steps_taken(&self) -> usize {
        self.steps_taken
    }

    /// The capacities of every buffer that could grow: unchanged from one frame to the next
    /// once running.
    #[must_use]
    pub fn capacities(&self) -> [usize; 6] {
        [
            self.u.iter().map(Vec::capacity).sum(),
            self.prev.iter().map(Vec::capacity).sum(),
            self.rings.capacity(),
            self.felt.capacity(),
            self.lit.capacity() + self.row.capacity(),
            self.bloom.capacity(),
        ]
    }
}

/// One leapfrog step of the wave equation from `u` into `prev`; the frame's
/// rim reflects (its sponge takes the wave first), and walls (which keep nothing) hold still.
fn leapfrog(u: &[f32], prev: &mut [f32], (c2, keep): (&[f32], &[f32]), (gw, gh): (usize, usize)) {
    for y in 0..gh {
        let row = y * gw;
        let here = &u[row..][..gw];
        let above = &u[y.saturating_sub(1) * gw..][..gw];
        let below = &u[(y + 1).min(gh - 1) * gw..][..gw];
        let (c2, keep) = (&c2[row..][..gw], &keep[row..][..gw]);
        let next = &mut prev[row..][..gw];
        let cell = |x: usize, sides: f32, was: f32| {
            let lap = sides + above[x] + below[x] - 4.0 * here[x];
            let v = (2.0 * here[x] - was + c2[x] * lap) * keep[x];
            v.clamp(-CLAMP, CLAMP)
        };
        for x in 1..gw.max(2) - 1 {
            next[x] = cell(x, here[x - 1] + here[x + 1], next[x]);
        }
        let last = gw - 1;
        if last > 0 {
            next[last] = cell(last, here[last - 1] + here[last], next[last]);
        }
        next[0] = cell(0, here[0] + here[1.min(last)], next[0]);
    }
}

/// Takes every open cell a little toward the mean of those round it.
fn calm(grid: &mut [f32], spare: &mut [f32], solid: &[bool], gw: usize) {
    spare.copy_from_slice(grid);
    let gh = grid.len() / gw.max(1);
    if gw < 3 || gh < 3 {
        return;
    }
    for y in 1..gh - 1 {
        let row = y * gw;
        for x in 1..gw - 1 {
            let i = row + x;
            if !solid[i] {
                let round = spare[i - 1] + spare[i + 1] + spare[i - gw] + spare[i + gw];
                grid[i] += CALM * (0.25 * round - spare[i]);
            }
        }
    }
}

/// Blurs a grid of rows `gw` long by a cell each way.
fn soften(grid: &mut [f32], spare: &mut [f32], gw: usize) {
    let n = grid.len();
    if gw == 0 || n == 0 {
        return;
    }
    spare.copy_from_slice(grid);
    for (i, v) in grid.iter_mut().enumerate() {
        let x = i % gw;
        let before = if x > 0 { spare[i - 1] } else { 0.0 };
        let after = if x + 1 < gw { spare[i + 1] } else { 0.0 };
        *v = 0.5 * spare[i] + 0.25 * (before + after);
    }
    spare.copy_from_slice(grid);
    for (i, v) in grid.iter_mut().enumerate() {
        let before = i.checked_sub(gw).map_or(0.0, |j| spare[j]);
        let after = if i + gw < n { spare[i + gw] } else { 0.0 };
        *v = 0.5 * spare[i] + 0.25 * (before + after);
    }
}

#[cfg(test)]
#[path = "ripples_tests.rs"]
mod tests;
