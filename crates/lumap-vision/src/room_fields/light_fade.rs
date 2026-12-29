//! Pure-Rust reflectance-cancelling light generator for **Fade the Room**
//! (`light-fade-the-room`).
//!
//! In a dark room where the projector is the only lamp, shining the inverse of each spot's
//! linear-light reflectance drains colour out of the room (**Black and white**) and then evens
//! out brightness between pale doors and darker walls (**Blank**). While a camera watches, any
//! pixel covered by a person receives soft plain neutral light so people keep their true colour.
//!
//! The [`CorrectionMap`] is computed once per scan and setting (not per frame). Rendering a
//! live frame is one blend/clamp per pixel, capped strictly below full white (`<= 80 %`).

use super::gives_back::GivesBack;
use super::wall_return::PackedWallReturn;
use crate::image::{Gray, Rgba};
use lumap_core::borrow_colour::colour::to_linear;
use std::f64::consts::PI;

/// Minimum allowed fade duration in seconds (ensures slow, gentle transitions).
pub const MIN_FADE_SECONDS: f32 = 5.0;
/// Maximum allowed fade duration in seconds.
pub const MAX_FADE_SECONDS: f32 = 120.0;
/// Default fade duration in seconds.
pub const DEFAULT_FADE_SECONDS: f32 = 40.0;

/// Minimum allowed light level (20 %).
pub const MIN_LIGHT_LEVEL: f32 = 0.20;
/// Maximum allowed light level (80 %, never full white).
pub const MAX_LIGHT_LEVEL: f32 = 0.80;
/// Default light level (45 %).
pub const DEFAULT_LIGHT_LEVEL: f32 = 0.45;

/// Ambient black-frame mean luma (0..=255) above which the room is too bright to fade cleanly.
pub const MAX_AMBIENT_BLACK_MEAN: f32 = 20.0;

/// Plain-English warning shown when ambient room light overpowers the projector.
pub const ROOM_TOO_LIGHT_MSG: &str =
    "The room is too light for this: the projector must be the only lamp. Close the curtains and try again.";

/// Minimum linear reflectance considered measurable (avoids dividing by near-zero noise).
const MIN_REFLECTANCE: f32 = 1e-3;
/// Percentile of per-pixel minimum channel reflectance used to choose a reachable target grey.
const REACHABLE_QUANTILE: f64 = 0.25;
/// Damping factor applied per camera correction round to avoid ringing or overshoot.
const REFINE_DAMPING: f32 = 0.7;

/// Computes the mean luma (`0.0..=255.0`) of a scan's ambient black frame.
/// Returns `0.0` when the frame is empty or inconsistent.
#[must_use]
pub fn black_mean_luma(black: &Gray) -> f32 {
    if black.width == 0 || black.height == 0 || !black.is_consistent() || black.data.is_empty() {
        return 0.0;
    }
    let sum: u64 = black.data.iter().map(|&v| u64::from(v)).sum();
    (sum as f64 / black.data.len() as f64) as f32
}

/// Converts an 8-bit sRGB channel value (`0..=255`) into linear light (`0.0..=1.0`).
#[must_use]
pub fn srgb_to_linear(v: u8) -> f32 {
    to_linear(f32::from(v) / 255.0)
}

/// How far **Fade the Room** drains the room.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum FadeMode {
    /// Neutral projection leaving the room in its own colours.
    Colour,
    /// Cancels object colour while preserving relative brightness (default).
    #[default]
    BlackAndWhite,
    /// Cancels both colour and brightness variation so the room fades toward an even grey mist.
    Blank,
}

impl FadeMode {
    /// Target blend amount `0.0..=1.0` used by the slow automatic fade cycle.
    #[must_use]
    pub const fn target_amount(self) -> f32 {
        match self {
            Self::Colour => 0.0,
            Self::BlackAndWhite => 0.5,
            Self::Blank => 1.0,
        }
    }
}

/// Settings controlling **Fade the Room**.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct LightFadeSettings {
    /// Target fade stage (`Colour`, `BlackAndWhite`, or `Blank`).
    pub mode: FadeMode,
    /// Duration of one fade transition in seconds (`5.0..=120.0`).
    pub fade_seconds: f32,
    /// Peak linear projector light level (`0.20..=0.80`).
    pub light_level: f32,
    /// When `true`, pixels marked by a person mask receive plain soft white light instead.
    pub people_keep_colour: bool,
}

impl Default for LightFadeSettings {
    fn default() -> Self {
        Self {
            mode: FadeMode::default(),
            fade_seconds: DEFAULT_FADE_SECONDS,
            light_level: DEFAULT_LIGHT_LEVEL,
            people_keep_colour: true,
        }
    }
}

impl LightFadeSettings {
    /// Returns a copy with `fade_seconds` and `light_level` clamped to safe ranges.
    #[must_use]
    pub fn clamped(self) -> Self {
        let secs = if self.fade_seconds.is_finite() {
            self.fade_seconds.clamp(MIN_FADE_SECONDS, MAX_FADE_SECONDS)
        } else {
            DEFAULT_FADE_SECONDS
        };
        let level = if self.light_level.is_finite() {
            self.light_level.clamp(MIN_LIGHT_LEVEL, MAX_LIGHT_LEVEL)
        } else {
            DEFAULT_LIGHT_LEVEL
        };
        Self {
            fade_seconds: secs,
            light_level: level,
            ..self
        }
    }
}

/// Precomputed per-pixel linear RGB projector correction map (worked out once per scan).
#[derive(Debug, Clone, PartialEq)]
pub struct CorrectionMap {
    /// Width in projector pixels.
    pub width: u32,
    /// Height in projector pixels.
    pub height: u32,
    /// Linear projector RGB values in `[0.0, light_level]`, row-major.
    pub gain_rgb: Vec<[f32; 3]>,
    /// Number of measured pixels too dark or saturated to cancel without clipping.
    pub clipped_pixels: usize,
    /// Total number of valid measured pixels.
    pub total_measured: usize,
    /// Linear target grey achieved across reachable pixels in `Blank` mode.
    pub target_grey: f32,
}

impl CorrectionMap {
    /// Share of measured pixels that could not be fully cancelled without hitting the cap.
    #[must_use]
    pub fn unfixable_fraction(&self) -> f32 {
        if self.total_measured == 0 {
            0.0
        } else {
            self.clipped_pixels as f32 / self.total_measured as f32
        }
    }
}

/// Measured brightness spread and colour strength across a reflected room image.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct RoomMetrics {
    /// Coefficient of variation (`std_dev / mean`) of reflected linear luminance.
    pub luma_spread: f32,
    /// Mean saturation `(max - min) / max` of reflected linear RGB.
    pub mean_chroma: f32,
}

/// True when the scan's ambient black-frame mean brightness is too high for **Fade the Room**.
#[must_use]
pub fn room_is_too_light(black_mean_luma: f32) -> bool {
    black_mean_luma.is_finite() && black_mean_luma > MAX_AMBIENT_BLACK_MEAN
}

/// Slow smooth cosine fade amount (`0.0 -> target -> 0.0`) over `2 * fade_seconds`.
#[must_use]
pub fn fade_amount_at(elapsed_s: f64, settings: &LightFadeSettings) -> f32 {
    let s = settings.clamped();
    let target = s.mode.target_amount();
    if target <= 0.0 || !elapsed_s.is_finite() {
        return 0.0;
    }
    let half = f64::from(s.fade_seconds);
    let cycle = half * 2.0;
    let phase = elapsed_s.rem_euclid(cycle) / cycle;
    let wave = 0.5 * (1.0 - (2.0 * PI * phase).cos());
    (wave as f32) * target
}

fn luma(rgb: [f32; 3]) -> f32 {
    0.2126 * rgb[0] + 0.7152 * rgb[1] + 0.0722 * rgb[2]
}

fn valid_albedo(a: [f32; 3]) -> bool {
    a.iter().all(|c| c.is_finite() && *c >= MIN_REFLECTANCE)
}

fn quantile_f32(values: &mut [f32], q: f64) -> f32 {
    if values.is_empty() {
        return 0.0;
    }
    values.sort_by(f32::total_cmp);
    let idx = ((values.len() - 1) as f64 * q.clamp(0.0, 1.0)).round() as usize;
    values[idx.min(values.len() - 1)]
}

fn soften_map(src: &[[f32; 3]], width: u32, height: u32, radius: usize) -> Vec<[f32; 3]> {
    if radius == 0 || width == 0 || height == 0 {
        return src.to_vec();
    }
    let (w, h) = (width as usize, height as usize);
    let mut horiz = vec![[0.0_f32; 3]; w * h];
    for y in 0..h {
        for x in 0..w {
            let x0 = x.saturating_sub(radius);
            let x1 = (x + radius + 1).min(w);
            let mut sum = [0.0_f32; 3];
            for xx in x0..x1 {
                let p = src[y * w + xx];
                for c in 0..3 {
                    sum[c] += p[c];
                }
            }
            let inv = 1.0 / (x1 - x0) as f32;
            horiz[y * w + x] = [sum[0] * inv, sum[1] * inv, sum[2] * inv];
        }
    }
    let mut out = vec![[0.0_f32; 3]; w * h];
    for y in 0..h {
        let y0 = y.saturating_sub(radius);
        let y1 = (y + radius + 1).min(h);
        let inv = 1.0 / (y1 - y0) as f32;
        for x in 0..w {
            let mut sum = [0.0_f32; 3];
            for yy in y0..y1 {
                let p = horiz[yy * w + x];
                for c in 0..3 {
                    sum[c] += p[c];
                }
            }
            out[y * w + x] = [sum[0] * inv, sum[1] * inv, sum[2] * inv];
        }
    }
    out
}

/// Computes a reusable [`CorrectionMap`] from per-pixel linear RGB wall reflectance.
/// Unknown pixels (non-finite or near-zero) receive neutral `light_level` and are not guessed.
#[must_use]
pub fn build_correction_map(
    albedo_linear: &[[f32; 3]],
    width: u32,
    height: u32,
    mode: FadeMode,
    light_level: f32,
    blur_radius_px: usize,
) -> CorrectionMap {
    let level = if light_level.is_finite() {
        light_level.clamp(MIN_LIGHT_LEVEL, MAX_LIGHT_LEVEL)
    } else {
        DEFAULT_LIGHT_LEVEL
    };
    let expected = width as usize * height as usize;
    if expected == 0 || albedo_linear.len() < expected {
        return CorrectionMap {
            width,
            height,
            gain_rgb: Vec::new(),
            clipped_pixels: 0,
            total_measured: 0,
            target_grey: 0.0,
        };
    }

    let mut min_channels = Vec::with_capacity(expected);
    for &a in &albedo_linear[..expected] {
        if valid_albedo(a) {
            min_channels.push(a[0].min(a[1]).min(a[2]));
        }
    }
    let total_measured = min_channels.len();
    let target_grey = level * quantile_f32(&mut min_channels, REACHABLE_QUANTILE);

    let mut gain_rgb = vec![[level; 3]; expected];
    let mut clipped_pixels = 0usize;
    for (out, &a) in gain_rgb.iter_mut().zip(&albedo_linear[..expected]) {
        if !valid_albedo(a) {
            continue;
        }
        match mode {
            FadeMode::Colour => *out = [level, level, level],
            FadeMode::BlackAndWhite => {
                let y = luma(a);
                let raw = [y / a[0], y / a[1], y / a[2]];
                let max_c = raw[0].max(raw[1]).max(raw[2]).max(MIN_REFLECTANCE);
                let scale = level / max_c;
                *out = [
                    (raw[0] * scale).clamp(0.0, level),
                    (raw[1] * scale).clamp(0.0, level),
                    (raw[2] * scale).clamp(0.0, level),
                ];
            }
            FadeMode::Blank => {
                let raw = [target_grey / a[0], target_grey / a[1], target_grey / a[2]];
                if raw[0] > level || raw[1] > level || raw[2] > level {
                    clipped_pixels += 1;
                }
                *out = [
                    raw[0].clamp(0.0, level),
                    raw[1].clamp(0.0, level),
                    raw[2].clamp(0.0, level),
                ];
            }
        }
    }
    if blur_radius_px > 0 && mode != FadeMode::Colour {
        gain_rgb = soften_map(&gain_rgb, width, height, blur_radius_px);
        for p in &mut gain_rgb {
            for c in p {
                *c = c.clamp(0.0, level);
            }
        }
    }
    CorrectionMap {
        width,
        height,
        gain_rgb,
        clipped_pixels,
        total_measured,
        target_grey,
    }
}

/// Builds a [`CorrectionMap`] directly from a [`GivesBack`] reflectance map measured during scan.
#[must_use]
pub fn build_correction_from_gives_back(
    gives_back: &GivesBack,
    settings: &LightFadeSettings,
    blur_radius_px: usize,
) -> CorrectionMap {
    let s = settings.clamped();
    let (w, h) = (gives_back.width, gives_back.height);
    let mut albedo = Vec::with_capacity(w as usize * h as usize);
    for y in 0..h {
        for x in 0..w {
            let entry = gives_back.get(x, y).map_or([f32::NAN; 3], |mix| {
                [
                    mix[0][0] + mix[0][1] + mix[0][2],
                    mix[1][0] + mix[1][1] + mix[1][2],
                    mix[2][0] + mix[2][1] + mix[2][2],
                ]
            });
            albedo.push(entry);
        }
    }
    build_correction_map(&albedo, w, h, s.mode, s.light_level, blur_radius_px)
}

/// Resamples a [`PackedWallReturn`] onto `(width, height)` linear RGB albedo values.
/// Unknown pixels remain `[f32::NAN; 3]` so they stay neutral instead of being guessed.
#[must_use]
pub fn albedo_from_packed(wall: &PackedWallReturn, width: u32, height: u32) -> Vec<[f32; 3]> {
    if wall.width == 0 || wall.height == 0 || width == 0 || height == 0 {
        return Vec::new();
    }
    let (sw, sh) = (u64::from(wall.width), u64::from(wall.height));
    let mut out = Vec::with_capacity(width as usize * height as usize);
    for y in 0..height {
        let sy = ((u64::from(y) * sh) / u64::from(height)).min(sh - 1) as u32;
        for x in 0..width {
            let sx = ((u64::from(x) * sw) / u64::from(width)).min(sw - 1) as u32;
            let entry = wall.get(sx, sy).map_or([f32::NAN; 3], |mix| {
                [
                    mix[0][0] + mix[0][1] + mix[0][2],
                    mix[1][0] + mix[1][1] + mix[1][2],
                    mix[2][0] + mix[2][1] + mix[2][2],
                ]
            });
            out.push(entry);
        }
    }
    out
}

/// Builds a [`CorrectionMap`] from a persisted [`PackedWallReturn`] (`wall_return.bin`),
/// resampled to `(width, height)` so the render thread works at source size.
#[must_use]
pub fn build_correction_from_packed(
    wall: &PackedWallReturn,
    width: u32,
    height: u32,
    settings: &LightFadeSettings,
    blur_radius_px: usize,
) -> CorrectionMap {
    let s = settings.clamped();
    let albedo = albedo_from_packed(wall, width, height);
    build_correction_map(
        &albedo,
        width,
        height,
        s.mode,
        s.light_level,
        blur_radius_px,
    )
}

/// Resamples a scan's colour photo into linear RGB albedo values at `(width, height)`.
/// Transparent (unseen) pixels remain `[f32::NAN; 3]`. Used as a clean fallback on scans
/// captured before `wall_return.bin` existed.
#[must_use]
pub fn albedo_from_photo(photo: &Rgba, width: u32, height: u32) -> Vec<[f32; 3]> {
    if photo.width == 0 || photo.height == 0 || width == 0 || height == 0 || !photo.is_consistent()
    {
        return Vec::new();
    }
    let (pw, ph) = (u64::from(photo.width), u64::from(photo.height));
    let mut out = Vec::with_capacity(width as usize * height as usize);
    for y in 0..height {
        let y0 = (u64::from(y) * ph) / u64::from(height);
        let y1 = ((u64::from(y + 1) * ph) / u64::from(height))
            .max(y0 + 1)
            .min(ph);
        for x in 0..width {
            let x0 = (u64::from(x) * pw) / u64::from(width);
            let x1 = ((u64::from(x + 1) * pw) / u64::from(width))
                .max(x0 + 1)
                .min(pw);
            let (mut sum, mut count) = ([0.0_f64; 3], 0u32);
            for py in y0..y1 {
                for px in x0..x1 {
                    let [r, g, b, a] = photo.get(px as u32, py as u32);
                    if a > 0 {
                        sum[0] += f64::from(srgb_to_linear(r));
                        sum[1] += f64::from(srgb_to_linear(g));
                        sum[2] += f64::from(srgb_to_linear(b));
                        count += 1;
                    }
                }
            }
            if count == 0 {
                out.push([f32::NAN; 3]);
            } else {
                let inv = 1.0 / f64::from(count);
                out.push([
                    (sum[0] * inv) as f32,
                    (sum[1] * inv) as f32,
                    (sum[2] * inv) as f32,
                ]);
            }
        }
    }
    out
}

/// Builds a fallback [`CorrectionMap`] from a scan's colour `photo` when measured wall return
/// (`wall_return.bin`) is unavailable or unusable.
#[must_use]
pub fn build_correction_from_photo(
    photo: &Rgba,
    width: u32,
    height: u32,
    settings: &LightFadeSettings,
    blur_radius_px: usize,
) -> CorrectionMap {
    let s = settings.clamped();
    let albedo = albedo_from_photo(photo, width, height);
    build_correction_map(
        &albedo,
        width,
        height,
        s.mode,
        s.light_level,
        blur_radius_px,
    )
}

/// Applies one damped camera-feedback refinement round to `map`. For every pixel where
/// `observed_linear` is valid, scales the projected gain toward `target_linear`, clamps strictly
/// to `[0.0, light_level]`, updates `clipped_pixels`, and softens by `blur_radius_px`.
pub fn refine_correction_map(
    map: &mut CorrectionMap,
    observed_linear: &[[f32; 3]],
    target_linear: [f32; 3],
    light_level: f32,
    blur_radius_px: usize,
) {
    let level = if light_level.is_finite() {
        light_level.clamp(MIN_LIGHT_LEVEL, MAX_LIGHT_LEVEL)
    } else {
        DEFAULT_LIGHT_LEVEL
    };
    let n = map.gain_rgb.len().min(observed_linear.len());
    let mut clipped = 0usize;
    for (i, &obs) in observed_linear.iter().take(n).enumerate() {
        if !valid_albedo(obs) {
            continue;
        }
        let mut hit = false;
        for c in 0..3 {
            let want = target_linear[c].max(0.0);
            let ratio = (want / obs[c]).clamp(0.25, 4.0);
            let factor = 1.0 + (ratio - 1.0) * REFINE_DAMPING;
            let next = map.gain_rgb[i][c] * factor;
            if next > level {
                hit = true;
            }
            map.gain_rgb[i][c] = next.clamp(0.0, level);
        }
        if hit {
            clipped += 1;
        }
    }
    map.clipped_pixels = clipped;
    if blur_radius_px > 0 {
        map.gain_rgb = soften_map(&map.gain_rgb, map.width, map.height, blur_radius_px);
        for p in &mut map.gain_rgb {
            for c in p {
                *c = c.clamp(0.0, level);
            }
        }
    }
}

fn linear_to_srgb_u8(v: f32) -> u8 {
    let x = v.clamp(0.0, 1.0);
    let s = if x <= 0.003_130_8 {
        12.92 * x
    } else {
        1.055 * x.powf(1.0 / 2.4) - 0.055
    };
    (s.clamp(0.0, 1.0) * 255.0).round() as u8
}

/// Writes one projector frame into `out`, blending from neutral `light_level` toward
/// `correction` by `amount` (`0.0..=1.0`). Pixels marked in `people_mask` receive plain soft
/// neutral light instead so people keep their natural colour. Reuses `out`'s buffer.
pub fn render_fade_frame_into(
    out: &mut Rgba,
    correction: &CorrectionMap,
    amount: f32,
    people_mask: Option<&[u8]>,
    settings: &LightFadeSettings,
) {
    let s = settings.clamped();
    let level = s.light_level;
    let t = if amount.is_finite() {
        amount.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let total = correction.width as usize * correction.height as usize;
    let bytes = total * 4;
    if out.width != correction.width || out.height != correction.height || out.data.len() != bytes {
        out.width = correction.width;
        out.height = correction.height;
        out.data.resize(bytes, 0);
    }
    let neutral = linear_to_srgb_u8(level);
    for i in 0..total.min(correction.gain_rgb.len()) {
        let on_person =
            s.people_keep_colour && people_mask.and_then(|m| m.get(i)).is_some_and(|&v| v > 0);
        let off = i * 4;
        if on_person {
            out.data[off] = neutral;
            out.data[off + 1] = neutral;
            out.data[off + 2] = neutral;
            out.data[off + 3] = 255;
            continue;
        }
        let corr = correction.gain_rgb[i];
        for (c, &gain) in corr.iter().enumerate() {
            let lin = (level + (gain - level) * t).clamp(0.0, level);
            out.data[off + c] = linear_to_srgb_u8(lin);
        }
        out.data[off + 3] = 255;
    }
}

/// Renders one projector frame blending from neutral `light_level` toward `correction` by
/// `amount` (`0.0..=1.0`). Pixels marked in `people_mask` receive plain soft light instead so
/// people keep their natural colour.
#[must_use]
pub fn render_fade_frame(
    correction: &CorrectionMap,
    amount: f32,
    people_mask: Option<&[u8]>,
    settings: &LightFadeSettings,
) -> Rgba {
    let mut out = Rgba::new(correction.width, correction.height);
    render_fade_frame_into(&mut out, correction, amount, people_mask, settings);
    out
}

/// Measures reflected luminance spread and average colour strength when `proj_linear` shines on
/// `albedo_linear`.
#[must_use]
pub fn measure_reflection(albedo_linear: &[[f32; 3]], proj_linear: &[[f32; 3]]) -> RoomMetrics {
    let mut lumas = Vec::new();
    let mut chroma_sum = 0.0_f64;
    for (&a, &p) in albedo_linear.iter().zip(proj_linear.iter()) {
        if !valid_albedo(a) {
            continue;
        }
        let r = [a[0] * p[0], a[1] * p[1], a[2] * p[2]];
        lumas.push(luma(r));
        let hi = r[0].max(r[1]).max(r[2]);
        let lo = r[0].min(r[1]).min(r[2]);
        if hi > MIN_REFLECTANCE {
            chroma_sum += f64::from((hi - lo) / hi);
        }
    }
    if lumas.is_empty() {
        return RoomMetrics {
            luma_spread: 0.0,
            mean_chroma: 0.0,
        };
    }
    let n = lumas.len() as f64;
    let mean = lumas.iter().map(|&v| f64::from(v)).sum::<f64>() / n;
    let var = lumas
        .iter()
        .map(|&v| {
            let d = f64::from(v) - mean;
            d * d
        })
        .sum::<f64>()
        / n;
    let spread = if mean > f64::from(MIN_REFLECTANCE) {
        (var.sqrt() / mean) as f32
    } else {
        0.0
    };
    RoomMetrics {
        luma_spread: spread,
        mean_chroma: (chroma_sum / n) as f32,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn synthetic_coloured_room() -> (Vec<[f32; 3]>, u32, u32) {
        let (w, h) = (20u32, 10u32);
        let mut albedo = Vec::with_capacity((w * h) as usize);
        for y in 0..h {
            for x in 0..w {
                let colour = if x < 4 {
                    [0.80, 0.25, 0.25] // red cushion
                } else if x < 8 {
                    [0.25, 0.72, 0.28] // green plant
                } else if x < 12 {
                    [0.25, 0.30, 0.78] // blue book
                } else if y < 5 {
                    [0.85, 0.85, 0.82] // pale door
                } else {
                    [0.35, 0.35, 0.35] // darker wall
                };
                albedo.push(colour);
            }
        }
        (albedo, w, h)
    }

    #[test]
    fn black_and_white_and_blank_meet_spread_and_chroma_reduction_bars() {
        let (albedo, w, h) = synthetic_coloured_room();
        let white = vec![[DEFAULT_LIGHT_LEVEL; 3]; albedo.len()];
        let baseline = measure_reflection(&albedo, &white);
        assert!(baseline.luma_spread > 0.2 && baseline.mean_chroma > 0.25);

        let bw = build_correction_map(
            &albedo,
            w,
            h,
            FadeMode::BlackAndWhite,
            DEFAULT_LIGHT_LEVEL,
            0,
        );
        let bw_metrics = measure_reflection(&albedo, &bw.gain_rgb);
        assert!(
            bw_metrics.mean_chroma < baseline.mean_chroma * 0.2,
            "bw chroma {bw_metrics:?} vs baseline {baseline:?}"
        );

        let blank = build_correction_map(&albedo, w, h, FadeMode::Blank, DEFAULT_LIGHT_LEVEL, 0);
        let blank_metrics = measure_reflection(&albedo, &blank.gain_rgb);
        assert!(
            blank_metrics.luma_spread < baseline.luma_spread * 0.25,
            "blank spread {blank_metrics:?} vs baseline {baseline:?}"
        );
        assert!(
            blank_metrics.mean_chroma < baseline.mean_chroma * 0.2,
            "blank chroma {blank_metrics:?} vs baseline {baseline:?}"
        );
    }

    #[test]
    fn settings_clamp_safety_bounds_and_never_hit_full_white() {
        let wild = LightFadeSettings {
            mode: FadeMode::Blank,
            fade_seconds: 0.1,
            light_level: 1.5,
            people_keep_colour: true,
        }
        .clamped();
        assert!((wild.fade_seconds - MIN_FADE_SECONDS).abs() < 1e-6);
        assert!((wild.light_level - MAX_LIGHT_LEVEL).abs() < 1e-6);

        let (albedo, w, h) = synthetic_coloured_room();
        let map = build_correction_map(&albedo, w, h, FadeMode::Blank, 1.5, 1);
        for px in &map.gain_rgb {
            assert!(px
                .iter()
                .all(|&c| (0.0..=MAX_LIGHT_LEVEL + 1e-6).contains(&c)));
        }
        let frame = render_fade_frame(&map, 1.0, None, &wild);
        let cap_u8 = linear_to_srgb_u8(MAX_LIGHT_LEVEL);
        for ch in frame.data.chunks_exact(4) {
            assert!(ch[0] <= cap_u8 && ch[1] <= cap_u8 && ch[2] <= cap_u8);
            assert_eq!(ch[3], 255);
        }
    }

    #[test]
    fn people_mask_restores_plain_white_light_for_true_colour() {
        let albedo = vec![[0.80, 0.25, 0.25]; 4];
        let settings = LightFadeSettings {
            mode: FadeMode::BlackAndWhite,
            people_keep_colour: true,
            ..LightFadeSettings::default()
        };
        let map = build_correction_map(&albedo, 2, 2, settings.mode, settings.light_level, 0);
        let mask = [255u8, 0, 0, 0];
        let frame = render_fade_frame(&map, 1.0, Some(&mask), &settings);
        let neutral = linear_to_srgb_u8(settings.light_level);
        assert_eq!(&frame.data[0..3], &[neutral, neutral, neutral]);
        assert!(frame.data[4] < frame.data[5], "off-person spot cancels red");
    }

    #[test]
    fn fade_curve_is_smooth_slow_and_ambient_light_check_works() {
        let settings = LightFadeSettings {
            mode: FadeMode::Blank,
            fade_seconds: 40.0,
            ..LightFadeSettings::default()
        };
        assert!((fade_amount_at(0.0, &settings) - 0.0).abs() < 1e-5);
        assert!((fade_amount_at(40.0, &settings) - 1.0).abs() < 1e-5);
        assert!((fade_amount_at(80.0, &settings) - 0.0).abs() < 1e-5);
        assert!(room_is_too_light(25.0));
        assert!(!room_is_too_light(12.0));
    }

    #[test]
    fn studio_coloured_faces_meet_spread_and_chroma_targets_with_refinement() {
        let (pw, ph, cw, ch) = (40u32, 24u32, 40u32, 24u32);
        let room = crate::studio::Room::box_on_wall(pw, ph, cw, ch);
        let cam = crate::studio::CameraModel {
            width: cw,
            height: ch,
            blur: 0.0,
            noise: 0.0,
            ambient: 0.0,
            vignette: 0.0,
            gain: 1.0,
            gamma: 1.0,
            seed: 1,
        };
        let face_colours: [[f32; 3]; 4] = [
            [0.35, 0.35, 0.35], // wall
            [0.80, 0.25, 0.25], // red cushion
            [0.25, 0.72, 0.28], // green plant
            [0.85, 0.85, 0.80], // pale door
        ];
        let mut albedo = vec![[f32::NAN; 3]; (pw * ph) as usize];
        for cy in 0..ch {
            for cx in 0..cw {
                if let Some(p) = crate::studio::truth(&room, &cam, cx, cy) {
                    let px = (p.x.floor() as i64).clamp(0, i64::from(pw - 1)) as u32;
                    let py = (p.y.floor() as i64).clamp(0, i64::from(ph - 1)) as u32;
                    let face_idx = (px / 10).min(3) as usize;
                    albedo[(py * pw + px) as usize] = face_colours[face_idx];
                }
            }
        }
        let neutral = vec![[DEFAULT_LIGHT_LEVEL; 3]; albedo.len()];
        let baseline = measure_reflection(&albedo, &neutral);
        let mut blank =
            build_correction_map(&albedo, pw, ph, FadeMode::Blank, DEFAULT_LIGHT_LEVEL, 0);
        // Simulate two damped camera-feedback rounds.
        let target = [blank.target_grey; 3];
        for _ in 0..2 {
            let observed: Vec<[f32; 3]> = albedo
                .iter()
                .zip(&blank.gain_rgb)
                .map(|(&a, &g)| {
                    if valid_albedo(a) {
                        [a[0] * g[0], a[1] * g[1], a[2] * g[2]]
                    } else {
                        [f32::NAN; 3]
                    }
                })
                .collect();
            refine_correction_map(&mut blank, &observed, target, DEFAULT_LIGHT_LEVEL, 0);
        }
        let after = measure_reflection(&albedo, &blank.gain_rgb);
        assert!(
            after.luma_spread < baseline.luma_spread * 0.25,
            "spread {after:?} vs {baseline:?}"
        );
        assert!(
            after.mean_chroma < baseline.mean_chroma * 0.20,
            "chroma {after:?} vs {baseline:?}"
        );
    }

    #[test]
    fn packed_wall_return_and_photo_fallback_both_work_and_respect_unknowns() {
        let mut cam = vec![[f32::NAN; 2]; 4];
        cam[0] = [0.5, 0.5];
        cam[1] = [1.5, 0.5];
        let map = crate::correspondence::ProjectorMap {
            proj_w: 2,
            proj_h: 2,
            cam,
            filled: Vec::new(),
            guessed: Vec::new(),
        };
        let photos = [
            Rgba {
                width: 2,
                height: 2,
                data: [200, 10, 10, 255].repeat(4),
            },
            Rgba {
                width: 2,
                height: 2,
                data: [10, 180, 10, 255].repeat(4),
            },
            Rgba {
                width: 2,
                height: 2,
                data: [10, 10, 170, 255].repeat(4),
            },
            Rgba {
                width: 2,
                height: 2,
                data: [210, 190, 180, 255].repeat(4),
            },
            Rgba {
                width: 2,
                height: 2,
                data: [145, 130, 125, 255].repeat(4),
            },
            Rgba {
                width: 2,
                height: 2,
                data: [8, 8, 8, 255].repeat(4),
            },
        ];
        let cp = super::super::gives_back::ColourPhotos {
            red: &photos[0],
            green: &photos[1],
            blue: &photos[2],
            white: &photos[3],
            grey: &photos[4],
            black: &photos[5],
        };
        let gb = GivesBack::measure(&cp, None, &map).unwrap();
        let packed = PackedWallReturn::pack(&gb);
        let settings = LightFadeSettings::default();
        let corr = build_correction_from_packed(&packed, 4, 4, &settings, 0);
        assert!(corr.total_measured > 0);
        // Bottom half maps to unmeasured rows in `packed`, so stays neutral.
        assert!((corr.gain_rgb[12][0] - settings.light_level).abs() < 1e-6);

        let fallback_photo = Rgba {
            width: 4,
            height: 2,
            data: vec![
                220, 70, 70, 255, 220, 70, 70, 255, 70, 200, 70, 255, 0, 0, 0, 0, 220, 70, 70, 255,
                220, 70, 70, 255, 70, 200, 70, 255, 0, 0, 0, 0,
            ],
        };
        let fb = build_correction_from_photo(&fallback_photo, 4, 2, &settings, 0);
        assert_eq!(fb.total_measured, 6, "transparent pixels stay unmeasured");
        assert!(
            fb.gain_rgb[0][0] < fb.gain_rgb[0][1],
            "red spot cancels red"
        );
        assert!((fb.gain_rgb[3][0] - settings.light_level).abs() < 1e-6);
    }

    #[test]
    fn black_mean_luma_and_in_place_render_work() {
        let dark = Gray::from_fn(4, 2, |_, _| 8);
        let bright = Gray::from_fn(4, 2, |_, _| 35);
        assert!(!room_is_too_light(black_mean_luma(&dark)));
        assert!(room_is_too_light(black_mean_luma(&bright)));
        assert!((black_mean_luma(&Gray::new(0, 0))).abs() < 1e-6);

        let albedo = vec![[0.80, 0.25, 0.25]; 4];
        let settings = LightFadeSettings {
            mode: FadeMode::BlackAndWhite,
            people_keep_colour: false,
            ..LightFadeSettings::default()
        };
        let map = build_correction_map(&albedo, 2, 2, settings.mode, settings.light_level, 0);
        let mask = [255u8, 0, 0, 0];
        let expected = render_fade_frame(&map, 1.0, Some(&mask), &settings);
        let mut reused = Rgba::new(1, 1);
        render_fade_frame_into(&mut reused, &map, 1.0, Some(&mask), &settings);
        assert_eq!(reused, expected);
        // With people_keep_colour off, pixel 0 still gets the colour correction.
        assert!(reused.data[0] < reused.data[1]);
    }
}
