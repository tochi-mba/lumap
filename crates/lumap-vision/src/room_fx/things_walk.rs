//! **Your things go for a walk**: a soft spotlight finds real objects from the room scan,
//! fades the real spot to dark, and walks a feathered cut-out of each object on two small legs
//! of light along the nearest ledge or wall before bringing it gently back home.
//!
//! Runs deterministically on a ~160-wide simulation grid with pre-allocated frame buffers
//! (zero runtime allocations after construction and zero reuse of any other room effect's
//! drawing). Fades in and out over two seconds, fades the home spotlight over at least a third
//! of a second so object and copy are never both at full light, keeps peak light under two
//! thirds of full light (one third on pale walls), stays black on people, keep-dark clutter,
//! and the border of the light, and caps beat hops and per-block brightness rises within 3 Hz.

#[path = "things_walk_cutout.rs"]
mod cutout;

pub use cutout::{
    assign_return_homes, may_walk, nearest_walk_y, pick_walk_target, CutoutSprite, FEATHER_PX,
    INSET_PX, MIN_AREA_FRACTION, MIN_SCORE,
};

use super::nature::Drive;
use crate::find::Suggestion;
use crate::image::Rgba;
use crate::room_fields::RoomFields;

/// Target simulation grid width for drawing walkers and soft pools.
const SIM_WIDTH: usize = 160;
/// Maximum number of simultaneous walking objects.
const MAX_WALKERS: usize = 6;
/// Smooth fade-in and fade-out duration in real seconds.
const FADE_SECS: f32 = 2.0;
/// Minimum real-second spacing between beat hops (strictly under 3 Hz).
const MIN_HOP_GAP_SECS: f32 = 0.45;
/// Coarse block grid for the real-time brightness-rise limiter.
const BLOCK_COLS: usize = 8;
const BLOCK_ROWS: usize = 6;
/// Maximum allowed block mean luminance rise per real second.
const MAX_RISE_PER_SEC: f32 = 0.25;
/// Peak channel cap on dark/mid walls (two thirds of full light).
pub const MAX_PEAK_DARK: f32 = 2.0 / 3.0;
/// Peak channel cap on pale walls (one third of full light).
pub const MAX_PEAK_PALE: f32 = 1.0 / 3.0;
/// Mean wall albedo luminance above which the wall counts as pale.
const PALE_WALL_LUMA: f32 = 0.62;

/// User-adjustable settings for [`ThingsWalk`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WalkLook {
    /// How many objects take turns walking, `1..=6`.
    pub who_goes: u8,
    /// How far along the wall they wander, `0..=1`.
    pub how_far: f32,
    /// Walking pace multiplier, `0.3..=2.0`.
    pub pace: f32,
    /// How strongly music drives steps and hops, `0..=1`.
    pub music: f32,
}

impl Default for WalkLook {
    fn default() -> Self {
        Self {
            who_goes: 3,
            how_far: 0.6,
            pace: 1.0,
            music: 0.5,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum WalkPhase {
    Spotlight,
    StepOut,
    Walk,
    ReturnHome,
}

#[derive(Debug, Clone, Copy)]
struct Walker {
    home: [f32; 2],
    return_home: [f32; 2],
    walk_y: f32,
    pos: [f32; 2],
    target: [f32; 2],
    half_w: f32,
    half_h: f32,
    tint: [f32; 3],
    sprite: Option<usize>,
    pool_light: f32,
    phase: WalkPhase,
    phase_t: f32,
    hop: f32,
    step_phase: f32,
    stagger: f32,
}

#[derive(Debug, Clone, Copy)]
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed ^ 0x94d0_49bb_1331_11eb)
    }

    fn next_u32(&mut self) -> u32 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let mut z = self.0;
        z = (z ^ (z >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
        (z ^ (z >> 31)) as u32
    }

    fn f32(&mut self) -> f32 {
        (self.next_u32() >> 8) as f32 / 16_777_216.0
    }
}

#[derive(Debug, Clone)]
struct BlockCap {
    prev: [f32; BLOCK_COLS * BLOCK_ROWS],
    cur: [f32; BLOCK_COLS * BLOCK_ROWS],
    counts: [u32; BLOCK_COLS * BLOCK_ROWS],
    scales: [f32; BLOCK_COLS * BLOCK_ROWS],
}

impl BlockCap {
    fn new() -> Self {
        Self {
            prev: [0.0; BLOCK_COLS * BLOCK_ROWS],
            cur: [0.0; BLOCK_COLS * BLOCK_ROWS],
            counts: [0; BLOCK_COLS * BLOCK_ROWS],
            scales: [1.0; BLOCK_COLS * BLOCK_ROWS],
        }
    }

    fn reset(&mut self) {
        self.prev = [0.0; BLOCK_COLS * BLOCK_ROWS];
    }

    fn apply_rgb(
        &mut self,
        (r, g, b): (&mut [f32], &mut [f32], &mut [f32]),
        (w, h): (usize, usize),
        cap: f32,
        real_dt: f32,
    ) {
        if w == 0 || h == 0 || r.is_empty() {
            return;
        }
        let max_step = MAX_RISE_PER_SEC * real_dt.clamp(0.0, 0.25);
        self.cur = [0.0; BLOCK_COLS * BLOCK_ROWS];
        self.counts = [0; BLOCK_COLS * BLOCK_ROWS];
        for i in 0..r.len() {
            r[i] = r[i].clamp(0.0, cap);
            g[i] = g[i].clamp(0.0, cap);
            b[i] = b[i].clamp(0.0, cap);
            let lum = 0.2126 * r[i] + 0.7152 * g[i] + 0.0722 * b[i];
            let cell = block_cell(i, w, h);
            self.cur[cell] += lum;
            self.counts[cell] += 1;
        }
        for c in 0..(BLOCK_COLS * BLOCK_ROWS) {
            if self.counts[c] == 0 {
                self.scales[c] = 1.0;
                continue;
            }
            let mean = self.cur[c] / self.counts[c] as f32;
            let allowed = self.prev[c] + max_step;
            let s = if mean > allowed && mean > 1e-6 {
                (allowed / mean).clamp(0.0, 1.0)
            } else {
                1.0
            };
            self.scales[c] = s;
            self.prev[c] = mean * s;
        }
        for i in 0..r.len() {
            let s = self.scales[block_cell(i, w, h)];
            r[i] *= s;
            g[i] *= s;
            b[i] *= s;
        }
    }
}

fn block_cell(idx: usize, w: usize, h: usize) -> usize {
    let row = (idx / w * BLOCK_ROWS / h).min(BLOCK_ROWS - 1);
    let col = (idx % w * BLOCK_COLS / w).min(BLOCK_COLS - 1);
    row * BLOCK_COLS + col
}

/// Pure-Rust generative **Your things go for a walk** simulation on a ~160-wide grid.
#[derive(Debug, Clone)]
#[allow(clippy::struct_excessive_bools)] // Independent simulation and input flags.
pub struct ThingsWalk {
    out_w: u32,
    out_h: u32,
    gw: usize,
    gh: usize,
    seed: u64,
    time: f32,
    active: bool,
    has_objects: bool,
    fade: f32,
    hop_pulse: f32,
    hop_cooldown: f32,
    last_hit: f32,
    wall_luma: f32,
    swap_round: bool,
    round_swapped: bool,
    cutouts: Vec<CutoutSprite>,
    walkers: Vec<Walker>,
    buf_r: Vec<f32>,
    buf_g: Vec<f32>,
    buf_b: Vec<f32>,
    cap: BlockCap,
}

impl ThingsWalk {
    /// Creates a new simulation from `fields` and deterministic `seed`.
    #[must_use]
    pub fn new(fields: &RoomFields, seed: u64) -> Self {
        Self::build(fields, None, seed)
    }

    /// Creates a new simulation that samples each walker's cut-out colour from `photo`.
    #[must_use]
    pub fn with_photo(fields: &RoomFields, photo: &Rgba, seed: u64) -> Self {
        Self::build(fields, Some(photo), seed)
    }

    /// Creates a simulation using real found-object outlines (`suggestions`) cut out from the
    /// scan's colour `photo`, honouring per-outline user overrides (`allowed`).
    #[must_use]
    pub fn with_cutouts(
        fields: &RoomFields,
        photo: &Rgba,
        proj_size: (u32, u32),
        suggestions: &[Suggestion],
        allowed: &[Option<bool>],
        seed: u64,
    ) -> Self {
        let mut sim = Self::build(fields, Some(photo), seed);
        let cutouts = cutout::extract_cutouts(
            fields,
            photo,
            proj_size,
            suggestions,
            allowed,
            (sim.gw, sim.gh),
            MAX_WALKERS,
        );
        if cutouts.is_empty() {
            return sim;
        }
        let mut walkers = Vec::with_capacity(cutouts.len());
        for (i, sp) in cutouts.iter().enumerate() {
            let walk_y = nearest_walk_y(sp.home, sp.half_h, (sim.gw, sim.gh), fields);
            walkers.push(Walker {
                home: sp.home,
                return_home: sp.home,
                walk_y,
                pos: sp.home,
                target: sp.home,
                half_w: sp.half_w,
                half_h: sp.half_h,
                tint: sp.mean_rgb,
                sprite: Some(i),
                pool_light: 0.0,
                phase: WalkPhase::Spotlight,
                phase_t: 0.0,
                hop: 0.0,
                step_phase: (i as f32) * 1.1,
                stagger: i as f32 * 0.55,
            });
        }
        sim.cutouts = cutouts;
        sim.walkers = walkers;
        sim.has_objects = true;
        sim
    }

    fn build(fields: &RoomFields, photo: Option<&Rgba>, seed: u64) -> Self {
        let (out_w, out_h) = (fields.width, fields.height);
        let gw = if out_w == 0 {
            0
        } else {
            (out_w as usize).min(SIM_WIDTH)
        };
        let gh = if out_w == 0 || out_h == 0 {
            0
        } else {
            ((gw as f32 * out_h as f32 / out_w as f32).round() as usize).clamp(1, SIM_WIDTH)
        };
        let n = gw * gh;
        let mut rng = Rng::new(seed);
        let (walkers, has_objects) = seed_walkers(fields, photo, gw, gh, &mut rng);
        Self {
            out_w,
            out_h,
            gw,
            gh,
            seed,
            time: 0.0,
            active: true,
            has_objects,
            fade: 0.0,
            hop_pulse: 0.0,
            hop_cooldown: 0.0,
            last_hit: 0.0,
            wall_luma: mean_luma(fields),
            swap_round: false,
            round_swapped: false,
            cutouts: Vec::new(),
            walkers,
            buf_r: vec![0.0; n],
            buf_g: vec![0.0; n],
            buf_b: vec![0.0; n],
            cap: BlockCap::new(),
        }
    }

    /// Simulation grid dimensions `(width, height)`.
    #[must_use]
    pub fn grid_size(&self) -> (usize, usize) {
        (self.gw, self.gh)
    }

    /// Current deterministic seed.
    #[must_use]
    pub fn seed(&self) -> u64 {
        self.seed
    }

    /// Whether the scan provided real objects (otherwise uses a calm fallback pool).
    #[must_use]
    pub fn has_objects(&self) -> bool {
        self.has_objects
    }

    /// Number of prepared walkers.
    #[must_use]
    pub fn walker_count(&self) -> usize {
        self.walkers.len()
    }

    /// Number of real-object photo cut-outs currently loaded.
    #[must_use]
    pub fn cutout_count(&self) -> usize {
        self.cutouts.len()
    }

    /// Destination home position for walker `index` (swaps on alternating rounds with 2+).
    #[must_use]
    pub fn walker_return_home(&self, index: usize) -> Option<[f32; 2]> {
        self.walkers.get(index).map(|w| w.return_home)
    }

    /// Current simulation-grid position of walker `index`.
    #[must_use]
    pub fn walker_pos(&self, index: usize) -> Option<[f32; 2]> {
        self.walkers.get(index).map(|w| w.pos)
    }

    /// Home simulation-grid position of walker `index`.
    #[must_use]
    pub fn walker_home(&self, index: usize) -> Option<[f32; 2]> {
        self.walkers.get(index).map(|w| w.home)
    }

    /// Current spotlight strength (`0..=1`) left on walker `index`'s real home spot.
    #[must_use]
    pub fn home_spot_light(&self, index: usize) -> f32 {
        self.walkers.get(index).map_or(0.0, |w| w.pool_light)
    }

    /// Resets the simulation to a fresh pattern seed.
    pub fn reset_seed(&mut self, fields: &RoomFields, seed: u64) {
        *self = Self::new(fields, seed);
    }

    /// Turns the effect on or off, easing over two real seconds.
    pub fn set_active(&mut self, active: bool) {
        self.active = active;
    }

    /// Immediately clears all light (used for blackout).
    pub fn cut_black(&mut self) {
        self.fade = 0.0;
        self.hop_pulse = 0.0;
        self.buf_r.fill(0.0);
        self.buf_g.fill(0.0);
        self.buf_b.fill(0.0);
        self.cap.reset();
    }

    /// Renders with default [`WalkLook`].
    pub fn render_default(&mut self, out: &mut Rgba, drive: &Drive<'_>, dt: f32) {
        self.render(out, drive, &WalkLook::default(), dt);
    }

    /// Advances walking objects and draws straight RGBA pixels into `out`.
    pub fn render(&mut self, out: &mut Rgba, drive: &Drive<'_>, look: &WalkLook, dt: f32) {
        let (w, h) = (drive.fields.width, drive.fields.height);
        if w != self.out_w || h != self.out_h {
            *self = Self::new(drive.fields, self.seed);
        }
        if self.gw < 6 || self.gh < 6 {
            out.width = w;
            out.height = h;
            let len = (w as usize) * (h as usize) * 4;
            out.data.clear();
            out.data.resize(len, 0);
            return;
        }
        let step = sanitize_dt(dt);
        let real_dt = drive.real_dt.map_or(step, sanitize_dt);
        self.time += step;
        self.update_fade_and_hop(drive, look, real_dt);
        let who = usize::from(look.who_goes.clamp(1, MAX_WALKERS as u8)).min(self.walkers.len());
        self.step_walkers(who, drive, look, step);
        self.draw_scene(who, drive);

        let cap = if self.wall_luma >= PALE_WALL_LUMA {
            MAX_PEAK_PALE
        } else {
            MAX_PEAK_DARK
        };
        let gain = (0.35 + 0.65 * drive.strength()) * self.fade;
        for i in 0..self.buf_r.len() {
            self.buf_r[i] *= gain;
            self.buf_g[i] *= gain;
            self.buf_b[i] *= gain;
        }
        self.cap.apply_rgb(
            (&mut self.buf_r, &mut self.buf_g, &mut self.buf_b),
            (self.gw, self.gh),
            cap,
            real_dt,
        );
        upsample_rgba(
            out,
            (w, h),
            (self.gw, self.gh),
            (&self.buf_r, &self.buf_g, &self.buf_b),
            drive,
        );
    }

    fn update_fade_and_hop(&mut self, drive: &Drive<'_>, look: &WalkLook, real_dt: f32) {
        let delta = real_dt / FADE_SECS;
        self.fade = if self.active {
            (self.fade + delta).min(1.0)
        } else {
            (self.fade - delta).max(0.0)
        };
        self.hop_cooldown = (self.hop_cooldown - real_dt).max(0.0);
        let music = if look.music.is_finite() {
            look.music.clamp(0.0, 1.0)
        } else {
            0.5
        };
        let hit = drive.hit();
        if hit > 0.65 && self.last_hit <= 0.65 && self.hop_cooldown <= 0.0 && music > 0.0 {
            self.hop_pulse = 0.75 * music;
            self.hop_cooldown = MIN_HOP_GAP_SECS;
        }
        self.last_hit = hit;
        self.hop_pulse = (self.hop_pulse - real_dt * 1.9).max(0.0);
    }

    fn step_walkers(&mut self, who: usize, drive: &Drive<'_>, look: &WalkLook, dt: f32) {
        let pace = if look.pace.is_finite() {
            look.pace.clamp(0.3, 2.0)
        } else {
            1.0
        };
        let far = if look.how_far.is_finite() {
            look.how_far.clamp(0.0, 1.0)
        } else {
            0.6
        };
        let wdt = dt * pace;
        let max_dist = (self.gw as f32 * 0.42) * far;
        let (gw, gh) = (self.gw, self.gh);
        let hop_boost = self.hop_pulse;
        let mut entering_return = false;

        for (idx, w) in self.walkers.iter_mut().take(who).enumerate() {
            // Wait gently for staggered starts so objects peel off one after another.
            if self.time < w.stagger && !self.has_objects {
                w.pool_light = (w.pool_light + dt * 0.5).min(0.45);
                continue;
            }
            if !self.active {
                w.phase = WalkPhase::ReturnHome;
            }
            w.phase_t += wdt;
            let dir = if idx % 2 == 0 { 1.0 } else { -1.0 };
            w.target = pick_walk_target(
                w.home,
                w.walk_y,
                w.half_w,
                dir,
                max_dist,
                (gw, gh),
                drive.fields,
            );
            match w.phase {
                WalkPhase::Spotlight => {
                    w.pos = w.home;
                    w.hop = 0.0;
                    w.pool_light = (w.pool_light + dt * 1.4).min(1.0);
                    if w.phase_t >= 0.8 + w.stagger * 0.25 {
                        w.phase = WalkPhase::StepOut;
                        w.phase_t = 0.0;
                        self.round_swapped = false;
                    }
                }
                _ => {
                    if advance_walker(w, wdt, dt, hop_boost, (gw, gh), drive) {
                        entering_return = true;
                    }
                }
            }
        }
        if entering_return && !self.round_swapped && who >= 2 {
            self.swap_round = !self.swap_round;
            self.round_swapped = true;
            let homes: Vec<[f32; 2]> = self.walkers.iter().take(who).map(|w| w.home).collect();
            let dests = assign_return_homes(&homes, self.swap_round);
            for (w, d) in self.walkers.iter_mut().take(who).zip(dests) {
                w.return_home = d;
            }
        }
    }

    fn draw_scene(&mut self, who: usize, drive: &Drive<'_>) {
        self.buf_r.fill(0.0);
        self.buf_g.fill(0.0);
        self.buf_b.fill(0.0);
        let (gw, gh) = (self.gw, self.gh);
        let sx = self.out_w as f32 / gw as f32;
        let sy = self.out_h as f32 / gh as f32;

        for w in self.walkers.iter().take(who) {
            let sprite = w.sprite.and_then(|i| self.cutouts.get(i));
            // Soft spotlight pool left on the real object's home spot.
            if w.pool_light > 0.01 {
                if let Some(sp) = sprite {
                    sp.draw_home_white(
                        (&mut self.buf_r, &mut self.buf_g, &mut self.buf_b),
                        (gw, gh),
                        w.pool_light * 0.75,
                    );
                } else {
                    stamp_oval(
                        (&mut self.buf_r, &mut self.buf_g, &mut self.buf_b),
                        (gw, gh),
                        w.home,
                        (w.half_w + 1.5, w.half_h + 1.5),
                        [0.95, 0.92, 0.85],
                        w.pool_light * 0.75,
                    );
                }
            }
            // Draw walking cut-out once it has begun leaving home.
            let away = (w.pos[0] - w.home[0]).hypot(w.pos[1] - w.home[1]);
            if away > 0.5 || w.phase != WalkPhase::Spotlight {
                let behind_relief = drive.fields.relief.sample(w.pos[0] * sx, w.pos[1] * sy);
                let occ = if away > w.half_w * 1.4 && behind_relief > 0.45 {
                    0.35
                } else {
                    1.0
                };
                let copy_alpha = (1.0 - w.pool_light * 0.85).clamp(0.0, 1.0) * occ;
                let center = [w.pos[0], (w.pos[1] - w.hop).max(w.half_h + 2.0)];
                if let Some(sp) = sprite {
                    sp.draw_into(
                        (&mut self.buf_r, &mut self.buf_g, &mut self.buf_b),
                        (gw, gh),
                        center,
                        copy_alpha,
                    );
                } else {
                    stamp_oval(
                        (&mut self.buf_r, &mut self.buf_g, &mut self.buf_b),
                        (gw, gh),
                        center,
                        (w.half_w, w.half_h),
                        w.tint,
                        copy_alpha,
                    );
                }
                // Two short animated legs of light beneath the walking cut-out.
                if copy_alpha > 0.15 {
                    let stride = w.step_phase.sin() * (w.half_w * 0.42);
                    for s in [-1.0f32, 1.0] {
                        let foot = [
                            center[0] + s * w.half_w * 0.35 + s * stride * 0.5,
                            center[1] + w.half_h + 2.2,
                        ];
                        stamp_oval(
                            (&mut self.buf_r, &mut self.buf_g, &mut self.buf_b),
                            (gw, gh),
                            foot,
                            (1.1, 2.2),
                            [0.95, 0.92, 0.82],
                            copy_alpha * 0.85,
                        );
                    }
                }
            }
        }
    }
}

fn advance_walker(
    w: &mut Walker,
    wdt: f32,
    dt: f32,
    hop_boost: f32,
    (gw, gh): (usize, usize),
    drive: &Drive<'_>,
) -> bool {
    match w.phase {
        WalkPhase::Spotlight => false,
        WalkPhase::StepOut => {
            let u = (w.phase_t / 0.6).clamp(0.0, 1.0);
            // Real home spot fades smoothly over >= 0.6 s as copy lifts loose.
            w.pool_light = (1.0 - u).max(0.0);
            w.hop = (u * std::f32::consts::PI).sin() * 4.0 + hop_boost * 2.0;
            w.pos = [
                lerp(w.home[0], w.target[0], u * 0.22),
                lerp(w.home[1], w.walk_y, u),
            ];
            if u >= 1.0 {
                w.phase = WalkPhase::Walk;
                w.phase_t = 0.0;
            }
            false
        }
        WalkPhase::Walk => {
            w.pool_light = (w.pool_light - dt * 2.5).max(0.0);
            w.step_phase += wdt * std::f32::consts::TAU * 2.0;
            w.hop = w.step_phase.sin().abs() * 2.5 + hop_boost * 3.0;
            let u = (w.phase_t / 3.6).clamp(0.0, 1.0);
            let next_x = lerp(w.home[0], w.target[0], 0.22 + 0.78 * u);
            if !is_blocked_grid([next_x, w.walk_y], gw, gh, drive) {
                w.pos = [next_x, w.walk_y];
            }
            if u >= 1.0 {
                w.phase = WalkPhase::ReturnHome;
                w.phase_t = 0.0;
                return true;
            }
            false
        }
        WalkPhase::ReturnHome => {
            w.step_phase += wdt * std::f32::consts::TAU * 2.0;
            w.hop = w.step_phase.sin().abs() * 1.8;
            let u = (w.phase_t / 2.2).clamp(0.0, 1.0);
            w.pos = [
                lerp(w.target[0], w.return_home[0], u),
                lerp(w.walk_y, w.return_home[1], u),
            ];
            if u > 0.7 {
                w.pool_light = ((u - 0.7) / 0.3).clamp(0.0, 1.0);
            } else {
                w.pool_light = (w.pool_light - dt * 2.0).max(0.0);
            }
            if u >= 1.0 {
                w.phase = WalkPhase::Spotlight;
                w.phase_t = 0.0;
            }
            false
        }
    }
}

fn stamp_oval(
    bufs: (&mut [f32], &mut [f32], &mut [f32]),
    (gw, gh): (usize, usize),
    center: [f32; 2],
    radii: (f32, f32),
    tint: [f32; 3],
    strength: f32,
) {
    if strength <= 0.005 || radii.0 <= 0.2 || radii.1 <= 0.2 {
        return;
    }
    let (r_buf, g_buf, b_buf) = bufs;
    let x0 = (center[0] - radii.0 - 1.5).floor().max(1.0) as usize;
    let x1 = (center[0] + radii.0 + 1.5).ceil().min((gw - 2) as f32) as usize;
    let y0 = (center[1] - radii.1 - 1.5).floor().max(1.0) as usize;
    let y1 = (center[1] + radii.1 + 1.5).ceil().min((gh - 2) as f32) as usize;
    for y in y0..=y1 {
        let dy = (y as f32 + 0.5 - center[1]) / radii.1;
        for x in x0..=x1 {
            let dx = (x as f32 + 0.5 - center[0]) / radii.0;
            let d = (dx * dx + dy * dy).sqrt();
            if d > 1.2 {
                continue;
            }
            let body = ((1.0 - d) / 0.35).clamp(0.0, 1.0);
            let rim = (1.0 - ((d - 0.92).abs() / 0.14)).clamp(0.0, 1.0) * 0.35;
            let a = (body * 0.85 + rim).clamp(0.0, 1.0) * strength;
            let idx = y * gw + x;
            let vr = a * tint[0];
            let vg = a * tint[1];
            let vb = a * tint[2];
            if vr > r_buf[idx] {
                r_buf[idx] = vr;
            }
            if vg > g_buf[idx] {
                g_buf[idx] = vg;
            }
            if vb > b_buf[idx] {
                b_buf[idx] = vb;
            }
        }
    }
}

fn seed_walkers(
    fields: &RoomFields,
    photo: Option<&Rgba>,
    gw: usize,
    gh: usize,
    rng: &mut Rng,
) -> (Vec<Walker>, bool) {
    let mut walkers = Vec::with_capacity(MAX_WALKERS);
    if gw < 6 || gh < 6 || fields.width == 0 || fields.height == 0 {
        return (walkers, false);
    }
    let sx = gw as f32 / fields.width as f32;
    let sy = gh as f32 / fields.height as f32;
    let mut push_unique = |walkers: &mut Vec<Walker>, px: f32, py: f32| {
        if walkers.len() >= MAX_WALKERS || !px.is_finite() || !py.is_finite() {
            return;
        }
        let gx = (px * sx).clamp(10.0, (gw - 11) as f32);
        let gy = (py * sy).clamp(10.0, (gh - 11) as f32);
        if fields.clutter_keep.sample(px, py) < 0.25 {
            return;
        }
        if walkers
            .iter()
            .any(|w: &Walker| (w.home[0] - gx).hypot(w.home[1] - gy) < 16.0)
        {
            return;
        }
        let tint = sample_photo_tint(photo, px, py, fields.width, fields.height, rng);
        let stagger = walkers.len() as f32 * 0.55;
        let walk_y = nearest_walk_y([gx, gy], 7.0, (gw, gh), fields);
        walkers.push(Walker {
            home: [gx, gy],
            return_home: [gx, gy],
            walk_y,
            pos: [gx, gy],
            target: [gx, gy],
            half_w: 5.0 + rng.f32() * 2.5,
            half_h: 6.0 + rng.f32() * 2.5,
            tint,
            sprite: None,
            pool_light: 0.0,
            phase: WalkPhase::Spotlight,
            phase_t: 0.0,
            hop: 0.0,
            step_phase: rng.f32() * std::f32::consts::TAU,
            stagger,
        });
    };

    for peak in &fields.anchors.peaks {
        push_unique(&mut walkers, peak.at[0], peak.at[1]);
    }
    for corner in &fields.anchors.corners {
        push_unique(&mut walkers, corner.at[0], corner.at[1]);
    }
    for rail in &fields.anchors.ledges {
        let m = rail.at(0.5);
        push_unique(&mut walkers, m[0], m[1]);
    }
    let has_objects = !walkers.is_empty();
    if !has_objects {
        // Calm fallback pool when no scan objects are present.
        push_unique(
            &mut walkers,
            fields.width as f32 * 0.5,
            fields.height as f32 * 0.52,
        );
    }
    (walkers, has_objects)
}

fn sample_photo_tint(
    photo: Option<&Rgba>,
    px: f32,
    py: f32,
    fw: u32,
    fh: u32,
    rng: &mut Rng,
) -> [f32; 3] {
    if let Some(img) = photo {
        if img.width > 0 && img.height > 0 && img.is_consistent() && fw > 0 && fh > 0 {
            let x = ((px / fw as f32) * img.width as f32) as u32;
            let y = ((py / fh as f32) * img.height as f32) as u32;
            let c = img.get(x.min(img.width - 1), y.min(img.height - 1));
            let r = (f32::from(c[0]) / 255.0).max(0.18);
            let g = (f32::from(c[1]) / 255.0).max(0.18);
            let b = (f32::from(c[2]) / 255.0).max(0.18);
            return [r, g, b];
        }
    }
    // Warm sunlit palette when no colour photo is passed in.
    let mix = rng.f32();
    [0.92, 0.72 + 0.16 * mix, 0.45 + 0.25 * (1.0 - mix)]
}

fn is_blocked_grid(p: [f32; 2], gw: usize, gh: usize, drive: &Drive<'_>) -> bool {
    let (w, h) = (drive.fields.width, drive.fields.height);
    if w == 0 || h == 0 || gw == 0 || gh == 0 {
        return true;
    }
    let px = ((p[0] / gw as f32 * w as f32) as u32).min(w - 1);
    let py = ((p[1] / gh as f32 * h as f32) as u32).min(h - 1);
    if drive.people.width == w
        && drive.people.height == h
        && drive.people.is_consistent()
        && drive.people.get(px, py) > 0
    {
        return true;
    }
    let idx = py as usize * w as usize + px as usize;
    drive.respect_clutter
        && drive.fields.clutter_keep.width == w
        && drive.fields.clutter_keep.height == h
        && drive
            .fields
            .clutter_keep
            .data
            .get(idx)
            .copied()
            .unwrap_or(1.0)
            < 0.25
}

fn lerp(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t.clamp(0.0, 1.0)
}

fn sanitize_dt(dt: f32) -> f32 {
    if dt.is_finite() {
        dt.clamp(0.0, 0.25)
    } else {
        0.0
    }
}

fn mean_luma(fields: &RoomFields) -> f32 {
    if fields.albedo_luma.data.is_empty() {
        return 0.4;
    }
    let sum: f64 = fields
        .albedo_luma
        .data
        .iter()
        .map(|&v| if v.is_finite() { f64::from(v) } else { 0.0 })
        .sum();
    (sum / fields.albedo_luma.data.len() as f64) as f32
}

fn upsample_rgba(
    out: &mut Rgba,
    (w, h): (u32, u32),
    (gw, gh): (usize, usize),
    (r_buf, g_buf, b_buf): (&[f32], &[f32], &[f32]),
    drive: &Drive<'_>,
) {
    out.width = w;
    out.height = h;
    let len = (w as usize) * (h as usize) * 4;
    if out.data.len() != len {
        out.data.resize(len, 0);
    }
    let people_ok =
        drive.people.width == w && drive.people.height == h && drive.people.is_consistent();
    let clutter_ok = drive.respect_clutter
        && drive.fields.clutter_keep.width == w
        && drive.fields.clutter_keep.height == h;
    let (wu, hu) = (w as usize, h as usize);
    if gw == 0 || gh == 0 || wu == 0 || hu == 0 {
        return;
    }
    let scale_x = gw as f32 / wu as f32;
    let scale_y = gh as f32 / hu as f32;
    let max_x = (gw - 1) as f32;
    let max_y = (gh - 1) as f32;
    for y in 0..hu {
        let fy = ((y as f32 + 0.5) * scale_y - 0.5).clamp(0.0, max_y);
        let y0 = fy.floor() as usize;
        let y1 = (y0 + 1).min(gh - 1);
        let ty = fy - y0 as f32;
        let r0 = y0 * gw;
        let r1 = y1 * gw;
        for x in 0..wu {
            let off = (y * wu + x) * 4;
            if x == 0 || y == 0 || x + 1 == wu || y + 1 == hu {
                out.data[off..off + 4].copy_from_slice(&[0, 0, 0, 0]);
                continue;
            }
            let fx = ((x as f32 + 0.5) * scale_x - 0.5).clamp(0.0, max_x);
            let x0 = fx.floor() as usize;
            let x1 = (x0 + 1).min(gw - 1);
            let tx = fx - x0 as f32;
            let sample = |buf: &[f32]| {
                let top = buf[r0 + x0] * (1.0 - tx) + buf[r0 + x1] * tx;
                let bot = buf[r1 + x0] * (1.0 - tx) + buf[r1 + x1] * tx;
                top * (1.0 - ty) + bot * ty
            };
            let mut mask = 1.0f32;
            if clutter_ok {
                mask *= drive.fields.clutter_keep.data[y * wu + x].clamp(0.0, 1.0);
            }
            if people_ok && drive.people.data[y * wu + x] > 0 {
                mask = 0.0;
            }
            let vr = sample(r_buf) * mask;
            let vg = sample(g_buf) * mask;
            let vb = sample(b_buf) * mask;
            if vr <= 0.004 && vg <= 0.004 && vb <= 0.004 {
                out.data[off..off + 4].copy_from_slice(&[0, 0, 0, 0]);
                continue;
            }
            out.data[off..off + 4].copy_from_slice(&[
                (vr * 255.0).round().clamp(0.0, 255.0) as u8,
                (vg * 255.0).round().clamp(0.0, 255.0) as u8,
                (vb * 255.0).round().clamp(0.0, 255.0) as u8,
                255,
            ]);
        }
    }
    drive.fields.reach.fade_rgba(&mut out.data);
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
#[path = "things_walk_tests.rs"]
mod tests;
