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

/// How many petals drift down from the branch.
const PETALS: usize = 30;
/// Largest unscaled petal radius (in square measure).
const PETAL_MAX_SIZE: f64 = 0.048;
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

/// Cherry branch curving from the upper-left with side twigs and open five-petal blossoms,
/// plus bigger notched petals tumbling down and right from the branch. A beat is a gust that
/// swells the petals and brightens the blossoms for a moment.
fn petals(t: f64, c: &Canvas, hit: f64) -> Vec<[f64; 3]> {
    let mut dots = c.dots();
    draw_cherry_branch(&mut dots, t, c, hit);
    for k in 0..PETALS as i64 {
        let near = 0.58 + 0.42 * hash(k, 83, 6);
        let size = (0.030 + (PETAL_MAX_SIZE - 0.030) * hash(k, 79, 5)) * near * (1.0 + 0.25 * hit);
        // Spawn petals along the branch curve and drift smoothly downward and right.
        let spawn_u = 0.08 + 0.50 * hash(k, 61, 1);
        let branch_v = 0.17 + 0.12 * (spawn_u * 2.2).sin();
        let speed_y = 0.038 + 0.026 * hash(k, 73, 4);
        let speed_x = 0.022 + 0.020 * hash(k, 71, 3);
        let life = (hash(k, 67, 2) + t * speed_y / 0.90).fract();
        let at = (
            spawn_u + life * (speed_x / speed_y) * 0.52 + 0.022 * (life * TAU + k as f64).sin(),
            branch_v + life * 0.86,
        );
        let fade = smoothstep(0.0, 0.08, life) * smoothstep(1.0, 0.84, life);
        let spin = t * (0.55 + 0.75 * hash(k, 89, 7)) + hash(k, 97, 8) * TAU;
        let (s, co) = spin.sin_cos();
        let flip = 0.34
            + 0.66
                * (t * (0.85 + hash(k, 101, 9)) + hash(k, 103, 10) * TAU)
                    .cos()
                    .abs();
        let (long, short) = (size, size * 0.78 * flip);
        let bright = near * fade * (0.86 + 0.14 * (t * 1.2 + k as f64).sin());
        let px = c.px;
        c.around(at, (1.15 * size, 1.15 * size), |i, dx, dy| {
            let (lx, ly) = (dx * co + dy * s, dy * co - dx * s);
            let e = (lx / long).powi(2) + (ly / short).powi(2);
            if e >= 1.5 {
                return;
            }
            let body = cover((1.0 - e.sqrt()) * short, px);
            let notch = cover(0.20 * long - (lx - long).hypot(ly), px);
            let lit = body * (1.0 - notch) * bright;
            if lit <= 0.0 {
                return;
            }
            let heart = (1.0 - e).max(0.0);
            let d = &mut dots[i];
            d[0] += lit;
            d[1] += lit * (0.64 + 0.24 * heart);
            d[2] += lit * (0.76 + 0.16 * heart);
        });
    }
    dots
}

/// Draws the cherry branch (entering softly from the upper-left) and swaying five-petal
/// blossoms along its boughs.
fn draw_cherry_branch(dots: &mut [[f64; 3]], t: f64, c: &Canvas, hit: f64) {
    let sway = 0.008 * (t * 0.65).sin();
    let pt = |u: f64, v: f64| ((u - 0.5) * c.ax, (v - 0.5) * c.ay);
    let segments = [
        (pt(0.03, 0.22), pt(0.24, 0.21 + sway * 0.4), 0.013),
        (pt(0.24, 0.21 + sway * 0.4), pt(0.46, 0.27 + sway), 0.010),
        (pt(0.46, 0.27 + sway), pt(0.62, 0.22 + sway * 1.3), 0.0065),
        (
            pt(0.26, 0.22 + sway * 0.5),
            pt(0.36, 0.35 + sway * 1.1),
            0.006,
        ),
        (
            pt(0.39, 0.25 + sway * 0.8),
            pt(0.50, 0.14 + sway * 1.2),
            0.0055,
        ),
    ];
    for (a, b, rad) in segments {
        let lo_u = ((a.0.min(b.0) - rad) / c.ax + 0.5).clamp(0.0, 1.0);
        let hi_u = ((a.0.max(b.0) + rad) / c.ax + 0.5).clamp(0.0, 1.0);
        let lo_v = ((a.1.min(b.1) - rad) / c.ay + 0.5).clamp(0.0, 1.0);
        let hi_v = ((a.1.max(b.1) + rad) / c.ay + 0.5).clamp(0.0, 1.0);
        let pad = 2.0 * c.px;
        let mid = ((lo_u + hi_u) * 0.5, (lo_v + hi_v) * 0.5);
        let reach = (
            (hi_u - lo_u) * 0.5 * c.ax + pad,
            (hi_v - lo_v) * 0.5 * c.ay + pad,
        );
        let px = c.px;
        c.around(mid, reach, |i, dx, dy| {
            let (wx, wy) = (dx + (mid.0 - 0.5) * c.ax, dy + (mid.1 - 0.5) * c.ay);
            let d = off_line(wx, wy, a, b);
            let w = cover(rad - d, px);
            if w > 0.0 {
                let p = &mut dots[i];
                p[0] = p[0].max(0.28 * w);
                p[1] = p[1].max(0.18 * w);
                p[2] = p[2].max(0.17 * w);
            }
        });
    }
    let blooms = [
        (0.17, 0.21 + sway * 0.3, 0.036),
        (0.32, 0.24 + sway * 0.6, 0.032),
        (0.35, 0.34 + sway * 1.1, 0.030),
        (0.49, 0.15 + sway * 1.2, 0.028),
        (0.57, 0.23 + sway * 1.3, 0.034),
    ];
    let gain = 0.88 + 0.18 * hit;
    for (u, v, rad) in blooms {
        let px = c.px;
        c.around((u, v), (rad * 1.2, rad * 1.2), |i, dx, dy| {
            let r = dx.hypot(dy);
            if r > rad * 1.15 {
                return;
            }
            let lobe = 0.58 + 0.42 * (5.0 * dy.atan2(dx) + t * 0.15).cos().abs();
            let cov = cover(rad * lobe - r, px);
            if cov > 0.0 {
                let core = smoothstep(rad * 0.32, 0.0, r);
                let d = &mut dots[i];
                d[0] = (d[0] + cov * gain).min(1.0);
                d[1] = (d[1] + cov * gain * (0.64 + 0.28 * core)).min(1.0);
                d[2] = (d[2] + cov * gain * (0.78 + 0.10 * core)).min(1.0);
            }
        });
    }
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

/// A six-fold frost crystal in the middle of the dark: six arms with branches and a
/// hexagonal plate at its heart, growing slowly and melting back, glinting along its lines.
/// The bar's swell softens its glow wider and a beat makes it glint.
fn frost(t: f64, c: Canvas, color: [f32; 4], bass: f64, hit: f64) -> Frame {
    let reach = 0.08 + 0.36 * (0.5 - 0.5 * (TAU * t / 18.0 + 2.0).cos());
    let width = (0.0035 + 0.0015 * bass).max(0.7 * c.px);
    let haze = 0.006 * (1.0 + 0.5 * bass);
    let gain = 1.0 + 0.4 * hit;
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
        let glint = (0.5 + 0.5 * (t * 2.7 + r * 61.0).sin()).powi(8);
        let tip = smoothstep(reach + 0.01, reach - 0.02, r);
        let lum = (line * (0.75 + 0.25 * glint) + glow) * tip * gain * c.vignette(u, v);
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
        let biggest_petal = 1.15 * PETAL_MAX_SIZE * 1.25;
        let biggest_lantern = 3.2 * LANTERNS[2].1;
        assert!(biggest_petal < WRAP && biggest_lantern < WRAP);
    }

    #[test]
    fn cherry_blossoms_have_a_branch_and_bigger_petals() {
        let f = render_sized(GeneratorKind::CherryDrift, 2.0, WHITE, 256, 256);
        // The branch and blossoms light the upper-left area inside the border.
        let branch_lit = (24..104)
            .flat_map(|y| (24..160).map(move |x| (x, y)))
            .map(|(x, y)| f.pixel(x, y)[0])
            .filter(|&r| r > 40)
            .count();
        assert!(branch_lit > 200, "expected blossoming branch: {branch_lit}");
        // Single petals below the branch are visibly larger than rice grains (at least 6 px wide).
        let petal_px = (120..240)
            .map(|y| {
                let f = &f;
                (0..256).filter(move |&x| f.pixel(x, y)[0] > 80).count()
            })
            .max()
            .unwrap_or(0);
        assert!(petal_px >= 6, "petals too small: {petal_px} px across");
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
