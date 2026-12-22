//! A brick wall that breathes in waves. Each brick stands a little proud of its black mortar,
//! its edges rounded and lit from the upper left, so the wall looks laid and not printed.
//!
//! What a place's light can do is held by how it is drawn. A brick breathes in and out once in
//! 6.3 s ([`BREATH`]), so 1.6 times a second at speed 10: never more than two rises in any
//! second. The relief never moves, and the music only ever dims the whole wall by under a tenth
//! of full light ([`AudioPulse::softened`]), too little to add a rise of its own.

use super::super::canvas::{cover, smoothstep, Canvas};
use super::super::helpers::{relief, Timed, TimedLayer};
use super::super::value_noise;
use crate::{AudioPulse, Frame};
use std::sync::Arc;

/// How many bricks go across the picture, and how many courses down it.
const ACROSS: f64 = 4.0;
const COURSES: f64 = 8.0;
/// How much of a brick's cell the mortar takes: down its left, and along its top.
const MORTAR: (f64, f64) = (0.05, 0.1);
/// How far a brick stands out of the wall and how wide its rounded edge is, in the square
/// measure, so both are the same on every side of a brick whatever the wall's shape.
const DEPTH: f64 = 0.012;
const BEVEL: f64 = 0.02;
/// How rough a brick's face is, in the same measure, and how many grains go along the
/// picture's short side.
const GRAIN: (f64, f64) = (0.0008, 60.0);
/// How fast a brick breathes, in radians a second at speed 1. Any faster than this, and three
/// rises fit in one second at speed 10.
const BREATH: f64 = 1.0;
/// The brightest a brick gets: what the flat face of one reaches at the top of its breath. Its
/// lit edges stop there too, so nothing is pure white.
const BRIGHTEST: f64 = 0.95;
/// More than any slope is lit by [`relief`] (1.28 facing the light): the layer keeps shares of
/// it, `0..=1`.
const MOST_LIT: f64 = 1.3;

/// The laid wall, worked out once for a size: how lit each pixel of it is, black in the mortar.
static WALL: TimedLayer = TimedLayer::new();

/// The course and the brick in it that the point `(u, v)` is in, and where in its cell the
/// point is, `0..1` across and down. Every other course is half a brick along.
fn cell(u: f64, v: f64) -> (f64, f64, f64, f64) {
    let gv = v * COURSES;
    let row = gv.floor();
    let offset = if row as i64 % 2 == 0 { 0.0 } else { 0.125 };
    let gu = (u + offset) * ACROSS;
    let col = gu.floor();
    (row, col, gu - col, gv - row)
}

/// How far the point is inside its brick from the nearest side edge and from the nearest of
/// its top and bottom, as shares of the picture's width and height. Negative in the mortar.
fn inside(fu: f64, fv: f64) -> (f64, f64) {
    (
        (fu - MORTAR.0).min(1.0 - fu) / ACROSS,
        (fv - MORTAR.1).min(1.0 - fv) / COURSES,
    )
}

/// Lays the wall for canvas `c`: the height of every point, shaded.
fn lay(c: &Canvas) -> Timed {
    let mut heights = Vec::with_capacity(c.w as usize * c.h as usize);
    for y in 0..c.h {
        for x in 0..c.w {
            let (u, v) = c.uv(x, y);
            let (_, _, fu, fv) = cell(u, v);
            let (iu, iv) = inside(fu, fv);
            let short_of = |i: f64| (BEVEL - i).max(0.0);
            let in_from_edge = BEVEL - short_of(iu * c.ax).hypot(short_of(iv * c.ay));
            let (px, py) = c.sq(u, v);
            let grain = GRAIN.0 * value_noise(px * GRAIN.1, py * GRAIN.1, 3.0);
            heights.push(smoothstep(0.0, BEVEL, in_from_edge) * (DEPTH + grain));
        }
    }
    let shaded = relief(c, &heights);
    let wide = c.w as usize;
    let wall = Timed::new(c, |u, v| {
        let (_, _, fu, fv) = cell(u, v);
        let (iu, iv) = inside(fu, fv);
        // A pixel's middle, so rounding down is the pixel itself.
        let at = (v * f64::from(c.h)) as usize * wide + (u * f64::from(c.w)) as usize;
        let brick = cover(iu, c.du) * cover(iv, c.dv);
        // It is there from the start: the wall does not grow.
        (0.0, shaded[at] * brick / MOST_LIT)
    });
    super::super::scratch::give_layer(Arc::new(shaded));
    wall
}

/// The wall at time `t`. It dips a little between the beats of the music.
pub(super) fn draw(t: f64, c: Canvas, color: [f32; 4], pulse: AudioPulse) -> Frame {
    let wall = WALL.get(&c, lay);
    let gain = f64::from(pulse.softened().pump());
    c.shade(color, move |x, y| {
        let lit = wall.lit((y * c.w + x) as usize, 0.0, 0.0) * MOST_LIT;
        if lit <= 0.0 {
            return 0.0;
        }
        let (u, v) = c.uv(x, y);
        let (row, col, _, _) = cell(u, v);
        let breathe = (t * BREATH - (col + row * 0.5) * 0.6)
            .sin()
            .mul_add(0.35, 0.6);
        (breathe * lit).min(BRIGHTEST) * gain
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::super::super::helpers::rises::{hostile, most_rises, RATE};
    use super::super::super::{render_live, render_sized};
    use super::*;
    use lumap_core::project::GeneratorKind;

    const WHITE: [f32; 4] = [1.0; 4];
    const KIND: GeneratorKind = GeneratorKind::Bricks;

    /// The mean light of twenty points along the middle half of the line from `a` to `b`, both
    /// `0..1` across and down.
    fn along(f: &Frame, a: (f64, f64), b: (f64, f64)) -> f64 {
        let sum: f64 = (0..20)
            .map(|i| {
                let k = 0.25 + 0.5 * (f64::from(i) + 0.5) / 20.0;
                let at = |a: f64, b: f64, size: u32| ((a + (b - a) * k) * f64::from(size)) as i64;
                f64::from(f.pixel(at(a.0, b.0, f.width), at(a.1, b.1, f.height))[0])
            })
            .sum();
        sum / 20.0
    }

    #[test]
    fn a_brick_stands_proud_and_is_lit_from_the_upper_left_on_any_shape() {
        for (w, h) in [(256, 256), (181, 362), (512, 128)] {
            let c = Canvas::new(w, h);
            let f = render_sized(KIND, 0.9, WHITE, w, h);
            // The second whole brick of the third course, and half way up its rounded edge.
            let (left, right) = (1.05 / 4.0, 2.0 / 4.0);
            let (top, bottom) = (2.1 / 8.0, 3.0 / 8.0);
            let (du, dv) = (0.01 / c.ax, 0.01 / c.ay);
            let middle = f64::midpoint(top, bottom);
            let face = along(&f, (left, middle), (right, middle));
            let above = along(&f, (left, top + dv), (right, top + dv));
            let below = along(&f, (left, bottom - dv), (right, bottom - dv));
            let before = along(&f, (left + du, top), (left + du, bottom));
            let after = along(&f, (right - du, top), (right - du, bottom));
            let all = format!("{w}x{h}: {face} {above} {below} {before} {after}");
            assert!(face > 100.0, "{all}");
            assert!(above > 1.08 * face && before > 1.08 * face, "{all}");
            assert!(below < 0.75 * face && after < 0.75 * face, "{all}");
        }
    }

    #[test]
    fn a_brick_is_never_pure_white_and_its_face_is_as_bright_as_ever() {
        let mut brightest = 0;
        for i in 0..20 {
            let f = render_sized(KIND, f64::from(i) * 0.25, WHITE, 128, 128);
            let most = f.rgba.chunks_exact(4).map(|p| p[0]).max().unwrap();
            assert!(most <= 243, "{most}");
            brightest = brightest.max(most);
        }
        assert!(brightest >= 240, "{brightest}");
    }

    #[test]
    fn it_breathes_softly_with_the_music() {
        let sum = |f: &Frame| f.rgba.chunks_exact(4).map(|p| f64::from(p[0])).sum::<f64>();
        let on_beat = AudioPulse {
            env: 0.8,
            bass: 0.6,
            beat_phase: 0.0,
            beat_hit: 1.0,
        };
        let between = AudioPulse {
            beat_phase: 0.5,
            beat_hit: 0.0,
            ..on_beat
        };
        let still = render_sized(KIND, 1.0, WHITE, 64, 64);
        assert_eq!(render_live(KIND, 1.0, WHITE, 64, 64, on_beat), still);
        let dipped = render_live(KIND, 1.0, WHITE, 64, 64, between);
        assert!(sum(&dipped) < 0.98 * sum(&still));
        assert!(sum(&dipped) > 0.94 * sum(&still));
    }

    #[test]
    fn no_place_brightens_more_than_twice_a_second_whatever_the_speed_and_the_music() {
        for speed in [10.0, -10.0, 3.0] {
            for loud in [false, true] {
                let n = most_rises(|i| {
                    let pulse = if loud { hostile(i) } else { AudioPulse::QUIET };
                    let t = i as f64 / RATE as f64 * speed;
                    render_live(KIND, t, WHITE, 48, 48, pulse)
                });
                assert!((1..=2).contains(&n), "{n} at speed {speed}, music {loud}");
            }
        }
    }
}
