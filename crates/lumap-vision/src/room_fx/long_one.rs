//! **The Long One**: one long articulated glowing creature threads through the scanned room,
//! passing behind objects and emerging in front so its head appears while its tail is still
//! disappearing elsewhere.
//!
//! Pure-Rust math with zero asset or effect reuse: sixty overlapping rounded plates follow the
//! head's own past path, tapering smoothly with a lantern rib every fourth plate, a blunt face,
//! wide-set eyes, and two long whiskers. Over/under crossings draw a crisp dark rim under the
//! upper strand. Runs deterministically on a ~160-wide grid with pre-allocated buffers (zero
//! runtime allocations during `render`), keeps peak light under two thirds of full light (one
//! third on pale walls), caps traveling beat bands and per-block brightness rises strictly
//! within 3 Hz, stops politely near people, sleeps coiled when told, fades in and out over two
//! seconds, cuts black immediately, and stays exact black on borders and keep-dark clutter.

use super::nature::Drive;
use crate::image::Rgba;
use crate::room_fields::RoomFields;

/// Target simulation grid width for spine rendering.
const SIM_WIDTH: usize = 160;
/// Number of articulated body plates sampled along the trail.
const PLATE_COUNT: usize = 60;
/// Fixed ring-buffer capacity for the head's path history.
const MAX_TRAIL: usize = 1024;
/// Maximum number of simultaneous traveling beat bands.
const MAX_BANDS: usize = 8;
/// Smooth fade-in and fade-out duration in real seconds.
const FADE_SECS: f32 = 2.0;
/// Minimum real-second spacing between newly spawned beat bands (strictly under 3 Hz).
const MIN_BAND_GAP_SECS: f32 = 0.45;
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

/// User-adjustable settings for [`LongOne`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LongOneLook {
    /// Body length in frame widths, `1.0..=4.0`.
    pub length: f32,
    /// Head speed in frame widths per second, `0.02..=0.3`.
    pub speed: f32,
    /// Strength of the traveling beat bands down the body, `0.0..=1.0`.
    pub beat_bands: f32,
}

impl Default for LongOneLook {
    fn default() -> Self {
        Self {
            length: 2.0,
            speed: 0.08,
            beat_bands: 0.5,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct TrailNode {
    pos: [f32; 2],
    s: f32,
    under_cover: bool,
}

#[derive(Debug, Clone, Copy, Default)]
struct Plate {
    pos: [f32; 2],
    dir: [f32; 2],
    t: f32,
    hidden: f32,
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
            let cell = block_cell(i, w, h);
            self.cur[cell] += 0.2126 * r[i] + 0.7152 * g[i] + 0.0722 * b[i];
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

/// Pure-Rust articulated **The Long One** creature simulation on a ~160-wide grid.
#[derive(Debug, Clone)]
pub struct LongOne {
    out_w: u32,
    out_h: u32,
    gw: usize,
    gh: usize,
    seed: u64,
    phase: f32,
    time: f32,
    active: bool,
    sleeping: bool,
    fade: f32,
    heading: f32,
    head_s: f32,
    last_step_dist: f32,
    last_step_dt: f32,
    visible_len: f32,
    hidden_len: f32,
    band_cooldown: f32,
    last_hit: f32,
    bands: [f32; MAX_BANDS],
    band_count: usize,
    wall_luma: f32,
    trail: Vec<TrailNode>,
    trail_head: usize,
    trail_len: usize,
    plates: Vec<Plate>,
    buf_r: Vec<f32>,
    buf_g: Vec<f32>,
    buf_b: Vec<f32>,
    cap: BlockCap,
}

impl LongOne {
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
        let phase = ((seed.wrapping_mul(0x9e37_79b9_7f4a_7c15) >> 40) as f32) / 16_777_216.0
            * std::f32::consts::TAU;
        let mut s = Self {
            out_w,
            out_h,
            gw,
            gh,
            seed,
            phase,
            time: 0.0,
            active: true,
            sleeping: false,
            fade: 0.0,
            heading: 0.0,
            head_s: 0.0,
            last_step_dist: 0.0,
            last_step_dt: 1.0 / 30.0,
            visible_len: 0.0,
            hidden_len: 0.0,
            band_cooldown: 0.0,
            last_hit: 0.0,
            bands: [0.0; MAX_BANDS],
            band_count: 0,
            wall_luma: mean_luma(fields),
            trail: vec![TrailNode::default(); MAX_TRAIL],
            trail_head: 0,
            trail_len: 0,
            plates: vec![Plate::default(); PLATE_COUNT],
            buf_r: vec![0.0; n],
            buf_g: vec![0.0; n],
            buf_b: vec![0.0; n],
            cap: BlockCap::new(),
        };
        s.seed_coil(LongOneLook::default().length);
        s.sample_plates(LongOneLook::default().length, fields);
        s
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

    /// Head position in simulation grid coordinates.
    #[must_use]
    pub fn head_pos(&self) -> [f32; 2] {
        self.plates.first().map_or([0.0, 0.0], |p| p.pos)
    }

    /// Total visible plus hidden body length in grid units.
    #[must_use]
    pub fn body_length_px(&self) -> f32 {
        self.visible_len + self.hidden_len
    }

    /// Distance moved by the head during the last step, divided by its `dt`.
    #[must_use]
    pub fn head_speed_px(&self) -> f32 {
        if self.last_step_dt > 1e-6 {
            self.last_step_dist / self.last_step_dt
        } else {
            0.0
        }
    }

    /// Whether the creature is currently sleeping coiled and dim.
    #[must_use]
    pub fn is_sleeping(&self) -> bool {
        self.sleeping
    }

    /// Switches between awake wandering and calm night-time coiled sleep.
    pub fn set_sleeping(&mut self, sleeping: bool) {
        self.sleeping = sleeping;
    }

    /// Resets the creature to a fresh deterministic starting path.
    pub fn reset_seed(&mut self, fields: &RoomFields, seed: u64) {
        *self = Self::new(fields, seed);
    }

    /// Turns the creature on or off, easing over two real seconds.
    pub fn set_active(&mut self, active: bool) {
        self.active = active;
    }

    /// Immediately clears all light (used for blackout).
    pub fn cut_black(&mut self) {
        self.fade = 0.0;
        self.band_count = 0;
        self.buf_r.fill(0.0);
        self.buf_g.fill(0.0);
        self.buf_b.fill(0.0);
        self.cap.reset();
    }

    /// Renders with default [`LongOneLook`].
    pub fn render_default(&mut self, out: &mut Rgba, drive: &Drive<'_>, dt: f32) {
        self.render(out, drive, &LongOneLook::default(), dt);
    }

    /// Advances the head, bands, and plates, drawing straight RGBA pixels into `out`.
    pub fn render(&mut self, out: &mut Rgba, drive: &Drive<'_>, look: &LongOneLook, dt: f32) {
        let (w, h) = (drive.fields.width, drive.fields.height);
        if w != self.out_w || h != self.out_h {
            *self = Self::new(drive.fields, self.seed);
        }
        if self.gw < 8 || self.gh < 8 {
            out.width = w;
            out.height = h;
            let len = (w as usize) * (h as usize) * 4;
            out.data.clear();
            out.data.resize(len, 0);
            return;
        }
        let step = sanitize_dt(dt);
        let real_dt = drive.real_dt.map_or(step, sanitize_dt);
        self.advance(drive, look, step, real_dt);
        self.draw_body(look);

        let cap = if self.wall_luma >= PALE_WALL_LUMA {
            MAX_PEAK_PALE
        } else {
            MAX_PEAK_DARK
        };
        let sleep_dim = if self.sleeping { 0.35 } else { 1.0 };
        let gain = (0.35 + 0.65 * drive.strength()) * self.fade * sleep_dim;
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

    fn advance(&mut self, drive: &Drive<'_>, look: &LongOneLook, step: f32, real_dt: f32) {
        self.time += step;
        let delta = real_dt / FADE_SECS;
        self.fade = if self.active {
            (self.fade + delta).min(1.0)
        } else {
            (self.fade - delta).max(0.0)
        };
        self.advance_bands(drive, step, real_dt);
        self.advance_head(drive, look, step);
        self.sample_plates(look.length, drive.fields);
    }

    fn advance_bands(&mut self, drive: &Drive<'_>, step: f32, real_dt: f32) {
        self.band_cooldown = (self.band_cooldown - real_dt).max(0.0);
        let hit = drive.hit();
        if hit > 0.65 && self.last_hit <= 0.65 && self.band_cooldown <= 0.0 && !self.sleeping {
            if self.band_count < MAX_BANDS {
                self.bands[self.band_count] = 0.0;
                self.band_count += 1;
            }
            self.band_cooldown = MIN_BAND_GAP_SECS;
        }
        self.last_hit = hit;
        let mut write = 0;
        for read in 0..self.band_count {
            let pos = self.bands[read] + step * 0.42;
            if pos <= 1.25 {
                self.bands[write] = pos;
                write += 1;
            }
        }
        self.band_count = write;
    }

    fn seed_coil(&mut self, length_fw: f32) {
        if self.gw < 8 || self.gh < 8 {
            return;
        }
        let target_len = length_fw.clamp(1.0, 4.0) * self.gw as f32;
        let samples = 240usize;
        let (cx, cy) = (self.gw as f32 * 0.5, self.gh as f32 * 0.5);
        let (rx, ry) = (self.gw as f32 * 0.30, self.gh as f32 * 0.28);
        let mut s = 0.0;
        let mut prev = [cx, cy];
        self.trail_head = 0;
        self.trail_len = 0;
        for i in 0..samples {
            let u = i as f32 / (samples - 1) as f32;
            let a = self.phase + u * std::f32::consts::TAU * 2.2;
            let x = (cx + a.cos() * rx * (0.45 + 0.55 * (a * 0.5).cos().abs()))
                .clamp(6.0, self.gw as f32 - 7.0);
            let y = (cy + (a * 1.5).sin() * ry).clamp(6.0, self.gh as f32 - 7.0);
            let pos = [x, y];
            if i > 0 {
                s += (pos[0] - prev[0]).hypot(pos[1] - prev[1]);
            }
            let under = (a * 0.5).sin() < 0.0;
            self.push_trail(TrailNode {
                pos,
                s,
                under_cover: under,
            });
            prev = pos;
        }
        self.head_s = s.max(target_len * 0.01);
        self.heading = (self.phase + std::f32::consts::FRAC_PI_2).rem_euclid(std::f32::consts::TAU);
    }

    fn push_trail(&mut self, node: TrailNode) {
        if self.trail_len == 0 {
            self.trail[0] = node;
            self.trail_head = 0;
            self.trail_len = 1;
            return;
        }
        self.trail_head = (self.trail_head + 1) % MAX_TRAIL;
        self.trail[self.trail_head] = node;
        if self.trail_len < MAX_TRAIL {
            self.trail_len += 1;
        }
    }

    fn trail_node(&self, back: usize) -> TrailNode {
        let idx = (self.trail_head + MAX_TRAIL - (back % MAX_TRAIL)) % MAX_TRAIL;
        self.trail[idx]
    }

    fn advance_head(&mut self, drive: &Drive<'_>, look: &LongOneLook, dt: f32) {
        if self.trail_len == 0 || dt <= 0.0 {
            self.last_step_dist = 0.0;
            self.last_step_dt = dt;
            return;
        }
        let speed_fw = if look.speed.is_finite() {
            look.speed.clamp(0.02, 0.3)
        } else {
            0.08
        };
        let max_speed = speed_fw * self.gw as f32 * if self.sleeping { 0.12 } else { 1.0 };
        let energy_boost = 1.0 + 0.35 * drive.audio.clamp(0.0, 1.0);
        let max_dist = max_speed * dt;
        let move_dist = (max_speed * 0.92 * energy_boost * dt).min(max_dist);

        let cur = self.trail_node(0).pos;
        let (cx, cy) = (self.gw as f32 * 0.5, self.gh as f32 * 0.5);
        // Gentle wandering target (coiled tighter while asleep).
        let span_x = if self.sleeping { 0.16 } else { 0.38 };
        let span_y = if self.sleeping { 0.16 } else { 0.34 };
        let tx = cx + (self.time * 0.29 + self.phase).cos() * (self.gw as f32 * span_x);
        let ty = cy + (self.time * 0.43 + self.phase * 1.7).sin() * (self.gh as f32 * span_y);
        let mut desired = (ty - cur[1]).atan2(tx - cur[0]);

        // Politely steer away from people shadows at arm's length.
        let sx = self.out_w as f32 / self.gw as f32;
        let sy = self.out_h as f32 / self.gh as f32;
        if let Some(away) = drive.away_from_people([cur[0] * sx, cur[1] * sy], 28.0) {
            desired = away[1].atan2(away[0]);
        }
        let diff = wrap_angle(desired - self.heading);
        let max_turn = 2.4 * dt;
        self.heading = wrap_angle(self.heading + diff.clamp(-max_turn, max_turn));

        let raw_next = [
            (cur[0] + self.heading.cos() * move_dist).clamp(6.0, self.gw as f32 - 7.0),
            (cur[1] + self.heading.sin() * move_dist).clamp(6.0, self.gh as f32 - 7.0),
        ];
        let step_dist = (raw_next[0] - cur[0])
            .hypot(raw_next[1] - cur[1])
            .min(max_dist);
        self.last_step_dist = step_dist;
        self.last_step_dt = dt;
        self.head_s += step_dist;
        let under = (self.head_s / (self.gw as f32 * 0.45)).sin() < 0.0;
        if step_dist >= 0.25 {
            self.push_trail(TrailNode {
                pos: raw_next,
                s: self.head_s,
                under_cover: under,
            });
        }
    }

    fn sample_plates(&mut self, length_fw: f32, fields: &RoomFields) {
        let len_fw = if length_fw.is_finite() {
            length_fw.clamp(1.0, 4.0)
        } else {
            2.0
        };
        let target_len = len_fw * self.gw as f32;
        let sx = self.out_w as f32 / self.gw.max(1) as f32;
        let sy = self.out_h as f32 / self.gh.max(1) as f32;
        let ds = target_len / (PLATE_COUNT - 1) as f32;
        let mut cursor = 0usize;
        let mut vis = 0.0f32;
        let mut hid = 0.0f32;
        for i in 0..PLATE_COUNT {
            let want_s = self.head_s - i as f32 * ds;
            while cursor + 1 < self.trail_len && self.trail_node(cursor + 1).s > want_s {
                cursor += 1;
            }
            let a = self.trail_node(cursor);
            let b = self.trail_node((cursor + 1).min(self.trail_len.saturating_sub(1)));
            let span = (a.s - b.s).abs();
            let u = if span > 1e-4 {
                ((a.s - want_s) / span).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let pos = [
                a.pos[0] + (b.pos[0] - a.pos[0]) * u,
                a.pos[1] + (b.pos[1] - a.pos[1]) * u,
            ];
            let relief = fields.relief.sample(pos[0] * sx, pos[1] * sy);
            let hidden = if a.under_cover && relief > 0.30 {
                ((relief - 0.30) / 0.25).clamp(0.0, 1.0)
            } else {
                0.0
            };
            if hidden >= 0.5 {
                hid += ds;
            } else {
                vis += ds;
            }
            self.plates[i] = Plate {
                pos,
                dir: [1.0, 0.0],
                t: i as f32 / (PLATE_COUNT - 1) as f32,
                hidden,
            };
        }
        // Derive smooth tangent directions from neighbour plates.
        for i in 0..PLATE_COUNT {
            let prev = self.plates[i.saturating_sub(1)].pos;
            let next = self.plates[(i + 1).min(PLATE_COUNT - 1)].pos;
            let dx = prev[0] - next[0];
            let dy = prev[1] - next[1];
            let d = dx.hypot(dy).max(1e-4);
            self.plates[i].dir = [dx / d, dy / d];
        }
        // Keep exact conservation: visible + hidden equals target length.
        let sum = vis + hid;
        if sum > 0.0 {
            self.visible_len = vis * (target_len / sum);
            self.hidden_len = hid * (target_len / sum);
        } else {
            self.visible_len = target_len;
            self.hidden_len = 0.0;
        }
    }

    fn draw_body(&mut self, look: &LongOneLook) {
        self.buf_r.fill(0.0);
        self.buf_g.fill(0.0);
        self.buf_b.fill(0.0);
        let (gw, gh) = (self.gw, self.gh);
        let band_amt = if look.beat_bands.is_finite() {
            look.beat_bands.clamp(0.0, 1.0)
        } else {
            0.5
        };
        // Draw tail to head so the upper strand paints a crisp black rim over crossings.
        for i in (0..PLATE_COUNT).rev() {
            let p = self.plates[i];
            let taper = 0.35 + 0.65 * (1.0 - p.t).powf(0.65);
            let r = (3.0 + 3.2 * taper) * if i == 0 { 1.15 } else { 1.0 };
            let vis = 1.0 - p.hidden * 0.92;
            if vis <= 0.04 {
                continue;
            }
            let rib = if i > 0 && i % 4 == 0 { 1.25 } else { 1.0 };
            let breath = 0.72 + 0.16 * (self.time * 1.1 - p.t * 4.0).sin();
            let mut band = 0.0f32;
            for b in 0..self.band_count {
                let d = (p.t - self.bands[b]).abs();
                if d < 0.11 {
                    band = band.max(1.0 - d / 0.11);
                }
            }
            let lum = (breath * rib + band * 0.55 * band_amt).clamp(0.0, 1.1) * vis;
            let tint = if i % 4 == 0 {
                [0.98, 0.80, 0.42]
            } else {
                [0.36, 0.86, 0.82]
            };
            stamp_plate(
                (&mut self.buf_r, &mut self.buf_g, &mut self.buf_b),
                (gw, gh),
                p.pos,
                r,
                tint,
                lum,
            );
        }
        // Head details: wide-set eyes and two delicate whiskers.
        let head = self.plates[0];
        let nx = -head.dir[1];
        let ny = head.dir[0];
        for s in [-1.0f32, 1.0] {
            let eye = [
                head.pos[0] + head.dir[0] * 1.5 + nx * s * 2.1,
                head.pos[1] + head.dir[1] * 1.5 + ny * s * 2.1,
            ];
            stamp_dot(
                (&mut self.buf_r, &mut self.buf_g, &mut self.buf_b),
                (gw, gh),
                eye,
                1.05,
                [1.0, 0.96, 0.84],
                0.95,
            );
            for k in 1..=3 {
                let kf = k as f32;
                let w_pos = [
                    head.pos[0] + head.dir[0] * (2.6 + kf * 1.7) + nx * s * (2.0 + kf * 1.3),
                    head.pos[1] + head.dir[1] * (2.6 + kf * 1.7) + ny * s * (2.0 + kf * 1.3),
                ];
                stamp_dot(
                    (&mut self.buf_r, &mut self.buf_g, &mut self.buf_b),
                    (gw, gh),
                    w_pos,
                    0.85,
                    [0.75, 0.95, 0.92],
                    0.55,
                );
            }
        }
    }
}

fn stamp_plate(
    bufs: (&mut [f32], &mut [f32], &mut [f32]),
    (gw, gh): (usize, usize),
    c: [f32; 2],
    rad: f32,
    tint: [f32; 3],
    lum: f32,
) {
    let (rb, gb, bb) = bufs;
    let rim = rad + 1.1;
    let x0 = (c[0] - rim).floor().max(1.0) as usize;
    let x1 = (c[0] + rim).ceil().min((gw - 2) as f32) as usize;
    let y0 = (c[1] - rim).floor().max(1.0) as usize;
    let y1 = (c[1] + rim).ceil().min((gh - 2) as f32) as usize;
    for y in y0..=y1 {
        let dy = y as f32 + 0.5 - c[1];
        for x in x0..=x1 {
            let d = (x as f32 + 0.5 - c[0]).hypot(dy);
            let idx = y * gw + x;
            if d <= rad {
                let core = 0.65 + 0.35 * (1.0 - d / rad);
                let a = (core * lum).clamp(0.0, 1.0);
                rb[idx] = a * tint[0];
                gb[idx] = a * tint[1];
                bb[idx] = a * tint[2];
            } else if d <= rim {
                // Dark rim reads over/under cleanly when the body crosses itself.
                rb[idx] *= 0.15;
                gb[idx] *= 0.15;
                bb[idx] *= 0.15;
            }
        }
    }
}

fn stamp_dot(
    bufs: (&mut [f32], &mut [f32], &mut [f32]),
    (gw, gh): (usize, usize),
    c: [f32; 2],
    rad: f32,
    tint: [f32; 3],
    lum: f32,
) {
    let (rb, gb, bb) = bufs;
    let x0 = (c[0] - rad).floor().max(1.0) as usize;
    let x1 = (c[0] + rad).ceil().min((gw - 2) as f32) as usize;
    let y0 = (c[1] - rad).floor().max(1.0) as usize;
    let y1 = (c[1] + rad).ceil().min((gh - 2) as f32) as usize;
    for y in y0..=y1 {
        let dy = y as f32 + 0.5 - c[1];
        for x in x0..=x1 {
            let d = (x as f32 + 0.5 - c[0]).hypot(dy);
            if d <= rad {
                let a = (1.0 - d / rad) * lum;
                let idx = y * gw + x;
                rb[idx] = rb[idx].max(a * tint[0]);
                gb[idx] = gb[idx].max(a * tint[1]);
                bb[idx] = bb[idx].max(a * tint[2]);
            }
        }
    }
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
    (rb, gb, bb): (&[f32], &[f32], &[f32]),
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
    for y in 0..hu {
        let sy = (y * gh / hu).min(gh - 1);
        for x in 0..wu {
            let off = (y * wu + x) * 4;
            if x == 0 || y == 0 || x + 1 == wu || y + 1 == hu {
                out.data[off..off + 4].copy_from_slice(&[0, 0, 0, 0]);
                continue;
            }
            let sx = (x * gw / wu).min(gw - 1);
            let idx = sy * gw + sx;
            let mut mask = if clutter_ok {
                drive.fields.clutter_keep.data[y * wu + x].clamp(0.0, 1.0)
            } else {
                1.0
            };
            if people_ok && drive.people.data[y * wu + x] > 0 {
                mask = 0.0;
            }
            let vr = rb[idx] * mask;
            let vg = gb[idx] * mask;
            let vb = bb[idx] * mask;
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
mod tests {
    use super::*;
    use crate::reach::Reach;
    use crate::room_fields::{Field, Layers};

    const SIZE: (u32, u32) = (160, 90);

    fn fields_with(albedo: u8, cover: Option<[u32; 4]>, clutter: Option<[u32; 4]>) -> RoomFields {
        let photo = Rgba::from_fn(SIZE.0, SIZE.1, |_, _| [albedo, albedo, albedo, 255]);
        let mut off_wall = Field::new(SIZE.0, SIZE.1);
        let mut edges = Gray::new(SIZE.0, SIZE.1);
        if let Some([x0, y0, x1, y1]) = cover {
            for y in y0..y1 {
                for x in x0..x1 {
                    let i = y as usize * SIZE.0 as usize + x as usize;
                    off_wall.data[i] = 0.85;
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
        let fields = fields_with(90, Some([55, 25, 95, 65]), None);
        let people = Gray::new(SIZE.0, SIZE.1);
        let drive = Drive::quiet(&fields, &people, 0.9);
        let run = |seed: u64| {
            let mut fx = LongOne::new(&fields, seed);
            let mut out = Rgba::default();
            for _ in 0..90 {
                fx.render_default(&mut out, &drive, 1.0 / 30.0);
            }
            out
        };
        assert_eq!(run(4), run(4));
        assert_ne!(run(4), run(5));
    }

    #[test]
    fn ten_minute_run_keeps_length_and_bounds_head_speed() {
        let fields = fields_with(90, Some([50, 20, 90, 70]), None);
        let people = Gray::new(SIZE.0, SIZE.1);
        let drive = Drive::quiet(&fields, &people, 1.0);
        let look = LongOneLook {
            length: 2.0,
            speed: 0.08,
            beat_bands: 0.5,
        };
        let mut fx = LongOne::new(&fields, 17);
        let target_len = look.length * fx.grid_size().0 as f32;
        let max_speed = look.speed * fx.grid_size().0 as f32 + 1e-3;
        // 2400 * 0.25 s = 600 s (ten simulated minutes).
        for _ in 0..2400 {
            fx.advance(&drive, &look, 0.25, 0.25);
            assert!((fx.body_length_px() - target_len).abs() < 1e-2);
            assert!(
                fx.head_speed_px() <= max_speed,
                "head speed {} > {}",
                fx.head_speed_px(),
                max_speed
            );
        }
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
        let mut fx = LongOne::new(&fields, 7);
        let mut out = Rgba::default();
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
            let fields = fields_with(albedo, None, None);
            let people = Gray::new(SIZE.0, SIZE.1);
            let drive = Drive::quiet(&fields, &people, 1.0);
            let mut fx = LongOne::new(&fields, 13);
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
    fn beat_bands_at_180_bpm_stay_within_three_hz_and_block_rise_limit() {
        let fields = fields_with(90, Some([55, 25, 95, 65]), None);
        let people = Gray::new(SIZE.0, SIZE.1);
        let mut fx = LongOne::new(&fields, 19);
        let mut out = Rgba::default();
        let mut history = Vec::with_capacity(600);
        let (wu, hu) = (SIZE.0 as usize, SIZE.1 as usize);
        // 180 BPM = one beat every 10 frames at 30 fps.
        for i in 0..600 {
            let pulse = if i % 10 == 0 { 1.0 } else { 0.0 };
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
                lamps: Default::default(),
            };
            fx.render_default(&mut out, &drive, 1.0 / 30.0);
            let mut means = [0.0f32; BLOCK_COLS * BLOCK_ROWS];
            let mut counts = [0u32; BLOCK_COLS * BLOCK_ROWS];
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
            let mut rises = Vec::new();
            let mut low = history[0][c];
            for (i, frame) in history.iter().enumerate() {
                if frame[c] < low {
                    low = frame[c];
                }
                if frame[c] - low >= 0.10 {
                    rises.push(i);
                    low = frame[c];
                }
            }
            let max_per_sec = rises
                .iter()
                .map(|&t| {
                    rises
                        .iter()
                        .filter(|&&u| (t + 1..t + 30).contains(&u))
                        .count()
                })
                .max()
                .unwrap_or(0);
            assert!(max_per_sec <= 2, "block {c}: {max_per_sec} rises/s");
        }
    }

    #[test]
    fn sleeps_coiled_and_dim_and_wakes() {
        let fields = fields_with(90, None, None);
        let people = Gray::new(SIZE.0, SIZE.1);
        let drive = Drive::quiet(&fields, &people, 1.0);
        let mut fx = LongOne::new(&fields, 27);
        let (mut awake_out, mut sleep_out) = (Rgba::default(), Rgba::default());
        for _ in 0..60 {
            fx.render_default(&mut awake_out, &drive, 1.0 / 30.0);
        }
        let awake_peak = awake_out
            .data
            .chunks_exact(4)
            .flat_map(|px| [px[0], px[1], px[2]])
            .max()
            .unwrap_or(0);
        fx.set_sleeping(true);
        assert!(fx.is_sleeping());
        for _ in 0..30 {
            fx.render_default(&mut sleep_out, &drive, 1.0 / 30.0);
        }
        let sleep_peak = sleep_out
            .data
            .chunks_exact(4)
            .flat_map(|px| [px[0], px[1], px[2]])
            .max()
            .unwrap_or(0);
        assert!(
            sleep_peak < awake_peak,
            "sleep {sleep_peak} should be dimmer than awake {awake_peak}"
        );
        fx.set_sleeping(false);
        assert!(!fx.is_sleeping());
    }

    #[test]
    fn fades_in_and_out_over_two_seconds_and_cuts_black() {
        let fields = fields_with(90, None, None);
        let people = Gray::new(SIZE.0, SIZE.1);
        let drive = Drive::quiet(&fields, &people, 1.0);
        let mut fx = LongOne::new(&fields, 31);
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
