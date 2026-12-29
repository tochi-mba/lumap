//! **Slime Roads**: tiny agents leave glowing trails anchored to the room's real edges,
//! rails, corners, and occluder rims, settling into a living network linking them instead of
//! drifting into floating rings on blank open wall.
//!
//! Runs deterministically on a ~160-wide simulation grid with pre-allocated agent and trail
//! buffers (zero runtime allocations after construction). Eases in and out over two seconds,
//! keeps peak light under two thirds of full light (one third on pale walls), avoids people,
//! unreached cutouts, and keep-dark clutter, fades to exact black before the border of the
//! light, and caps beat pulses and per-block brightness rises strictly within 3 Hz.

use super::nature::Drive;
use crate::image::Rgba;
use crate::room_fields::RoomFields;

const SIM_WIDTH: usize = 160;
const MAX_AGENTS: usize = 2048;
const MAX_FOOD: usize = 16;
const FADE_SECS: f32 = 2.0;
const MIN_PULSE_GAP_SECS: f32 = 0.45;
const REDRAW_SECS: f32 = 180.0;
const BLOCK_COLS: usize = 8;
const BLOCK_ROWS: usize = 6;
const MAX_RISE_PER_SEC: f32 = 0.25;
/// Peak channel cap on dark/mid walls (two thirds of full light).
pub const MAX_PEAK_DARK: f32 = 2.0 / 3.0;
/// Peak channel cap on pale walls (one third of full light).
pub const MAX_PEAK_PALE: f32 = 1.0 / 3.0;
const PALE_WALL_LUMA: f32 = 0.62;

/// User-adjustable settings for [`SlimeRoads`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct SlimeLook {
    /// Share of agents active, `0..=1`.
    pub density: f32,
    /// How fast the trails are forgotten, `0..=1`.
    pub forget: f32,
    /// Trail colour as straight RGB, each channel `0..=1`.
    pub colour: [f32; 3],
}

impl Default for SlimeLook {
    fn default() -> Self {
        Self {
            density: 0.70,
            forget: 0.35,
            colour: [0.95, 0.78, 0.34],
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct Agent {
    x: f32,
    y: f32,
    angle: f32,
}

#[derive(Debug, Clone, Copy)]
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed ^ 0xa076_1d64_78bd_642f)
    }
    fn next_u32(&mut self) -> u32 {
        self.0 = self.0.wrapping_add(0x9e37_79b9_7f4a_7c15);
        let z = (self.0 ^ (self.0 >> 30)).wrapping_mul(0xbf58_476d_1ce4_e5b9);
        let z = (z ^ (z >> 27)).wrapping_mul(0x94d0_49bb_1331_11eb);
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
}

impl BlockCap {
    fn new() -> Self {
        Self {
            prev: [0.0; BLOCK_COLS * BLOCK_ROWS],
            cur: [0.0; BLOCK_COLS * BLOCK_ROWS],
            counts: [0; BLOCK_COLS * BLOCK_ROWS],
        }
    }
    fn reset(&mut self) {
        self.prev = [0.0; BLOCK_COLS * BLOCK_ROWS];
    }
    fn apply(&mut self, buf: &mut [f32], w: usize, h: usize, cap: f32, real_dt: f32) {
        if w == 0 || h == 0 || buf.is_empty() {
            return;
        }
        let max_step = MAX_RISE_PER_SEC * real_dt.clamp(0.0, 0.25);
        self.cur = [0.0; BLOCK_COLS * BLOCK_ROWS];
        self.counts = [0; BLOCK_COLS * BLOCK_ROWS];
        for (i, v) in buf.iter_mut().enumerate() {
            *v = v.clamp(0.0, cap);
            let cell = block_cell(i, w, h);
            self.cur[cell] += *v;
            self.counts[cell] += 1;
        }
        let mut scales = [1.0f32; BLOCK_COLS * BLOCK_ROWS];
        for c in 0..(BLOCK_COLS * BLOCK_ROWS) {
            if self.counts[c] == 0 {
                continue;
            }
            let mean = self.cur[c] / self.counts[c] as f32;
            let allowed = self.prev[c] + max_step;
            let s = if mean > allowed && mean > 1e-6 {
                (allowed / mean).clamp(0.0, 1.0)
            } else {
                1.0
            };
            scales[c] = s;
            self.prev[c] = mean * s;
        }
        for (i, v) in buf.iter_mut().enumerate() {
            *v *= scales[block_cell(i, w, h)];
        }
    }
}

fn block_cell(idx: usize, w: usize, h: usize) -> usize {
    (idx / w * BLOCK_ROWS / h).min(BLOCK_ROWS - 1) * BLOCK_COLS
        + (idx % w * BLOCK_COLS / w).min(BLOCK_COLS - 1)
}

/// Pure-Rust generative Slime Roads simulation on a ~160-wide grid.
#[derive(Debug, Clone)]
pub struct SlimeRoads {
    out_w: u32,
    out_h: u32,
    gw: usize,
    gh: usize,
    seed: u64,
    rng: Rng,
    time: f32,
    active: bool,
    has_anchors: bool,
    fade: f32,
    pulse: f32,
    pulse_cooldown: f32,
    last_hit: f32,
    wall_luma: f32,
    food: Vec<[f32; 2]>,
    wall_guide: Vec<f32>,
    trail: Vec<f32>,
    next_trail: Vec<f32>,
    limited: Vec<f32>,
    agents: Vec<Agent>,
    cap: BlockCap,
}

impl SlimeRoads {
    /// Creates a new simulation sized for `fields` with deterministic `seed`.
    #[must_use]
    pub fn new(fields: &RoomFields, seed: u64) -> Self {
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
        let (food, has_anchors) = seed_food(fields, gw, gh, &mut rng);
        let wall_guide = build_wall_guide(fields, gw, gh, has_anchors, &food);
        let mut agents = Vec::with_capacity(MAX_AGENTS);
        for i in 0..MAX_AGENTS {
            let spawn = if food.is_empty() {
                [gw as f32 * 0.5, gh as f32 * 0.5]
            } else {
                food[i % food.len()]
            };
            let spread = rng.f32() * 2.2;
            let theta = rng.f32() * std::f32::consts::TAU;
            agents.push(Agent {
                x: (spawn[0] + theta.cos() * spread).clamp(1.0, (gw.saturating_sub(2)) as f32),
                y: (spawn[1] + theta.sin() * spread).clamp(1.0, (gh.saturating_sub(2)) as f32),
                angle: rng.f32() * std::f32::consts::TAU,
            });
        }
        Self {
            out_w,
            out_h,
            gw,
            gh,
            seed,
            rng,
            time: 0.0,
            active: true,
            has_anchors,
            fade: 0.0,
            pulse: 0.0,
            pulse_cooldown: 0.0,
            last_hit: 0.0,
            wall_luma: mean_luma(fields),
            food,
            wall_guide,
            trail: vec![0.0; n],
            next_trail: vec![0.0; n],
            limited: vec![0.0; n],
            agents,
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

    /// Food node positions in simulation grid coordinates.
    #[must_use]
    pub fn food_nodes(&self) -> &[[f32; 2]] {
        &self.food
    }

    /// Resets the simulation to a fresh pattern seed.
    pub fn reset_seed(&mut self, fields: &RoomFields, seed: u64) {
        *self = Self::new(fields, seed);
    }

    /// Turns the effect on or off, easing over two real seconds.
    pub fn set_active(&mut self, active: bool) {
        self.active = active;
    }

    /// Immediately clears all light and trails (used for blackout).
    pub fn cut_black(&mut self) {
        self.active = false;
        self.fade = 0.0;
        self.pulse = 0.0;
        self.trail.fill(0.0);
        self.next_trail.fill(0.0);
        self.limited.fill(0.0);
        self.cap.reset();
    }

    /// Renders with default [`SlimeLook`].
    pub fn render_default(&mut self, out: &mut Rgba, drive: &Drive<'_>, dt: f32) {
        self.render(out, drive, &SlimeLook::default(), dt);
    }

    /// Advances agents, diffuses trails, and draws straight RGBA pixels into `out`.
    pub fn render(&mut self, out: &mut Rgba, drive: &Drive<'_>, look: &SlimeLook, dt: f32) {
        let (w, h) = (drive.fields.width, drive.fields.height);
        if w != self.out_w || h != self.out_h {
            *self = Self::new(drive.fields, self.seed);
        }
        if self.gw < 3 || self.gh < 3 {
            out.width = w;
            out.height = h;
            out.data.clear();
            out.data.resize((w as usize) * (h as usize) * 4, 0);
            return;
        }
        let step = sanitize_dt(dt);
        let real_dt = drive.real_dt.map_or(step, sanitize_dt);
        self.time += step;
        self.update_fade_and_pulse(drive, real_dt);
        self.deposit_food_scent(drive, step);
        self.step_agents(drive, look, step);
        self.diffuse_and_decay(look, step);
        let cap = if self.wall_luma >= PALE_WALL_LUMA {
            MAX_PEAK_PALE
        } else {
            MAX_PEAK_DARK
        };
        let gain = (0.35 + 0.65 * drive.strength()) * (1.0 + self.pulse) * self.fade;
        self.limited.copy_from_slice(&self.trail);
        for v in &mut self.limited {
            *v *= gain;
        }
        self.cap
            .apply(&mut self.limited, self.gw, self.gh, cap, real_dt);
        upsample_rgba(out, (w, h), (self.gw, self.gh), &self.limited, look, drive);
    }

    fn update_fade_and_pulse(&mut self, drive: &Drive<'_>, real_dt: f32) {
        let delta = real_dt / FADE_SECS;
        self.fade = if self.active {
            (self.fade + delta).min(1.0)
        } else {
            (self.fade - delta).max(0.0)
        };
        self.pulse_cooldown = (self.pulse_cooldown - real_dt).max(0.0);
        let hit = drive.hit();
        if hit > 0.65 && self.last_hit <= 0.65 && self.pulse_cooldown <= 0.0 {
            self.pulse = 0.40;
            self.pulse_cooldown = MIN_PULSE_GAP_SECS;
        }
        self.last_hit = hit;
        self.pulse = (self.pulse - real_dt * 0.90).max(0.0);
    }

    fn deposit_food_scent(&mut self, drive: &Drive<'_>, dt: f32) {
        let amount = (0.85 * dt).min(0.25);
        for &[fx, fy] in &self.food {
            let cx = (fx.round() as isize).clamp(1, (self.gw.saturating_sub(2)) as isize);
            let cy = (fy.round() as isize).clamp(1, (self.gh.saturating_sub(2)) as isize);
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let gx = (cx + dx).clamp(1, (self.gw.saturating_sub(2)) as isize) as usize;
                    let gy = (cy + dy).clamp(1, (self.gh.saturating_sub(2)) as isize) as usize;
                    if is_blocked(gx, gy, self.gw, self.gh, drive) {
                        continue;
                    }
                    let falloff = if dx == 0 && dy == 0 { 1.0 } else { 0.45 };
                    let idx = gy * self.gw + gx;
                    self.trail[idx] = (self.trail[idx] + amount * falloff).min(1.0);
                }
            }
        }
    }

    fn step_agents(&mut self, drive: &Drive<'_>, look: &SlimeLook, dt: f32) {
        let active_n = ((128.0 + (MAX_AGENTS - 128) as f32 * look.density.clamp(0.0, 1.0))
            as usize)
            .clamp(1, MAX_AGENTS);
        let (speed, sensor_dist, sensor_angle, turn_rate) = (36.0, 5.5, 0.48, 3.2 * dt);
        let gw_f = (self.gw.saturating_sub(2)).max(1) as f32;
        let gh_f = (self.gh.saturating_sub(2)).max(1) as f32;
        let deposit = (1.6 * dt).min(0.24);
        let guide_w = if self.has_anchors { 0.38 } else { 0.0 };
        let food_len = self.food.len();
        for (i, a) in self.agents.iter_mut().take(active_n).enumerate() {
            let s_l = sample_field(
                &self.trail,
                &self.wall_guide,
                guide_w,
                (self.gw, self.gh),
                (a.x, a.y),
                a.angle - sensor_angle,
                sensor_dist,
            );
            let s_c = sample_field(
                &self.trail,
                &self.wall_guide,
                guide_w,
                (self.gw, self.gh),
                (a.x, a.y),
                a.angle,
                sensor_dist,
            );
            let s_r = sample_field(
                &self.trail,
                &self.wall_guide,
                guide_w,
                (self.gw, self.gh),
                (a.x, a.y),
                a.angle + sensor_angle,
                sensor_dist,
            );
            if s_c >= s_l && s_c >= s_r {
                a.angle += (self.rng.f32() - 0.5) * 0.25 * turn_rate;
            } else if s_l > s_r {
                a.angle -= turn_rate;
            } else if s_r > s_l {
                a.angle += turn_rate;
            } else {
                a.angle += (self.rng.f32() - 0.5) * 2.0 * turn_rate;
            }
            if food_len >= 2 {
                let target = self.food[(i + (self.time * 0.08) as usize) % food_len];
                let desired = (target[1] - a.y).atan2(target[0] - a.x);
                let cx = (a.x.floor() as usize).min(self.gw - 1);
                let cy = (a.y.floor() as usize).min(self.gh - 1);
                let off_edge = self.has_anchors && self.wall_guide[cy * self.gw + cx] < 0.12;
                let pull = if off_edge { 1.6 * dt } else { 0.9 * dt };
                a.angle += wrap_angle(desired - a.angle) * pull.min(0.32);
            }
            let nx = a.x + a.angle.cos() * speed * dt;
            let ny = a.y + a.angle.sin() * speed * dt;
            let (ix, iy) = (nx.clamp(1.0, gw_f) as usize, ny.clamp(1.0, gh_f) as usize);
            if nx < 1.0
                || nx > gw_f
                || ny < 1.0
                || ny > gh_f
                || is_blocked(ix, iy, self.gw, self.gh, drive)
            {
                a.angle =
                    wrap_angle(a.angle + std::f32::consts::PI * (0.55 + 0.9 * self.rng.f32()));
                continue;
            }
            a.x = nx;
            a.y = ny;
            let idx = iy * self.gw + ix;
            self.trail[idx] = (self.trail[idx] + deposit).min(1.0);
        }
    }

    fn diffuse_and_decay(&mut self, look: &SlimeLook, dt: f32) {
        let cycle_boost = if (self.time % REDRAW_SECS) > REDRAW_SECS - 12.0 {
            0.35
        } else {
            0.0
        };
        let forget = (look.forget.clamp(0.0, 1.0) + cycle_boost).clamp(0.0, 1.0);
        let decay = (1.0 - dt * (0.18 + 0.95 * forget)).clamp(0.70, 0.995);
        let (gw, gh) = (self.gw, self.gh);
        for y in 0..gh {
            for x in 0..gw {
                let idx = y * gw + x;
                if x == 0 || y == 0 || x + 1 == gw || y + 1 == gh {
                    self.next_trail[idx] = 0.0;
                    continue;
                }
                let mut sum = 0.0;
                for dy in -1isize..=1 {
                    for dx in -1isize..=1 {
                        sum += self.trail
                            [(y as isize + dy) as usize * gw + (x as isize + dx) as usize];
                    }
                }
                // Unanchored blank-wall wisps fade slightly faster so no floating rings linger.
                let blank_fade = if self.has_anchors && self.wall_guide[idx] < 0.12 {
                    0.94
                } else {
                    1.0
                };
                self.next_trail[idx] =
                    (self.trail[idx] * 0.45 + (sum / 9.0) * 0.55) * decay * blank_fade;
            }
        }
        std::mem::swap(&mut self.trail, &mut self.next_trail);
    }
}

fn node_allowed(fields: &RoomFields, px: f32, py: f32) -> bool {
    px.is_finite()
        && py.is_finite()
        && px >= 2.0
        && py >= 2.0
        && px < fields.width as f32 - 2.0
        && py < fields.height as f32 - 2.0
        && (fields.clutter_keep.data.is_empty() || fields.clutter_keep.sample(px, py) >= 0.25)
        && (fields.unreached_mask.data.is_empty() || fields.unreached_mask.sample(px, py) < 0.5)
        && (fields.reach.fade.data.is_empty() || fields.reach.fade.sample(px, py) > 0.25)
}

fn seed_food(fields: &RoomFields, gw: usize, gh: usize, rng: &mut Rng) -> (Vec<[f32; 2]>, bool) {
    let mut nodes: Vec<[f32; 2]> = Vec::with_capacity(MAX_FOOD);
    if gw < 4 || gh < 4 || fields.width == 0 || fields.height == 0 {
        return (nodes, false);
    }
    let (sx, sy) = (
        gw as f32 / fields.width as f32,
        gh as f32 / fields.height as f32,
    );
    let push_unique = |nodes: &mut Vec<[f32; 2]>, px: f32, py: f32| {
        if nodes.len() >= MAX_FOOD || !node_allowed(fields, px, py) {
            return;
        }
        let (gx, gy) = (px * sx, py * sy);
        if gx < 2.0 || gx > (gw - 3) as f32 || gy < 2.0 || gy > (gh - 3) as f32 {
            return;
        }
        if nodes.iter().all(|n| (n[0] - gx).hypot(n[1] - gy) >= 8.0) {
            nodes.push([gx, gy]);
        }
    };
    for corner in &fields.anchors.corners {
        push_unique(&mut nodes, corner.at[0], corner.at[1]);
    }
    for rail in fields.anchors.rails() {
        for t in [0.0_f32, 0.5, 1.0] {
            let p = rail.at(t);
            let q = if node_allowed(fields, p[0], p[1]) {
                p
            } else {
                [p[0] + rail.normal[0] * 2.5, p[1] + rail.normal[1] * 2.5]
            };
            push_unique(&mut nodes, q[0], q[1]);
        }
    }
    let (wu, hu) = (fields.width as usize, fields.height as usize);
    let short = fields.width.min(fields.height) as f32;
    if fields.unreached_edges.data.len() == wu * hu && nodes.len() < MAX_FOOD {
        let step = ((short * 0.05) as usize).max(3);
        for y in (2..hu.saturating_sub(2)).step_by(step) {
            for x in (2..wu.saturating_sub(2)).step_by(step) {
                if nodes.len() >= MAX_FOOD || fields.unreached_edges.data[y * wu + x] <= 0.5 {
                    continue;
                }
                let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
                if let Some(n) = fields.unreached_outward(fx, fy) {
                    push_unique(&mut nodes, fx + n[0] * 3.0, fy + n[1] * 3.0);
                }
            }
        }
    }
    for peak in &fields.anchors.peaks {
        push_unique(&mut nodes, peak.at[0], peak.at[1]);
    }
    if nodes.len() < 2 {
        for rail in fields.anchors.ledges.iter().chain(&fields.anchors.lips) {
            for t in [0.0_f32, 0.5, 1.0] {
                let p = rail.at(t);
                push_unique(&mut nodes, p[0], p[1]);
            }
        }
    }
    if nodes.len() < 2 && fields.edge_dt.data.len() == wu * hu {
        let step = ((short * 0.07) as usize).max(4);
        for y in (3..hu.saturating_sub(3)).step_by(step) {
            for x in (3..wu.saturating_sub(3)).step_by(step) {
                if fields.edge_dt.data[y * wu + x] <= 1.0 {
                    let g = fields.edge_grad.sample(x as f32 + 0.5, y as f32 + 0.5);
                    push_unique(&mut nodes, x as f32 + g[0] * 2.0, y as f32 + g[1] * 2.0);
                }
            }
        }
    }
    let has_anchors = !nodes.is_empty();
    if nodes.len() < 2 && !has_anchors {
        for [ax, ay] in [[0.24_f32, 0.30], [0.76, 0.30], [0.24, 0.70], [0.76, 0.70]] {
            let jx = (rng.f32() - 0.5) * 0.08;
            let jy = (rng.f32() - 0.5) * 0.08;
            push_unique(
                &mut nodes,
                (ax + jx) * fields.width as f32,
                (ay + jy) * fields.height as f32,
            );
        }
    }
    (nodes, has_anchors)
}

fn build_wall_guide(
    fields: &RoomFields,
    gw: usize,
    gh: usize,
    has_anchors: bool,
    food: &[[f32; 2]],
) -> Vec<f32> {
    if !has_anchors || gw == 0 || gh == 0 {
        return vec![1.0; gw * gh];
    }
    let (sx, sy) = (
        fields.width as f32 / gw as f32,
        fields.height as f32 / gh as f32,
    );
    let falloff = (fields.width.min(fields.height) as f32 * 0.14).max(8.0);
    let has_rim = !fields.unreached_edges.data.is_empty();
    let has_edge = !fields.edge_dt.data.is_empty();
    let mut guide = vec![0.0f32; gw * gh];
    for gy in 0..gh {
        for gx in 0..gw {
            let (px, py) = ((gx as f32 + 0.5) * sx, (gy as f32 + 0.5) * sy);
            if !node_allowed(fields, px, py) {
                continue;
            }
            let mut d = (fields.width + fields.height) as f32;
            if has_edge {
                d = d.min(fields.edge_dt.sample(px, py));
            }
            if has_rim {
                d = d.min(fields.unreached_dt.sample(px, py));
            }
            for &[fx, fy] in food {
                d = d.min((fx * sx - px).hypot(fy * sy - py));
            }
            guide[gy * gw + gx] = (-d / falloff).exp().clamp(0.0, 1.0);
        }
    }
    guide
}

fn sample_field(
    trail: &[f32],
    guide: &[f32],
    guide_w: f32,
    (gw, gh): (usize, usize),
    (x, y): (f32, f32),
    angle: f32,
    dist: f32,
) -> f32 {
    let sx = (x + angle.cos() * dist).round() as isize;
    let sy = (y + angle.sin() * dist).round() as isize;
    if sx < 1
        || sy < 1
        || sx >= (gw.saturating_sub(1)) as isize
        || sy >= (gh.saturating_sub(1)) as isize
    {
        return -1.0;
    }
    let idx = sy as usize * gw + sx as usize;
    trail[idx] + guide_w * guide[idx]
}

fn is_blocked(gx: usize, gy: usize, gw: usize, gh: usize, drive: &Drive<'_>) -> bool {
    let (w, h) = (drive.fields.width, drive.fields.height);
    if w == 0 || h == 0 || gw == 0 || gh == 0 {
        return true;
    }
    let (fx, fy) = (
        gx as f32 / gw as f32 * w as f32,
        gy as f32 / gh as f32 * h as f32,
    );
    let (px, py) = ((fx as u32).min(w - 1), (fy as u32).min(h - 1));
    if drive.people.width == w
        && drive.people.height == h
        && drive.people.is_consistent()
        && drive.people.get(px, py) > 0
    {
        return true;
    }
    if (!drive.fields.unreached_mask.data.is_empty()
        && drive.fields.unreached_mask.sample(fx, fy) >= 0.5)
        || (!drive.fields.reach.fade.data.is_empty()
            && drive.fields.reach.fade.sample(fx, fy) <= 0.25)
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

fn wrap_angle(mut a: f32) -> f32 {
    while a > std::f32::consts::PI {
        a -= std::f32::consts::TAU;
    }
    while a < -std::f32::consts::PI {
        a += std::f32::consts::TAU;
    }
    a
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
    trail: &[f32],
    look: &SlimeLook,
    drive: &Drive<'_>,
) {
    out.width = w;
    out.height = h;
    let (wu, hu) = (w as usize, h as usize);
    if out.data.len() != wu * hu * 4 {
        out.data.resize(wu * hu * 4, 0);
    }
    if gw == 0 || gh == 0 || wu == 0 || hu == 0 {
        return;
    }
    let defaults = [0.95_f32, 0.78, 0.34];
    let [cr, cg, cb] = std::array::from_fn(|i| {
        if look.colour[i].is_finite() {
            look.colour[i].clamp(0.0, 1.0)
        } else {
            defaults[i]
        }
    });
    let people_ok =
        drive.people.width == w && drive.people.height == h && drive.people.is_consistent();
    let clutter_ok = drive.respect_clutter
        && drive.fields.clutter_keep.width == w
        && drive.fields.clutter_keep.height == h
        && drive.fields.clutter_keep.data.len() == wu * hu;
    let unreached_ok = drive.fields.unreached_mask.width == w
        && drive.fields.unreached_mask.height == h
        && drive.fields.unreached_mask.data.len() == wu * hu;
    let (scale_x, scale_y) = (gw as f32 / wu as f32, gh as f32 / hu as f32);
    let (max_x, max_y) = ((gw - 1) as f32, (gh - 1) as f32);
    for y in 0..hu {
        let fy = ((y as f32 + 0.5) * scale_y - 0.5).clamp(0.0, max_y);
        let (y0, ty) = (fy.floor() as usize, fy - fy.floor());
        let (r0, r1) = (y0 * gw, (y0 + 1).min(gh - 1) * gw);
        for x in 0..wu {
            let off = (y * wu + x) * 4;
            if x == 0 || y == 0 || x + 1 == wu || y + 1 == hu {
                out.data[off..off + 4].copy_from_slice(&[0, 0, 0, 0]);
                continue;
            }
            let fx = ((x as f32 + 0.5) * scale_x - 0.5).clamp(0.0, max_x);
            let (x0, tx) = (fx.floor() as usize, fx - fx.floor());
            let x1 = (x0 + 1).min(gw - 1);
            let top = trail[r0 + x0] * (1.0 - tx) + trail[r0 + x1] * tx;
            let bot = trail[r1 + x0] * (1.0 - tx) + trail[r1 + x1] * tx;
            let mut val = top * (1.0 - ty) + bot * ty;
            if clutter_ok {
                val *= drive.fields.clutter_keep.data[y * wu + x].clamp(0.0, 1.0);
            }
            if unreached_ok {
                val *= (1.0 - drive.fields.unreached_mask.data[y * wu + x]).clamp(0.0, 1.0);
            }
            if people_ok && drive.people.data[y * wu + x] > 0 {
                val = 0.0;
            }
            if val <= 0.004 {
                out.data[off..off + 4].copy_from_slice(&[0, 0, 0, 0]);
            } else {
                out.data[off..off + 4].copy_from_slice(&[
                    (val * cr * 255.0).round().clamp(0.0, 255.0) as u8,
                    (val * cg * 255.0).round().clamp(0.0, 255.0) as u8,
                    (val * cb * 255.0).round().clamp(0.0, 255.0) as u8,
                    255,
                ]);
            }
        }
    }
    drive.fields.reach.fade_rgba(&mut out.data);
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;
    use crate::reach::Reach;
    use crate::room_features::FeatureKind;
    use crate::room_fields::{Field, Layers};
    use crate::room_fx::nature::fixture::feature;
    use crate::Gray;

    const SIZE: (u32, u32) = (160, 90);

    fn fields_with(albedo: u8, obstacles: &[[u32; 4]], clutter: Option<[u32; 4]>) -> RoomFields {
        let photo = Rgba::from_fn(SIZE.0, SIZE.1, |_, _| [albedo, albedo, albedo, 255]);
        let (mut off_wall, mut edges) = (Field::new(SIZE.0, SIZE.1), Gray::new(SIZE.0, SIZE.1));
        for &[x0, y0, x1, y1] in obstacles {
            for y in y0..y1 {
                for x in x0..x1 {
                    off_wall.data[y as usize * SIZE.0 as usize + x as usize] = 0.85;
                    if x == x0 || x + 1 == x1 || y == y0 || y + 1 == y1 {
                        edges.set(x, y, 255);
                    }
                }
            }
        }
        let mut fields = RoomFields::compute(&Layers {
            size: SIZE,
            edges: &edges,
            off_wall: &off_wall,
            steps: &Gray::new(SIZE.0, SIZE.1),
            unreached: &Gray::new(SIZE.0, SIZE.1),
            features: &[],
            photo: &photo,
            blur: None,
            projector_per_px: 1.0,
            reach: Some(&Reach::whole(SIZE.0, SIZE.1)),
        });
        if let Some([x0, y0, x1, y1]) = clutter {
            for y in y0..y1 {
                for x in x0..x1 {
                    fields.clutter_keep.data[y as usize * SIZE.0 as usize + x as usize] = 0.0;
                }
            }
        }
        fields
    }

    #[test]
    fn deterministic_for_same_seed_and_time() {
        let fields = fields_with(90, &[[28, 32, 46, 58], [114, 32, 132, 58]], None);
        let people = Gray::new(SIZE.0, SIZE.1);
        let drive = Drive::quiet(&fields, &people, 0.9);
        let run = |seed: u64| {
            let (mut fx, mut out) = (SlimeRoads::new(&fields, seed), Rgba::default());
            for _ in 0..45 {
                fx.render_default(&mut out, &drive, 1.0 / 30.0);
            }
            out
        };
        assert_eq!(run(42), run(42));
        assert_ne!(run(42), run(43));
    }

    #[test]
    fn stays_black_on_borders_clutter_and_people() {
        let fields = fields_with(90, &[], Some([40, 20, 70, 70]));
        let people = Gray::from_fn(SIZE.0, SIZE.1, |x, y| {
            if (95..125).contains(&x) && (15..75).contains(&y) {
                255
            } else {
                0
            }
        });
        let drive = Drive::quiet(&fields, &people, 1.0);
        let (mut fx, mut out) = (SlimeRoads::new(&fields, 7), Rgba::default());
        for _ in 0..90 {
            fx.render_default(&mut out, &drive, 1.0 / 30.0);
        }
        for y in 20..70 {
            for x in 40..70 {
                assert_eq!(out.get(x, y), [0, 0, 0, 0]);
            }
        }
        for y in 15..75 {
            for x in 95..125 {
                assert_eq!(out.get(x, y), [0, 0, 0, 0]);
            }
        }
        for x in 0..SIZE.0 {
            assert_eq!(out.get(x, 0), [0, 0, 0, 0]);
            assert_eq!(out.get(x, SIZE.1 - 1), [0, 0, 0, 0]);
        }
    }

    #[test]
    fn peak_caps_respect_dark_and_pale_walls() {
        for (albedo, cap) in [(80u8, MAX_PEAK_DARK), (220u8, MAX_PEAK_PALE)] {
            let fields = fields_with(albedo, &[], None);
            let people = Gray::new(SIZE.0, SIZE.1);
            let drive = Drive::quiet(&fields, &people, 1.0);
            let (mut fx, mut out) = (SlimeRoads::new(&fields, 13), Rgba::default());
            let max_u8 = (cap * 255.0).ceil() as u8 + 1;
            for _ in 0..120 {
                fx.render_default(&mut out, &drive, 1.0 / 30.0);
                for px in out.data.chunks_exact(4) {
                    assert!(px[0] <= max_u8 && px[1] <= max_u8 && px[2] <= max_u8);
                }
            }
        }
    }

    #[test]
    fn beat_pulses_stay_within_three_hz_and_block_rise_limit() {
        let fields = fields_with(90, &[[28, 32, 46, 58], [114, 32, 132, 58]], None);
        let people = Gray::new(SIZE.0, SIZE.1);
        let (mut fx, mut out) = (SlimeRoads::new(&fields, 19), Rgba::default());
        let mut history = Vec::with_capacity(600);
        let (wu, hu) = (SIZE.0 as usize, SIZE.1 as usize);
        for i in 0..600 {
            let pulse = if i % 3 == 0 { 1.0 } else { 0.0 };
            let drive = Drive {
                fields: &fields,
                people: &people,
                raw_beat: pulse,
                beat: pulse,
                trigger: pulse,
                audio: 1.0,
                intensity: 1.0,
                respect_clutter: true,
                real_dt: Some(1.0 / 30.0),
                lamps: crate::room_fx::Lamps::default(),
            };
            fx.render_default(&mut out, &drive, 1.0 / 30.0);
            let (mut means, mut counts) = (
                [0.0f32; BLOCK_COLS * BLOCK_ROWS],
                [0u32; BLOCK_COLS * BLOCK_ROWS],
            );
            for (idx, px) in out.data.chunks_exact(4).enumerate() {
                let cell = block_cell(idx, wu, hu);
                means[cell] += (0.2126 * f32::from(px[0])
                    + 0.7152 * f32::from(px[1])
                    + 0.0722 * f32::from(px[2]))
                    / 255.0;
                counts[cell] += 1;
            }
            for (m, &cnt) in means.iter_mut().zip(&counts) {
                if cnt > 0 {
                    *m /= cnt as f32;
                }
            }
            history.push(means);
        }
        for c in 0..(BLOCK_COLS * BLOCK_ROWS) {
            let (mut rises, mut low) = (Vec::new(), history[0][c]);
            for (i, frame) in history.iter().enumerate() {
                low = low.min(frame[c]);
                if frame[c] - low >= 0.10 {
                    rises.push(i);
                    low = frame[c];
                }
            }
            let max_per_sec = rises
                .iter()
                .map(|&t| rises.iter().filter(|&&u| (t..t + 30).contains(&u)).count())
                .max()
                .unwrap_or(0);
            assert!(max_per_sec <= 2, "block {c}: {max_per_sec} rises/s");
        }
    }

    #[test]
    fn grows_roads_between_two_obstacles() {
        let fields = fields_with(90, &[[28, 32, 46, 58], [114, 32, 132, 58]], None);
        let people = Gray::new(SIZE.0, SIZE.1);
        let drive = Drive::quiet(&fields, &people, 1.0);
        let mut fx = SlimeRoads::new(&fields, 23);
        assert!(
            fx.food_nodes().len() >= 2,
            "expected anchors on both obstacles"
        );
        let mut out = Rgba::default();
        for _ in 0..180 {
            fx.render_default(&mut out, &drive, 1.0 / 30.0);
        }
        let lit_corridor = (20..70)
            .flat_map(|y| (52..108).map(move |x| (x, y)))
            .filter(|&(x, y)| {
                let px = out.get(x, y);
                px[0] > 0 || px[1] > 0 || px[2] > 0
            })
            .count();
        assert!(
            lit_corridor >= 20,
            "expected roads linking obstacles, got {lit_corridor} px"
        );
    }

    #[test]
    fn anchors_to_rails_and_unreached_rims_and_stays_off_unreached_interiors() {
        let photo = Rgba::from_fn(SIZE.0, SIZE.1, |_, _| [95, 95, 95, 255]);
        let unreached = Gray::from_fn(SIZE.0, SIZE.1, |x, y| {
            if (60..130).contains(&x) && (26..72).contains(&y) {
                255
            } else {
                0
            }
        });
        let rail = feature(FeatureKind::Ledge, 0.08, 0.22, 0.34, 0.25);
        let fields = RoomFields::compute(&Layers {
            size: SIZE,
            edges: &Gray::new(SIZE.0, SIZE.1),
            off_wall: &Field::new(SIZE.0, SIZE.1),
            steps: &Gray::new(SIZE.0, SIZE.1),
            unreached: &unreached,
            features: &[rail],
            photo: &photo,
            blur: None,
            projector_per_px: 1.0,
            reach: Some(&Reach::whole(SIZE.0, SIZE.1)),
        });
        let people = Gray::new(SIZE.0, SIZE.1);
        let drive = Drive::quiet(&fields, &people, 1.0);
        let mut fx = SlimeRoads::new(&fields, 37);
        assert!(fx.has_anchors);
        assert!(fx.food_nodes().len() >= 2);
        let mut out = Rgba::default();
        for _ in 0..150 {
            fx.render_default(&mut out, &drive, 1.0 / 30.0);
        }
        assert!(out.data.iter().any(|&b| b > 0));
        for y in 28..70 {
            for x in 62..128 {
                assert_eq!(
                    out.get(x, y),
                    [0, 0, 0, 0],
                    "bleed inside unreached at ({x},{y})"
                );
            }
        }
        for x in 0..SIZE.0 {
            assert_eq!(out.get(x, 0), [0, 0, 0, 0]);
            assert_eq!(out.get(x, SIZE.1 - 1), [0, 0, 0, 0]);
        }
    }

    #[test]
    fn fades_in_and_out_over_two_seconds_and_cuts_black() {
        let fields = fields_with(90, &[], None);
        let people = Gray::new(SIZE.0, SIZE.1);
        let drive = Drive::quiet(&fields, &people, 1.0);
        let (mut fx, mut out) = (SlimeRoads::new(&fields, 31), Rgba::default());
        fx.render_default(&mut out, &drive, 0.0);
        assert!(out.data.iter().all(|&b| b == 0));
        for _ in 0..60 {
            fx.render_default(&mut out, &drive, 1.0 / 30.0);
        }
        assert!(out.data.iter().any(|&b| b > 0));
        fx.set_active(false);
        for _ in 0..60 {
            fx.render_default(&mut out, &drive, 1.0 / 30.0);
        }
        assert!(out.data.iter().all(|&b| b == 0));
        fx.set_active(true);
        for _ in 0..60 {
            fx.render_default(&mut out, &drive, 1.0 / 30.0);
        }
        assert!(out.data.iter().any(|&b| b > 0));
        fx.cut_black();
        fx.render_default(&mut out, &drive, 0.0);
        assert!(out.data.iter().all(|&b| b == 0));
    }
}
