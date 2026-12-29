//! Flame organ: a row of flames along the bottom edge that plays the music, low notes on the
//! left and high notes on the right. Each flame rises from a blue root through amber to yellow
//! with a little lag and lean so it burns instead of bouncing. In silence they sink to blue
//! pilot lights, with one flame now and then licking up calmly as if bored.
//!
//! Only the tight bounding box around each flame is shaded, so a quiet shelf costs almost
//! nothing. Smoothing lives in [`OrganState`] on the source so the drawing function stays a
//! pure function of `(t, c, color, pulse, bands, dial)`.

use super::super::canvas::{smoothstep, Canvas};
use super::super::hash;
use super::super::nature::blackbody;
use crate::bands::{Bands, BANDS};
use crate::{AudioPulse, Frame};
use std::f64::consts::TAU;

/// Minimum fall duration in seconds (slower than 1/5 s so drum rolls never flash).
pub const FALL_SECONDS: f64 = 0.22;
/// Fast attack time constant in seconds so bass hits respond cleanly.
const ATTACK_TAU: f64 = 0.035;
/// Default flame count on wide or square surfaces.
const DEFAULT_FLAMES: usize = 16;
/// Default flame count on tall surfaces (`height > width`).
const TALL_FLAMES: usize = 5;
/// Peak channel ceiling so flames stay vivid yellow/blue and never blow out to full white.
const MAX_GLOW: f64 = 0.90;

/// Stateful band smoother held by `GeneratorSource` so the draw call remains pure.
#[derive(Debug, Clone)]
pub struct OrganState {
    raw_bands: Option<Bands>,
    smoothed: Bands,
    last_t: Option<f64>,
}

impl Default for OrganState {
    fn default() -> Self {
        Self {
            raw_bands: None,
            smoothed: [0.0; BANDS],
            last_t: None,
        }
    }
}

impl OrganState {
    /// Stores the latest 16-band spectrum from the mixer or `LiveEar`.
    pub fn set_bands(&mut self, bands: Option<Bands>) {
        self.raw_bands = bands;
    }

    /// Advances smoothed band heights to `t` seconds. Attack is brisk; fall is capped at
    /// [`FALL_SECONDS`] from full scale to zero so no flame drops faster than a fifth of a second.
    pub fn advance(&mut self, t: f64, pulse: AudioPulse) -> Bands {
        let dt = match self.last_t {
            Some(prev) if t > prev => (t - prev).min(1.0),
            _ => 0.0,
        };
        self.last_t = Some(t);
        let target = self.target_bands(t, pulse);
        if dt <= 0.0 {
            for (s, trg) in self.smoothed.iter_mut().zip(target) {
                if trg > *s {
                    *s = trg;
                }
            }
            return self.smoothed;
        }
        let attack = 1.0 - (-dt / ATTACK_TAU).exp();
        let max_drop = (dt / FALL_SECONDS) as f32;
        for (s, trg) in self.smoothed.iter_mut().zip(target) {
            if trg >= *s {
                *s += (trg - *s) * attack as f32;
            } else {
                *s = (*s - max_drop).max(trg).max(0.0);
            }
        }
        self.smoothed
    }

    /// True when any smoothed band currently carries audible energy.
    #[must_use]
    pub fn has_energy(&self) -> bool {
        self.smoothed.iter().any(|&v| v > 0.005)
    }

    fn target_bands(&self, t: f64, pulse: AudioPulse) -> Bands {
        if let Some(b) = self.raw_bands {
            return b.map(|v| {
                if v.is_finite() {
                    v.clamp(0.0, 1.0)
                } else {
                    0.0
                }
            });
        }
        if pulse.is_quiet() {
            return [0.0; BANDS];
        }
        level_wave_bands(t, pulse)
    }
}

/// Travelling-wave fallback when only an overall audio level is available (no 16-band spectrum).
#[must_use]
pub(super) fn level_wave_bands(t: f64, pulse: AudioPulse) -> Bands {
    let p = pulse.clamped();
    let amp = p.env.max(p.bass).clamp(0.0, 1.0);
    std::array::from_fn(|i| {
        let u = i as f64 / (BANDS - 1) as f64;
        let wave = (u * 2.8 - t * 2.4).sin().mul_add(0.32, 0.68);
        let bass_tilt = if i < 4 {
            f64::from(p.bass) * (1.0 - u * 1.4).max(0.0)
        } else {
            0.0
        };
        ((f64::from(amp) * wave) + bass_tilt * 0.45).clamp(0.0, 1.0) as f32
    })
}

/// Flame count for canvas `c` and optional dial (`5..=24`).
#[must_use]
pub(super) fn flame_count(c: &Canvas, dial: Option<f32>) -> usize {
    if let Some(d) = dial {
        return (5.0 + 19.0 * f64::from(d.clamp(0.0, 1.0))).round() as usize;
    }
    if c.h > c.w {
        TALL_FLAMES
    } else {
        DEFAULT_FLAMES
    }
}

/// Resamples 16-band loudness values across `count` flames (low on the left, high on the right).
fn sample_band(bands: &Bands, index: usize, count: usize) -> f64 {
    if count <= 1 {
        return f64::from(bands[0].clamp(0.0, 1.0));
    }
    let pos = index as f64 * (BANDS - 1) as f64 / (count - 1) as f64;
    let lo = (pos.floor() as usize).min(BANDS - 1);
    let hi = (lo + 1).min(BANDS - 1);
    let frac = pos - lo as f64;
    let a = f64::from(bands[lo].clamp(0.0, 1.0));
    let b = f64::from(bands[hi].clamp(0.0, 1.0));
    a + (b - a) * frac
}

/// Occasional calm lick when the whole organ is idling on pilot lights.
fn bored_lick(index: usize, count: usize, t: f64) -> f64 {
    let slot_s = 6.0;
    let cycle = (t / slot_s).floor() as i64;
    let phase = (t / slot_s) - (t / slot_s).floor();
    let chosen = (hash(cycle, 71, 3) * count as f64) as usize;
    if index != chosen.min(count.saturating_sub(1)) {
        return 0.0;
    }
    // Smooth bell rise and fall over the middle of the 6-second slot (zero jump at boundaries).
    let env = (phase * std::f64::consts::PI).sin().powi(2);
    0.36 * env * smoothstep(0.05, 0.25, phase) * (1.0 - smoothstep(0.75, 0.95, phase))
}

/// Renders one pure frame of the Flame organ.
pub(crate) fn draw(
    t: f64,
    c: Canvas,
    color: [f32; 4],
    pulse: AudioPulse,
    bands: Option<Bands>,
    dial: Option<f32>,
) -> Frame {
    let count = flame_count(&c, dial);
    let effective = bands.or_else(|| (!pulse.is_quiet()).then(|| level_wave_bands(t, pulse)));
    let quiet = effective.is_none_or(|b| b.iter().all(|&v| v < 0.005));
    let (w, h) = (c.w as usize, c.h as usize);
    let mut buf = vec![[0.0f64; 3]; w * h];
    let slot_w = (f64::from(c.w) * 0.88) / count as f64;
    let start_x = f64::from(c.w) * 0.06 + slot_w * 0.5;
    let base_y = f64::from((c.h.saturating_sub(3)));
    let max_h = f64::from((c.h.saturating_sub(6))) * 0.92;
    let tint = [
        f64::from(color[0].clamp(0.0, 1.0)),
        f64::from(color[1].clamp(0.0, 1.0)),
        f64::from(color[2].clamp(0.0, 1.0)),
    ];
    let alpha = (f64::from(color[3].clamp(0.0, 1.0)) * 255.0).round() as u8;

    for i in 0..count {
        let level = effective.map_or(0.0, |b| sample_band(&b, i, count));
        let pilot = 0.14 + 0.04 * hash(i as i64, 17, 5);
        let wobble = 0.025 * (t * 0.85 + hash(i as i64, 29, 7) * TAU).sin();
        let lick = if quiet { bored_lick(i, count, t) } else { 0.0 };
        let height_frac = (pilot + level * 0.82 + lick + wobble).clamp(0.08, 0.98);
        let flame_h = (max_h * height_frac).max(2.0);
        let half_w = (slot_w * 0.42 * (0.68 + 0.32 * level)).max(1.2);
        let cx = start_x + i as f64 * slot_w;
        let lean = slot_w * 0.24 * (t * 1.15 + hash(i as i64, 43, 11) * TAU).sin();
        draw_flame(
            &mut buf,
            (c.w, c.h),
            (cx, base_y),
            (half_w, flame_h),
            lean,
            level + lick * 0.8,
            t + i as f64 * 0.73,
        );
    }

    pack_frame(&buf, c.w, c.h, tint, alpha)
}

fn draw_flame(
    buf: &mut [[f64; 3]],
    (w, h): (u32, u32),
    (cx, base_y): (f64, f64),
    (half_w, flame_h): (f64, f64),
    lean: f64,
    energy: f64,
    phase: f64,
) {
    let pad = (half_w * 1.8).ceil();
    let x0 = ((cx - pad - lean.abs()).floor() as i64).clamp(1, i64::from(w) - 2) as usize;
    let x1 = ((cx + pad + lean.abs()).ceil() as i64).clamp(1, i64::from(w) - 2) as usize;
    let y0 = ((base_y - flame_h - 3.0).floor() as i64).clamp(1, i64::from(h) - 2) as usize;
    let y1 = ((base_y + 1.0).ceil() as i64).clamp(1, i64::from(h) - 2) as usize;
    let wide = w as usize;
    let hot = energy.clamp(0.0, 1.0);

    for y in y0..=y1 {
        let up = ((base_y - y as f64) / flame_h).clamp(-0.2, 1.05);
        if !(0.0..=1.0).contains(&up) {
            continue;
        }
        let sway = lean * up * up + half_w * 0.12 * up * (phase * 1.9 + up * 4.2).sin();
        let taper = (1.0 - up).powf(0.62) * (0.48 + 0.52 * (1.0 - up * 0.35));
        let local_w = (half_w * taper).max(0.55);
        for x in x0..=x1 {
            let off = ((x as f64 + 0.5) - (cx + sway)) / local_w;
            let body = (1.0 - off * off).max(0.0);
            let halo = (1.0 - (off / 1.75).powi(2)).max(0.0).powi(2) * (1.0 - up * 0.7);
            if body <= 0.0 && halo <= 0.0 {
                continue;
            }
            let blue_zone = (1.0 - smoothstep(0.08, 0.38 + 0.16 * (1.0 - hot), up))
                * body.sqrt()
                * (0.55 + 0.35 * (1.0 - up));
            let heat =
                (body.sqrt() * (1.0 - 0.72 * up.powf(1.2)) * (0.28 + 0.72 * hot)).clamp(0.0, 0.88);
            let warm_mix = smoothstep(0.14, 0.44, up) * (0.20 + 0.80 * hot);
            let warm = blackbody(heat);
            let blue = [0.16 * blue_zone, 0.48 * blue_zone, 0.92 * blue_zone];
            let halo_rgb = [
                0.08 * halo * (0.3 + 0.7 * hot),
                0.10 * halo * (0.45 + 0.55 * hot),
                0.18 * halo * (1.0 - 0.65 * hot),
            ];
            let slot = &mut buf[y * wide + x];
            for ch in 0..3 {
                let f = blue[ch] * (1.0 - warm_mix * 0.65) + warm[ch] * warm_mix + halo_rgb[ch];
                slot[ch] = slot[ch].max(f.min(MAX_GLOW));
            }
        }
    }
}

fn pack_frame(buf: &[[f64; 3]], w: u32, h: u32, tint: [f64; 3], alpha: u8) -> Frame {
    let mut rgba = vec![0u8; (w * h * 4) as usize];
    for (idx, px) in buf.iter().enumerate() {
        let base = idx * 4;
        rgba[base] = (px[0].min(MAX_GLOW) * tint[0] * 255.0).round() as u8;
        rgba[base + 1] = (px[1].min(MAX_GLOW) * tint[1] * 255.0).round() as u8;
        rgba[base + 2] = (px[2].min(MAX_GLOW) * tint[2] * 255.0).round() as u8;
        rgba[base + 3] = alpha;
    }
    Frame {
        width: w,
        height: h,
        rgba,
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
#[path = "flame_organ_tests.rs"]
mod tests;
