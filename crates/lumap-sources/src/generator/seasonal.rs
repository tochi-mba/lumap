//! Looks for the time of year: cherry blossom drifting in spring, sky lanterns rising on an
//! autumn evening, and a frost crystal growing in winter. Each is a pure function of the time
//! and the music's [`AudioPulse`] on a canvas of any shape, lights only what it draws (the
//! rest is true black), and fades to black before the picture's edge.

use super::canvas::{cover, off_line, smoothstep, Canvas};
use super::hash;
use crate::{AudioPulse, Frame};
use lumap_core::project::GeneratorKind;
use std::f64::consts::{PI, TAU};
use std::sync::Arc;

/// How many petals drift across the picture.
const PETALS: usize = 40;
/// How far past each edge (in `0..1` of the picture) a petal or a lantern goes before it comes
/// round again: further than either ever reaches, so none is seen to jump.
const WRAP: f64 = 0.12;
/// The lanterns at each depth, far to near: how many, how big (the square measure), how fast
/// they rise (pictures a second) and how bright they are.
const LANTERNS: [(usize, f64, f64, f64); 3] = [
    (12, 0.012, 0.012, 0.45),
    (8, 0.02, 0.02, 0.7),
    (5, 0.032, 0.032, 1.0),
];

/// Renders one of the seasonal looks, or `None` for a kind this module does not draw.
pub(super) fn render(
    kind: GeneratorKind,
    t: f64,
    c: Canvas,
    color: [f32; 4],
    pulse: AudioPulse,
) -> Option<Frame> {
    let bass = f64::from(pulse.bass);
    let hit = f64::from(pulse.beat_hit);
    let dots = match kind {
        GeneratorKind::CherryDrift => petals(t, &c, hit),
        GeneratorKind::AutumnLanterns => lanterns(t, &c, hit),
        GeneratorKind::FrostCrystal => return Some(frost(t, c, color, bass, hit)),
        _ => return None,
    };
    let dots = Arc::new(dots);
    let wide = c.w as usize;
    let drawn = {
        let dots = Arc::clone(&dots);
        c.paint(color, move |x, y| {
            let (u, v) = c.uv(x, y);
            let vig = c.vignette(u, v);
            dots[y as usize * wide + x as usize].map(|d| d * vig)
        })
    };
    super::scratch::give_dots(dots);
    Some(drawn)
}

/// Where something drifting from `start` at `speed` (both in `0..1` of the picture a second)
/// is at time `t`: across the picture and [`WRAP`] beyond it each way, and round again.
fn drift(start: f64, speed: f64, t: f64) -> f64 {
    (start + t * speed).rem_euclid(1.0 + 2.0 * WRAP) - WRAP
}

/// Cherry blossom petals tumbling down and across the picture: each a small pink oval with a
/// notch at its tip, turning and flipping as it falls, nearer ones bigger and brighter. A beat
/// is a gust that swells them for a moment.
fn petals(t: f64, c: &Canvas, hit: f64) -> Vec<[f64; 3]> {
    let mut dots = c.dots();
    for k in 0..PETALS as i64 {
        let near = 0.55 + 0.45 * hash(k, 83, 6);
        let size = (0.016 + 0.01 * hash(k, 79, 5)) * near * (1.0 + 0.25 * hit);
        let at = (
            drift(hash(k, 61, 1), 0.025 + 0.02 * hash(k, 71, 3), t),
            drift(hash(k, 67, 2), 0.035 + 0.025 * hash(k, 73, 4), t),
        );
        let spin = t * (0.6 + 0.8 * hash(k, 89, 7)) + hash(k, 97, 8) * TAU;
        let (s, co) = spin.sin_cos();
        let flip = 0.3
            + 0.7
                * (t * (0.9 + hash(k, 101, 9)) + hash(k, 103, 10) * TAU)
                    .cos()
                    .abs();
        let (long, short) = (size, size * 0.62 * flip);
        let bright = near * (0.85 + 0.15 * (t * 1.3 + k as f64).sin());
        let px = c.px;
        c.around(at, (1.1 * size, 1.1 * size), |i, dx, dy| {
            let (lx, ly) = (dx * co + dy * s, dy * co - dx * s);
            let e = (lx / long).powi(2) + (ly / short).powi(2);
            if e >= 1.5 {
                return;
            }
            let body = cover((1.0 - e.sqrt()) * short, px);
            let notch = cover(0.18 * long - (lx - long).hypot(ly), px);
            let lit = body * (1.0 - notch) * bright;
            if lit <= 0.0 {
                return;
            }
            let heart = (1.0 - e).max(0.0);
            let d = &mut dots[i];
            d[0] += lit;
            d[1] += lit * (0.62 + 0.25 * heart);
            d[2] += lit * (0.74 + 0.15 * heart);
        });
    }
    dots
}

/// Sky lanterns rising at three depths, far ones small, dim and slow: each a glowing paper
/// body, wider at the top, with its flame bright at the bottom and a soft halo. The flames
/// flicker, and leap on a beat.
fn lanterns(t: f64, c: &Canvas, hit: f64) -> Vec<[f64; 3]> {
    let mut dots = c.dots();
    let mut first = 0;
    for (count, size, rise, bright) in LANTERNS {
        for n in 0..count {
            let k = (first + n) as i64 + 1;
            let sway = 0.015 * (t * 0.3 + k as f64 * 1.3).sin();
            let at = (
                0.06 + 0.88 * hash(k, 107, 1) + sway / c.ax,
                drift(hash(k, 109, 2), -rise, t),
            );
            let flame = (0.8 + 0.2 * (t * 7.3 + k as f64 * 1.7).sin() + 0.3 * hit) * bright;
            let (w, h) = (0.7 * size, size);
            let px = c.px;
            c.around(at, (3.2 * size, 3.2 * size), |i, dx, dy| {
                let wide = w * (1.0 - 0.18 * (dy / h).clamp(-1.0, 1.0));
                let body = cover((wide - dx.abs()).min(h - dy.abs()), px);
                let glow = body * bright * (0.55 + 0.225 * (dy / h + 1.0).clamp(0.0, 2.0));
                let f2 = (dx * dx + (dy - 0.75 * h).powi(2)) / (0.25 * size).powi(2);
                let fire = flame * (-f2).exp();
                let halo = 0.25 * bright * (-(dx * dx + dy * dy) / (1.2 * size).powi(2)).exp();
                let d = &mut dots[i];
                d[0] += glow + fire + halo;
                d[1] += 0.55 * glow + 0.88 * fire + 0.6 * halo;
                d[2] += 0.18 * glow + 0.55 * fire + 0.3 * halo;
            });
        }
        first += count;
    }
    dots
}

/// How many side branches each arm of the frost crystal has.
const BRANCHES: usize = 6;

/// How far the point `(x, y)` (folded into one half-arm: `x` along the arm, `y >= 0` across
/// it) is from the lines of a frost crystal `reach` long: its arm, the side branches that leave
/// it at 60 degrees and the hexagonal plate round its heart.
fn frost_lines(x: f64, y: f64, reach: f64) -> f64 {
    let mut d = off_line(x, y, (0.0, 0.0), (reach, 0.0));
    for k in 0..BRANCHES {
        let from = reach * (0.22 + 0.13 * k as f64);
        // No longer than keeps it inside its own half-arm (a 30 degree wedge).
        let long = ((reach - from) * 0.62).min(from * 0.95);
        let to = (from + 0.5 * long, 0.866 * long);
        d = d.min(off_line(x, y, (from, 0.0), to));
    }
    let plate = (x * (PI / 6.0).cos() + y * (PI / 6.0).sin() - 0.16 * reach).abs();
    d.min(plate)
}

/// The brightest the frost crystal's lines are drawn, so that a white one is never pure white.
const FROST_CAP: f64 = 0.92;
/// How much brighter the crystal shines on a beat or in a loud bar. The brightest line gives
/// 0.83 of full light and 0.9 with this: under a tenth more, so no music can make it flash.
const FROST_SWELL: f64 = 0.035;

/// A six-fold frost crystal in the middle of the dark: six arms with branches and a
/// hexagonal plate at its heart, growing slowly and melting back, glinting along its lines.
/// A beat, or a loud bar, makes it shine a little brighter: the light only, never the width of
/// a line, whose edges would flash. Its glints pass under three times a second at speed 10.
fn frost(t: f64, c: Canvas, color: [f32; 4], bass: f64, hit: f64) -> Frame {
    let reach = 0.08 + 0.36 * (0.5 - 0.5 * (TAU * t / 18.0 + 2.0).cos());
    let width = 0.0035_f64.max(0.7 * c.px);
    let haze = 0.006;
    let gain = 1.0 + FROST_SWELL * hit.max(bass);
    c.paint(color, move |x, y| {
        let (u, v) = c.uv(x, y);
        let (px, py) = c.sq(u, v);
        let r = px.hypot(py);
        if r > reach + 0.08 {
            return [0.0; 3];
        }
        let a = py.atan2(px);
        let folded = (a + PI / 6.0).rem_euclid(PI / 3.0) - PI / 6.0;
        let (fy, fx) = folded.sin_cos();
        let d = frost_lines(r * fx, r * fy.abs(), reach);
        let line = cover(width - d, c.px);
        let glow = 0.3 * (-(d / haze).powi(2)).exp();
        let glint = (0.5 + 0.5 * (t * 1.8 + r * 61.0).sin()).powi(8);
        let tip = smoothstep(reach + 0.01, reach - 0.02, r);
        let shone = (line * (0.75 + 0.25 * glint) + glow).min(FROST_CAP);
        let lum = shone * tip * gain * c.vignette(u, v);
        [(0.78 + 0.22 * line) * lum, (0.9 + 0.1 * line) * lum, lum]
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::super::{render_live, render_sized};
    use super::*;

    const WHITE: [f32; 4] = [1.0; 4];
    const KINDS: [GeneratorKind; 3] = [
        GeneratorKind::CherryDrift,
        GeneratorKind::AutumnLanterns,
        GeneratorKind::FrostCrystal,
    ];

    fn ends_in_black(f: &Frame) -> bool {
        let (w, h) = (i64::from(f.width), i64::from(f.height));
        let black = |x, y| f.pixel(x, y)[..3] == [0, 0, 0];
        (0..w).all(|x| black(x, 0) && black(x, h - 1))
            && (0..h).all(|y| black(0, y) && black(w - 1, y))
    }

    fn black_share(f: &Frame) -> f64 {
        let black = f
            .rgba
            .chunks_exact(4)
            .filter(|p| p[..3] == [0, 0, 0])
            .count();
        black as f64 / f64::from(f.width * f.height)
    }

    #[test]
    fn each_lights_its_shapes_on_black_and_ends_in_black_at_any_shape() {
        for kind in KINDS {
            for (w, h) in [(256, 256), (341, 192), (120, 213)] {
                for t in [0.0, 3.7, 12.5] {
                    let f = render_sized(kind, t, WHITE, w, h);
                    assert!(ends_in_black(&f), "{kind:?} at {w}x{h}, {t} s");
                    let brightest = f.rgba.chunks_exact(4).map(|p| p[0].max(p[1]).max(p[2]));
                    assert!(brightest.max().unwrap() > 60, "{kind:?} at {w}x{h}, {t} s");
                    assert!(
                        black_share(&f) > 0.5,
                        "{kind:?} at {w}x{h}, {t} s: {}",
                        black_share(&f)
                    );
                }
            }
        }
    }

    #[test]
    fn petals_and_lanterns_come_round_out_of_sight() {
        // A petal or a lantern comes round further out than it ever reaches.
        for start in [0.0, 0.3, 0.99] {
            for speed in [0.012, 0.06, -0.032] {
                for t in [0.0, 5.5, 41.0] {
                    let at = drift(start, speed, t);
                    assert!((-WRAP..1.0 + WRAP).contains(&at), "{at}");
                }
            }
        }
        let biggest_petal = 1.1 * 0.026 * 1.25;
        let biggest_lantern = 3.2 * LANTERNS[2].1;
        assert!(biggest_petal < WRAP && biggest_lantern < WRAP);
    }

    #[test]
    fn no_music_makes_the_frost_crystal_flash_and_no_line_of_it_is_pure_white() {
        /// How much light a pixel gives, 0 to 1 (WCAG's relative luminance).
        fn light(p: &[u8]) -> f64 {
            let part = |v: u8| {
                let v = f64::from(v) / 255.0;
                if v <= 0.040_45 {
                    v / 12.92
                } else {
                    ((v + 0.055) / 1.055).powf(2.4)
                }
            };
            0.2126 * part(p[0]) + 0.7152 * part(p[1]) + 0.0722 * part(p[2])
        }
        let loud = AudioPulse {
            env: 1.0,
            bass: 1.0,
            beat_phase: 0.0,
            beat_hit: 1.0,
        };
        for (w, h) in [(128, 128), (192, 108)] {
            // Small, half grown and full: the most the music can change it from one picture
            // to the next, whatever it does, is under a tenth of full light at any pixel.
            for t in [0.0, 6.0, 12.5, 21.0] {
                let quiet = render_sized(GeneratorKind::FrostCrystal, t, WHITE, w, h);
                let lit = render_live(GeneratorKind::FrostCrystal, t, WHITE, w, h, loud);
                let mut changed = 0.0_f64;
                for (a, b) in quiet.rgba.chunks_exact(4).zip(lit.rgba.chunks_exact(4)) {
                    changed = changed.max((light(b) - light(a)).abs());
                    assert!(b[..3].iter().any(|v| *v < 250), "{b:?} at {w}x{h}, {t} s");
                }
                assert!(changed > 0.02 && changed < 0.095, "{changed} at {t} s");
            }
        }
    }

    #[test]
    fn the_frost_crystal_is_six_fold() {
        let f = render_sized(GeneratorKind::FrostCrystal, 6.0, WHITE, 256, 256);
        let near = |a: [u8; 4], b: [u8; 4]| (0..3).all(|i| a[i].abs_diff(b[i]) <= 1);
        let mut lit = 0;
        for y in 0..256 {
            for x in 0..256 {
                let p = f.pixel(x, y);
                if p[0] > 0 {
                    lit += 1;
                }
                // Half a turn round the middle, and a mirror across it: the same crystal.
                assert!(near(p, f.pixel(255 - x, 255 - y)), "{x},{y}");
                assert!(near(p, f.pixel(x, 255 - y)), "{x},{y}");
            }
        }
        assert!(lit > 500, "{lit}");
        // A beat makes it glint brighter.
        let beat = AudioPulse {
            env: 0.5,
            bass: 0.3,
            beat_phase: 0.0,
            beat_hit: 1.0,
        };
        let glinting = render_live(GeneratorKind::FrostCrystal, 6.0, WHITE, 256, 256, beat);
        let sum = |f: &Frame| -> u64 { f.rgba.chunks_exact(4).map(|p| u64::from(p[2])).sum() };
        assert!(sum(&glinting) > sum(&f));
        for kind in [GeneratorKind::CherryDrift, GeneratorKind::AutumnLanterns] {
            let still = render_sized(kind, 6.0, WHITE, 128, 128);
            let moved = render_live(kind, 6.0, WHITE, 128, 128, beat);
            assert!(sum(&moved) > sum(&still), "{kind:?}");
        }
    }
}
