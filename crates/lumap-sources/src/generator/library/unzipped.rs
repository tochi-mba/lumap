//! *Unzipped*: a zip runs down the middle of plain cloth (sideways on a wide shape), gets
//! stuck halfway with a small jiggle, backs up slightly, tries again, and peels the cloth open
//! in a smooth V with a shaded rolled edge onto flat sky, gold, or clear underneath.
//!
//! Designed for every seat in the room: the opening is one flat bright field kept well below
//! full white so it never turns into a perspective trick or triggers glare. Teeth are sized
//! above 4 % of the short side so they stay crisp from 3 m away.

use super::super::canvas::{cover, smoothstep, Canvas};
use crate::{AudioPulse, Frame};
use lumap_core::project::GeneratorKind;
use std::f64::consts::TAU;

/// Full closed -> open -> closed loop duration (seconds at speed 1).
pub(super) const LOOP_SECS: f64 = 20.0;
/// Tooth spacing along the seam (share of short side; >= 4 % so teeth stay distinct).
const TOOTH_PITCH: f64 = 0.056;
/// Tooth width across the seam (share of short side).
const TOOTH_HALF_W: f64 = 0.022;
/// Tooth height along the seam (share of short side).
const TOOTH_HALF_H: f64 = 0.017;
/// Maximum half-opening width at the far end of the V (share of short side).
const MAX_HALF_GAP: f64 = 0.34;
/// Width of the shaded rolled cloth edge bordering the opening.
const ROLL_W: f64 = 0.052;
/// Flat sky blue inside the opening (well under full white).
const SKY_RGB: [f64; 3] = [0.46, 0.70, 0.88];
/// Flat warm gold inside the opening (well under full white).
const GOLD_RGB: [f64; 3] = [0.80, 0.64, 0.28];
/// Brass tooth base colour.
const BRASS_RGB: [f64; 3] = [0.76, 0.60, 0.28];

/// Inside material chosen by the look's dial (`0` sky, `1` gold, `2` clear).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum InsideKind {
    /// Flat calm sky blue.
    Sky,
    /// Flat warm gold.
    Gold,
    /// Transparent cutout (`alpha = 0`) revealing the surface beneath.
    Clear,
}

impl InsideKind {
    fn from_dial(dial: Option<f32>) -> Self {
        let v = GeneratorKind::Unzipped
            .dial()
            .map_or(0.0, |d| d.value(dial));
        if v >= 1.5 {
            Self::Clear
        } else if v >= 0.5 {
            Self::Gold
        } else {
            Self::Sky
        }
    }
}

/// Pull position (`0.0` closed at start edge, `1.0` open at end edge) at loop time `t`.
///
/// Includes the stuck-halfway jiggle (around `t = 3.2..5.0` s), holds open, then zips smoothly
/// shut back to `0.0` so the 20-second loop has zero seam jump.
#[must_use]
pub(super) fn pull_position(t: f64, pulse: AudioPulse) -> f64 {
    let phase = t.rem_euclid(LOOP_SECS);
    let base = if phase < 3.2 {
        0.48 * smoothstep(0.0, 3.2, phase)
    } else if phase < 5.0 {
        // Stuck halfway: slight jiggle back and forth before freeing.
        let u = (phase - 3.2) / 1.8;
        let back = -0.045 * (u * std::f64::consts::PI).sin();
        let jiggle = 0.014 * (u * 3.0 * TAU).sin() * (1.0 - (u - 0.5).abs() * 2.0).max(0.0);
        0.48 + back + jiggle
    } else if phase < 8.0 {
        0.48 + 0.52 * smoothstep(5.0, 8.0, phase)
    } else if phase < 10.5 {
        1.0
    } else if phase < 18.5 {
        1.0 - smoothstep(10.5, 18.5, phase)
    } else {
        0.0
    };
    let beat = if pulse.beat_hit.is_finite() {
        f64::from(pulse.beat_hit.clamp(0.0, 1.0)) * 0.025
    } else {
        0.0
    };
    (base + beat).clamp(0.0, 1.0)
}

/// Smooth V half-opening width at normalized seam position `along` (`0..=1`) given `pull`.
#[inline]
pub(super) fn opening_half_gap(along: f64, pull: f64) -> f64 {
    if along >= pull || pull <= 1e-4 {
        return 0.0;
    }
    let behind = (pull - along).clamp(0.0, 1.0);
    let curve = smoothstep(0.0, 0.55, behind).powf(0.85);
    MAX_HALF_GAP * curve
}

/// Subtle diagonal denim twill texture multiplier in `0.78..=1.0`.
#[inline]
fn cloth_weave(x: u32, y: u32) -> f64 {
    let diag = f64::from((x + y) & 3);
    let fine = f64::from((x ^ (y * 3)) & 1);
    0.84 + 0.05 * (diag * std::f64::consts::FRAC_PI_2).sin() + 0.03 * fine
}

/// Pre-tinted colours for one frame of *Unzipped* so zeroed tint channels stay strictly zero.
#[derive(Clone, Copy)]
struct Palette {
    cloth: [f64; 3],
    bg: [f64; 3],
    brass: [f64; 3],
}

impl Palette {
    fn of(color: [f32; 4], inside: InsideKind) -> Self {
        let cloth = [
            f64::from(color[0].clamp(0.0, 1.0)),
            f64::from(color[1].clamp(0.0, 1.0)),
            f64::from(color[2].clamp(0.0, 1.0)),
        ];
        let gate = cloth.map(|ch| smoothstep(0.0, 0.05, ch));
        let scale = |rgb: [f64; 3]| [rgb[0] * gate[0], rgb[1] * gate[1], rgb[2] * gate[2]];
        let bg = match inside {
            InsideKind::Sky => scale(SKY_RGB),
            InsideKind::Gold => scale(GOLD_RGB),
            InsideKind::Clear => [0.0, 0.0, 0.0],
        };
        Self {
            cloth,
            bg,
            brass: scale(BRASS_RGB),
        }
    }
}

/// Evaluates one pixel of the zipper frame, returning `([r, g, b], is_inside)`.
fn shade_pixel(
    along: f64,
    across: f64,
    pull: f64,
    px: f64,
    weave: f64,
    palette: Palette,
) -> ([f64; 3], f64) {
    let gap = opening_half_gap(along, pull);
    let abs_a = across.abs();
    let in_open = cover(gap - abs_a, px);

    let bg = palette.bg;
    let brass = palette.brass;
    let cloth = palette.cloth;
    if in_open >= 0.999 {
        return (bg, 1.0);
    }

    // Denim cloth with subtle vertical/horizontal seam darkening and rolled flap shading.
    let mut rgb = [cloth[0] * weave, cloth[1] * weave, cloth[2] * weave];
    let dist_from_edge = (abs_a - gap).max(0.0);
    if gap > 0.002 && dist_from_edge < ROLL_W {
        let r_t = dist_from_edge / ROLL_W;
        // Raised specular roll rim dropping into a soft crease behind the curled flap.
        let shade = 0.72 + 0.42 * (r_t * std::f64::consts::PI).sin() - 0.14 * (1.0 - r_t);
        rgb = [
            (rgb[0] * shade).clamp(0.0, 0.92),
            (rgb[1] * shade).clamp(0.0, 0.92),
            (rgb[2] * shade).clamp(0.0, 0.92),
        ];
    } else if along >= pull && abs_a < 0.048 {
        // Dark centre groove under joined teeth.
        let groove = smoothstep(0.0, 0.048, abs_a);
        let mul = 0.35 + 0.65 * groove;
        rgb = [rgb[0] * mul, rgb[1] * mul, rgb[2] * mul];
    }

    // Interlocking teeth: joined along the seam below the pull, parted onto each flap above it.
    let row = (along / TOOTH_PITCH).floor();
    let phase_a = (along - (row + 0.5) * TOOTH_PITCH).abs();
    let tooth_side = if (row as i64).rem_euclid(2) == 0 {
        -1.0
    } else {
        1.0
    };
    let tooth_center = if along < pull {
        tooth_side * (gap + TOOTH_HALF_W * 0.85)
    } else {
        tooth_side * (TOOTH_HALF_W * 0.38)
    };
    let in_tooth =
        cover(TOOTH_HALF_W - (across - tooth_center).abs(), px) * cover(TOOTH_HALF_H - phase_a, px);
    if in_tooth > 0.01 {
        let glint = 0.78 + 0.22 * (1.0 - phase_a / TOOTH_HALF_H).max(0.0);
        for (c, &b) in rgb.iter_mut().zip(&brass) {
            *c = *c * (1.0 - in_tooth) + (b * glint) * in_tooth;
        }
    }

    // Metallic slider body and hanging pull tab riding at `along = pull`.
    let slider_dx = abs_a;
    let slider_dy = (along - pull).abs();
    let in_slider = cover(0.040 - slider_dx, px) * cover(0.046 - slider_dy, px);
    let tab_dy = (along - (pull - 0.055)).abs();
    let in_tab = cover(0.022 - slider_dx, px) * cover(0.042 - tab_dy, px);
    let metal = in_slider.max(in_tab);
    if metal > 0.01 {
        let bevel = 0.65 + 0.30 * (1.0 - (slider_dx / 0.040).clamp(0.0, 1.0));
        for (c, &b) in rgb.iter_mut().zip(&brass) {
            *c = *c * (1.0 - metal) + (b * bevel).clamp(0.0, 0.90) * metal;
        }
    }

    let mixed = [
        rgb[0] * (1.0 - in_open) + bg[0] * in_open,
        rgb[1] * (1.0 - in_open) + bg[1] * in_open,
        rgb[2] * (1.0 - in_open) + bg[2] * in_open,
    ];
    (mixed, in_open)
}

/// Draws the *Unzipped* look at time `t` (seconds) with optional `dial` (`0` sky, `1` gold,
/// `2` clear).
pub(super) fn draw(
    t: f64,
    c: Canvas,
    color: [f32; 4],
    pulse: AudioPulse,
    dial: Option<f32>,
) -> Frame {
    let inside = InsideKind::from_dial(dial);
    let pull = pull_position(t, pulse);
    let sideways = c.ax > c.ay;
    let palette = Palette::of(color, inside);
    let base_alpha = (f64::from(color[3].clamp(0.0, 1.0)) * 255.0).round() as u8;
    let px = c.px;
    let mut rgba = vec![0u8; c.w as usize * c.h as usize * 4];
    for y in 0..c.h {
        let v = (f64::from(y) + 0.5) / f64::from(c.h);
        for x in 0..c.w {
            let u = (f64::from(x) + 0.5) / f64::from(c.w);
            let (sx, sy) = c.sq(u, v);
            let (along, across) = if sideways { (u, sy) } else { (v, sx) };
            let weave = cloth_weave(x, y);
            let (rgb, in_open) = shade_pixel(along, across, pull, px, weave, palette);
            let i = (y as usize * c.w as usize + x as usize) * 4;
            rgba[i] = (rgb[0].clamp(0.0, 1.0) * 255.0).round() as u8;
            rgba[i + 1] = (rgb[1].clamp(0.0, 1.0) * 255.0).round() as u8;
            rgba[i + 2] = (rgb[2].clamp(0.0, 1.0) * 255.0).round() as u8;
            rgba[i + 3] = if inside == InsideKind::Clear && in_open > 0.5 {
                0
            } else {
                base_alpha
            };
        }
    }
    Frame {
        width: c.w,
        height: c.h,
        rgba,
    }
}

#[cfg(test)]
#[path = "unzipped_tests.rs"]
mod tests;
