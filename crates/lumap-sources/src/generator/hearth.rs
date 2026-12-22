//! The hearth and the deep sky: smouldering embers with sparks curling up, one wax candle, a
//! swirling solar nebula, and luminous ink unfurling in black water. Each is a pure function of
//! the time and the music's [`AudioPulse`] on a canvas of any shape, lights only what glows (the
//! rest is true black), and fades to black before the picture's edge.

mod candle;

use super::canvas::{smoothstep, Canvas};
use super::nature::blackbody;
use super::{hash, Lattice};
use crate::{AudioPulse, Frame};
use lumap_core::project::GeneratorKind;
use std::sync::Arc;

/// How many sparks curl up from the embers.
pub(super) const SPARKS: usize = 36;

/// Renders one of the hearth and sky looks, or `None` for a kind this module does not draw.
pub(super) fn render(
    kind: GeneratorKind,
    t: f64,
    c: Canvas,
    color: [f32; 4],
    pulse: AudioPulse,
) -> Option<Frame> {
    let bass = f64::from(pulse.bass);
    let hit = f64::from(pulse.beat_hit);
    Some(match kind {
        GeneratorKind::HearthEmbers => embers(t, c, color, bass, hit),
        GeneratorKind::Candle => candle::draw(t, c, color, pulse),
        GeneratorKind::SolarNebula => nebula(t, c, color, bass, hit),
        GeneratorKind::InkFlow => ink(t, c, color, bass, hit),
        _ => return None,
    })
}

/// Where spark `k` is at time `t` (`0..1` across and down), how bright it is and how hot. A
/// spark rises from the coals, curling as it goes, and dies away before it reaches the top
/// third; it is dark at both ends of its life, so a new one starting somewhere else never pops.
pub(super) fn spark(k: usize, t: f64, ax: f64) -> ((f64, f64), f64, f64) {
    let k = k as i64;
    let life_span = 2.4 + 2.2 * hash(k, 41, 1);
    let turn = t / life_span + hash(k, 43, 2);
    let nth = turn.floor() as i64;
    let life = turn - turn.floor();
    let from = 0.08 + 0.84 * hash(k, 47, nth);
    let curl = 0.03 * (life * std::f64::consts::TAU * 1.3 + hash(k, 59, nth) * 6.0).sin()
        + 0.02 * life * (t * 0.4 + k as f64).sin();
    let at = (
        from + curl / ax,
        0.9 - life * (0.55 + 0.25 * hash(k, 53, nth)),
    );
    let bright = smoothstep(0.0, 0.08, life) * (1.0 - life).powf(1.5);
    (at, bright, 0.55 + 0.4 * (1.0 - life))
}

/// A low bed of smouldering coals along the bottom, never hotter than orange, with sparks
/// curling up from it. The bar's swell stokes the coals and a beat brightens the sparks.
fn embers(t: f64, c: Canvas, color: [f32; 4], bass: f64, hit: f64) -> Frame {
    let mut dots = c.dots();
    let r = 0.006_f64.max(0.7 * c.px);
    for k in 0..SPARKS {
        let (at, bright, heat) = spark(k, t, c.ax);
        if bright <= 0.0 {
            continue;
        }
        let g = bright * (0.7 + 0.3 * (t * 9.0 + k as f64).sin()) * (1.0 + 0.8 * hit);
        let glow = blackbody(heat);
        c.around(at, (3.0 * r, 3.0 * r), |i, dx, dy| {
            let d2 = (dx * dx + dy * dy) / (r * r);
            if d2 < 9.0 {
                let w = g * (-d2).exp();
                for (d, p) in dots[i].iter_mut().zip(glow) {
                    *d += w * p;
                }
            }
        });
    }
    let dots = Arc::new(dots);
    let (hx, hy) = (0.5 * c.ax, 0.5 * c.ay);
    let z = t * 0.35;
    let coals = Lattice::over((-hx * 9.0, hx * 9.0), (-hy * 5.0, hy * 5.0), z);
    let stoke = 1.0 + 0.3 * bass;
    let wide = c.w as usize;
    let drawn = {
        let dots = Arc::clone(&dots);
        c.paint(color, move |x, y| {
            let (u, v) = c.uv(x, y);
            let (px, py) = c.sq(u, v);
            let bed = smoothstep(0.70, 0.95, v);
            let heat = if bed > 0.0 {
                let n = coals.noise(px * 9.0, py * 5.0, z);
                let breath = 0.55 + 0.1 * (t * 0.9 + px * 7.0).sin();
                (bed * (0.35 + 0.65 * n) * breath * stoke).min(0.75)
            } else {
                0.0
            };
            let coal = blackbody(heat);
            let d = dots[y as usize * wide + x as usize];
            let vig = c.vignette(u, v);
            [
                (coal[0] + d[0]) * vig,
                (coal[1] + d[1]) * vig,
                (coal[2] + d[2]) * vig,
            ]
        })
    };
    super::scratch::give_dots(dots);
    drawn
}

/// A cloud of gas swirling slowly round a bright star, magenta where it is thin and gold where
/// it is dense, fading to black space well inside the picture. The bar's swell spreads the
/// cloud and a beat flares the star.
fn nebula(t: f64, c: Canvas, color: [f32; 4], bass: f64, hit: f64) -> Frame {
    let reach = 0.5 * c.ax.hypot(c.ay);
    let (z1, z2) = (t * 0.07, t * 0.11 + 2.0);
    let wisp = Lattice::over((-reach * 3.5, reach * 3.5), (-reach * 3.5, reach * 3.5), z1);
    let fine = Lattice::over(
        (-reach * 8.0 + 3.0, reach * 8.0 + 3.0),
        (-reach * 8.0, reach * 8.0),
        z2,
    );
    let outer = 0.42 + 0.06 * bass;
    let core = 0.0012 * (1.0 + 1.5 * hit);
    let shine = 0.9 + 0.1 * (t * 1.7).sin();
    let swirl = t * 0.06;
    c.paint(color, move |x, y| {
        let (u, v) = c.uv(x, y);
        let (px, py) = c.sq(u, v);
        let r2 = px * px + py * py;
        let r = r2.sqrt();
        let a = py.atan2(px) + swirl + 1.8 * r;
        let (s, co) = a.sin_cos();
        let (qx, qy) = (r * co, r * s);
        let n1 = wisp.noise(qx * 3.5, qy * 3.5, z1);
        let n2 = fine.noise(qx * 8.0 + 3.0, qy * 8.0, z2);
        let fall = 1.0 - smoothstep(0.08, outer, r);
        let gas = smoothstep(0.38, 0.78, 0.7 * n1 + 0.3 * n2) * fall;
        let mix = n2.clamp(0.0, 1.0);
        let star = (-r2 / core).exp() * shine + 0.25 * (-r2 / 0.01).exp();
        let vig = c.vignette(u, v);
        [
            (gas * (0.85 + 0.15 * mix) + star) * vig,
            (gas * (0.18 + 0.54 * mix) + 0.92 * star) * vig,
            (gas * (0.62 - 0.34 * mix) + 0.75 * star) * vig,
        ]
    })
}

/// Tendrils of ink unfurling through black water and sinking slowly, indigo turning to teal:
/// the ridges of a noise field bent by two slower ones. A beat brightens them.
fn ink(t: f64, c: Canvas, color: [f32; 4], bass: f64, hit: f64) -> Frame {
    let (hx, hy) = (0.5 * c.ax, 0.5 * c.ay);
    let sink = t * 0.025;
    let (za, zc) = (t * 0.05, t * 0.08);
    let (low, high) = (-hy * 2.0 - sink * 2.0, hy * 2.0 - sink * 2.0);
    let bend = Lattice::over((-hx * 2.0, hx * 2.0), (low, high), za);
    let bend_too = Lattice::over(
        (-hx * 2.0 + 7.3, hx * 2.0 + 7.3),
        (low + 1.7, high + 1.7),
        za + 3.0,
    );
    let field = Lattice::over(
        (-hx * 3.5 - 0.9, hx * 3.5 + 0.9),
        ((-hy - sink) * 3.5 - 0.9, (hy - sink) * 3.5 + 0.9),
        zc,
    );
    let gain = (0.85 + 0.15 * bass) * (1.0 + 0.4 * hit);
    c.paint(color, move |x, y| {
        let (u, v) = c.uv(x, y);
        let (px, py) = c.sq(u, v);
        let a = bend.noise(px * 2.0, py * 2.0 - sink * 2.0, za);
        let b = bend_too.noise(px * 2.0 + 7.3, py * 2.0 - sink * 2.0 + 1.7, za + 3.0);
        let n = field.noise(
            px * 3.5 + 1.8 * (a - 0.5),
            (py - sink) * 3.5 + 1.8 * (b - 0.5),
            zc,
        );
        let ridge = smoothstep(0.82, 0.97, 1.0 - (2.0 * n - 1.0).abs());
        let cloud = 0.25 * smoothstep(0.6, 0.85, n);
        let lum = (ridge + cloud) * gain * c.vignette(u, v);
        let teal = a.clamp(0.0, 1.0);
        [
            (0.35 - 0.15 * teal) * lum,
            (0.3 + 0.65 * teal) * lum,
            (1.0 - 0.15 * teal) * lum,
        ]
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::super::{render_live, render_sized};
    use super::*;

    const WHITE: [f32; 4] = [1.0; 4];
    const KINDS: [GeneratorKind; 3] = [
        GeneratorKind::HearthEmbers,
        GeneratorKind::SolarNebula,
        GeneratorKind::InkFlow,
    ];

    fn ends_in_black(f: &Frame) -> bool {
        let (w, h) = (i64::from(f.width), i64::from(f.height));
        let black = |x, y| f.pixel(x, y)[..3] == [0, 0, 0];
        (0..w).all(|x| black(x, 0) && black(x, h - 1))
            && (0..h).all(|y| black(0, y) && black(w - 1, y))
    }

    #[test]
    fn each_glows_and_ends_in_black_at_any_shape() {
        for kind in KINDS {
            for (w, h) in [(256, 256), (341, 192), (120, 213)] {
                for t in [0.0, 3.7, 12.5] {
                    let f = render_sized(kind, t, WHITE, w, h);
                    assert!(ends_in_black(&f), "{kind:?} at {w}x{h}, {t} s");
                    let brightest = f.rgba.chunks_exact(4).map(|p| p[0].max(p[1]).max(p[2]));
                    assert!(brightest.max().unwrap() > 60, "{kind:?} at {w}x{h}, {t} s");
                }
            }
        }
    }

    #[test]
    fn the_embers_smoulder_low_and_their_sparks_die_dark() {
        // The coals never burn hotter than orange: red over green over blue, blue nearly nil.
        let f = render_sized(GeneratorKind::HearthEmbers, 2.0, WHITE, 256, 256);
        for x in (20..236).step_by(9) {
            let p = f.pixel(x, 240);
            assert!(p[0] >= p[1] && p[1] >= p[2], "{x}: {p:?}");
        }
        assert!((20..236).any(|x| f.pixel(x, 240)[0] > 120), "the bed glows");
        // The top quarter is dark but for sparks: mostly true black.
        let top = (0..64)
            .flat_map(|y| (0..256).map(move |x| (x, y)))
            .filter(|&(x, y)| f.pixel(x, y)[..3] == [0, 0, 0])
            .count();
        assert!(top > 64 * 256 * 9 / 10, "{top}");
        // Every spark is dark as it starts and as it dies, so none pops in or out.
        for k in 0..SPARKS {
            for t in [0.0, 1.7, 9.3, 20.0] {
                let (at, bright, heat) = spark(k, t, 1.0);
                assert!((0.0..=1.0).contains(&bright), "{k} at {t}");
                assert!((0.55..=0.95).contains(&heat));
                assert!(at.1 > 0.1 && at.1 <= 0.9 && at.0 > 0.0 && at.0 < 1.0);
            }
            let span = 2.4 + 2.2 * hash(k as i64, 41, 1);
            let start = (1.0 - hash(k as i64, 43, 2)) * span;
            let (_, born, _) = spark(k, start + 1e-6, 1.0);
            let (_, dying, _) = spark(k, start - 1e-6, 1.0);
            assert!(born < 1e-3 && dying < 1e-3, "{k}: {born} {dying}");
        }
    }

    #[test]
    fn a_beat_brightens_the_sparks_and_the_star() {
        let on_beat = AudioPulse {
            env: 0.6,
            bass: 0.5,
            beat_phase: 0.0,
            beat_hit: 1.0,
        };
        for kind in KINDS {
            let still = render_sized(kind, 4.0, WHITE, 96, 96);
            let moved = render_live(kind, 4.0, WHITE, 96, 96, on_beat);
            let sum = |f: &Frame| -> u64 { f.rgba.chunks_exact(4).map(|p| u64::from(p[0])).sum() };
            assert!(sum(&moved) > sum(&still), "{kind:?}");
        }
    }
}
