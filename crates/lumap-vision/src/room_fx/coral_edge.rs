//! **Coral Edge**: living ribbons start along the scan's real rails and cleaned unreached
//! rims, folding and branching like brain coral without ever crossing themselves, crossing a
//! room edge, entering unreached cutouts, or lighting keep-dark clutter or people.
//!
//! Runs deterministically on a ~160-wide simulation grid with fixed-size ribbon and raster
//! buffers (zero runtime allocations after construction). Eases in and out over two seconds,
//! keeps peak light under two thirds of full light (one third on pale walls), fades to exact
//! black before the border of the light, and caps beat pulses and per-block brightness rises
//! strictly within 3 Hz.

use super::nature::Drive;
use crate::image::Rgba;
use crate::room_fields::RoomFields;

const SIM_WIDTH: usize = 160;
const MAX_RIBBONS: usize = 8;
const MAX_SEED_RIBBONS: usize = 5;
const MAX_NODES: usize = 64;
const MIN_NODES: usize = 14;
const BRANCH_START_NODES: usize = 8;
const FADE_SECS: f32 = 2.0;
const MIN_PULSE_GAP_SECS: f32 = 0.45;
const BLOCK_COLS: usize = 8;
const BLOCK_ROWS: usize = 6;
const MAX_RISE_PER_SEC: f32 = 0.25;
/// Peak channel cap on dark/mid walls (two thirds of full light).
pub const MAX_PEAK_DARK: f32 = 2.0 / 3.0;
/// Peak channel cap on pale walls (one third of full light).
pub const MAX_PEAK_PALE: f32 = 1.0 / 3.0;
const PALE_WALL_LUMA: f32 = 0.62;
const MAX_NODE_STEP: f32 = 0.42;

/// User-adjustable settings for [`CoralEdge`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct CoralLook {
    /// Growth speed, `0..=1`.
    pub speed: f32,
    /// How tightly the folds pack together, `0..=1`.
    pub tightness: f32,
    /// Ribbon colour as straight RGB, each channel `0..=1`.
    pub colour: [f32; 3],
}

impl Default for CoralLook {
    fn default() -> Self {
        Self {
            speed: 0.65,
            tightness: 0.55,
            colour: [0.96, 0.56, 0.48],
        }
    }
}

#[derive(Debug, Clone, Copy)]
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed ^ 0xd6e8_feb8_6659_fd93)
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

#[derive(Debug, Clone)]
struct Ribbon {
    nodes: Vec<[f32; 2]>,
    receding: bool,
    split_accum: f32,
    is_branch: bool,
}

impl Ribbon {
    fn empty(is_branch: bool) -> Self {
        Self {
            nodes: Vec::with_capacity(MAX_NODES),
            receding: false,
            split_accum: 0.0,
            is_branch,
        }
    }
}

/// Pure-Rust generative Coral Edge differential-growth simulation on a ~160-wide grid.
#[derive(Debug, Clone)]
pub struct CoralEdge {
    out_w: u32,
    out_h: u32,
    gw: usize,
    gh: usize,
    seed: u64,
    rng: Rng,
    time: f32,
    active: bool,
    fade: f32,
    pulse: f32,
    pulse_cooldown: f32,
    last_hit: f32,
    branch_cooldown: f32,
    wall_luma: f32,
    ribbons: Vec<Ribbon>,
    scratch: Vec<[f32; 2]>,
    raster: Vec<f32>,
    limited: Vec<f32>,
    cap: BlockCap,
}

impl CoralEdge {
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
        let (n, mut rng, mut ribbons) = (gw * gh, Rng::new(seed), Vec::with_capacity(MAX_RIBBONS));
        seed_ribbons(fields, gw, gh, &mut rng, &mut ribbons);
        while ribbons.len() < MAX_RIBBONS {
            ribbons.push(Ribbon::empty(true));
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
            fade: 0.0,
            pulse: 0.0,
            pulse_cooldown: 0.0,
            last_hit: 0.0,
            branch_cooldown: 0.8,
            wall_luma: mean_luma(fields),
            ribbons,
            scratch: Vec::with_capacity(MAX_NODES),
            raster: vec![0.0; n],
            limited: vec![0.0; n],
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

    /// Total number of curve nodes across all active ribbons.
    #[must_use]
    pub fn node_count(&self) -> usize {
        self.ribbons.iter().map(|r| r.nodes.len()).sum()
    }

    /// Number of active coral ribbons (primary edge ribbons plus budded branches).
    #[must_use]
    pub fn ribbon_count(&self) -> usize {
        self.ribbons.iter().filter(|r| !r.nodes.is_empty()).count()
    }

    /// Returns `true` if any two non-adjacent segments of any ribbon intersect.
    #[must_use]
    pub fn has_self_crossing(&self) -> bool {
        self.ribbons.iter().any(|r| {
            let len = r.nodes.len();
            if len < 4 {
                return false;
            }
            for i in 0..(len - 1) {
                for j in (i + 2)..(len - 1) {
                    if segments_intersect(r.nodes[i], r.nodes[i + 1], r.nodes[j], r.nodes[j + 1]) {
                        return true;
                    }
                }
            }
            false
        })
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
        self.active = false;
        self.fade = 0.0;
        self.pulse = 0.0;
        self.raster.fill(0.0);
        self.limited.fill(0.0);
        self.cap.reset();
    }

    /// Renders with default [`CoralLook`].
    pub fn render_default(&mut self, out: &mut Rgba, drive: &Drive<'_>, dt: f32) {
        self.render(out, drive, &CoralLook::default(), dt);
    }

    /// Advances differential growth and draws straight RGBA pixels into `out`.
    pub fn render(&mut self, out: &mut Rgba, drive: &Drive<'_>, look: &CoralLook, dt: f32) {
        let (w, h) = (drive.fields.width, drive.fields.height);
        if w != self.out_w || h != self.out_h {
            *self = Self::new(drive.fields, self.seed);
        }
        if self.gw < 6 || self.gh < 6 {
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
        self.step_growth(drive, look, step);
        self.rasterize();
        let cap = if self.wall_luma >= PALE_WALL_LUMA {
            MAX_PEAK_PALE
        } else {
            MAX_PEAK_DARK
        };
        let gain = (0.35 + 0.65 * drive.strength()) * (1.0 + self.pulse) * self.fade;
        self.limited.copy_from_slice(&self.raster);
        for v in &mut self.limited {
            *v *= gain;
        }
        self.cap
            .apply(&mut self.limited, self.gw, self.gh, cap, real_dt);
        upsample_rgba(out, (w, h), (self.gw, self.gh), &self.limited, look, drive);
    }

    fn update_fade_and_pulse(&mut self, drive: &Drive<'_>, real_dt: f32) {
        let d = real_dt / FADE_SECS;
        self.fade = if self.active {
            (self.fade + d).min(1.0)
        } else {
            (self.fade - d).max(0.0)
        };
        self.pulse_cooldown = (self.pulse_cooldown - real_dt).max(0.0);
        let hit = drive.hit();
        if hit > 0.65 && self.last_hit <= 0.65 && self.pulse_cooldown <= 0.0 {
            self.pulse = 0.35;
            self.pulse_cooldown = MIN_PULSE_GAP_SECS;
        }
        self.last_hit = hit;
        self.pulse = (self.pulse - real_dt * 0.85).max(0.0);
    }

    fn step_growth(&mut self, drive: &Drive<'_>, look: &CoralLook, dt: f32) {
        if dt <= 0.0 {
            return;
        }
        let (speed, tight) = (look.speed.clamp(0.0, 1.0), look.tightness.clamp(0.0, 1.0));
        let (repel_r, ideal_len) = (8.5 - 3.5 * tight, 2.5 - 0.75 * tight);
        let step_scale = (0.5 + 1.2 * speed + self.pulse * 0.8) * dt * 10.0;
        let (max_gx, max_gy) = ((self.gw - 3) as f32, (self.gh - 3) as f32);
        let scale_xy = (
            self.out_w as f32 / self.gw as f32,
            self.out_h as f32 / self.gh as f32,
        );
        for r_idx in 0..self.ribbons.len() {
            let n_len = self.ribbons[r_idx].nodes.len();
            if n_len < 3 {
                continue;
            }
            for i in 1..(n_len - 1) {
                let jitter = (self.rng.f32() - 0.5) * 0.1;
                let (fx, fy) = node_force(
                    &self.ribbons,
                    (r_idx, i),
                    repel_r,
                    self.time + jitter,
                    scale_xy,
                    drive.fields,
                );
                let mag = fx.hypot(fy);
                if mag <= 1e-5 {
                    continue;
                }
                let p = self.ribbons[r_idx].nodes[i];
                let s = (mag * step_scale).min(MAX_NODE_STEP) / mag;
                let cand = [
                    (p[0] + fx * s).clamp(2.0, max_gx),
                    (p[1] + fy * s).clamp(2.0, max_gy),
                ];
                if !is_blocked_grid(cand, self.gw, self.gh, drive)
                    && !move_would_cross(&self.ribbons[r_idx].nodes, i, cand)
                {
                    self.ribbons[r_idx].nodes[i] = cand;
                }
            }
            self.advance_ribbon_length(r_idx, speed, ideal_len, dt);
        }
        self.branch_cooldown = (self.branch_cooldown - dt).max(0.0);
        if self.branch_cooldown <= 0.0 && self.maybe_bud_branch(drive) {
            self.branch_cooldown = 1.6;
        }
    }

    fn advance_ribbon_length(&mut self, r_idx: usize, speed: f32, ideal_len: f32, dt: f32) {
        let r = &mut self.ribbons[r_idx];
        let rate = if r.is_branch {
            0.55 + 2.4 * speed + self.pulse * 1.4
        } else {
            0.8 + 3.6 * speed + self.pulse * 2.0
        };
        r.split_accum += rate * dt;
        let cap_n = if r.is_branch {
            MAX_NODES / 2 + 8
        } else {
            MAX_NODES
        };
        while r.split_accum >= 1.0 {
            r.split_accum -= 1.0;
            if r.receding {
                if r.nodes.len() > MIN_NODES.min(BRANCH_START_NODES) {
                    r.nodes.pop();
                } else {
                    r.receding = false;
                }
            } else if r.nodes.len() >= cap_n {
                r.receding = true;
            } else {
                subdivide_one(&mut r.nodes, &mut self.scratch, ideal_len);
            }
        }
    }

    fn maybe_bud_branch(&mut self, drive: &Drive<'_>) -> bool {
        let Some(slot) = self.ribbons.iter().position(|r| r.nodes.is_empty()) else {
            return false;
        };
        let (max_gx, max_gy) = ((self.gw - 3) as f32, (self.gh - 3) as f32);
        let mut choice: Option<([f32; 2], [f32; 2])> = None;
        for parent in self
            .ribbons
            .iter()
            .filter(|r| !r.is_branch && r.nodes.len() >= 18)
        {
            let pick = 2 + (self.rng.next_u32() as usize) % (parent.nodes.len() - 4);
            let (p, a, b) = (
                parent.nodes[pick],
                parent.nodes[pick - 1],
                parent.nodes[pick + 1],
            );
            let (tx, ty) = (b[0] - a[0], b[1] - a[1]);
            let tl = tx.hypot(ty).max(1e-4);
            let sign = if self.rng.f32() < 0.5 { 1.0 } else { -1.0 };
            for s in [sign, -sign] {
                let n = [-ty / tl * s, tx / tl * s];
                let ok = (1..=4).all(|k| {
                    let q = [
                        p[0] + n[0] * (k as f32 * 2.2),
                        p[1] + n[1] * (k as f32 * 2.2),
                    ];
                    q[0] >= 2.0
                        && q[1] >= 2.0
                        && q[0] <= max_gx
                        && q[1] <= max_gy
                        && !is_blocked_grid(q, self.gw, self.gh, drive)
                });
                if ok {
                    choice = Some((p, n));
                    break;
                }
            }
            if choice.is_some() {
                break;
            }
        }
        let Some((origin, n)) = choice else {
            return false;
        };
        let branch = &mut self.ribbons[slot];
        branch.nodes.clear();
        branch.receding = false;
        branch.split_accum = 0.0;
        branch.is_branch = true;
        for i in 0..BRANCH_START_NODES {
            let (d, wob) = (2.0 + i as f32 * 1.1, (i as f32 * 0.9).sin() * 0.6);
            let q = [
                (origin[0] + n[0] * d - n[1] * wob).clamp(2.0, max_gx),
                (origin[1] + n[1] * d + n[0] * wob).clamp(2.0, max_gy),
            ];
            if is_blocked_grid(q, self.gw, self.gh, drive) {
                break;
            }
            branch.nodes.push(q);
        }
        if branch.nodes.len() < 4 {
            branch.nodes.clear();
            return false;
        }
        true
    }

    fn rasterize(&mut self) {
        self.raster.fill(0.0);
        let (gw, gh) = (self.gw, self.gh);
        for ribbon in &self.ribbons {
            let radius = if ribbon.is_branch { 1.3_f32 } else { 1.6_f32 };
            for i in 0..ribbon.nodes.len().saturating_sub(1) {
                let (a, b) = (ribbon.nodes[i], ribbon.nodes[i + 1]);
                let x0 = (a[0].min(b[0]) - radius).floor().max(1.0) as usize;
                let x1 = (a[0].max(b[0]) + radius).ceil().min((gw - 2) as f32) as usize;
                let y0 = (a[1].min(b[1]) - radius).floor().max(1.0) as usize;
                let y1 = (a[1].max(b[1]) + radius).ceil().min((gh - 2) as f32) as usize;
                for y in y0..=y1 {
                    for x in x0..=x1 {
                        let d = point_seg_dist([x as f32 + 0.5, y as f32 + 0.5], a, b);
                        if d < radius {
                            let v = 1.0 - d / radius;
                            let soft = v * v * (3.0 - 2.0 * v);
                            let idx = y * gw + x;
                            if soft > self.raster[idx] {
                                self.raster[idx] = soft;
                            }
                        }
                    }
                }
            }
        }
    }
}

fn node_force(
    ribbons: &[Ribbon],
    (r_idx, i): (usize, usize),
    repel_r: f32,
    phase: f32,
    (sx, sy): (f32, f32),
    fields: &RoomFields,
) -> (f32, f32) {
    let nodes = &ribbons[r_idx].nodes;
    let (p, prev, next) = (nodes[i], nodes[i - 1], nodes[i + 1]);
    let mut fx = (prev[0] + next[0] - 2.0 * p[0]) * 0.30;
    let mut fy = (prev[1] + next[1] - 2.0 * p[1]) * 0.30;
    let repel_r2 = repel_r * repel_r;
    for (o_idx, other) in ribbons.iter().enumerate() {
        for (j, &q) in other.nodes.iter().enumerate() {
            if o_idx == r_idx && j.abs_diff(i) <= 2 {
                continue;
            }
            let (dx, dy) = (p[0] - q[0], p[1] - q[1]);
            let d2 = dx * dx + dy * dy;
            if d2 > 1e-4 && d2 < repel_r2 {
                let d = d2.sqrt();
                let push = (1.0 - d / repel_r) * if o_idx == r_idx { 0.55 } else { 0.35 };
                fx += (dx / d) * push;
                fy += (dy / d) * push;
            }
        }
    }
    let (tx, ty) = (next[0] - prev[0], next[1] - prev[1]);
    let tl = tx.hypot(ty).max(1e-4);
    let wave = (phase * 1.4 + i as f32 * 0.77 + r_idx as f32 * 1.9).sin() * 0.24;
    fx += (-ty / tl) * wave;
    fy += (tx / tl) * wave;
    let (px, py) = (p[0] * sx, p[1] * sy);
    let ed = fields.edge_dt.sample(px, py);
    if ed < 4.5 {
        let g = fields.edge_grad.sample(px, py);
        let push = (4.5 - ed) / 4.5 * 0.42;
        fx += g[0] * push;
        fy += g[1] * push;
    }
    if !fields.unreached_dt.data.is_empty() && fields.unreached_mask.sample(px, py) < 0.5 {
        let ud = fields.unreached_dt.sample(px, py);
        if ud < 4.0 {
            let g = fields.unreached_grad.sample(px, py);
            let push = (4.0 - ud) / 4.0 * 0.5;
            fx += g[0] * push;
            fy += g[1] * push;
        }
    }
    (fx, fy)
}

fn subdivide_one(nodes: &mut Vec<[f32; 2]>, scratch: &mut Vec<[f32; 2]>, ideal_len: f32) {
    if nodes.len() >= MAX_NODES || nodes.len() < 2 {
        return;
    }
    let (mut best_i, mut best_d) = (None, ideal_len);
    for i in 0..(nodes.len() - 1) {
        let d = (nodes[i + 1][0] - nodes[i][0]).hypot(nodes[i + 1][1] - nodes[i][1]);
        if d > best_d {
            best_d = d;
            best_i = Some(i);
        }
    }
    let Some(i) = best_i else {
        return;
    };
    let mid = [
        0.5 * (nodes[i][0] + nodes[i + 1][0]),
        0.5 * (nodes[i][1] + nodes[i + 1][1]),
    ];
    scratch.clear();
    scratch.extend_from_slice(&nodes[..=i]);
    scratch.push(mid);
    scratch.extend_from_slice(&nodes[(i + 1)..]);
    std::mem::swap(nodes, scratch);
}

fn px_open(fields: &RoomFields, px: f32, py: f32) -> bool {
    px >= 1.0
        && py >= 1.0
        && px < fields.width as f32 - 1.0
        && py < fields.height as f32 - 1.0
        && (fields.clutter_keep.data.is_empty() || fields.clutter_keep.sample(px, py) >= 0.35)
        && (fields.unreached_mask.data.is_empty() || fields.unreached_mask.sample(px, py) < 0.5)
        && (fields.reach.fade.data.is_empty() || fields.reach.fade.sample(px, py) > 0.25)
}

fn push_seed_seg(
    fields: &RoomFields,
    (gw, gh): (usize, usize),
    rng: &mut Rng,
    (a, b): ([f32; 2], [f32; 2]),
    out: &mut Vec<Ribbon>,
) {
    let (dx, dy) = (b[0] - a[0], b[1] - a[1]);
    let len = dx.hypot(dy);
    if out.len() >= MAX_SEED_RIBBONS || len < 6.0 {
        return;
    }
    let mid = [0.5 * (a[0] + b[0]), 0.5 * (a[1] + b[1])];
    let apart = out.iter().all(|r| {
        r.nodes.is_empty()
            || (r.nodes[r.nodes.len() / 2][0] - mid[0])
                .hypot(r.nodes[r.nodes.len() / 2][1] - mid[1])
                >= 10.0
    });
    if !apart {
        return;
    }
    let (sx, sy) = (
        fields.width as f32 / gw as f32,
        fields.height as f32 / gh as f32,
    );
    let (nx, ny) = (-dy / len, dx / len);
    let mut r = Ribbon::empty(false);
    for i in 0..MIN_NODES {
        let t = i as f32 / (MIN_NODES - 1) as f32;
        let wobble = (t * std::f32::consts::TAU).sin() * 1.4 * (0.5 + 0.5 * rng.f32());
        let gx = (a[0] + dx * t + nx * wobble).clamp(2.0, (gw - 3) as f32);
        let gy = (a[1] + dy * t + ny * wobble).clamp(2.0, (gh - 3) as f32);
        if px_open(fields, gx * sx, gy * sy) {
            r.nodes.push([gx, gy]);
        }
    }
    if r.nodes.len() >= 4 {
        out.push(r);
    }
}

fn seed_ribbons(fields: &RoomFields, gw: usize, gh: usize, rng: &mut Rng, out: &mut Vec<Ribbon>) {
    if gw < 6 || gh < 6 || fields.width == 0 || fields.height == 0 {
        return;
    }
    let (sx, sy) = (
        gw as f32 / fields.width as f32,
        gh as f32 / fields.height as f32,
    );
    let clamp_g = |p: [f32; 2]| {
        [
            (p[0] * sx).clamp(3.0, (gw - 4) as f32),
            (p[1] * sy).clamp(3.0, (gh - 4) as f32),
        ]
    };
    let mut rails: Vec<_> = fields
        .anchors
        .rails()
        .filter(|r| r.length() >= 14.0)
        .collect();
    rails.sort_by(|a, b| (b.length() * b.score).total_cmp(&(a.length() * a.score)));
    for rail in rails {
        let shift = if px_open(fields, rail.at(0.5)[0], rail.at(0.5)[1]) {
            [0.0, 0.0]
        } else {
            [rail.normal[0] * 3.0, rail.normal[1] * 3.0]
        };
        push_seed_seg(
            fields,
            (gw, gh),
            rng,
            (
                clamp_g([rail.a[0] + shift[0], rail.a[1] + shift[1]]),
                clamp_g([rail.b[0] + shift[0], rail.b[1] + shift[1]]),
            ),
            out,
        );
    }
    let (wu, hu) = (fields.width as usize, fields.height as usize);
    let short = fields.width.min(fields.height) as f32;
    if fields.unreached_edges.data.len() == wu * hu && out.len() < MAX_SEED_RIBBONS {
        let step = ((short * 0.04) as usize).max(3);
        let span = (short * 0.16).clamp(8.0, 26.0);
        for y in (2..hu.saturating_sub(2)).step_by(step) {
            for x in (2..wu.saturating_sub(2)).step_by(step) {
                if out.len() >= MAX_SEED_RIBBONS || fields.unreached_edges.data[y * wu + x] <= 0.5 {
                    continue;
                }
                let (fx, fy) = (x as f32 + 0.5, y as f32 + 0.5);
                let Some(n) = fields.unreached_outward(fx, fy) else {
                    continue;
                };
                let (tx, ty) = (-n[1], n[0]);
                let a = [fx + n[0] * 2.5 - tx * span, fy + n[1] * 2.5 - ty * span];
                let b = [fx + n[0] * 2.5 + tx * span, fy + n[1] * 2.5 + ty * span];
                push_seed_seg(fields, (gw, gh), rng, (clamp_g(a), clamp_g(b)), out);
            }
        }
    }
    if out.len() < 2 {
        for r in fields.anchors.ledges.iter().chain(&fields.anchors.lips) {
            if r.length() >= 14.0 {
                push_seed_seg(fields, (gw, gh), rng, (clamp_g(r.a), clamp_g(r.b)), out);
            }
        }
    }
    if out.is_empty() && fields.edge_dt.data.len() == wu * hu {
        let step = ((short * 0.06) as usize).max(4);
        for y in (4..hu.saturating_sub(4)).step_by(step) {
            for x in (4..wu.saturating_sub(4)).step_by(step) {
                if fields.edge_dt.data[y * wu + x] <= 1.0 {
                    let g = fields.edge_grad.sample(x as f32 + 0.5, y as f32 + 0.5);
                    let len = g[0].hypot(g[1]);
                    let (tx, ty) = if len > 0.1 {
                        (-g[1] / len, g[0] / len)
                    } else {
                        (1.0, 0.0)
                    };
                    let a = [x as f32 - tx * 14.0, y as f32 - ty * 14.0];
                    let b = [x as f32 + tx * 14.0, y as f32 + ty * 14.0];
                    push_seed_seg(fields, (gw, gh), rng, (clamp_g(a), clamp_g(b)), out);
                }
            }
        }
    }
    if out.is_empty() {
        let ay = gh as f32 * (0.44 + 0.12 * rng.f32());
        push_seed_seg(
            fields,
            (gw, gh),
            rng,
            ([gw as f32 * 0.28, ay], [gw as f32 * 0.72, ay]),
            out,
        );
    }
}

fn point_seg_dist(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let (abx, aby) = (b[0] - a[0], b[1] - a[1]);
    let len2 = abx * abx + aby * aby;
    if len2 <= 1e-6 {
        return (p[0] - a[0]).hypot(p[1] - a[1]);
    }
    let t = (((p[0] - a[0]) * abx + (p[1] - a[1]) * aby) / len2).clamp(0.0, 1.0);
    (p[0] - (a[0] + abx * t)).hypot(p[1] - (a[1] + aby * t))
}

fn orient(a: [f32; 2], b: [f32; 2], c: [f32; 2]) -> f64 {
    (f64::from(b[0]) - f64::from(a[0])) * (f64::from(c[1]) - f64::from(a[1]))
        - (f64::from(b[1]) - f64::from(a[1])) * (f64::from(c[0]) - f64::from(a[0]))
}

fn on_segment(a: [f32; 2], b: [f32; 2], p: [f32; 2]) -> bool {
    const EPS: f32 = 1e-5;
    p[0] <= a[0].max(b[0]) + EPS
        && p[0] >= a[0].min(b[0]) - EPS
        && p[1] <= a[1].max(b[1]) + EPS
        && p[1] >= a[1].min(b[1]) - EPS
}

fn segments_intersect(a: [f32; 2], b: [f32; 2], c: [f32; 2], d: [f32; 2]) -> bool {
    const EPS: f64 = 1e-9;
    if a[0].max(b[0]) < c[0].min(d[0]) - 1e-5
        || c[0].max(d[0]) < a[0].min(b[0]) - 1e-5
        || a[1].max(b[1]) < c[1].min(d[1]) - 1e-5
        || c[1].max(d[1]) < a[1].min(b[1]) - 1e-5
    {
        return false;
    }
    let (o1, o2, o3, o4) = (
        orient(a, b, c),
        orient(a, b, d),
        orient(c, d, a),
        orient(c, d, b),
    );
    ((o1 > EPS && o2 < -EPS || o1 < -EPS && o2 > EPS)
        && (o3 > EPS && o4 < -EPS || o3 < -EPS && o4 > EPS))
        || (o1.abs() <= EPS && on_segment(a, b, c))
        || (o2.abs() <= EPS && on_segment(a, b, d))
        || (o3.abs() <= EPS && on_segment(c, d, a))
        || (o4.abs() <= EPS && on_segment(c, d, b))
}

fn move_would_cross(nodes: &[[f32; 2]], i: usize, cand: [f32; 2]) -> bool {
    let (prev, next) = (nodes[i - 1], nodes[i + 1]);
    (0..nodes.len() - 1).any(|j| {
        let (c, d) = (nodes[j], nodes[j + 1]);
        (j != i && j + 1 != i - 1 && j != i - 1 && segments_intersect(prev, cand, c, d))
            || (j != i - 1 && j != i && j != i + 1 && segments_intersect(cand, next, c, d))
    })
}

fn is_blocked_grid(p: [f32; 2], gw: usize, gh: usize, drive: &Drive<'_>) -> bool {
    let (w, h) = (drive.fields.width, drive.fields.height);
    if w == 0 || h == 0 || gw == 0 || gh == 0 {
        return true;
    }
    let (fx, fy) = (p[0] / gw as f32 * w as f32, p[1] / gh as f32 * h as f32);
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
    buf: &[f32],
    look: &CoralLook,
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
    let defaults = [0.96_f32, 0.56, 0.48];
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
            let top = buf[r0 + x0] * (1.0 - tx) + buf[r0 + x1] * tx;
            let bot = buf[r1 + x0] * (1.0 - tx) + buf[r1 + x1] * tx;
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

    fn fields_with(
        albedo: u8,
        edge_box: Option<[u32; 4]>,
        clutter: Option<[u32; 4]>,
    ) -> RoomFields {
        let photo = Rgba::from_fn(SIZE.0, SIZE.1, |_, _| [albedo, albedo, albedo, 255]);
        let (mut off_wall, mut edges) = (Field::new(SIZE.0, SIZE.1), Gray::new(SIZE.0, SIZE.1));
        if let Some([x0, y0, x1, y1]) = edge_box {
            for y in y0..y1 {
                for x in x0..x1 {
                    off_wall.data[y as usize * SIZE.0 as usize + x as usize] = 0.7;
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

    fn assert_clear_box(out: &Rgba, [x0, y0, x1, y1]: [u32; 4]) {
        for y in y0..y1 {
            for x in x0..x1 {
                assert_eq!(out.get(x, y), [0, 0, 0, 0], "non-black at ({x},{y})");
            }
        }
    }

    #[test]
    fn deterministic_for_same_seed_and_time() {
        let fields = fields_with(90, Some([50, 25, 110, 65]), None);
        let people = Gray::new(SIZE.0, SIZE.1);
        let drive = Drive::quiet(&fields, &people, 0.9);
        let run = |seed: u64| {
            let (mut fx, mut out) = (CoralEdge::new(&fields, seed), Rgba::default());
            for _ in 0..90 {
                fx.render_default(&mut out, &drive, 1.0 / 30.0);
            }
            out
        };
        assert_eq!(run(5), run(5));
        assert_ne!(run(5), run(6));
    }

    #[test]
    fn grows_without_ever_crossing_itself() {
        let fields = fields_with(90, Some([40, 20, 120, 70]), None);
        let people = Gray::new(SIZE.0, SIZE.1);
        let drive = Drive::quiet(&fields, &people, 1.0);
        let mut fx = CoralEdge::new(&fields, 17);
        let start_n = fx.node_count();
        let mut out = Rgba::default();
        for _ in 0..360 {
            fx.render_default(&mut out, &drive, 1.0 / 30.0);
            assert!(
                !fx.has_self_crossing(),
                "ribbon crossed itself at t={}",
                fx.time
            );
        }
        assert!(fx.node_count() > start_n, "expected ribbon to grow");
    }

    #[test]
    fn stays_black_on_borders_clutter_and_people() {
        let fields = fields_with(90, None, Some([40, 20, 70, 70]));
        let people = Gray::from_fn(SIZE.0, SIZE.1, |x, y| {
            if (95..125).contains(&x) && (15..75).contains(&y) {
                255
            } else {
                0
            }
        });
        let drive = Drive::quiet(&fields, &people, 1.0);
        let (mut fx, mut out) = (CoralEdge::new(&fields, 7), Rgba::default());
        for _ in 0..120 {
            fx.render_default(&mut out, &drive, 1.0 / 30.0);
        }
        assert_clear_box(&out, [40, 20, 70, 70]);
        assert_clear_box(&out, [95, 15, 125, 75]);
        assert_clear_box(&out, [0, 0, SIZE.0, 1]);
        assert_clear_box(&out, [0, SIZE.1 - 1, SIZE.0, SIZE.1]);
    }

    #[test]
    fn peak_caps_respect_dark_and_pale_walls() {
        for (albedo, cap) in [(80u8, MAX_PEAK_DARK), (220u8, MAX_PEAK_PALE)] {
            let fields = fields_with(albedo, None, None);
            let people = Gray::new(SIZE.0, SIZE.1);
            let drive = Drive::quiet(&fields, &people, 1.0);
            let (mut fx, mut out) = (CoralEdge::new(&fields, 13), Rgba::default());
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
        let fields = fields_with(90, Some([50, 25, 110, 65]), None);
        let people = Gray::new(SIZE.0, SIZE.1);
        let (mut fx, mut out) = (CoralEdge::new(&fields, 19), Rgba::default());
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
    fn grows_multiple_ribbons_along_rails_and_unreached_rims_masked() {
        let photo = Rgba::from_fn(SIZE.0, SIZE.1, |_, _| [95, 95, 95, 255]);
        let unreached = Gray::from_fn(SIZE.0, SIZE.1, |x, y| {
            if (50..110).contains(&x) && (28..64).contains(&y) {
                255
            } else {
                0
            }
        });
        let rail = feature(FeatureKind::Ledge, 0.08, 0.14, 0.45, 0.18);
        let mut fields = RoomFields::compute(&Layers {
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
        for y in 70..84 {
            for x in 20..40 {
                fields.clutter_keep.data[y * SIZE.0 as usize + x] = 0.0;
            }
        }
        let people = Gray::new(SIZE.0, SIZE.1);
        let drive = Drive::quiet(&fields, &people, 1.0);
        let mut fx = CoralEdge::new(&fields, 29);
        assert!(
            fx.ribbon_count() >= 2,
            "expected multiple ribbons on rail + rim"
        );
        let mut out = Rgba::default();
        for _ in 0..150 {
            fx.render_default(&mut out, &drive, 1.0 / 30.0);
            assert!(!fx.has_self_crossing());
        }
        assert!(out.data.iter().any(|&b| b > 0));
        assert_clear_box(&out, [52, 30, 108, 62]);
        assert_clear_box(&out, [20, 70, 40, 84]);
    }

    #[test]
    fn fades_in_and_out_over_two_seconds_and_cuts_black() {
        let fields = fields_with(90, None, None);
        let people = Gray::new(SIZE.0, SIZE.1);
        let drive = Drive::quiet(&fields, &people, 1.0);
        let (mut fx, mut out) = (CoralEdge::new(&fields, 31), Rgba::default());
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
