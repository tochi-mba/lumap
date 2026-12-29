//! Calm bedroom-safe visual hour moments for every clock face.
//!
//! Reuses [`lumap_core::clock_hour_moment`] for scheduling, legacy `Digits` -> `Pulse`
//! resolution, and brightness bounds. Only already-lit clock pixels are touched, so transparent
//! wall space never lights up, the fitted clock shape is preserved on tall and wide surfaces,
//! and the resting frame returns byte-exact once the moment finishes.

use crate::Frame;
use lumap_core::clock_hour_moment::{
    HourMomentFrame, HourMomentStyle, MomentKind, MAX_MOMENT_BRIGHTNESS_BOOST,
};
use std::f32::consts::{PI, TAU};

/// Sub-second cache resolution (steps per second) while an hour moment animates.
pub const MOMENT_KEY_HZ: f64 = 10.0;

/// Maximum per-channel RGB value reached by the warm hour-moment tint (strictly below 255).
const WARM_CAP: [f32; 3] = [238.0, 226.0, 208.0];

/// Builds a cache key for a frame rendered during an active hour moment.
#[must_use]
pub fn moment_cache_key(base_key: u64, progress: f64) -> u64 {
    let clamped = if progress.is_finite() {
        progress.clamp(0.0, 1.0)
    } else {
        0.0
    };
    let steps = (lumap_core::clock_hour_moment::MAX_HOUR_MOMENT_SECS * MOMENT_KEY_HZ).round();
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    let step = (clamped * steps).round() as u64;
    base_key.wrapping_mul(128).wrapping_add(step + 1)
}

/// Applies the calm face-specific hour moment overlay directly onto a copied resting frame.
///
/// Returns immediately without modifying any byte when `!moment.active` or
/// `moment.brightness_boost <= 0.0`.
pub fn apply_hour_moment(
    frame: &mut Frame,
    moment: HourMomentFrame,
    style: HourMomentStyle,
    color: [f32; 4],
) {
    if !moment.active || !moment.brightness_boost.is_finite() || moment.brightness_boost <= 0.0 {
        return;
    }
    let w = frame.width;
    let h = frame.height;
    if w == 0 || h == 0 {
        return;
    }
    let norm_boost = (moment.brightness_boost / MAX_MOMENT_BRIGHTNESS_BOOST).clamp(0.0, 1.0);
    #[allow(clippy::cast_possible_truncation)]
    let max_boost = (MAX_MOMENT_BRIGHTNESS_BOOST * norm_boost) as f32;
    #[allow(clippy::cast_possible_truncation)]
    let p = moment.progress.clamp(0.0, 1.0) as f32;
    let kind = moment.kind;
    let tint = [clamp01(color[0]), clamp01(color[1]), clamp01(color[2])];
    let geom = MomentGeom::new(w, h, p, style);
    let row_stride = w as usize * 4;
    for y in 0..h {
        #[allow(clippy::cast_precision_loss)]
        let ny = (y as f32 + 0.5) / h as f32;
        let row_start = y as usize * row_stride;
        for x in 0..w {
            let idx = row_start + x as usize * 4;
            let a = frame.rgba[idx + 3];
            if a == 0 {
                continue;
            }
            #[allow(clippy::cast_precision_loss)]
            let nx = (x as f32 + 0.5) / w as f32;
            let spatial = spatial_weight(kind, geom, nx, ny);
            let boost = (max_boost * spatial).clamp(0.0, max_boost);
            if boost <= 0.0005 {
                continue;
            }
            modulate_pixel(&mut frame.rgba[idx..idx + 4], boost, tint);
        }
    }
}

/// Precomputed per-frame geometry for fast pixel weighting without redundant trig calls.
#[derive(Debug, Clone, Copy)]
struct MomentGeom {
    aspect: f32,
    progress: f32,
    sweep_cos: f32,
    sweep_sin: f32,
    style: HourMomentStyle,
}

impl MomentGeom {
    #[allow(clippy::cast_precision_loss)]
    fn new(w: u32, h: u32, progress: f32, style: HourMomentStyle) -> Self {
        let aspect = w as f32 / h.max(1) as f32;
        let angle = progress * TAU - PI * 0.5;
        Self {
            aspect,
            progress,
            sweep_cos: angle.cos(),
            sweep_sin: angle.sin(),
            style,
        }
    }
}

/// Returns the spatial wave weight in `[0.0, 1.0]` for one pixel in normalised `(nx, ny)` space.
fn spatial_weight(kind: MomentKind, g: MomentGeom, nx: f32, ny: f32) -> f32 {
    let base = match g.style {
        HourMomentStyle::Sweep => 0.25,
        HourMomentStyle::LightChime => 0.40,
    };
    let wave = match kind {
        MomentKind::HandSweep => hand_sweep_wave(g, nx, ny),
        MomentKind::RimWave => rim_wave(g, nx, ny),
        MomentKind::PulseRing => pulse_wave(g, nx, ny),
        MomentKind::WordGlow => word_glow_wave(g, nx, ny),
        MomentKind::FlapCascade => flap_cascade_wave(g, nx),
        MomentKind::HorizonArc => horizon_arc_wave(g, nx, ny),
        MomentKind::WedgeTurn => wedge_turn_wave(g, nx, ny),
    };
    (base + (1.0 - base) * wave.clamp(0.0, 1.0)).clamp(0.0, 1.0)
}

fn hand_sweep_wave(g: MomentGeom, nx: f32, ny: f32) -> f32 {
    let (dx, dy) = centred_square(g.aspect, nx, ny);
    let len = dx.hypot(dy);
    if len <= 1e-4 {
        return 1.0;
    }
    let dot = (dx * g.sweep_cos + dy * g.sweep_sin) / len;
    ((dot + 1.0) * 0.5).powi(3)
}

fn rim_wave(g: MomentGeom, nx: f32, ny: f32) -> f32 {
    let (dx, dy) = centred_square(g.aspect, nx, ny);
    let r = dx.hypot(dy);
    let ring = (1.0 - ((r - 0.42).abs() / 0.14)).clamp(0.0, 1.0);
    let hand = hand_sweep_wave(g, nx, ny);
    (0.45 * ring + 0.55 * hand * ring.max(0.25)).clamp(0.0, 1.0)
}

fn pulse_wave(g: MomentGeom, nx: f32, ny: f32) -> f32 {
    let centre_x = g.progress;
    let dx = (nx - centre_x).abs();
    let band = (1.0 - dx / 0.28).clamp(0.0, 1.0);
    let lower_bias = if ny > 0.58 { 1.0 } else { 0.65 };
    band * lower_bias
}

fn word_glow_wave(g: MomentGeom, nx: f32, ny: f32) -> f32 {
    let diag = 0.5 * (nx + ny);
    (1.0 - (diag - g.progress).abs() / 0.35).clamp(0.0, 1.0)
}

fn flap_cascade_wave(g: MomentGeom, nx: f32) -> f32 {
    (1.0 - (nx - g.progress).abs() / 0.25).clamp(0.0, 1.0)
}

fn horizon_arc_wave(g: MomentGeom, nx: f32, ny: f32) -> f32 {
    let across = (1.0 - (nx - g.progress).abs() / 0.30).clamp(0.0, 1.0);
    let band = (1.0 - (ny - 0.50).abs() / 0.36).clamp(0.0, 1.0);
    across * (0.4 + 0.6 * band)
}

fn wedge_turn_wave(g: MomentGeom, nx: f32, ny: f32) -> f32 {
    let (dx, dy) = centred_square(g.aspect, nx, ny);
    let len = dx.hypot(dy);
    if len <= 1e-4 {
        return 1.0;
    }
    let dot = (dx * g.sweep_cos + dy * g.sweep_sin) / len;
    let lobe = ((dot + 0.35) / 1.35).clamp(0.0, 1.0);
    let radius = (1.0 - (len - 0.32).abs() / 0.35).clamp(0.0, 1.0);
    lobe * (0.45 + 0.55 * radius)
}

/// Maps normalised `(nx, ny)` to coordinates scaled by the shorter side around the centre.
fn centred_square(aspect: f32, nx: f32, ny: f32) -> (f32, f32) {
    let dx = nx - 0.5;
    let dy = ny - 0.5;
    if aspect >= 1.0 {
        (dx * aspect, dy)
    } else {
        (dx, dy / aspect.max(1e-4))
    }
}

/// Gently warms and modulates one lit pixel without ever spiking to harsh full white.
fn modulate_pixel(px: &mut [u8], boost: f32, tint: [f32; 3]) {
    let mix = (boost * 2.6).clamp(0.0, 0.72);
    for c in 0..3 {
        let orig = f32::from(px[c]);
        let lifted = orig + (255.0 - orig) * 0.35 * tint[c];
        let target = lifted.min(WARM_CAP[c]);
        let out = orig + (target - orig) * mix;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        {
            px[c] = out.round().clamp(0.0, 255.0) as u8;
        }
    }
    let alpha = f32::from(px[3]);
    if alpha < 235.0 {
        let next_a = alpha + (235.0 - alpha) * boost * 1.4;
        #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
        {
            px[3] = next_a.round().clamp(0.0, 255.0) as u8;
        }
    }
}

fn clamp01(v: f32) -> f32 {
    if v.is_finite() {
        v.clamp(0.0, 1.0)
    } else {
        0.0
    }
}
