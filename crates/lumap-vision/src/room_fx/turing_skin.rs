//! **Turing Skin**: Gray-Scott reaction-diffusion living texture growing strictly per face.
//!
//! Simulates on a deterministic ~160-wide grid with pre-allocated buffers (zero per-frame
//! allocations in [`TuringSkin::render`]). Any hard face/edge jump (`steps_proj`, `edge_dt`,
//! `clutter_keep`, or outer border) acts as a strict zero-flux Neumann boundary so patterns never
//! bleed across object edges. Lighting stays photosafe: `<= 3 Hz` beat pulse gate, `8x6` block
//! rise limiter (`MAX_RISE_PER_SEC = 0.25`), peak caps (`<= 2/3` dark, `<= 1/3` pale wall),
//! `2 s` fade in/out, immediate [`TuringSkin::cut_black`], and exact `[0, 0, 0, 0]` on borders,
//! clutter, and people.

use super::light_kit::Drive as LightDrive;
use crate::image::Rgba;
use crate::room_fields::RoomFields;

/// Maximum simulation grid width in cells (aspect ratio follows [`RoomFields`]).
pub const SIM_WIDTH: u32 = 160;
/// Seconds for smooth fade in and fade out.
pub const FADE_SECS: f32 = 2.0;
/// Maximum allowed upward rise in any `8x6` block's mean luminance per real second.
pub const MAX_RISE_PER_SEC: f32 = 0.25;
/// Maximum accepted beat-pulse rate in hertz.
pub const MAX_BEAT_HZ: f64 = 3.0;
/// Minimum seconds between two accepted beat pulses (`1 / 3` s).
const MIN_BEAT_INTERVAL_SECS: f64 = 1.0 / MAX_BEAT_HZ;
/// Maximum per-channel brightness on dark or mid-tone walls (`2/3`).
pub const MAX_PEAK_DARK: f32 = 2.0 / 3.0;
/// Maximum per-channel brightness on pale walls (`1/3`).
pub const MAX_PEAK_PALE: f32 = 1.0 / 3.0;
/// Mean wall albedo above which the pale-wall ceiling applies.
const PALE_WALL_LUMA: f32 = 0.62;
/// Grid columns for coarse block luminance limiting.
pub const BLOCK_COLS: usize = 8;
/// Grid rows for coarse block luminance limiting.
pub const BLOCK_ROWS: usize = 6;
/// Number of Gray-Scott substeps run per call to [`TuringSkin::step_sim`].
const SUBSTEPS_PER_FRAME: usize = 2;
/// Gray-Scott diffusion rates (`Du`, `Dv`).
const DIFF_U: f32 = 0.16;
const DIFF_V: f32 = 0.08;
/// Base Gray-Scott coral/mitosis parameters (`feed`, `kill`).
const BASE_FEED: f32 = 0.037;
const BASE_KILL: f32 = 0.060;

/// Deterministic Gray-Scott reaction-diffusion room effect with zero-flux face boundaries.
#[derive(Debug, Clone)]
pub struct TuringSkin {
    gw: usize,
    gh: usize,
    seed: u64,
    u: Vec<f32>,
    v: Vec<f32>,
    next_u: Vec<f32>,
    next_v: Vec<f32>,
    wall: Vec<bool>,
    feed_bias: Vec<f32>,
    linear: Vec<[f32; 3]>,
    prev_mean: [f32; BLOCK_COLS * BLOCK_ROWS],
    limiter_init: bool,
    active: bool,
    fade: f32,
    beat_env: f32,
    last_beat_t: f64,
    accepted_beats: u64,
    wall_mean_luma: f32,
}

impl TuringSkin {
    /// Builds a new [`TuringSkin`] sized to `fields` with deterministic `seed`.
    #[must_use]
    pub fn new(fields: &RoomFields, seed: u64) -> Self {
        let (gw, gh) = grid_dims(fields.width, fields.height);
        let n = gw * gh;
        let mut wall = vec![false; n];
        let mut feed_bias = vec![0.0_f32; n];
        let mut u = vec![1.0_f32; n];
        let mut v = vec![0.0_f32; n];
        let wall_mean_luma = mean_albedo(fields);
        let has_edges = fields.edge_dt.data.iter().any(|&d| d <= 0.5);

        for gy in 0..gh {
            for gx in 0..gw {
                let idx = gy * gw + gx;
                if is_barrier(fields, gx, gy, gw, gh, has_edges) {
                    continue;
                }
                wall[idx] = true;
                let relief = sample_field(&fields.relief, gx, gy, gw, gh, 0.0);
                feed_bias[idx] = (relief - 0.5) * 0.008;
            }
        }
        seed_patches(&mut u, &mut v, &wall, gw, gh, seed);

        let frame_n = (fields.width as usize).saturating_mul(fields.height as usize);
        Self {
            gw,
            gh,
            seed,
            u,
            v,
            next_u: vec![1.0; n],
            next_v: vec![0.0; n],
            wall,
            feed_bias,
            linear: vec![[0.0; 3]; frame_n],
            prev_mean: [0.0; BLOCK_COLS * BLOCK_ROWS],
            limiter_init: false,
            active: true,
            fade: 0.0,
            beat_env: 0.0,
            last_beat_t: f64::NEG_INFINITY,
            accepted_beats: 0,
            wall_mean_luma,
        }
    }

    /// Seed this instance was initialised with.
    #[must_use]
    pub const fn seed(&self) -> u64 {
        self.seed
    }

    /// Simulation grid dimensions `(width, height)` in cells.
    #[must_use]
    pub const fn grid_size(&self) -> (usize, usize) {
        (self.gw, self.gh)
    }

    /// Enables or disables the effect; brightness eases over [`FADE_SECS`].
    pub fn set_active(&mut self, active: bool) {
        self.active = active;
    }

    /// Current smooth fade level (`0.0..=1.0`).
    #[must_use]
    pub const fn fade(&self) -> f32 {
        self.fade
    }

    /// Number of beat pulses accepted under the `<= 3 Hz` limiter.
    #[must_use]
    pub const fn accepted_beats(&self) -> u64 {
        self.accepted_beats
    }

    /// Per-channel peak ceiling derived from the wall's mean albedo.
    #[must_use]
    pub fn peak_cap(&self) -> f32 {
        if self.wall_mean_luma.is_finite() && self.wall_mean_luma >= PALE_WALL_LUMA {
            MAX_PEAK_PALE
        } else {
            MAX_PEAK_DARK
        }
    }

    /// Immediately cuts output to black without waiting for the 2 s fade.
    pub fn cut_black(&mut self) {
        self.active = false;
        self.fade = 0.0;
        self.beat_env = 0.0;
        self.prev_mean = [0.0; BLOCK_COLS * BLOCK_ROWS];
        self.limiter_init = false;
    }

    /// Reads reaction concentration `v` at grid cell `(gx, gy)`.
    #[must_use]
    pub fn sample_v(&self, gx: usize, gy: usize) -> f32 {
        if gx >= self.gw || gy >= self.gh {
            return 0.0;
        }
        self.v[gy * self.gw + gx]
    }

    /// Advances the Gray-Scott simulation, fade envelope, and `<= 3 Hz` beat envelope without
    /// allocating.
    pub fn step_sim(&mut self, audio: f32, beat: f32, clock_t: f64, dt: f32) {
        let step_dt = clean_dt(dt);
        let fade_step = step_dt / FADE_SECS;
        self.fade = if self.active {
            (self.fade + fade_step).min(1.0)
        } else {
            (self.fade - fade_step).max(0.0)
        };
        let beat_in = if beat.is_finite() {
            beat.clamp(0.0, 1.0)
        } else {
            0.0
        };
        if beat_in > 0.65
            && clock_t.is_finite()
            && clock_t - self.last_beat_t >= MIN_BEAT_INTERVAL_SECS
        {
            self.last_beat_t = clock_t;
            self.beat_env = 1.0;
            self.accepted_beats = self.accepted_beats.saturating_add(1);
        } else {
            self.beat_env = (self.beat_env - step_dt * 1.6).max(0.0);
        }
        if self.gw < 3 || self.gh < 3 {
            return;
        }
        let audio_clean = if audio.is_finite() {
            audio.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let feed_mod = audio_clean * 0.004 + self.beat_env * 0.002;
        let sim_dt = (step_dt * 30.0).clamp(0.25, 1.0);
        for _ in 0..SUBSTEPS_PER_FRAME {
            self.substep(feed_mod, sim_dt);
        }
    }

    fn substep(&mut self, feed_mod: f32, sim_dt: f32) {
        let (gw, gh) = (self.gw, self.gh);
        for gy in 0..gh {
            for gx in 0..gw {
                let idx = gy * gw + gx;
                if !self.wall[idx] {
                    self.next_u[idx] = 1.0;
                    self.next_v[idx] = 0.0;
                    continue;
                }
                let u0 = self.u[idx];
                let v0 = self.v[idx];
                let (lu, lv) = laplacian_zero_flux(&self.u, &self.v, &self.wall, gx, gy, gw, gh);
                let uvv = u0 * v0 * v0;
                let feed = (BASE_FEED + self.feed_bias[idx] + feed_mod).clamp(0.015, 0.08);
                let kill = BASE_KILL;
                let du = DIFF_U * lu - uvv + feed * (1.0 - u0);
                let dv = DIFF_V * lv + uvv - (feed + kill) * v0;
                self.next_u[idx] = (u0 + du * sim_dt).clamp(0.0, 1.0);
                self.next_v[idx] = (v0 + dv * sim_dt).clamp(0.0, 1.0);
            }
        }
        std::mem::swap(&mut self.u, &mut self.next_u);
        std::mem::swap(&mut self.v, &mut self.next_v);
    }

    /// Renders one photosafe frame into pre-sized `out` with zero heap allocations.
    pub fn render(&mut self, fields: &RoomFields, drive: &LightDrive<'_>, out: &mut Rgba) {
        let (w, h) = (fields.width, fields.height);
        let n = (w as usize).saturating_mul(h as usize);
        if w == 0 || h == 0 || out.width != w || out.height != h || out.data.len() != n * 4 {
            return;
        }
        if self.linear.len() != n {
            return;
        }
        let real_dt = drive.people_step();
        self.step_sim(
            drive.audio,
            drive.hit().min(1.0),
            drive.clock(),
            drive.step(),
        );

        let cap = self.peak_cap();
        let tint = drive.rgb();
        let gain = drive.strength() * self.fade * (0.85 + 0.15 * self.beat_env);
        let people = drive.people_at(w, h);
        let keep_len = fields.clutter_keep.data.len();

        for y in 0..h {
            for x in 0..w {
                let idx = y as usize * w as usize + x as usize;
                let border = x == 0 || y == 0 || x + 1 == w || y + 1 == h;
                let masked_person = people.is_some_and(|p| p.get(x, y) > 0);
                let keep = if drive.respect_clutter && keep_len == n {
                    fields.clutter_keep.get(x, y).clamp(0.0, 1.0)
                } else {
                    1.0
                };
                if border || masked_person || keep <= 0.0 || gain <= 0.0 {
                    self.linear[idx] = [0.0; 3];
                    continue;
                }
                let gx = (x as usize * self.gw / w as usize).min(self.gw.saturating_sub(1));
                let gy = (y as usize * self.gh / h as usize).min(self.gh.saturating_sub(1));
                let cell = gy * self.gw + gx;
                if !self.wall[cell] {
                    self.linear[idx] = [0.0; 3];
                    continue;
                }
                let tone = (self.v[cell] * 2.4).clamp(0.0, 1.0) * gain * keep;
                self.linear[idx] = [
                    (tint[0] * tone).clamp(0.0, cap),
                    (tint[1] * tone).clamp(0.0, cap),
                    (tint[2] * tone).clamp(0.0, cap),
                ];
            }
        }
        self.limit_blocks(w, h, cap, real_dt);
        write_rgba(&self.linear, cap, out);
    }

    fn limit_blocks(&mut self, w: u32, h: u32, cap: f32, real_dt: f32) {
        let mut cur_mean = [0.0_f32; BLOCK_COLS * BLOCK_ROWS];
        let mut counts = [0_u32; BLOCK_COLS * BLOCK_ROWS];
        let mut scales = [1.0_f32; BLOCK_COLS * BLOCK_ROWS];
        let (wu, hu) = (w as usize, h as usize);
        let max_step = MAX_RISE_PER_SEC * real_dt.clamp(0.0, 0.25);
        for (idx, rgb) in self.linear.iter_mut().enumerate() {
            rgb[0] = rgb[0].clamp(0.0, cap);
            rgb[1] = rgb[1].clamp(0.0, cap);
            rgb[2] = rgb[2].clamp(0.0, cap);
            let lum = 0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2];
            let bx = ((idx % wu) * BLOCK_COLS / wu).min(BLOCK_COLS - 1);
            let by = ((idx / wu) * BLOCK_ROWS / hu).min(BLOCK_ROWS - 1);
            let cell = by * BLOCK_COLS + bx;
            cur_mean[cell] += lum;
            counts[cell] += 1;
        }
        for cell in 0..(BLOCK_COLS * BLOCK_ROWS) {
            if counts[cell] == 0 {
                continue;
            }
            let mean = cur_mean[cell] / counts[cell] as f32;
            let allowed = if self.limiter_init {
                self.prev_mean[cell] + max_step
            } else {
                max_step
            };
            if mean > allowed && mean > 1e-6 {
                scales[cell] = (allowed / mean).clamp(0.0, 1.0);
                self.prev_mean[cell] = allowed;
            } else {
                self.prev_mean[cell] = mean;
            }
        }
        self.limiter_init = true;
        for (idx, rgb) in self.linear.iter_mut().enumerate() {
            let bx = ((idx % wu) * BLOCK_COLS / wu).min(BLOCK_COLS - 1);
            let by = ((idx / wu) * BLOCK_ROWS / hu).min(BLOCK_ROWS - 1);
            let s = scales[by * BLOCK_COLS + bx];
            rgb[0] *= s;
            rgb[1] *= s;
            rgb[2] *= s;
        }
    }
}

fn laplacian_zero_flux(
    u: &[f32],
    v: &[f32],
    wall: &[bool],
    gx: usize,
    gy: usize,
    gw: usize,
    gh: usize,
) -> (f32, f32) {
    let idx = gy * gw + gx;
    let (u0, v0) = (u[idx], v[idx]);
    let mut lu = -u0;
    let mut lv = -v0;
    let neighbors = [
        (gx.wrapping_sub(1), gy, gx > 0, 0.25_f32),
        (gx + 1, gy, gx + 1 < gw, 0.25_f32),
        (gx, gy.wrapping_sub(1), gy > 0, 0.25_f32),
        (gx, gy + 1, gy + 1 < gh, 0.25_f32),
    ];
    for (nx, ny, ok, weight) in neighbors {
        if ok {
            let ni = ny * gw + nx;
            if wall[ni] {
                lu += u[ni] * weight;
                lv += v[ni] * weight;
            } else {
                // Zero-flux Neumann boundary: mirror center cell across face/edge jumps.
                lu += u0 * weight;
                lv += v0 * weight;
            }
        } else {
            lu += u0 * weight;
            lv += v0 * weight;
        }
    }
    (lu, lv)
}

fn grid_dims(w: u32, h: u32) -> (usize, usize) {
    if w == 0 || h == 0 {
        return (0, 0);
    }
    let gw = w.min(SIM_WIDTH) as usize;
    let gh = ((u64::from(h) * gw as u64 + u64::from(w) / 2) / u64::from(w)).max(1) as usize;
    (gw, gh)
}

fn is_barrier(
    fields: &RoomFields,
    gx: usize,
    gy: usize,
    gw: usize,
    gh: usize,
    has_edges: bool,
) -> bool {
    if gx == 0 || gy == 0 || gx + 1 >= gw || gy + 1 >= gh {
        return true;
    }
    if sample_field(&fields.steps_proj, gx, gy, gw, gh, 0.0) >= 0.5 {
        return true;
    }
    if has_edges && sample_field(&fields.edge_dt, gx, gy, gw, gh, 1.0) <= 0.5 {
        return true;
    }
    sample_field(&fields.clutter_keep, gx, gy, gw, gh, 1.0) <= 0.05
}

fn sample_field(
    field: &crate::room_fields::Field,
    gx: usize,
    gy: usize,
    gw: usize,
    gh: usize,
    default: f32,
) -> f32 {
    if field.width == 0 || field.height == 0 {
        return default;
    }
    if field.data.len() != field.width as usize * field.height as usize {
        return default;
    }
    let x = ((gx * field.width as usize) / gw.max(1)).min(field.width as usize - 1) as u32;
    let y = ((gy * field.height as usize) / gh.max(1)).min(field.height as usize - 1) as u32;
    field.get(x, y)
}

fn mean_albedo(fields: &RoomFields) -> f32 {
    if fields.albedo_luma.data.is_empty() {
        return 0.3;
    }
    let sum: f32 = fields
        .albedo_luma
        .data
        .iter()
        .copied()
        .filter(|v| v.is_finite())
        .sum();
    (sum / fields.albedo_luma.data.len() as f32).clamp(0.0, 1.0)
}

fn seed_patches(u: &mut [f32], v: &mut [f32], wall: &[bool], gw: usize, gh: usize, seed: u64) {
    let mut rng = seed ^ 0x9E37_79B9_7F4A_7C15;
    let seeds = (gw * gh / 180).clamp(1, 24);
    for _ in 0..seeds {
        let cx = (splitmix64(&mut rng) as usize) % gw.max(1);
        let cy = (splitmix64(&mut rng) as usize) % gh.max(1);
        for dy in -2i32..=2 {
            for dx in -2i32..=2 {
                let x = cx as i32 + dx;
                let y = cy as i32 + dy;
                if x < 0 || y < 0 || x >= gw as i32 || y >= gh as i32 {
                    continue;
                }
                let idx = y as usize * gw + x as usize;
                if !wall[idx] {
                    continue;
                }
                let jitter = (splitmix64(&mut rng) & 0xff) as f32 / 255.0;
                u[idx] = 0.50;
                v[idx] = 0.25 + jitter * 0.15;
            }
        }
    }
}

fn splitmix64(state: &mut u64) -> u64 {
    *state = state.wrapping_add(0x9E37_79B9_7F4A_7C15);
    let mut z = *state;
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

fn clean_dt(dt: f32) -> f32 {
    if dt.is_finite() {
        dt.clamp(0.0, 0.25)
    } else {
        0.0
    }
}

fn write_rgba(linear: &[[f32; 3]], cap: f32, out: &mut Rgba) {
    let ceil_u8 = (cap.clamp(0.0, 1.0) * 255.0).floor() as u8;
    for (rgb, px) in linear.iter().zip(out.data.chunks_exact_mut(4)) {
        let peak = rgb[0].max(rgb[1]).max(rgb[2]);
        if peak <= 1e-5 {
            px[0] = 0;
            px[1] = 0;
            px[2] = 0;
            px[3] = 0;
        } else {
            px[0] = (rgb[0] * 255.0).round().clamp(0.0, f32::from(ceil_u8)) as u8;
            px[1] = (rgb[1] * 255.0).round().clamp(0.0, f32::from(ceil_u8)) as u8;
            px[2] = (rgb[2] * 255.0).round().clamp(0.0, f32::from(ceil_u8)) as u8;
            px[3] = 255;
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use crate::image::Gray;
    use crate::room_fields::Field;

    fn test_fields(w: u32, h: u32, albedo: f32) -> RoomFields {
        let mut f = RoomFields {
            width: w,
            height: h,
            edge_dt: Field::new(w, h),
            relief: Field::new(w, h),
            steps_proj: Field::new(w, h),
            clutter_keep: Field::new(w, h),
            albedo_luma: Field::new(w, h),
            ..RoomFields::default()
        };
        f.edge_dt.data.fill(10.0);
        f.relief.data.fill(0.5);
        f.clutter_keep.data.fill(1.0);
        f.albedo_luma.data.fill(albedo);
        f
    }

    fn px(out: &Rgba, x: u32, y: u32) -> [u8; 4] {
        let i = (y as usize * out.width as usize + x as usize) * 4;
        [
            out.data[i],
            out.data[i + 1],
            out.data[i + 2],
            out.data[i + 3],
        ]
    }

    #[test]
    fn same_seed_gives_identical_grid_and_frame() {
        let f = test_fields(64, 36, 0.25);
        let mut a = TuringSkin::new(&f, 42);
        let mut b = TuringSkin::new(&f, 42);
        let drive = LightDrive {
            dt: 1.0 / 30.0,
            t: 0.5,
            ..LightDrive::default()
        };
        let (mut oa, mut ob) = (Rgba::new(64, 36), Rgba::new(64, 36));
        for _ in 0..20 {
            a.render(&f, &drive, &mut oa);
            b.render(&f, &drive, &mut ob);
        }
        assert_eq!(a.u, b.u);
        assert_eq!(a.v, b.v);
        assert_eq!(oa.data, ob.data);
    }

    #[test]
    fn zero_flux_boundary_prevents_bleed_across_hard_face_edge() {
        let mut f = test_fields(64, 36, 0.25);
        for y in 0..36usize {
            f.steps_proj.data[y * 64 + 32] = 1.0;
        }
        let mut skin = TuringSkin::new(&f, 7);
        skin.u.fill(1.0);
        skin.v.fill(0.0);
        for y in 12..24 {
            for x in 14..26 {
                let i = y * skin.gw + x;
                skin.u[i] = 0.5;
                skin.v[i] = 0.45;
            }
        }
        for step in 0..120 {
            skin.step_sim(0.0, 0.0, f64::from(step) / 30.0, 1.0 / 30.0);
        }
        // Left face has active pattern; right face across step remains strictly zero.
        let left_sum: f32 = (1..36)
            .flat_map(|y| (1..32).map(move |x| (x, y)))
            .map(|(x, y)| skin.sample_v(x, y))
            .sum();
        let right_max: f32 = (0..36)
            .flat_map(|y| (33..64).map(move |x| (x, y)))
            .map(|(x, y)| skin.sample_v(x, y))
            .fold(0.0, f32::max);
        assert!(left_sum > 0.5, "expected active pattern on left face");
        assert_eq!(right_max, 0.0, "pattern bled across face boundary");
    }

    #[test]
    fn border_clutter_and_people_are_exact_zero_rgba() {
        let mut f = test_fields(48, 32, 0.25);
        for y in 10..20usize {
            for x in 10..20usize {
                f.clutter_keep.data[y * 48 + x] = 0.0;
            }
        }
        let mut people = Gray::new(48, 32);
        for y in 12..22 {
            for x in 28..38 {
                people.set(x, y, 255);
            }
        }
        let mut skin = TuringSkin::new(&f, 99);
        skin.v.fill(0.5);
        let mut out = Rgba::new(48, 32);
        let drive = LightDrive {
            dt: 0.25,
            t: 0.25,
            people: Some(&people),
            ..LightDrive::default()
        };
        skin.render(&f, &drive, &mut out);
        assert_eq!(px(&out, 0, 0), [0, 0, 0, 0]);
        assert_eq!(px(&out, 47, 31), [0, 0, 0, 0]);
        assert_eq!(px(&out, 15, 15), [0, 0, 0, 0], "clutter must stay black");
        assert_eq!(px(&out, 32, 16), [0, 0, 0, 0], "person must stay black");
    }

    #[test]
    fn dark_and_pale_wall_peak_caps_hold() {
        let dark = test_fields(48, 32, 0.2);
        let pale = test_fields(48, 32, 0.85);
        let mut s_dark = TuringSkin::new(&dark, 11);
        let mut s_pale = TuringSkin::new(&pale, 11);
        assert!((s_dark.peak_cap() - MAX_PEAK_DARK).abs() < 1e-6);
        assert!((s_pale.peak_cap() - MAX_PEAK_PALE).abs() < 1e-6);
        s_dark.v.fill(1.0);
        s_pale.v.fill(1.0);
        let (mut od, mut op) = (Rgba::new(48, 32), Rgba::new(48, 32));
        for step in 0..80 {
            let d = LightDrive {
                dt: 0.1,
                real_dt: Some(0.1),
                t: f64::from(step) * 0.1,
                intensity: 1.0,
                ..LightDrive::default()
            };
            s_dark.render(&dark, &d, &mut od);
            s_pale.render(&pale, &d, &mut op);
        }
        let max_rgb = |img: &Rgba| {
            img.data
                .chunks_exact(4)
                .map(|p| p[0].max(p[1]).max(p[2]))
                .max()
                .unwrap_or(0)
        };
        assert!(max_rgb(&od) <= (MAX_PEAK_DARK * 255.0).floor() as u8);
        assert!(max_rgb(&op) <= (MAX_PEAK_PALE * 255.0).floor() as u8);
    }

    #[test]
    fn flash_safety_limits_beat_rate_and_block_rise() {
        let f = test_fields(48, 32, 0.25);
        let mut skin = TuringSkin::new(&f, 5);
        skin.v.fill(0.9);
        let mut out = Rgba::new(48, 32);
        let mut prev_lum = 0.0_f32;
        for step in 0..30 {
            let t = f64::from(step) / 30.0;
            let drive = LightDrive {
                dt: 1.0 / 30.0,
                real_dt: Some(1.0 / 30.0),
                t,
                raw_beat: 1.0,
                intensity: 1.0,
                ..LightDrive::default()
            };
            skin.render(&f, &drive, &mut out);
            let mean_lum = out
                .data
                .chunks_exact(4)
                .map(|p| (f32::from(p[0]) + f32::from(p[1]) + f32::from(p[2])) / (3.0 * 255.0))
                .sum::<f32>()
                / (48.0 * 32.0);
            let rise = mean_lum - prev_lum;
            assert!(
                rise <= MAX_RISE_PER_SEC / 30.0 + 0.02,
                "step {step} rose by {rise}"
            );
            prev_lum = mean_lum;
        }
        assert!(
            skin.accepted_beats() <= 3,
            "1 s at 30 Hz must accept <= 3 beats, got {}",
            skin.accepted_beats()
        );
    }

    #[test]
    fn fade_takes_two_seconds_and_cut_black_drops_immediately() {
        let f = test_fields(32, 24, 0.25);
        let mut skin = TuringSkin::new(&f, 3);
        skin.v.fill(0.8);
        skin.step_sim(0.0, 0.0, 0.0, 0.25);
        assert!(skin.fade() > 0.0 && skin.fade() < 1.0);
        for i in 1..=8 {
            skin.step_sim(0.0, 0.0, f64::from(i) * 0.25, 0.25);
        }
        assert_eq!(skin.fade(), 1.0);
        skin.cut_black();
        assert_eq!(skin.fade(), 0.0);
        let mut out = Rgba::new(32, 24);
        skin.render(&f, &LightDrive::default(), &mut out);
        assert!(out.data.iter().all(|&b| b == 0));
    }
}
