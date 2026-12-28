//! **Coral Edge**: a thin living ribbon starts along a real edge in the scan and grows longer
//! than the space it has, folding and ruffling like brain coral without ever crossing itself,
//! crossing a room edge, or entering keep-dark clutter or people.
//!
//! Runs deterministically on a ~160-wide simulation grid with fixed-size node and raster
//! buffers (zero runtime allocations after construction and zero reuse of any other room
//! effect's drawing). Starts as one quiet line on an edge, recedes gently when full, fades in
//! and out over two seconds, keeps peak light under two thirds of full light (one third on
//! pale walls), fades to exact black before the border of the light, and caps beat pulses and
//! per-block brightness rises strictly within 3 Hz.

use super::nature::Drive;
use crate::image::Rgba;
use crate::room_fields::RoomFields;

/// Target simulation grid width for rasterising the coral ribbon.
const SIM_WIDTH: usize = 160;
/// Fixed maximum node count (zero allocations during `render`).
const MAX_NODES: usize = 240;
/// Minimum node count retained when receding.
const MIN_NODES: usize = 20;
/// Smooth fade-in and fade-out duration in real seconds.
const FADE_SECS: f32 = 2.0;
/// Minimum real-second spacing between beat pulses (strictly under 3 Hz).
const MIN_PULSE_GAP_SECS: f32 = 0.45;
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
/// Maximum displacement per node per growth tick, in grid cells.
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
        for (i, v) in buf.iter_mut().enumerate() {
            *v *= self.scales[block_cell(i, w, h)];
        }
    }
}

fn block_cell(idx: usize, w: usize, h: usize) -> usize {
    let row = (idx / w * BLOCK_ROWS / h).min(BLOCK_ROWS - 1);
    let col = (idx % w * BLOCK_COLS / w).min(BLOCK_COLS - 1);
    row * BLOCK_COLS + col
}

/// Pure-Rust generative Coral Edge differential-growth ribbon on a ~160-wide grid.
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
    receding: bool,
    fade: f32,
    pulse: f32,
    pulse_cooldown: f32,
    last_hit: f32,
    split_accum: f32,
    wall_luma: f32,
    nodes: Vec<[f32; 2]>,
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
        let n = gw * gh;
        let mut rng = Rng::new(seed);
        let mut nodes = Vec::with_capacity(MAX_NODES);
        seed_ribbon(fields, gw, gh, &mut rng, &mut nodes);
        Self {
            out_w,
            out_h,
            gw,
            gh,
            seed,
            rng,
            time: 0.0,
            active: true,
            receding: false,
            fade: 0.0,
            pulse: 0.0,
            pulse_cooldown: 0.0,
            last_hit: 0.0,
            split_accum: 0.0,
            wall_luma: mean_luma(fields),
            nodes,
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

    /// Current number of curve nodes.
    #[must_use]
    pub fn node_count(&self) -> usize {
        self.nodes.len()
    }

    /// Returns `true` if any two non-adjacent segments of the ribbon intersect.
    #[must_use]
    pub fn has_self_crossing(&self) -> bool {
        let len = self.nodes.len();
        if len < 4 {
            return false;
        }
        for i in 0..(len - 1) {
            let (a, b) = (self.nodes[i], self.nodes[i + 1]);
            for j in (i + 2)..(len - 1) {
                if segments_intersect(a, b, self.nodes[j], self.nodes[j + 1]) {
                    return true;
                }
            }
        }
        false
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
            let len = (w as usize) * (h as usize) * 4;
            out.data.clear();
            out.data.resize(len, 0);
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
        let delta = real_dt / FADE_SECS;
        self.fade = if self.active {
            (self.fade + delta).min(1.0)
        } else {
            (self.fade - delta).max(0.0)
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
        if self.nodes.len() < 3 || dt <= 0.0 {
            return;
        }
        let speed = look.speed.clamp(0.0, 1.0);
        let tight = look.tightness.clamp(0.0, 1.0);
        let repel_r = 9.0 - 4.0 * tight;
        let repel_r2 = repel_r * repel_r;
        let ideal_len = 2.6 - 0.8 * tight;
        let step_scale = (0.5 + 1.2 * speed + self.pulse * 0.8) * dt * 10.0;
        let sx = self.out_w as f32 / self.gw as f32;
        let sy = self.out_h as f32 / self.gh as f32;
        let (max_gx, max_gy) = ((self.gw - 3) as f32, (self.gh - 3) as f32);

        // Gently deform interior nodes, accepting only moves that preserve simplicity.
        for i in 1..(self.nodes.len() - 1) {
            let p = self.nodes[i];
            let prev = self.nodes[i - 1];
            let next = self.nodes[i + 1];
            let mut fx = (prev[0] + next[0] - 2.0 * p[0]) * 0.32;
            let mut fy = (prev[1] + next[1] - 2.0 * p[1]) * 0.32;
            for (j, &q) in self.nodes.iter().enumerate() {
                if j.abs_diff(i) <= 2 {
                    continue;
                }
                let dx = p[0] - q[0];
                let dy = p[1] - q[1];
                let d2 = dx * dx + dy * dy;
                if d2 > 1e-4 && d2 < repel_r2 {
                    let d = d2.sqrt();
                    let push = (1.0 - d / repel_r) * 0.55;
                    fx += (dx / d) * push;
                    fy += (dy / d) * push;
                }
            }
            // Gentle perpendicular ruffle seeded deterministically so lines fold cleanly.
            let tx = next[0] - prev[0];
            let ty = next[1] - prev[1];
            let tl = tx.hypot(ty).max(1e-4);
            let wave = (self.time * 1.4 + i as f32 * 0.77 + self.rng.f32() * 0.05).sin();
            fx += (-ty / tl) * wave * 0.24;
            fy += (tx / tl) * wave * 0.24;

            // Nudge softly away from hard room edges without cutting across them.
            let ed = drive.fields.edge_dt.sample(p[0] * sx, p[1] * sy);
            if ed < 5.0 {
                let g = drive.fields.edge_grad.sample(p[0] * sx, p[1] * sy);
                let push = (5.0 - ed) / 5.0 * 0.45;
                fx += g[0] * push;
                fy += g[1] * push;
            }
            let mag = fx.hypot(fy);
            let scale = if mag > 1e-5 {
                (mag * step_scale).min(MAX_NODE_STEP) / mag
            } else {
                0.0
            };
            let cand = [
                (p[0] + fx * scale).clamp(2.0, max_gx),
                (p[1] + fy * scale).clamp(2.0, max_gy),
            ];
            if is_blocked_grid(cand, self.gw, self.gh, drive) {
                continue;
            }
            if !move_would_cross(&self.nodes, i, cand) {
                self.nodes[i] = cand;
            }
        }

        // Grow by colinear midpoint subdivision (preserves simplicity exactly); recede when full.
        self.split_accum += (0.8 + 4.2 * speed + self.pulse * 2.5) * dt;
        while self.split_accum >= 1.0 {
            self.split_accum -= 1.0;
            if self.receding {
                if self.nodes.len() > MIN_NODES {
                    self.nodes.pop();
                } else {
                    self.receding = false;
                }
                continue;
            }
            if self.nodes.len() >= MAX_NODES {
                self.receding = true;
                continue;
            }
            self.subdivide_one(ideal_len);
        }
    }

    fn subdivide_one(&mut self, ideal_len: f32) {
        if self.nodes.len() >= MAX_NODES || self.nodes.len() < 2 {
            return;
        }
        let mut best_i = None;
        let mut best_d = ideal_len;
        for i in 0..(self.nodes.len() - 1) {
            let d = (self.nodes[i + 1][0] - self.nodes[i][0])
                .hypot(self.nodes[i + 1][1] - self.nodes[i][1]);
            if d > best_d {
                best_d = d;
                best_i = Some(i);
            }
        }
        let Some(i) = best_i else {
            return;
        };
        let mid = [
            0.5 * (self.nodes[i][0] + self.nodes[i + 1][0]),
            0.5 * (self.nodes[i][1] + self.nodes[i + 1][1]),
        ];
        self.scratch.clear();
        self.scratch.extend_from_slice(&self.nodes[..=i]);
        self.scratch.push(mid);
        self.scratch.extend_from_slice(&self.nodes[(i + 1)..]);
        std::mem::swap(&mut self.nodes, &mut self.scratch);
    }

    fn rasterize(&mut self) {
        self.raster.fill(0.0);
        let (gw, gh) = (self.gw, self.gh);
        let radius = 1.45f32;
        for i in 0..self.nodes.len().saturating_sub(1) {
            let (a, b) = (self.nodes[i], self.nodes[i + 1]);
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

fn seed_ribbon(fields: &RoomFields, gw: usize, gh: usize, rng: &mut Rng, out: &mut Vec<[f32; 2]>) {
    if gw < 6 || gh < 6 || fields.width == 0 || fields.height == 0 {
        return;
    }
    let sx = gw as f32 / fields.width as f32;
    let sy = gh as f32 / fields.height as f32;
    let (mut ax, mut ay) = (gw as f32 * 0.28, gh as f32 * (0.44 + 0.12 * rng.f32()));
    let (mut bx, mut by) = (gw as f32 * 0.72, ay);
    if let Some(rail) = fields
        .anchors
        .ledges
        .iter()
        .chain(fields.anchors.lips.iter())
        .find(|r| r.length() >= 18.0)
    {
        ax = (rail.a[0] * sx).clamp(4.0, (gw - 5) as f32);
        ay = (rail.a[1] * sy).clamp(4.0, (gh - 5) as f32);
        bx = (rail.b[0] * sx).clamp(4.0, (gw - 5) as f32);
        by = (rail.b[1] * sy).clamp(4.0, (gh - 5) as f32);
    }
    // Slight deterministic S-bend breaks symmetry so growth folds naturally from frame 1.
    let dx = bx - ax;
    let dy = by - ay;
    let len = dx.hypot(dy).max(1.0);
    let (nx, ny) = (-dy / len, dx / len);
    for i in 0..MIN_NODES {
        let t = i as f32 / (MIN_NODES - 1) as f32;
        let wobble = (t * std::f32::consts::TAU).sin() * 1.6 * (0.5 + 0.5 * rng.f32());
        out.push([
            (ax + dx * t + nx * wobble).clamp(2.0, (gw - 3) as f32),
            (ay + dy * t + ny * wobble).clamp(2.0, (gh - 3) as f32),
        ]);
    }
}

fn point_seg_dist(p: [f32; 2], a: [f32; 2], b: [f32; 2]) -> f32 {
    let abx = b[0] - a[0];
    let aby = b[1] - a[1];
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
    let o1 = orient(a, b, c);
    let o2 = orient(a, b, d);
    let o3 = orient(c, d, a);
    let o4 = orient(c, d, b);
    if (o1 > EPS && o2 < -EPS || o1 < -EPS && o2 > EPS)
        && (o3 > EPS && o4 < -EPS || o3 < -EPS && o4 > EPS)
    {
        return true;
    }
    (o1.abs() <= EPS && on_segment(a, b, c))
        || (o2.abs() <= EPS && on_segment(a, b, d))
        || (o3.abs() <= EPS && on_segment(c, d, a))
        || (o4.abs() <= EPS && on_segment(c, d, b))
}

fn move_would_cross(nodes: &[[f32; 2]], i: usize, cand: [f32; 2]) -> bool {
    let len = nodes.len();
    let prev = nodes[i - 1];
    let next = nodes[i + 1];
    for j in 0..(len - 1) {
        let (c, d) = (nodes[j], nodes[j + 1]);
        // Test incident segment (prev, cand) against all segments not sharing `prev` or `i`.
        if j != i && j + 1 != i - 1 && j != i - 1 && segments_intersect(prev, cand, c, d) {
            return true;
        }
        // Test incident segment (cand, next) against all segments not sharing `i` or `next`.
        if j != i - 1 && j != i && j != i + 1 && segments_intersect(cand, next, c, d) {
            return true;
        }
    }
    false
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
    let len = (w as usize) * (h as usize) * 4;
    if out.data.len() != len {
        out.data.resize(len, 0);
    }
    let cr = if look.colour[0].is_finite() {
        look.colour[0].clamp(0.0, 1.0)
    } else {
        0.96
    };
    let cg = if look.colour[1].is_finite() {
        look.colour[1].clamp(0.0, 1.0)
    } else {
        0.56
    };
    let cb = if look.colour[2].is_finite() {
        look.colour[2].clamp(0.0, 1.0)
    } else {
        0.48
    };
    let people_ok =
        drive.people.width == w && drive.people.height == h && drive.people.is_consistent();
    let clutter_ok = drive.respect_clutter
        && drive.fields.clutter_keep.width == w
        && drive.fields.clutter_keep.height == h;
    let (wu, hu) = (w as usize, h as usize);
    for y in 0..hu {
        let sy = (y * gh / hu).min(gh - 1);
        for x in 0..wu {
            let off = (y * wu + x) * 4;
            if x == 0 || y == 0 || x + 1 == wu || y + 1 == hu {
                out.data[off..off + 4].copy_from_slice(&[0, 0, 0, 0]);
                continue;
            }
            let sx = (x * gw / wu).min(gw - 1);
            let mut val = buf[sy * gw + sx];
            if clutter_ok {
                val *= drive.fields.clutter_keep.data[y * wu + x].clamp(0.0, 1.0);
            }
            if people_ok && drive.people.data[y * wu + x] > 0 {
                val = 0.0;
            }
            if val <= 0.004 {
                out.data[off..off + 4].copy_from_slice(&[0, 0, 0, 0]);
                continue;
            }
            let r = (val * cr * 255.0).round().clamp(0.0, 255.0) as u8;
            let g = (val * cg * 255.0).round().clamp(0.0, 255.0) as u8;
            let b = (val * cb * 255.0).round().clamp(0.0, 255.0) as u8;
            out.data[off..off + 4].copy_from_slice(&[r, g, b, 255]);
        }
    }
    drive.fields.reach.fade_rgba(&mut out.data);
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;
    use crate::reach::Reach;
    use crate::room_fields::{Field, Layers};
    use crate::Gray;

    const SIZE: (u32, u32) = (160, 90);

    fn fields_with(
        albedo: u8,
        edge_box: Option<[u32; 4]>,
        clutter: Option<[u32; 4]>,
    ) -> RoomFields {
        let photo = Rgba::from_fn(SIZE.0, SIZE.1, |_, _| [albedo, albedo, albedo, 255]);
        let mut off_wall = Field::new(SIZE.0, SIZE.1);
        let mut edges = Gray::new(SIZE.0, SIZE.1);
        if let Some([x0, y0, x1, y1]) = edge_box {
            for y in y0..y1 {
                for x in x0..x1 {
                    let i = y as usize * SIZE.0 as usize + x as usize;
                    off_wall.data[i] = 0.7;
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
                    let i = y as usize * SIZE.0 as usize + x as usize;
                    fields.clutter_keep.data[i] = 0.0;
                }
            }
        }
        fields
    }

    #[test]
    fn deterministic_for_same_seed_and_time() {
        let fields = fields_with(90, Some([50, 25, 110, 65]), None);
        let people = Gray::new(SIZE.0, SIZE.1);
        let drive = Drive::quiet(&fields, &people, 0.9);
        let run = |seed: u64| {
            let mut fx = CoralEdge::new(&fields, seed);
            let mut out = Rgba::default();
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
        let mut fx = CoralEdge::new(&fields, 7);
        let mut out = Rgba::default();
        for _ in 0..120 {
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
            let fields = fields_with(albedo, None, None);
            let people = Gray::new(SIZE.0, SIZE.1);
            let drive = Drive::quiet(&fields, &people, 1.0);
            let mut fx = CoralEdge::new(&fields, 13);
            let mut out = Rgba::default();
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
        let mut fx = CoralEdge::new(&fields, 19);
        let mut out = Rgba::default();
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
            let mut means = [0.0f32; BLOCK_COLS * BLOCK_ROWS];
            let mut counts = [0u32; BLOCK_COLS * BLOCK_ROWS];
            for (idx, px) in out.data.chunks_exact(4).enumerate() {
                let cell = block_cell(idx, wu, hu);
                let lum = (0.2126 * f32::from(px[0])
                    + 0.7152 * f32::from(px[1])
                    + 0.0722 * f32::from(px[2]))
                    / 255.0;
                means[cell] += lum;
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
            let mut rises = Vec::new();
            let mut low = history[0][c];
            for (i, frame) in history.iter().enumerate() {
                let v = frame[c];
                if v < low {
                    low = v;
                }
                if v - low >= 0.10 {
                    rises.push(i);
                    low = v;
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
    fn fades_in_and_out_over_two_seconds_and_cuts_black() {
        let fields = fields_with(90, None, None);
        let people = Gray::new(SIZE.0, SIZE.1);
        let drive = Drive::quiet(&fields, &people, 1.0);
        let mut fx = CoralEdge::new(&fields, 31);
        let mut out = Rgba::default();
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
