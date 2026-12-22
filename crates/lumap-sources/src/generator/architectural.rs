//! Architectural and kinetic looks for walls and buildings: a relief map's contour lines, a
//! Bauhaus grid, sun shafts, an old phosphor screen, a slow moire, and a laser show for a dance
//! floor (and the light of a window that is not there, drawn in `window.rs`, the light round a
//! closed door, drawn in `door.rs`, and a brick wall, drawn in `architectural/bricks.rs`). Each
//! is a pure function of the time and the music's [`AudioPulse`] on a canvas of any shape, lights
//! only what it draws (the rest is true black, so a projector throws nothing there), and, but
//! for the bricks, fades to black before the picture's edge.

mod bricks;

use super::canvas::{cover, smoothstep, Canvas};
use super::{hash, Lattice};
use crate::{AudioPulse, Frame, ShowHour};
use lumap_core::project::GeneratorKind;
use std::f64::consts::{PI, TAU};
use std::sync::Arc;

/// How many rings of the kinetic moire fit across the picture's short side.
const MOIRE_RINGS: f64 = 36.0;
/// How far from the middle the moire's two ring centres circle, in the square measure.
const MOIRE_ORBIT: f64 = 0.06;
/// How fast they circle, in radians a second at speed 1.
const MOIRE_TURN: f64 = 0.25;

/// The fastest any point of the kinetic moire changes from light to dark and back, in times a
/// second at speed 1: a ring moves past a point no faster than its centre moves. Kept well
/// under two a second, so the moire drifts and never flickers.
const MOIRE_MAX_HZ: f64 = MOIRE_RINGS * MOIRE_ORBIT * MOIRE_TURN;
const _: () = assert!(
    MOIRE_MAX_HZ < 2.0 && MOIRE_MAX_HZ > 0.1,
    "drifts, never flickers"
);

/// The music's pulse as four numbers: loudness, the bar's swell, where in the beat, the hit.
fn parts(pulse: AudioPulse) -> (f64, f64, f64, f64) {
    (
        f64::from(pulse.env),
        f64::from(pulse.bass),
        f64::from(pulse.beat_phase),
        f64::from(pulse.beat_hit),
    )
}

/// Renders one of the architectural and kinetic looks, or `None` for a kind this module does
/// not draw.
pub(super) fn render(
    kind: GeneratorKind,
    t: f64,
    c: Canvas,
    color: [f32; 4],
    pulse: AudioPulse,
) -> Option<Frame> {
    Some(match kind {
        GeneratorKind::Bricks => bricks::draw(t, c, color, pulse),
        GeneratorKind::TopoContour => topo(t, c, color, pulse),
        GeneratorKind::BauhausGrid => bauhaus(t, c, color, pulse),
        GeneratorKind::SunShafts => shafts(t, c, color, pulse, None),
        GeneratorKind::CrtPhosphor => crt(t, c, color, pulse),
        GeneratorKind::KineticMoire => moire(t, c, color, pulse),
        GeneratorKind::LissajousLaser => laser(t, c, color, pulse),
        GeneratorKind::WindowLight => super::window::light(t, c, color, pulse, None),
        GeneratorKind::SomebodysInThere => super::door::light(t, c, color, pulse, None),
        _ => return None,
    })
}

/// Contour lines of a relief that drifts and slowly changes shape, a bright line every fourth
/// level. The bar's swell brightens them and a beat flares them.
fn topo(t: f64, c: Canvas, color: [f32; 4], pulse: AudioPulse) -> Frame {
    let (_, bass, _, hit) = parts(pulse);
    let (hx, hy) = (0.5 * c.ax, 0.5 * c.ay);
    let drift = t * 0.06;
    let (z1, z2) = (t * 0.11, t * 0.17 + 5.0);
    let sink = t * 0.05;
    let low = Lattice::over(
        (-hx * 2.5 + drift, hx * 2.5 + drift),
        (-hy * 2.5, hy * 2.5),
        z1,
    );
    let high = Lattice::over(
        (-hx * 6.0, hx * 6.0),
        (-hy * 6.0 - sink, hy * 6.0 - sink),
        z2,
    );
    let gain = 0.85 + 0.15 * bass + 0.4 * hit;
    c.shade(color, move |x, y| {
        let (u, v) = c.uv(x, y);
        let (px, py) = c.sq(u, v);
        let h = 0.65 * low.noise(px * 2.5 + drift, py * 2.5, z1)
            + 0.35 * high.noise(px * 6.0, py * 6.0 - sink, z2);
        let level = h * 14.0;
        let off = (level - level.round()).abs();
        let major = if (level.round() as i64).rem_euclid(4) == 0 {
            1.0
        } else {
            0.4
        };
        smoothstep(0.11, 0.05, off) * major * gain * c.vignette(u, v)
    })
}

/// The colours of the Bauhaus grid: red, yellow, blue and an off-white.
const BAUHAUS: [[f64; 3]; 4] = [
    [0.92, 0.16, 0.1],
    [1.0, 0.8, 0.1],
    [0.12, 0.32, 0.92],
    [0.95, 0.94, 0.88],
];

/// How far inside one Bauhaus shape the point `(rx, ry)` is (turned with the shape, in cell
/// units: the cell's short side is 1, its middle is 0): a disc, a quarter disc, a half disc or
/// a square frame. Negative outside.
fn bauhaus_shape(shape: u32, rx: f64, ry: f64) -> f64 {
    match shape {
        0 => 0.36 - rx.hypot(ry),
        1 => (0.72 - (rx + 0.36).hypot(ry + 0.36)).min(0.36 - rx.abs().max(ry.abs())),
        2 => (0.36 - rx.hypot(ry)).min(ry),
        _ => {
            let m = rx.abs().max(ry.abs());
            (0.34 - m).min(m - 0.2)
        }
    }
}

/// A grid of primary shapes, one to a cell, each turning slowly and breathing in its own time
/// in a black gutter. On a beat half the cells flare.
fn bauhaus(t: f64, c: Canvas, color: [f32; 4], pulse: AudioPulse) -> Frame {
    let (_, bass, _, hit) = parts(pulse);
    let cols = (4.0 * c.ax).round().max(2.0);
    let rows = (4.0 * c.ay).round().max(2.0);
    // The cell's short side, in the square measure, and one pixel in cell units.
    let side = (c.ax / cols).min(c.ay / rows);
    let px = c.px / side;
    let (sx, sy) = (c.ax / cols / side, c.ay / rows / side);
    c.paint(color, move |x, y| {
        let (u, v) = c.uv(x, y);
        let (gu, gv) = (u * cols, v * rows);
        let (i, j) = (gu.floor() as i64, gv.floor() as i64);
        let (lx, ly) = ((gu.fract() - 0.5) * sx, (gv.fract() - 0.5) * sy);
        let shape = (hash(i, j, 7) * 4.0) as u32;
        let paint = BAUHAUS[((hash(i, j, 11) * 4.0) as usize).min(3)];
        let phase = hash(i, j, 13) * TAU;
        let turn = if hash(i, j, 19) < 0.5 { 1.0 } else { -1.0 };
        let a = t * 0.35 * turn + phase;
        let (sa, ca) = a.sin_cos();
        let (rx, ry) = (lx * ca + ly * sa, ly * ca - lx * sa);
        // Clipped to the cell's own square, so a turning shape never reaches the gutter.
        let inside = bauhaus_shape(shape, rx, ry).min(0.42 - lx.abs().max(ly.abs()));
        let flare = if hash(i, j, 17) < 0.5 { 0.6 * hit } else { 0.0 };
        let breath = 0.55 + 0.45 * (t * 0.8 + phase).sin() + 0.2 * bass + flare;
        let lit = cover(inside, px) * breath * c.vignette(u, v);
        paint.map(|p| p * lit)
    })
}

/// How many dust motes drift in the sun shafts.
const MOTES: usize = 24;

/// Where the real sun is at `hour`, for the sun shafts: how far across the sky (-1 rising on
/// the left, 0 at its highest, 1 setting on the right) and how high (0 on the horizon, 1 at
/// its highest). Through the night it goes back under the horizon from right to left, so it
/// never jumps.
pub(super) fn sun_across(hour: ShowHour) -> (f64, f64) {
    if let Some(day) = hour.daylight() {
        return (2.0 * day - 1.0, (PI * day).sin());
    }
    let night = 24.0 - hour.sun.daylight_hours();
    let into = (hour.hour() - hour.sun.sunset).rem_euclid(24.0) / night;
    (1.0 - 2.0 * into.clamp(0.0, 1.0), 0.0)
}

/// Warm shafts of light fanning down from a sun above the picture and swaying slowly, with
/// dust drifting through them. The bar's swell widens the shafts and a beat brightens them.
/// Told the `hour`, the sun stands where the real one does (low on the left at sunrise, high
/// at noon, low on the right at sunset) and its light reddens as it gets low; told nothing, it
/// sways as it always has.
pub(super) fn shafts(
    t: f64,
    c: Canvas,
    color: [f32; 4],
    pulse: AudioPulse,
    hour: Option<ShowHour>,
) -> Frame {
    let (_, bass, _, hit) = parts(pulse);
    let (sun, warm) = match hour.map(sun_across) {
        None => ((0.18 * (t * 0.07).sin(), -0.5 * c.ay - 0.35), (1.0, 1.0)),
        Some((across, high)) => (
            (
                0.4 * across + 0.04 * (t * 0.07).sin(),
                -0.5 * c.ay - 0.35 - 0.25 * high,
            ),
            (0.8 + 0.2 * high, 0.55 + 0.45 * high),
        ),
    };
    let mut dust = c.layer();
    for k in 0..MOTES as i64 {
        let u = (hash(k, 3, 1) + t * 0.004 * (1.0 + hash(k, 5, 2))).rem_euclid(1.0);
        let v = 0.1 + 0.8 * hash(k, 7, 3) + 0.02 * (t * 0.3 + k as f64).sin();
        let glint = 0.35 + 0.25 * (t * (0.5 + hash(k, 9, 4)) + k as f64).sin();
        c.light(&mut dust, (u, v), 0.004_f64.max(0.6 * c.px), glint);
    }
    let dust = Arc::new(dust);
    let wide = c.w as usize;
    let edge = 0.52 - 0.12 * bass;
    let gain = 1.0 + 0.35 * hit;
    let drawn = {
        let dust = Arc::clone(&dust);
        c.paint(color, move |x, y| {
            let (u, v) = c.uv(x, y);
            let (px, py) = c.sq(u, v);
            let (dx, dy) = (px - sun.0, py - sun.1);
            let ang = dx.atan2(dy);
            let n = 0.5
                + 0.25 * (ang * 23.0 + t * 0.31).sin()
                + 0.15 * (ang * 41.0 - t * 0.53 + 1.3).sin()
                + 0.10 * (ang * 67.0 + t * 0.9 + 4.0).sin();
            let shaft = smoothstep(edge, 0.85, n);
            let near = 1.0 - smoothstep(0.0, 1.1, (dx.hypot(dy) - 0.35) / c.ay);
            let cone = smoothstep(1.0, 0.7, ang.abs());
            let lum = (shaft * near * cone * 0.85
                + dust[y as usize * wide + x as usize] * (0.25 + shaft))
                * gain
                * c.vignette(u, v);
            [
                lum,
                (0.82 + 0.12 * near) * lum * warm.0,
                (0.55 + 0.25 * near) * lum * warm.1,
            ]
        })
    };
    super::scratch::give_layer(dust);
    drawn
}

/// How far inside a rounded rectangle centred on the middle, `half` across and down, with
/// corners `r` round, the point `(px, py)` is. Negative outside.
fn inside_rounded(px: f64, py: f64, half: (f64, f64), r: f64) -> f64 {
    let qx = px.abs() - (half.0 - r);
    let qy = py.abs() - (half.1 - r);
    -(qx.max(0.0).hypot(qy.max(0.0)) + qx.max(qy).min(0.0) - r)
}

/// An old phosphor screen: a rounded screen in the dark with a faint graticule, an oscilloscope
/// trace and a slowly rolling band, drawn in scanlines and red, green and blue phosphor
/// stripes. The music's loudness swings the trace wider and a beat brightens it.
fn crt(t: f64, c: Canvas, color: [f32; 4], pulse: AudioPulse) -> Frame {
    let (env, bass, _, hit) = parts(pulse);
    let half = (0.5 * c.ax - 0.07, 0.5 * c.ay - 0.07);
    let swing = 1.0 + 0.6 * env;
    let width = (0.012 + 0.008 * bass).max(c.px);
    let gain = 1.0 + 0.5 * hit;
    c.paint(color, move |x, y| {
        let (u, v) = c.uv(x, y);
        let (px, py) = c.sq(u, v);
        let screen = cover(inside_rounded(px, py, half, 0.1), c.px);
        if screen <= 0.0 {
            return [0.0; 3];
        }
        let (su, sv) = (px / half.0, py / half.1);
        let trace =
            0.45 * swing * (su * PI * 2.0 + t * 1.3).sin() * (su * PI * 0.5 - t * 0.4).cos();
        let d = (sv - trace).abs() * half.1;
        let glow = (-(d / width).powi(2)).exp() + 0.35 * (-(d / (3.0 * width)).powi(2)).exp();
        let near_grid = |s: f64, extent: f64| ((s * 4.0).round() / 4.0 - s).abs() * extent;
        let grid = 0.12
            * cover(
                0.004 - near_grid(su, half.0).min(near_grid(sv, half.1)),
                c.px,
            );
        let roll = (sv * 0.5 + 0.5 - t * 0.11).rem_euclid(1.0);
        let band = 0.14 * (-((roll - 0.5) / 0.06).powi(2)).exp();
        let scan = 0.72 + 0.28 * (PI * f64::from(y)).cos();
        let lum = (0.05 + band + grid + glow * gain) * screen * scan * c.vignette(u, v);
        let mut stripe = [0.55; 3];
        stripe[(x % 3) as usize] = 1.0;
        stripe.map(|s| s * lum)
    })
}

/// Two sets of fine rings whose centres circle each other slowly: where their lines cross, a
/// moire of broad dark and light fringes drifts across the picture. Every point changes under
/// [`MOIRE_MAX_HZ`] times a second; the music only brightens it.
fn moire(t: f64, c: Canvas, color: [f32; 4], pulse: AudioPulse) -> Frame {
    let (_, bass, _, hit) = parts(pulse);
    let (s, co) = (t * MOIRE_TURN).sin_cos();
    let centre = (MOIRE_ORBIT * co, MOIRE_ORBIT * s);
    let gain = 0.8 + 0.2 * bass + 0.5 * hit;
    c.shade(color, move |x, y| {
        let (u, v) = c.uv(x, y);
        let (px, py) = c.sq(u, v);
        let ring =
            |cx: f64, cy: f64| 0.5 + 0.5 * (TAU * MOIRE_RINGS * (px - cx).hypot(py - cy)).cos();
        let both = ring(centre.0, centre.1) * ring(-centre.0, -centre.1);
        both * both * gain * c.vignette(u, v)
    })
}

/// The laser ribbons: how many times each runs across and down on one loop, and its colour.
const RIBBONS: [(f64, f64, [f64; 3]); 3] = [
    (3.0, 2.0, [1.0, 0.2, 0.6]),
    (5.0, 4.0, [0.2, 0.9, 1.0]),
    (2.0, 3.0, [0.4, 1.0, 0.3]),
];

/// Draws the laser ribbons into `dots`: each a Lissajous figure turning in three dimensions,
/// brighter where it is nearer, drawn as a chain of small round glows close enough to read as
/// one unbroken line of even brightness.
fn ribbons(t: f64, c: &Canvas, flare: f64, dots: &mut [[f64; 3]]) {
    // Two pixels wide, and gone two and a half times that out: a thin glow costs least.
    let r = 0.9 * c.px;
    for (i, (a, b, paint)) in RIBBONS.into_iter().enumerate() {
        let fi = i as f64;
        // Faster than the figure ever moves along its loop (the turn and the perspective
        // included): stepping by this, no two points looked at are more than 0.7 r apart.
        let fastest = (0.2 * a.hypot(0.5 * (a + b))).hypot(0.26 * b) / 0.5;
        let steps = ((TAU * fastest / (0.7 * r)).round() as usize).clamp(200, 40_000);
        let step = TAU / steps as f64;
        let (sq, cq) = (t * 0.4 + fi * 2.1).sin_cos();
        let shift = t * 0.23 + fi;
        // A glow is drawn once the line has run 0.7 r on from the last, so they are between
        // 0.7 r and 1.4 r apart wherever the figure is fast or slow, and each is as bright as
        // the stretch of line it stands for.
        let mut last: Option<(f64, f64)> = None;
        for k in 0..steps {
            let s = k as f64 * step;
            let (px, py, pz) = (
                (a * s + shift).sin(),
                (b * s).sin(),
                (0.5 * (a + b) * s + t * 0.3).sin(),
            );
            let (xr, zr) = (px * cq + pz * sq, pz * cq - px * sq);
            let depth = 1.0 + 0.2 * zr;
            let here = (0.2 * xr / depth, 0.26 * py / depth);
            let run = last.map_or(r, |l| (here.0 - l.0).hypot(here.1 - l.1));
            if run < 0.7 * r {
                continue;
            }
            last = Some(here);
            let at = (0.5 + here.0 / c.ax, 0.5 + here.1 / c.ay);
            let near = 0.45 + 0.55 * (1.0 - (zr + 1.42) / 2.84);
            let g = 0.9 * run / (1.772 * r) * near * flare;
            c.around(at, (2.5 * r, 2.5 * r), |idx, dx, dy| {
                let d2 = (dx * dx + dy * dy) / (r * r);
                if d2 < 6.25 {
                    let w = g * (-d2).exp();
                    for (d, p) in dots[idx].iter_mut().zip(paint) {
                        *d += w * p;
                    }
                }
            });
        }
    }
}

/// How many rays fan up from the bottom of the laser show.
const RAYS: usize = 7;

/// Laser ribbons tracing turning Lissajous figures over a fan of violet rays from the bottom
/// of the picture. The rays glow faintly while nothing plays and flare on every beat, and the ribbons with them.
fn laser(t: f64, c: Canvas, color: [f32; 4], pulse: AudioPulse) -> Frame {
    let (_, bass, _, hit) = parts(pulse);
    let mut dots = c.dots();
    ribbons(t, &c, 1.0 + 0.5 * hit, &mut dots);
    let dots = Arc::new(dots);
    let fan: [f64; RAYS] =
        std::array::from_fn(|k| (k as f64 - 3.0) * 0.28 + 0.15 * (t * 0.5 + k as f64).sin());
    let base = (0.0, 0.5 * c.ay + 0.05);
    let rays_gain = (0.12 + 0.88 * hit) * (0.8 + 0.2 * bass);
    let wide = c.w as usize;
    let drawn = {
        let dots = Arc::clone(&dots);
        c.paint(color, move |x, y| {
            let (u, v) = c.uv(x, y);
            let (px, py) = c.sq(u, v);
            let (dx, dy) = (px - base.0, base.1 - py);
            let ang = dx.atan2(dy);
            let ray: f64 = fan
                .iter()
                .map(|f| {
                    let k = 1.0 - ((ang - f) / 0.035).powi(2);
                    if k > 0.0 {
                        k * k
                    } else {
                        0.0
                    }
                })
                .sum();
            let rays = ray * (-dx.hypot(dy) * 1.2).exp() * rays_gain;
            let d = dots[y as usize * wide + x as usize];
            let vig = c.vignette(u, v);
            [
                (d[0] + 0.6 * rays) * vig,
                (d[1] + 0.3 * rays) * vig,
                (d[2] + rays) * vig,
            ]
        })
    };
    super::scratch::give_dots(dots);
    drawn
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::super::{render_live, render_sized};
    use super::*;

    const WHITE: [f32; 4] = [1.0; 4];
    const KINDS: [GeneratorKind; 6] = [
        GeneratorKind::TopoContour,
        GeneratorKind::BauhausGrid,
        GeneratorKind::SunShafts,
        GeneratorKind::CrtPhosphor,
        GeneratorKind::KineticMoire,
        GeneratorKind::LissajousLaser,
    ];

    /// Whether the outermost ring of pixels is all true black.
    fn ends_in_black(f: &Frame) -> bool {
        let (w, h) = (i64::from(f.width), i64::from(f.height));
        let black = |x, y| f.pixel(x, y)[..3] == [0, 0, 0];
        (0..w).all(|x| black(x, 0) && black(x, h - 1))
            && (0..h).all(|y| black(0, y) && black(w - 1, y))
    }

    /// The summed light of a picture, all three colours.
    fn light(f: &Frame) -> u64 {
        f.rgba
            .chunks_exact(4)
            .map(|p| u64::from(p[0]) + u64::from(p[1]) + u64::from(p[2]))
            .sum()
    }

    #[test]
    fn each_lights_something_and_ends_in_black_at_any_shape() {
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
    fn the_laser_fan_flares_on_the_beat_and_everything_answers_the_music() {
        let quiet = render_sized(GeneratorKind::LissajousLaser, 2.0, WHITE, 128, 128);
        let between = AudioPulse {
            env: 0.5,
            bass: 0.5,
            beat_phase: 0.5,
            beat_hit: 0.0,
        };
        let on_beat = AudioPulse {
            beat_phase: 0.0,
            beat_hit: 1.0,
            ..between
        };
        let hit = render_live(GeneratorKind::LissajousLaser, 2.0, WHITE, 128, 128, on_beat);
        let off = render_live(GeneratorKind::LissajousLaser, 2.0, WHITE, 128, 128, between);
        assert!(
            light(&hit) > light(&off) + light(&off) / 10,
            "the fan and the ribbons flare"
        );
        assert!(light(&hit) > light(&quiet));
        // Every look here draws something else for a beat than for silence, and the same for
        // the same pulse.
        for kind in KINDS {
            let still = render_sized(kind, 2.0, WHITE, 64, 64);
            let moved = render_live(kind, 2.0, WHITE, 64, 64, on_beat);
            assert_ne!(still, moved, "{kind:?}");
            assert_eq!(moved, render_live(kind, 2.0, WHITE, 64, 64, on_beat));
        }
    }
}
