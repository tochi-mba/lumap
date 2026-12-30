//! **Glass Lagoon**: calm aqua water, rising glass bubbles, wet/grassy ledges, and soft drifting
//! sky ribbons built completely from scratch with zero reuse of any other room effect, look,
//! generator, texture, or bloom/afterglow helper.
//!
//! Only the shared plumbing required of every room effect is read: [`RoomFields`],
//! [`super::nature::Drive`], [`crate::image::Gray`], [`Rgba`], and `fields.reach.fade_rgba`.
//!
//! **Light and people note (D1):** the existing dark-wall camera fault that can hide people
//! from the camera still applies to the `drive.people` mask handed in here and is outside this
//! effect's scope.

mod bubbles;
mod limiter;
mod sky;
#[cfg(test)]
mod tests;
mod water;

use super::nature::Drive;
use crate::image::Rgba;
use crate::room_fields::RoomFields;
use bubbles::{BubbleField, Rng};
use limiter::BlockLimiter;

/// Duration of one calm cycle before wrapping gently without repeating identically.
const CYCLE_SECS: f32 = 300.0;
/// Seconds a big-moment ribbon swell decays back to calm.
const MOMENT_DECAY_SECS: f32 = 2.4;

/// Standalone, deterministic Glass Lagoon simulation and renderer.
#[derive(Debug, Clone)]
pub struct GlassLagoon {
    width: u32,
    height: u32,
    seed: u64,
    rng: Rng,
    time: f32,
    ribbon_boost: f32,
    last_hit: f32,
    water_y: f32,
    wall_mean_luma: f32,
    bubbles: BubbleField,
    limiter: BlockLimiter,
    linear: Vec<[f32; 3]>,
}

impl GlassLagoon {
    /// Creates a new simulation sized for `fields` with deterministic `seed`.
    #[must_use]
    pub fn new(fields: &RoomFields, seed: u64) -> Self {
        let (width, height) = (fields.width, fields.height);
        let wall_mean_luma = mean_wall_luma(fields);
        let mut rng = Rng::new(seed);
        let mut bubbles = BubbleField::new();
        if width > 0 && height > 0 {
            bubbles.seed_initial(fields, &mut rng, width as f32, height as f32);
        }
        Self {
            width,
            height,
            seed,
            rng,
            time: 0.0,
            ribbon_boost: 0.0,
            last_hit: 0.0,
            water_y: water::level_at(height as f32, 0.0),
            wall_mean_luma,
            bubbles,
            limiter: BlockLimiter::new(),
            linear: vec![[0.0; 3]; (width as usize) * (height as usize)],
        }
    }

    /// Current level water line in pixels (y down).
    #[must_use]
    pub fn water_line_y(&self) -> f32 {
        self.water_y
    }

    /// Number of active glass bubbles in the fixed-size pool.
    #[must_use]
    pub fn bubble_count(&self) -> usize {
        self.bubbles.alive_count()
    }

    /// Seed this instance was initialized with.
    #[must_use]
    pub fn seed(&self) -> u64 {
        self.seed
    }

    /// Advances the lagoon by `dt` effect seconds (`real_dt` drives the flash limiter and big
    /// moment decay) and draws straight RGBA pixels tinted by `color` into `out`.
    pub fn render(&mut self, out: &mut Rgba, color: [f32; 4], drive: &Drive<'_>, dt: f32) {
        let (w, h) = (drive.fields.width, drive.fields.height);
        if w != self.width || h != self.height {
            *self = Self::new(drive.fields, self.seed);
        }
        if w == 0 || h == 0 {
            out.width = 0;
            out.height = 0;
            out.data.clear();
            return;
        }
        let step = if dt.is_finite() {
            dt.clamp(0.0, 0.25)
        } else {
            0.0
        };
        let real_dt = drive
            .real_dt
            .filter(|v| v.is_finite())
            .map_or(step, |v| v.clamp(0.0, 0.25));

        self.time += step;
        if self.time > CYCLE_SECS * 100.0 {
            self.time %= CYCLE_SECS;
        }
        self.water_y = water::level_at(h as f32, self.time);

        let hit = drive.hit();
        if hit > 0.6 && self.last_hit <= 0.6 {
            self.bubbles
                .release_shoal(drive.fields, &mut self.rng, w as f32, h as f32);
            self.ribbon_boost = 0.28;
        }
        self.last_hit = hit;
        if self.ribbon_boost > 0.0 {
            self.ribbon_boost = (self.ribbon_boost - real_dt * (0.28 / MOMENT_DECAY_SECS)).max(0.0);
        }

        let strength = 0.35 + 0.65 * drive.strength();
        self.bubbles.step(
            drive.fields,
            &mut self.rng,
            w as f32,
            h as f32,
            self.water_y,
            self.time,
            step,
            drive.strength(),
        );

        sky::draw(
            &mut self.linear,
            w,
            h,
            self.water_y,
            self.time,
            self.ribbon_boost,
            strength,
        );
        water::draw(&mut self.linear, w, h, self.water_y, self.time, strength);
        water::draw_ledges(
            &mut self.linear,
            w,
            h,
            drive.fields,
            self.water_y,
            self.time,
            strength,
        );
        self.bubbles.draw(&mut self.linear, w, h, strength);

        apply_tint(&mut self.linear, color);
        apply_masks(&mut self.linear, w, h, drive);
        let cap = BlockLimiter::peak_cap(self.wall_mean_luma);
        self.limiter.apply(&mut self.linear, w, h, cap, real_dt);
        write_rgba(out, w, h, &self.linear, drive.fields);
    }
}

/// Applies RGBA tint in linear light before masking and limiting; exact identity at `[1.0; 4]`.
fn apply_tint(buf: &mut [[f32; 3]], color: [f32; 4]) {
    let clean = |v: f32| {
        if v.is_finite() {
            v.clamp(0.0, 1.0)
        } else {
            1.0
        }
    };
    let alpha = clean(color[3]);
    let tint = [
        clean(color[0]) * alpha,
        clean(color[1]) * alpha,
        clean(color[2]) * alpha,
    ];
    if tint.iter().all(|&c| (c - 1.0).abs() <= 1e-6) {
        return;
    }
    for rgb in buf.iter_mut() {
        rgb[0] *= tint[0];
        rgb[1] *= tint[1];
        rgb[2] *= tint[2];
    }
}

fn mean_wall_luma(fields: &RoomFields) -> f32 {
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

/// Dims light to zero inside keep-dark clutter and inside `drive.people` masks (never lights faces).
fn apply_masks(buf: &mut [[f32; 3]], w: u32, h: u32, drive: &Drive<'_>) {
    let people_ok = drive.people.width == w && drive.people.height == h;
    let clutter_ok = drive.respect_clutter
        && drive.fields.clutter_keep.width == w
        && drive.fields.clutter_keep.height == h;
    for (idx, rgb) in buf.iter_mut().enumerate() {
        let mut keep = 1.0_f32;
        if clutter_ok {
            keep *= drive.fields.clutter_keep.data[idx].clamp(0.0, 1.0);
        }
        if people_ok && drive.people.data[idx] > 0 {
            keep = 0.0;
        }
        rgb[0] *= keep;
        rgb[1] *= keep;
        rgb[2] *= keep;
    }
}

fn write_rgba(out: &mut Rgba, w: u32, h: u32, linear: &[[f32; 3]], fields: &RoomFields) {
    out.width = w;
    out.height = h;
    let len = (w as usize) * (h as usize) * 4;
    if out.data.len() != len {
        out.data.resize(len, 0);
    }
    for (i, rgb) in linear.iter().enumerate() {
        let r = (rgb[0].clamp(0.0, 1.0) * 255.0).round() as u8;
        let g = (rgb[1].clamp(0.0, 1.0) * 255.0).round() as u8;
        let b = (rgb[2].clamp(0.0, 1.0) * 255.0).round() as u8;
        let a = r.max(g).max(b);
        let off = i * 4;
        if a == 0 {
            out.data[off..off + 4].copy_from_slice(&[0, 0, 0, 0]);
        } else {
            out.data[off] = r;
            out.data[off + 1] = g;
            out.data[off + 2] = b;
            out.data[off + 3] = 255;
        }
    }
    fields.reach.fade_rgba(&mut out.data);
}
