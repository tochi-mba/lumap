//! The Room Bends: depth-driven shading swell, stretch, and flatten wave.
//!
//! No pattern is drawn: lumap uses the scan's relief and surface normals to light the room as if
//! its geometry were gently breathing. On a flat scan or one with no depth, [`RoomBends::has_depth`]
//! returns `false` and output stays strictly black.
//!
//! Safety: slow on purpose (swell period is clamped to at least [`MIN_PERIOD_S`], 3 s), beat
//! response is capped at 3 pulses per second, brightness stays within 2/3 on dark walls and 1/3 on
//! pale walls, an `8x6` block rise limiter caps rises to [`MAX_RISE_PER_SEC`], the effect fades in
//! and out over [`FADE_S`] (2 s), and [`RoomBends::cut_black`] zeroes output immediately.

use super::block_limiter::BlockRiseLimiter;
use crate::image::{Gray, Rgba};
use crate::room_fields::RoomFields;
use std::f32::consts::TAU;

/// Maximum simulation grid width for shading calculations.
pub const GRID_MAX_WIDTH: u32 = 160;
/// Shortest allowed swell period (seconds): slow on purpose for comfort.
pub const MIN_PERIOD_S: f32 = 3.0;
/// Default swell period (seconds): one calm swell every 10 to 20 s.
pub const DEFAULT_PERIOD_S: f32 = 12.0;
/// Fade-in and fade-out duration (seconds).
pub const FADE_S: f32 = 2.0;
/// Maximum allowed brightness rise per second inside any `8x6` limiter block.
pub const MAX_RISE_PER_SEC: f32 = super::block_limiter::MAX_RISE_PER_SEC;
/// Maximum shaded brightness allowed on dark walls (`albedo_luma == 0`).
pub const DARK_CAP: f32 = 2.0 / 3.0;
/// Maximum shaded brightness allowed on pale walls (`albedo_luma == 1`).
pub const PALE_CAP: f32 = 1.0 / 3.0;
/// Minimum relief span required to treat a scan as having usable depth.
pub const MIN_RELIEF_SPAN: f32 = 0.08;
/// Margin fraction along the projector border that always stays strictly black.
pub const BORDER_FRACTION: f32 = 0.04;
/// Horizontal block count for the per-block rise limiter.
pub const BLOCK_COLS: usize = super::block_limiter::BLOCK_COLS;
/// Vertical block count for the per-block rise limiter.
pub const BLOCK_ROWS: usize = super::block_limiter::BLOCK_ROWS;
/// Minimum gap between accepted beat pulses (seconds): at most 3 per second.
pub const MIN_BEAT_GAP_S: f32 = 1.0 / 3.0;

/// Library tile hover line.
pub const MOMENT_LINE: &str = "A wall you know is flat is breathing.";
/// Comfort note shown on the settings card.
pub const SLOW_ON_PURPOSE_NOTE: &str = "Slow on purpose";
/// Message shown when the scan has no usable depth.
pub const NO_DEPTH_MESSAGE: &str =
    "This scan has no depth. Scan again with a corner of the room in view.";

/// Which depth-driven illusion to shade.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum BendMode {
    /// A slow wave bulges the room gently toward and away from the viewer.
    #[default]
    Swell,
    /// Exaggerates the depth gradient so far corners appear to pull away.
    Stretch,
    /// Counter-shades real relief so protruding objects appear to flatten into the wall.
    Flatten,
}

impl BendMode {
    /// All bend modes in UI order.
    pub const ALL: [Self; 3] = [Self::Swell, Self::Stretch, Self::Flatten];

    /// Plain-English name for the mode.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Swell => "Swell",
            Self::Stretch => "Stretch",
            Self::Flatten => "Flatten",
        }
    }
}

/// Settings controlling [`RoomBends`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoomBendsConfig {
    /// Which shading illusion to run.
    pub mode: BendMode,
    /// Strength of the bend (`0.0..=1.0`).
    pub depth: f32,
    /// Swell period in seconds (clamped to at least [`MIN_PERIOD_S`]).
    pub period_s: f32,
    /// Deterministic seed shifting the initial wave phase.
    pub seed: u64,
    /// Whether the effect is switched on (drives the 2 s fade in/out).
    pub active: bool,
}

impl Default for RoomBendsConfig {
    fn default() -> Self {
        Self {
            mode: BendMode::Swell,
            depth: 0.7,
            period_s: DEFAULT_PERIOD_S,
            seed: 1,
            active: true,
        }
    }
}

impl RoomBendsConfig {
    fn sanitised(self) -> Self {
        let depth = if self.depth.is_finite() {
            self.depth.clamp(0.0, 1.0)
        } else {
            0.0
        };
        let period_s = if self.period_s.is_finite() {
            self.period_s.max(MIN_PERIOD_S)
        } else {
            DEFAULT_PERIOD_S
        };
        Self {
            mode: self.mode,
            depth,
            period_s,
            seed: self.seed,
            active: self.active,
        }
    }
}

/// Pre-allocated depth-shading room effect.
#[derive(Debug, Clone)]
pub struct RoomBends {
    width: u32,
    height: u32,
    grid_w: usize,
    grid_h: usize,
    has_depth: bool,
    relief_grid: Vec<f32>,
    normal_x: Vec<f32>,
    normal_y: Vec<f32>,
    albedo_grid: Vec<f32>,
    keep_grid: Vec<f32>,
    shade_grid: Vec<f32>,
    /// Pre-allocated `8x6` block rise-limiter state (zero per-frame heap allocation).
    pub limited: Vec<f32>,
    clip_fields: Box<RoomFields>,
    limiter: BlockRiseLimiter,
    fade: f32,
    time_s: f32,
    beat_env: f32,
    last_beat_s: Option<f32>,
    config: RoomBendsConfig,
}

fn border_weight(u: f32, v: f32) -> f32 {
    let margin = BORDER_FRACTION;
    let d = u.min(1.0 - u).min(v).min(1.0 - v);
    if d <= margin {
        return 0.0;
    }
    let fade = ((d - margin) / (margin * 1.5)).clamp(0.0, 1.0);
    fade * fade * (3.0 - 2.0 * fade)
}

fn seed_phase(seed: u64) -> f32 {
    let mut x = seed.wrapping_add(0x9E37_79B9_7F4A_7C15);
    x = (x ^ (x >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    x = (x ^ (x >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    ((x >> 40) as f32 / (1u32 << 24) as f32) * TAU
}

fn field_matches(field_len: usize, expected: usize) -> bool {
    expected > 0 && field_len == expected
}

struct SampledGrids {
    relief_grid: Vec<f32>,
    normal_x: Vec<f32>,
    normal_y: Vec<f32>,
    albedo_grid: Vec<f32>,
    keep_grid: Vec<f32>,
}

fn sample_grids(
    fields: &RoomFields,
    grid_w: usize,
    grid_h: usize,
    has_relief: bool,
) -> SampledGrids {
    let (w, h) = (fields.width, fields.height);
    let expected = w as usize * h as usize;
    let grid_n = grid_w * grid_h;
    let mut g = SampledGrids {
        relief_grid: vec![0.0; grid_n],
        normal_x: vec![0.0; grid_n],
        normal_y: vec![0.0; grid_n],
        albedo_grid: vec![0.5; grid_n],
        keep_grid: vec![0.0; grid_n],
    };
    if expected == 0 {
        return g;
    }
    let has_rgrad = field_matches(fields.relief_grad.data.len(), expected);
    let has_cgrad = field_matches(fields.crease_grad.data.len(), expected);
    let has_cdt = field_matches(fields.crease_dt.data.len(), expected);
    let has_egrad = field_matches(fields.edge_grad.data.len(), expected);
    let has_edt = field_matches(fields.edge_dt.data.len(), expected);
    let has_albedo = field_matches(fields.albedo_luma.data.len(), expected);
    let has_clutter = field_matches(fields.clutter_keep.data.len(), expected);
    for gy in 0..grid_h {
        let v = (gy as f32 + 0.5) / grid_h as f32;
        let fy = v * h as f32;
        for gx in 0..grid_w {
            let u = (gx as f32 + 0.5) / grid_w as f32;
            let fx = u * w as f32;
            let idx = gy * grid_w + gx;
            if has_relief {
                let r = fields.relief.sample(fx, fy);
                g.relief_grid[idx] = if r.is_finite() {
                    r.clamp(0.0, 1.0)
                } else {
                    0.0
                };
            }
            let [mut gx_val, mut gy_val] = if has_rgrad {
                fields.relief_grad.sample(fx, fy)
            } else {
                [0.0, 0.0]
            };
            if has_egrad && has_edt {
                let edge_soft = (1.0 - fields.edge_dt.sample(fx, fy) / 6.0).clamp(0.0, 1.0) * 0.25;
                let eg = fields.edge_grad.sample(fx, fy);
                gx_val += eg[0] * edge_soft;
                gy_val += eg[1] * edge_soft;
            }
            if has_cgrad && has_cdt {
                let cw = (1.0 - fields.crease_dt.sample(fx, fy) / 10.0).clamp(0.0, 1.0) * 0.65;
                let cg = fields.crease_grad.sample(fx, fy);
                gx_val += cg[0] * cw;
                gy_val += cg[1] * cw;
            }
            g.normal_x[idx] = if gx_val.is_finite() {
                gx_val.clamp(-1.0, 1.0)
            } else {
                0.0
            };
            g.normal_y[idx] = if gy_val.is_finite() {
                gy_val.clamp(-1.0, 1.0)
            } else {
                0.0
            };
            if has_albedo {
                let a = fields.albedo_luma.sample(fx, fy);
                g.albedo_grid[idx] = if a.is_finite() {
                    a.clamp(0.0, 1.0)
                } else {
                    0.5
                };
            }
            let clutter = if has_clutter {
                let k = fields.clutter_keep.sample(fx, fy);
                if k.is_finite() {
                    k.clamp(0.0, 1.0)
                } else {
                    0.0
                }
            } else {
                1.0
            };
            g.keep_grid[idx] = clutter * border_weight(u, v);
        }
    }
    g
}

impl RoomBends {
    /// Builds a [`RoomBends`] instance from a scan's [`RoomFields`].
    ///
    /// All simulation and limiter buffers are allocated here so [`Self::render`] allocates nothing.
    #[must_use]
    pub fn new(fields: &RoomFields, config: RoomBendsConfig) -> Self {
        let config = config.sanitised();
        let (w, h) = (fields.width, fields.height);
        let expected = w as usize * h as usize;
        let has_relief = field_matches(fields.relief.data.len(), expected);
        let (min_r, max_r) = if has_relief {
            fields
                .relief
                .data
                .iter()
                .fold((1.0_f32, 0.0_f32), |acc, &v| {
                    let c = if v.is_finite() {
                        v.clamp(0.0, 1.0)
                    } else {
                        0.0
                    };
                    (acc.0.min(c), acc.1.max(c))
                })
        } else {
            (0.0, 0.0)
        };
        let has_depth = has_relief && (max_r - min_r) >= MIN_RELIEF_SPAN;
        let grid_w = w.clamp(1, GRID_MAX_WIDTH) as usize;
        let grid_h = if w > 0 {
            ((u64::from(h) * grid_w as u64) / u64::from(w)).max(1) as usize
        } else {
            1
        };
        let sampled = sample_grids(fields, grid_w, grid_h, has_relief);
        let clip_fields = Box::new(RoomFields {
            width: w,
            height: h,
            unreached_mask: fields.unreached_mask.clone(),
            clutter_keep: fields.clutter_keep.clone(),
            reach: fields.reach.clone(),
            ..RoomFields::default()
        });
        Self {
            width: w,
            height: h,
            grid_w,
            grid_h,
            has_depth,
            relief_grid: sampled.relief_grid,
            normal_x: sampled.normal_x,
            normal_y: sampled.normal_y,
            albedo_grid: sampled.albedo_grid,
            keep_grid: sampled.keep_grid,
            shade_grid: vec![0.0; grid_w * grid_h],
            limited: vec![0.0; BLOCK_COLS * BLOCK_ROWS],
            clip_fields,
            limiter: BlockRiseLimiter::new(),
            fade: 0.0,
            time_s: 0.0,
            beat_env: 0.0,
            last_beat_s: None,
            config,
        }
    }

    /// True when the scan provides usable depth/relief for this effect.
    #[must_use]
    pub const fn has_depth(&self) -> bool {
        self.has_depth
    }

    /// Active sanitised configuration.
    #[must_use]
    pub const fn config(&self) -> RoomBendsConfig {
        self.config
    }

    /// Simulation grid size `(width, height)`, never wider than [`GRID_MAX_WIDTH`].
    #[must_use]
    pub const fn grid_size(&self) -> (usize, usize) {
        (self.grid_w, self.grid_h)
    }

    /// Current fade level (`0.0..=1.0`).
    #[must_use]
    pub const fn fade(&self) -> f32 {
        self.fade
    }

    /// Updates settings while enforcing the slow-swell period floor and depth bounds.
    pub fn set_config(&mut self, config: RoomBendsConfig) {
        self.config = config.sanitised();
    }

    /// Switches the effect on or off (triggers a 2 s fade in/out).
    pub fn set_active(&mut self, active: bool) {
        self.config.active = active;
    }

    /// Immediately blacks out all state and limiter history (for blackout/panic stop).
    pub fn cut_black(&mut self) {
        self.config.active = false;
        self.fade = 0.0;
        self.beat_env = 0.0;
        self.shade_grid.fill(0.0);
        self.limited.fill(0.0);
        self.limiter.reset();
    }

    /// Registers a music beat pulse, capped at 3 accepted pulses per second.
    /// Returns `true` when the pulse was accepted.
    pub fn notify_beat(&mut self, time_s: f32) -> bool {
        if !time_s.is_finite() {
            return false;
        }
        let allowed = self
            .last_beat_s
            .is_none_or(|prev| time_s < prev || (time_s - prev) >= MIN_BEAT_GAP_S - 1e-6);
        if allowed {
            self.last_beat_s = Some(time_s);
            self.beat_env = 1.0;
        }
        allowed
    }

    /// Advances simulation time, fade envelope, and beat decay.
    pub fn step(&mut self, dt: f32, has_people_close: bool) {
        let dt = if dt.is_finite() && dt > 0.0 {
            dt.min(0.25)
        } else {
            0.0
        };
        self.time_s += dt;
        let target = if self.has_depth && self.config.active && !has_people_close {
            1.0
        } else {
            0.0
        };
        let step = dt / FADE_S;
        if self.fade < target {
            self.fade = (self.fade + step).min(target);
        } else if self.fade > target {
            self.fade = (self.fade - step).max(target);
        }
        self.beat_env = (self.beat_env - dt * 1.4).max(0.0);
    }

    fn compute_grid(&mut self, dt: f32) {
        let phase = (self.time_s / self.config.period_s) * TAU + seed_phase(self.config.seed);
        let strength = self.config.depth * self.fade * (0.85 + 0.15 * self.beat_env);
        let gw = self.grid_w;
        let gh = self.grid_h;
        self.limiter.begin();

        for gy in 0..gh {
            let v = (gy as f32 + 0.5) / gh as f32;
            let by = ((v * BLOCK_ROWS as f32) as usize).min(BLOCK_ROWS - 1);
            for gx in 0..gw {
                let u = (gx as f32 + 0.5) / gw as f32;
                let bx = ((u * BLOCK_COLS as f32) as usize).min(BLOCK_COLS - 1);
                let idx = gy * gw + gx;
                let keep = self.keep_grid[idx];
                if keep <= 0.0 || strength <= 0.0 {
                    self.shade_grid[idx] = 0.0;
                    continue;
                }
                let r = self.relief_grid[idx];
                let nx = self.normal_x[idx];
                let ny = self.normal_y[idx];
                let wave = match self.config.mode {
                    BendMode::Swell => {
                        let arg = phase + (u * 1.1 + v * 0.7 + r * 0.8) * TAU;
                        0.5 + 0.5 * arg.sin()
                    }
                    BendMode::Stretch => {
                        let sweep = 0.5 + 0.5 * phase.sin();
                        ((1.0 - r) * (0.55 + 0.45 * sweep) + nx * 0.35 + ny * 0.25).clamp(0.0, 1.0)
                    }
                    BendMode::Flatten => {
                        let ease = 0.5 + 0.5 * phase.sin();
                        ((0.5 - (nx * 0.6 + ny * 0.4) * (1.0 - r * 0.5)) * ease).clamp(0.0, 1.0)
                    }
                };
                let albedo = self.albedo_grid[idx];
                let cap = DARK_CAP + (PALE_CAP - DARK_CAP) * albedo;
                let val = (wave * strength * keep).clamp(0.0, cap);
                self.shade_grid[idx] = val;
                self.limiter.add(by * BLOCK_COLS + bx, val);
            }
        }

        self.limiter.finish(dt, true);
        self.limited.copy_from_slice(self.limiter.prev());
    }

    /// Renders one frame into `frame` with zero heap allocations.
    ///
    /// Leaves the outer border, clutter zones, and any person mask strictly `[0, 0, 0, 0]`.
    pub fn render(&mut self, dt: f32, people: Option<&Gray>, frame: &mut Rgba) {
        let w = frame.width;
        let h = frame.height;
        let expected = w as usize * h as usize * 4;
        if w == 0 || h == 0 || frame.data.len() < expected {
            return;
        }
        let has_people_close = people.is_some_and(|p| {
            p.width == w
                && p.height == h
                && p.data.iter().filter(|&&v| v > 0).count() * 4 >= p.data.len()
        });
        self.step(dt, has_people_close);
        if !self.has_depth || self.fade <= 0.0 || w != self.width || h != self.height {
            frame.data[..expected].fill(0);
            return;
        }
        self.compute_grid(if dt.is_finite() && dt > 0.0 {
            dt.min(0.25)
        } else {
            0.0
        });

        let gw = self.grid_w;
        let gh = self.grid_h;
        let has_people_mask = people.is_some_and(|p| p.width == w && p.height == h);
        for y in 0..h as usize {
            let v = (y as f32 + 0.5) / h as f32;
            let by = ((v * BLOCK_ROWS as f32) as usize).min(BLOCK_ROWS - 1);
            let gy = ((v * gh as f32) as usize).min(gh - 1);
            let on_y_border = y == 0 || y + 1 == h as usize;
            for x in 0..w as usize {
                let o = (y * w as usize + x) * 4;
                let on_border = on_y_border || x == 0 || x + 1 == w as usize;
                let masked_person =
                    has_people_mask && people.is_some_and(|p| p.data[y * w as usize + x] > 0);
                if on_border || masked_person {
                    frame.data[o] = 0;
                    frame.data[o + 1] = 0;
                    frame.data[o + 2] = 0;
                    frame.data[o + 3] = 0;
                    continue;
                }
                let u = (x as f32 + 0.5) / w as f32;
                let bx = ((u * BLOCK_COLS as f32) as usize).min(BLOCK_COLS - 1);
                let gx = ((u * gw as f32) as usize).min(gw - 1);
                let keep = self.keep_grid[gy * gw + gx];
                if keep <= 0.0 {
                    frame.data[o] = 0;
                    frame.data[o + 1] = 0;
                    frame.data[o + 2] = 0;
                    frame.data[o + 3] = 0;
                    continue;
                }
                let val = (self.shade_grid[gy * gw + gx]
                    * self.limiter.scale_at(by * BLOCK_COLS + bx))
                .clamp(0.0, 1.0);
                let byte = (val * 255.0).round() as u8;
                frame.data[o] = byte;
                frame.data[o + 1] = byte;
                frame.data[o + 2] = byte;
                frame.data[o + 3] = byte;
            }
        }
        super::fx_kit::clip_unreached(frame, &self.clip_fields, true);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::room_fields::{Field, VecField};

    fn make_fields(
        w: u32,
        h: u32,
        relief_val: impl Fn(u32, u32) -> f32,
        albedo: f32,
    ) -> RoomFields {
        RoomFields {
            width: w,
            height: h,
            relief: Field::from_fn(w, h, relief_val),
            relief_grad: VecField::new(w, h),
            albedo_luma: Field::filled(w, h, albedo),
            clutter_keep: Field::filled(w, h, 1.0),
            ..RoomFields::default()
        }
    }

    fn blank(w: u32, h: u32) -> Rgba {
        Rgba {
            width: w,
            height: h,
            data: vec![0; w as usize * h as usize * 4],
        }
    }

    #[test]
    fn flat_or_empty_scan_has_no_depth_and_stays_black() {
        let flat = make_fields(80, 60, |_, _| 0.25, 0.5);
        let mut fx = RoomBends::new(&flat, RoomBendsConfig::default());
        assert!(!fx.has_depth());
        let mut out = blank(80, 60);
        for _ in 0..30 {
            fx.render(0.1, None, &mut out);
        }
        assert!(out.data.iter().all(|&b| b == 0));

        let empty = RoomFields::default();
        assert!(!RoomBends::new(&empty, RoomBendsConfig::default()).has_depth());
    }

    #[test]
    fn same_seed_and_time_produce_identical_frame() {
        let fields = make_fields(96, 64, |x, _| x as f32 / 95.0, 0.3);
        let cfg = RoomBendsConfig {
            seed: 77,
            ..RoomBendsConfig::default()
        };
        let mut a = RoomBends::new(&fields, cfg);
        let mut b = RoomBends::new(&fields, cfg);
        let (mut fa, mut fb) = (blank(96, 64), blank(96, 64));
        for _ in 0..40 {
            a.render(0.1, None, &mut fa);
            b.render(0.1, None, &mut fb);
        }
        assert_eq!(fa, fb);
        assert!(fa.data.iter().any(|&v| v > 0));
    }

    #[test]
    fn never_draws_on_border_clutter_or_people() {
        let mut fields = make_fields(80, 60, |x, _| x as f32 / 79.0, 0.2);
        fields.clutter_keep = Field::from_fn(80, 60, |x, y| {
            if (30..50).contains(&x) && (20..40).contains(&y) {
                0.0
            } else {
                1.0
            }
        });
        let people = Gray::from_fn(80, 60, |x, y| {
            if (55..65).contains(&x) && (25..35).contains(&y) {
                255
            } else {
                0
            }
        });
        let mut fx = RoomBends::new(&fields, RoomBendsConfig::default());
        let mut out = blank(80, 60);
        for _ in 0..30 {
            fx.render(0.1, Some(&people), &mut out);
        }
        let px = |x: usize, y: usize| {
            let i = (y * 80 + x) * 4;
            &out.data[i..i + 4]
        };
        for x in 0..80 {
            assert_eq!(px(x, 0), [0, 0, 0, 0]);
            assert_eq!(px(x, 59), [0, 0, 0, 0]);
        }
        for y in 0..60 {
            assert_eq!(px(0, y), [0, 0, 0, 0]);
            assert_eq!(px(79, y), [0, 0, 0, 0]);
        }
        assert_eq!(px(40, 30), [0, 0, 0, 0]);
        assert_eq!(px(60, 30), [0, 0, 0, 0]);
    }

    #[test]
    fn respects_dark_and_pale_wall_peak_caps() {
        let dark_fields = make_fields(80, 60, |x, _| x as f32 / 79.0, 0.0);
        let pale_fields = make_fields(80, 60, |x, _| x as f32 / 79.0, 1.0);
        let mut dark = RoomBends::new(
            &dark_fields,
            RoomBendsConfig {
                depth: 1.0,
                ..RoomBendsConfig::default()
            },
        );
        let mut pale = RoomBends::new(
            &pale_fields,
            RoomBendsConfig {
                depth: 1.0,
                ..RoomBendsConfig::default()
            },
        );
        let (mut fd, mut fp) = (blank(80, 60), blank(80, 60));
        for _ in 0..80 {
            dark.render(0.1, None, &mut fd);
            pale.render(0.1, None, &mut fp);
        }
        let max_dark = fd.data.iter().copied().max().unwrap_or(0);
        let max_pale = fp.data.iter().copied().max().unwrap_or(0);
        assert!(
            max_dark <= (DARK_CAP * 255.0).ceil() as u8,
            "dark={max_dark}"
        );
        assert!(
            max_pale <= (PALE_CAP * 255.0).ceil() as u8,
            "pale={max_pale}"
        );
    }

    #[test]
    fn period_is_slow_and_beat_and_block_rise_are_rate_limited() {
        let fields = make_fields(80, 60, |x, _| x as f32 / 79.0, 0.0);
        let mut fx = RoomBends::new(
            &fields,
            RoomBendsConfig {
                period_s: 0.2,
                depth: 1.0,
                ..RoomBendsConfig::default()
            },
        );
        assert!(fx.config().period_s >= MIN_PERIOD_S);
        let mut accepted = 0usize;
        for i in 0..20 {
            if fx.notify_beat(i as f32 * 0.05) {
                accepted += 1;
            }
        }
        assert!(accepted <= 3, "accepted {accepted} beats in 1 s");
        let mut out = blank(80, 60);
        fx.render(0.1, None, &mut out);
        assert!(fx
            .limited
            .iter()
            .all(|&v| v <= MAX_RISE_PER_SEC * 0.1 + 1e-5));
    }

    #[test]
    #[allow(
        clippy::float_cmp,
        reason = "This fixture checks exact limits or preserved values."
    )]
    fn fades_over_two_seconds_and_cut_black_clears_immediately() {
        let fields = make_fields(80, 60, |x, _| x as f32 / 79.0, 0.2);
        let mut fx = RoomBends::new(&fields, RoomBendsConfig::default());
        let mut out = blank(80, 60);
        fx.render(0.2, None, &mut out);
        assert!(fx.fade() > 0.0 && fx.fade() < 1.0);
        for _ in 0..15 {
            fx.render(0.2, None, &mut out);
        }
        assert!((fx.fade() - 1.0).abs() < 1e-5);
        fx.cut_black();
        assert_eq!(fx.fade(), 0.0);
        fx.set_active(false);
        fx.render(0.1, None, &mut out);
        assert!(out.data.iter().all(|&b| b == 0));
    }
}
