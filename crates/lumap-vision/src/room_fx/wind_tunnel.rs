//! **Wind Tunnel**: fine streaks of smoke stream across the scanned room, squeezing fast past
//! real edges and curling into calm wake eddies behind obstacles and people.
//!
//! Runs deterministically on a ~160-wide simulation grid upsampled onto the frame buffer with
//! zero runtime allocations after construction and zero reuse of any other room effect's drawing.
//! Peak light stays under two thirds of full light (one third on pale walls), fades in and out
//! over two seconds, obeys keep-dark clutter and people masks, fades to exact black before the
//! border of the light, and caps beat gusts and per-block brightness rises strictly within 3 Hz.

use super::nature::Drive;
use crate::image::{Gray, Rgba};
use crate::room_fields::RoomFields;

/// Target simulation grid width for the flow field and smoke trail buffer.
const SIM_WIDTH: usize = 160;
/// Fixed particle pool size (zero allocations during `render`).
const MAX_STREAKS: usize = 320;
/// Smooth fade-in and fade-out duration in real seconds.
const FADE_SECS: f32 = 2.0;
/// Minimum real-second spacing between beat gusts (strictly under 3 Hz).
const MIN_GUST_GAP_SECS: f32 = 0.45;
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

/// User-adjustable settings for [`WindTunnel`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct WindLook {
    /// Wind direction in radians (`0.0` blows left to right, y down).
    pub direction_rad: f32,
    /// Flow speed strength, `0..=1`.
    pub strength: f32,
    /// Smoke amount (number of active streaks and trail persistence), `0..=1`.
    pub smoke: f32,
}

impl Default for WindLook {
    fn default() -> Self {
        Self {
            direction_rad: 0.0,
            strength: 0.65,
            smoke: 0.70,
        }
    }
}

#[derive(Debug, Clone, Copy, Default)]
struct Streak {
    x: f32,
    y: f32,
    age: f32,
    life: f32,
    band: f32,
}

#[derive(Debug, Clone)]
struct Rng(u64);

impl Rng {
    fn new(seed: u64) -> Self {
        Self(seed ^ 0x9e37_79b9_7f4a_7c15)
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
            let cell = (i / w * BLOCK_ROWS / h).min(BLOCK_ROWS - 1) * BLOCK_COLS
                + (i % w * BLOCK_COLS / w).min(BLOCK_COLS - 1);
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
            let cell = (i / w * BLOCK_ROWS / h).min(BLOCK_ROWS - 1) * BLOCK_COLS
                + (i % w * BLOCK_COLS / w).min(BLOCK_COLS - 1);
            *v *= self.scales[cell];
        }
    }
}

/// Pure-Rust generative Wind Tunnel simulation on a ~160-wide grid.
#[derive(Debug, Clone)]
pub struct WindTunnel {
    out_w: u32,
    out_h: u32,
    gw: usize,
    gh: usize,
    seed: u64,
    rng: Rng,
    time: f32,
    active: bool,
    fade: f32,
    gust: f32,
    gust_cooldown: f32,
    last_hit: f32,
    wall_luma: f32,
    vel: Vec<[f32; 2]>,
    smoke: Vec<f32>,
    limited: Vec<f32>,
    streaks: Vec<Streak>,
    cap: BlockCap,
}

impl WindTunnel {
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
        let mut streaks = Vec::with_capacity(MAX_STREAKS);
        // Open calmly with one gentle ribbon crossing near the vertical middle.
        for i in 0..MAX_STREAKS {
            let first_wave = i < 24;
            streaks.push(Streak {
                x: if first_wave {
                    (i as f32 / 24.0) * gw as f32 * 0.45
                } else {
                    rng.f32() * gw as f32
                },
                y: if first_wave {
                    gh as f32 * (0.46 + 0.08 * rng.f32())
                } else {
                    rng.f32() * gh as f32
                },
                age: if first_wave { 0.0 } else { rng.f32() * 3.0 },
                life: 3.5 + rng.f32() * 3.5,
                band: rng.f32(),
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
            fade: 0.0,
            gust: 0.0,
            gust_cooldown: 0.0,
            last_hit: 0.0,
            wall_luma: mean_luma(fields),
            vel: vec![[0.0; 2]; n],
            smoke: vec![0.0; n],
            limited: vec![0.0; n],
            streaks,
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

    /// Resets the simulation to a fresh pattern seed.
    pub fn reset_seed(&mut self, fields: &RoomFields, seed: u64) {
        *self = Self::new(fields, seed);
    }

    /// Turns the effect on or off, easing over two real seconds.
    pub fn set_active(&mut self, active: bool) {
        self.active = active;
    }

    /// Immediately clears all light and smoke (used for blackout).
    pub fn cut_black(&mut self) {
        self.active = false;
        self.fade = 0.0;
        self.gust = 0.0;
        self.smoke.fill(0.0);
        self.cap.reset();
    }

    /// Samples the latest simulated flow vector at output pixel coordinates `(x, y)`.
    #[must_use]
    pub fn velocity_at(&self, x: f32, y: f32) -> [f32; 2] {
        if self.gw == 0 || self.gh == 0 || self.out_w == 0 || self.out_h == 0 {
            return [0.0, 0.0];
        }
        let gx =
            ((x / self.out_w as f32) * self.gw as f32).clamp(0.0, (self.gw - 1) as f32) as usize;
        let gy =
            ((y / self.out_h as f32) * self.gh as f32).clamp(0.0, (self.gh - 1) as f32) as usize;
        self.vel[gy * self.gw + gx]
    }

    /// Renders with default [`WindLook`].
    pub fn render_default(&mut self, out: &mut Rgba, drive: &Drive<'_>, dt: f32) {
        self.render(out, drive, &WindLook::default(), dt);
    }

    /// Advances flow, smoke streaks, beat gusts, and draws straight RGBA pixels into `out`.
    pub fn render(&mut self, out: &mut Rgba, drive: &Drive<'_>, look: &WindLook, dt: f32) {
        let (w, h) = (drive.fields.width, drive.fields.height);
        if w != self.out_w || h != self.out_h {
            *self = Self::new(drive.fields, self.seed);
        }
        if self.gw == 0 || self.gh == 0 {
            out.width = 0;
            out.height = 0;
            out.data.clear();
            return;
        }
        let step = sanitize_dt(dt);
        let real_dt = drive.real_dt.map_or(step, sanitize_dt);
        self.time += step;
        self.update_fade_and_gust(drive, real_dt);
        self.rebuild_flow(drive.fields, drive.people, look);
        self.advect_streaks(look, step);
        let cap = if self.wall_luma >= PALE_WALL_LUMA {
            MAX_PEAK_PALE
        } else {
            MAX_PEAK_DARK
        };
        let strength = (0.30 + 0.70 * drive.strength()) * self.fade;
        self.limited.copy_from_slice(&self.smoke);
        for v in &mut self.limited {
            *v *= strength;
        }
        self.cap
            .apply(&mut self.limited, self.gw, self.gh, cap, real_dt);
        upsample_rgba(out, (w, h), (self.gw, self.gh), &self.limited, drive);
        let decay = (1.0 - step * (1.25 - 0.55 * look.smoke.clamp(0.0, 1.0))).clamp(0.75, 0.99);
        for v in &mut self.smoke {
            *v *= decay;
        }
    }

    fn update_fade_and_gust(&mut self, drive: &Drive<'_>, real_dt: f32) {
        let delta = real_dt / FADE_SECS;
        self.fade = if self.active {
            (self.fade + delta).min(1.0)
        } else {
            (self.fade - delta).max(0.0)
        };
        self.gust_cooldown = (self.gust_cooldown - real_dt).max(0.0);
        let hit = drive.hit();
        if hit > 0.65 && self.last_hit <= 0.65 && self.gust_cooldown <= 0.0 {
            self.gust = 0.55;
            self.gust_cooldown = MIN_GUST_GAP_SECS;
        }
        self.last_hit = hit;
        self.gust = (self.gust - real_dt * 0.85).max(0.0);
    }

    fn rebuild_flow(&mut self, fields: &RoomFields, people: &Gray, look: &WindLook) {
        let dir = if look.direction_rad.is_finite() {
            look.direction_rad
        } else {
            0.0
        };
        let (dx, dy) = (dir.cos(), dir.sin());
        let base_speed = (16.0 + 30.0 * look.strength.clamp(0.0, 1.0)) * (1.0 + self.gust);
        let sx = self.out_w as f32 / self.gw.max(1) as f32;
        let sy = self.out_h as f32 / self.gh.max(1) as f32;
        let max_x = self.out_w.saturating_sub(1);
        let max_y = self.out_h.saturating_sub(1);
        let people_ok =
            people.width == self.out_w && people.height == self.out_h && people.is_consistent();

        let has_unreached = !fields.unreached_mask.data.is_empty();
        let has_unreached_dt = !fields.unreached_dt.data.is_empty();

        for gy in 0..self.gh {
            for gx in 0..self.gw {
                let fx = (gx as f32 + 0.5) * sx;
                let fy = (gy as f32 + 0.5) * sy;
                let px = (fx as u32).min(max_x);
                let py = (fy as u32).min(max_y);
                let mut vx = dx * base_speed;
                let mut vy = dy * base_speed;
                let edge_d = fields.edge_dt.sample(fx, fy);
                let unreached_d = if has_unreached_dt {
                    fields.unreached_dt.sample(fx, fy)
                } else {
                    (self.out_w + self.out_h) as f32
                };
                let relief = fields.relief.sample(fx, fy);
                let person = people_ok && people.get(px, py) > 0;
                let unreached = has_unreached && fields.unreached_mask.sample(fx, fy) >= 0.5;
                let solid_d = edge_d.min(unreached_d);
                let near_solid = relief >= 0.25 || solid_d < 8.0 || person || unreached;
                if near_solid {
                    let g = if unreached_d < edge_d && !fields.unreached_grad.data.is_empty() {
                        fields.unreached_grad.sample(fx, fy)
                    } else {
                        fields.edge_grad.sample(fx, fy)
                    };
                    let push = ((8.0 - solid_d).max(0.0) / 8.0).max(
                        if relief >= 0.25 || person || unreached {
                            0.75
                        } else {
                            0.0
                        },
                    );
                    // Deflect smoothly around the surface normal and speed up tangentially.
                    vx += g[0] * base_speed * 0.9 * push + (-g[1]) * base_speed * 0.35 * push;
                    vy += g[1] * base_speed * 0.9 * push + g[0] * base_speed * 0.35 * push;
                    if person || unreached {
                        vx *= 0.25;
                        vy *= 0.25;
                    }
                } else {
                    // Check slightly upwind for an obstacle or cutout casting a curling lee wake.
                    let ux = (fx - dx * 22.0).clamp(0.0, max_x as f32);
                    let uy = (fy - dy * 22.0).clamp(0.0, max_y as f32);
                    let upx = (ux as u32).min(max_x);
                    let upy = (uy as u32).min(max_y);
                    let wake_src = fields.relief.sample(ux, uy) >= 0.25
                        || (has_unreached && fields.unreached_mask.sample(ux, uy) >= 0.5)
                        || (people_ok && people.get(upx, upy) > 0);
                    if wake_src {
                        let phase = self.time * 2.2 + (gx as f32 * 0.23 + gy as f32 * 0.17);
                        let swirl = phase.sin() * base_speed * 0.65;
                        vx = vx * 0.42 + (-dy) * swirl;
                        vy = vy * 0.42 + dx * swirl;
                    }
                }
                self.vel[gy * self.gw + gx] = [vx, vy];
            }
        }
    }

    fn advect_streaks(&mut self, look: &WindLook, dt: f32) {
        let active_n = ((32.0 + (MAX_STREAKS - 32) as f32 * look.smoke.clamp(0.0, 1.0)) as usize)
            .clamp(1, MAX_STREAKS);
        let dir = if look.direction_rad.is_finite() {
            look.direction_rad
        } else {
            0.0
        };
        let (dx, dy) = (dir.cos(), dir.sin());
        let gw_f = self.gw as f32;
        let gh_f = self.gh as f32;

        for s in self.streaks.iter_mut().take(active_n) {
            s.age += dt;
            let xi = (s.x.floor() as isize).clamp(0, (self.gw - 1) as isize) as usize;
            let yi = (s.y.floor() as isize).clamp(0, (self.gh - 1) as isize) as usize;
            let v = self.vel[yi * self.gw + xi];
            s.x += v[0] * dt;
            s.y += v[1] * dt;
            let dead = s.age >= s.life || s.x < 0.0 || s.x >= gw_f || s.y < 0.0 || s.y >= gh_f;
            if dead {
                respawn(s, &mut self.rng, gw_f, gh_f, dx, dy);
                continue;
            }
            let env = (s.age / 0.4).min(1.0) * ((s.life - s.age) / 0.6).clamp(0.0, 1.0);
            let gain = (0.14 + 0.16 * s.band) * env;
            let px = (s.x.floor() as usize).min(self.gw - 1);
            let py = (s.y.floor() as usize).min(self.gh - 1);
            let idx = py * self.gw + px;
            self.smoke[idx] = (self.smoke[idx] + gain).min(1.0);
        }
    }
}

fn respawn(s: &mut Streak, rng: &mut Rng, gw: f32, gh: f32, dx: f32, dy: f32) {
    if dx.abs() >= dy.abs() {
        s.x = if dx >= 0.0 { 1.0 } else { (gw - 2.0).max(1.0) };
        s.y = (0.08 + 0.84 * rng.f32()) * gh;
    } else {
        s.x = (0.08 + 0.84 * rng.f32()) * gw;
        s.y = if dy >= 0.0 { 1.0 } else { (gh - 2.0).max(1.0) };
    }
    s.age = 0.0;
    s.life = 3.2 + rng.f32() * 3.8;
    s.band = rng.f32();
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
    smoke: &[f32],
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
    let (wu, hu) = (w as usize, h as usize);
    let clutter_ok = drive.respect_clutter
        && drive.fields.clutter_keep.width == w
        && drive.fields.clutter_keep.height == h
        && drive.fields.clutter_keep.data.len() == wu * hu;
    let unreached_ok = drive.fields.unreached_mask.width == w
        && drive.fields.unreached_mask.height == h
        && drive.fields.unreached_mask.data.len() == wu * hu;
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
            let top = smoke[r0 + x0] * (1.0 - tx) + smoke[r0 + x1] * tx;
            let bot = smoke[r1 + x0] * (1.0 - tx) + smoke[r1 + x1] * tx;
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
                continue;
            }
            // Cool silver-cyan wind tint with zero saturated red.
            let r = (val * 0.72 * 255.0).round().clamp(0.0, 255.0) as u8;
            let g = (val * 0.92 * 255.0).round().clamp(0.0, 255.0) as u8;
            let b = (val * 1.00 * 255.0).round().clamp(0.0, 255.0) as u8;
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

    const SIZE: (u32, u32) = (160, 90);

    fn fields_with(
        albedo: u8,
        obstacle: Option<[u32; 4]>,
        clutter: Option<[u32; 4]>,
    ) -> RoomFields {
        let photo = Rgba::from_fn(SIZE.0, SIZE.1, |_, _| [albedo, albedo, albedo, 255]);
        let mut off_wall = Field::new(SIZE.0, SIZE.1);
        let mut edges = Gray::new(SIZE.0, SIZE.1);
        if let Some([x0, y0, x1, y1]) = obstacle {
            for y in y0..y1 {
                for x in x0..x1 {
                    let i = y as usize * SIZE.0 as usize + x as usize;
                    off_wall.data[i] = 0.8;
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
        let fields = fields_with(90, Some([60, 30, 80, 60]), None);
        let people = Gray::new(SIZE.0, SIZE.1);
        let drive = Drive::quiet(&fields, &people, 0.8);
        let run = |seed: u64| {
            let mut fx = WindTunnel::new(&fields, seed);
            let mut out = Rgba::default();
            for _ in 0..45 {
                fx.render_default(&mut out, &drive, 1.0 / 30.0);
            }
            out
        };
        assert_eq!(run(11), run(11));
        assert_ne!(run(11), run(12));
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
        let mut fx = WindTunnel::new(&fields, 3);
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
            let mut fx = WindTunnel::new(&fields, 9);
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
    fn beat_gusts_stay_within_three_hz_and_block_rise_limit() {
        let fields = fields_with(90, Some([60, 30, 80, 60]), None);
        let people = Gray::new(SIZE.0, SIZE.1);
        let mut fx = WindTunnel::new(&fields, 5);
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
                let cell = (idx / wu * BLOCK_ROWS / hu).min(BLOCK_ROWS - 1) * BLOCK_COLS
                    + (idx % wu * BLOCK_COLS / wu).min(BLOCK_COLS - 1);
                let lum = (0.2126 * f32::from(px[0])
                    + 0.7152 * f32::from(px[1])
                    + 0.0722 * f32::from(px[2]))
                    / 255.0;
                means[cell] += lum;
                counts[cell] += 1;
            }
            for c in 0..means.len() {
                if counts[c] > 0 {
                    means[c] /= counts[c] as f32;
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
    fn flow_parts_around_obstacle_and_forms_lee_wake_eddy() {
        let fields = fields_with(90, Some([60, 30, 80, 60]), None);
        let people = Gray::new(SIZE.0, SIZE.1);
        let drive = Drive::quiet(&fields, &people, 1.0);
        let mut fx = WindTunnel::new(&fields, 17);
        let mut out = Rgba::default();
        fx.render_default(&mut out, &drive, 1.0 / 30.0);
        let free = fx.velocity_at(20.0, 45.0);
        let wake = fx.velocity_at(92.0, 45.0);
        assert!(free[0] > 10.0, "freestream x velocity: {free:?}");
        assert!(
            wake[0] < free[0] * 0.7 || wake[1].abs() > 2.0,
            "expected lee wake slowing/curl: free={free:?}, wake={wake:?}"
        );
    }

    #[test]
    fn deflects_and_masks_unreached_cutouts_and_reach_borders() {
        let photo = Rgba::from_fn(SIZE.0, SIZE.1, |_, _| [90, 90, 90, 255]);
        let unreached = Gray::from_fn(SIZE.0, SIZE.1, |x, y| {
            if (60..84).contains(&x) && (26..64).contains(&y) {
                255
            } else {
                0
            }
        });
        let fields = RoomFields::compute(&Layers {
            size: SIZE,
            edges: &Gray::new(SIZE.0, SIZE.1),
            off_wall: &Field::new(SIZE.0, SIZE.1),
            steps: &Gray::new(SIZE.0, SIZE.1),
            unreached: &unreached,
            features: &[],
            photo: &photo,
            blur: None,
            projector_per_px: 1.0,
            reach: Some(&Reach::whole(SIZE.0, SIZE.1)),
        });
        let people = Gray::new(SIZE.0, SIZE.1);
        let drive = Drive::quiet(&fields, &people, 1.0);
        let mut fx = WindTunnel::new(&fields, 27);
        let mut out = Rgba::default();
        for _ in 0..90 {
            fx.render_default(&mut out, &drive, 1.0 / 30.0);
        }
        let free = fx.velocity_at(20.0, 45.0);
        let wake = fx.velocity_at(96.0, 45.0);
        assert!(
            wake[0] < free[0] * 0.7 || wake[1].abs() > 2.0,
            "expected lee wake behind unreached cutout: free={free:?}, wake={wake:?}"
        );
        for y in 26..64 {
            for x in 60..84 {
                assert_eq!(out.get(x, y), [0, 0, 0, 0]);
            }
        }
        for x in 0..SIZE.0 {
            assert_eq!(out.get(x, 0), [0, 0, 0, 0]);
            assert_eq!(out.get(x, SIZE.1 - 1), [0, 0, 0, 0]);
        }
    }

    #[test]
    fn fades_in_and_out_over_two_seconds_and_cuts_black() {
        let fields = fields_with(90, None, None);
        let people = Gray::new(SIZE.0, SIZE.1);
        let drive = Drive::quiet(&fields, &people, 1.0);
        let mut fx = WindTunnel::new(&fields, 21);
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
