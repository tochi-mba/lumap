//! View-independent optical illusions that hold their effect from anywhere in the room.
//! Contrast is capped and motion stays smooth (< 3 flashes/s) for comfortable wall viewing:
//! nothing in them pops on or off, every hard edge is one pixel soft, and what loops comes
//! round with no jump.

use super::canvas::{cover, Canvas};
use super::hash;
use crate::Frame;
use lumap_core::project::{
    GeneratorKind, BARBER_STRIPES_PER_SECOND, SHAFT_FRAMES_PER_SECOND, WATERFALL_RADIANS_PER_SECOND,
};
use std::f64::consts::TAU;
use std::sync::Arc;

const WHITE: [f64; 3] = [0.92, 0.91, 0.88];
const PERI: [f64; 3] = [0.47, 0.55, 1.00];
const AMBER: [f64; 3] = [1.00, 0.69, 0.33];
const ROSE: [f64; 3] = [0.93, 0.54, 0.66];

fn smooth(e0: f64, e1: f64, x: f64) -> f64 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// One colour blended towards another: all `a` at 0, all `b` at 1.
fn mix(a: [f64; 3], b: [f64; 3], t: f64) -> [f64; 3] {
    [
        a[0] + (b[0] - a[0]) * t,
        a[1] + (b[1] - a[1]) * t,
        a[2] + (b[2] - a[2]) * t,
    ]
}

/// Stripes of 0 and 1, each 1 wide along `g`, the first (from 0 to 1) a 0. `px` is one pixel
/// in the same measure: the edge between two stripes is that soft, not a step.
fn stripes(g: f64, px: f64) -> f64 {
    let cell = g.floor();
    let into = g - cell;
    let inside = cover(into.min(1.0 - into), px);
    if (cell as i64).rem_euclid(2) == 0 {
        1.0 - inside
    } else {
        inside
    }
}

/// How far along its row the tiles of row `row` of the cafe wall are pushed at time `t`, in
/// shares of the picture's width. A tile is a quarter of the width. Neighbouring rows are
/// pushed opposite ways, and are always between a seventh and six sevenths of a tile apart:
/// never in line (when the wall is plain stripes and the illusion is gone) and never a whole
/// tile apart (a chequerboard), so the mortar lines always look as if they slope.
fn cafe_shift(row: f64, t: f64) -> f64 {
    let dir = if row as i64 % 2 == 0 { 1.0 } else { -1.0 };
    dir * (0.0625 + 0.045 * (t * 1.3).sin())
}

/// How much of each of the ten discs of the lilac chaser is there at time `t`. The gap goes
/// round the ring in four seconds; a disc fades out as the gap reaches it and back in as it
/// leaves, so nothing blinks.
fn lilac_discs(t: f64) -> [f64; 10] {
    let gap = (t * 2.5).rem_euclid(10.0);
    std::array::from_fn(|k| {
        let from_gap = ((gap - (k as f64 + 0.5) + 5.0).rem_euclid(10.0) - 5.0).abs();
        smooth(0.3, 0.7, from_gap)
    })
}

/// How far the water of the waterfall has run by time `t`. It runs for nine seconds and holds
/// still for three, then runs on from where it stopped: it never jumps back.
fn waterfall_flow(t: f64) -> f64 {
    (t / 12.0).floor() * 9.0 + t.rem_euclid(12.0).min(9.0)
}

/// How much of the waterfall's amber dot is there at time `t`: it fades in as the water stops,
/// stays while it is still, and fades out before the water runs again.
fn waterfall_dot(t: f64) -> f64 {
    let held = t.rem_euclid(12.0);
    smooth(9.0, 9.4, held) * (1.0 - smooth(11.6, 12.0, held))
}

/// Draws a round dot, a pixel soft at its edge, into `dots` (a picture `wide` pixels across,
/// row by row): `at` is its middle and `radius` its size, in pixels. Where dots overlap the
/// brighter shows.
fn stamp(dots: &mut [[f64; 3]], wide: i64, at: (f64, f64), radius: f64, col: [f64; 3]) {
    let tall = dots.len() as i64 / wide;
    let reach = radius.ceil() as i64 + 1;
    let (px, py) = (at.0.floor() as i64, at.1.floor() as i64);
    for y in (py - reach).max(0)..=(py + reach).min(tall - 1) {
        for x in (px - reach).max(0)..=(px + reach).min(wide - 1) {
            let away = (x as f64 + 0.5 - at.0).hypot(y as f64 + 0.5 - at.1);
            let disc = cover(radius - away, 1.0);
            if disc > 0.0 {
                let slot = &mut dots[(y * wide + x) as usize];
                for (part, lit) in slot.iter_mut().zip(col) {
                    *part = part.max(lit * disc);
                }
            }
        }
    }
}

/// The dots of the kinetic column at time `t`, as a picture of `c`'s size, row by row.
fn column_dots(t: f64, c: &Canvas) -> Vec<[f64; 3]> {
    let mut dots = c.dots();
    // A dot is 0.0125 of the picture's short side in radius, and never under a pixel.
    let radius = (0.0125 / c.px).max(1.0);
    for i in 0..320 {
        let k = i64::from(i);
        let ang = hash(k, 71, 1) * TAU + t * 0.9;
        let at = (
            (0.5 + ang.sin() * 0.36) * f64::from(c.w),
            ((hash(k, 73, 2) - 0.5) * 0.84 + 0.5) * f64::from(c.h),
        );
        // Bright and blue coming round the front, dim and amber going round the back, and
        // turning from the one to the other as it passes the edge of the column.
        let front = smooth(-0.15, 0.15, ang.cos());
        let col = mix(
            AMBER.map(|part| part * 0.58),
            PERI.map(|part| part * 0.95),
            front,
        );
        stamp(&mut dots, i64::from(c.w), at, radius, col);
    }
    dots
}

#[allow(clippy::too_many_lines)]
pub(super) fn render(kind: GeneratorKind, t: f64, c: Canvas, color: [f32; 4]) -> Option<Frame> {
    let frame = match kind {
        GeneratorKind::CafeWall => c.paint(color, move |x, y| {
            let (u, v) = c.uv(x, y);
            let rows = 8.0;
            let gv = v * rows;
            let row = gv.floor();
            let fv = gv - row;
            // The tiles of a row: black and white, a pixel soft where they meet.
            let tiles = |row: f64| 0.92 * stripes((u + cafe_shift(row, t)) * 4.0, 4.0 * c.du);
            // Grey mortar along the top of each row. A pixel that straddles one of its edges
            // is part mortar and part the tile on the other side of that edge.
            let pixel = rows * c.dv;
            let lvl = if fv < 0.08 {
                let (inside, beyond) = if fv < 0.04 {
                    (fv, row - 1.0)
                } else {
                    (0.08 - fv, row)
                };
                let mortar = cover(inside, pixel);
                0.5 * mortar + tiles(beyond) * (1.0 - mortar)
            } else {
                let tile = cover((fv - 0.08).min(1.0 - fv), pixel);
                tiles(row) * tile + 0.5 * (1.0 - tile)
            };
            [WHITE[0] * lvl, WHITE[1] * lvl, WHITE[2] * lvl]
        }),
        GeneratorKind::BarberPole => {
            // How far the stripes' phase moves from one pixel to the next, straight across
            // them: the least soft an edge may be.
            let pixel = (3.0 * c.du).hypot(6.0 * c.dv);
            let soft = 0.08_f64.max(pixel);
            c.paint(color, move |x, y| {
                let (u, v) = c.uv(x, y);
                let phase = (u * 3.0 + v * 6.0 + t * BARBER_STRIPES_PER_SECOND).rem_euclid(1.0);
                let lvl = smooth(0.5 - soft, 0.5 + soft, (phase - 0.5).abs() * 2.0);
                // A thin amber seam down one edge of every stripe.
                let off_seam = ((phase + 0.25).rem_euclid(1.0) - 0.5).abs();
                let seam = cover(0.04 - off_seam, pixel);
                mix(
                    PERI.map(|part| part * lvl),
                    AMBER.map(|part| part * 0.9),
                    seam,
                )
            })
        }
        GeneratorKind::InfiniteTunnel => {
            let inv_ln = 1.0 / 1.6_f64.ln();
            c.paint(color, move |x, y| {
                let (u, v) = c.uv(x, y);
                let du = ((u - 0.5) * 2.0).abs();
                let dv = ((v - 0.5) * 2.0).abs();
                let d = du.max(dv).max(1e-3);
                let z = d.ln() * inv_ln + t * SHAFT_FRAMES_PER_SECOND;
                let fz = z.rem_euclid(1.0);
                let ring = smooth(0.55, 0.75, fz) * (1.0 - smooth(0.90, 1.0, fz));
                let fog = (d * 1.6).clamp(0.0, 1.0);
                let col = if (z.floor() as i64).rem_euclid(2) == 0 {
                    PERI
                } else {
                    AMBER
                };
                col.map(|part| part * ring * fog)
            })
        }
        GeneratorKind::KineticColumn => {
            let dots = Arc::new(column_dots(t, &c));
            let wide = c.w as usize;
            let drawn = {
                let dots = Arc::clone(&dots);
                c.paint(color, move |x, y| dots[y as usize * wide + x as usize])
            };
            super::scratch::give_dots(dots);
            drawn
        }
        GeneratorKind::SteppingFeet => {
            // Both feet climb together; against the stripes they seem to take turns.
            let foot_v = 1.0 - (t * 0.14).rem_euclid(1.2) + 0.1;
            c.paint(color, move |x, y| {
                let (u, v) = c.uv(x, y);
                let stripe = 0.90 * stripes(v * 20.0, 20.0 * c.dv);
                let ground = [WHITE[0] * stripe, WHITE[1] * stripe, WHITE[2] * stripe];
                let tall = cover(0.085 - (v - foot_v).abs(), c.dv);
                let amber = tall * cover(0.13 - (u - 0.32).abs(), c.du);
                let blue = tall * cover(0.13 - (u - 0.68).abs(), c.du);
                mix(mix(ground, AMBER, amber), PERI, blue)
            })
        }
        GeneratorKind::LilacChaser => {
            let there = lilac_discs(t);
            // The ring of discs is round whatever the picture's shape.
            let discs: [(f64, f64, f64); 10] = std::array::from_fn(|k| {
                let a = TAU * (k as f64) / 10.0;
                (a.sin() * 0.33, -a.cos() * 0.33, there[k])
            });
            c.paint(color, move |x, y| {
                let (u, v) = c.uv(x, y);
                let (px, py) = c.sq(u, v);
                let mut rgb = [0.27, 0.29, 0.36];
                for (cx, cy, there) in discs {
                    let d2 = (px - cx) * (px - cx) + (py - cy) * (py - cy);
                    if d2 > 0.06 {
                        continue;
                    }
                    rgb = mix(rgb, ROSE, there * (-d2 / (0.065 * 0.065)).exp());
                }
                // The cross to stare at.
                let arm = |along: f64, across: f64| {
                    cover(0.032 - along.abs(), c.px) * cover(0.008 - across.abs(), c.px)
                };
                mix(rgb, [0.08; 3], arm(px, py).max(arm(py, px)))
            })
        }
        GeneratorKind::Waterfall => {
            let flow = waterfall_flow(t);
            let dot = waterfall_dot(t);
            c.paint(color, move |x, y| {
                let (u, v) = c.uv(x, y);
                let wave = (v * 14.0 - flow * WATERFALL_RADIANS_PER_SECOND + 0.8 * (u * 6.0).sin())
                    .sin()
                    * 0.5
                    + 0.5;
                let lvl = wave.powf(1.5);
                let water = PERI.map(|part| part * 0.88 * lvl);
                // The dot to stare at while the water is still.
                let (px, py) = c.sq(u, v);
                mix(water, AMBER, dot * cover(0.035 - px.hypot(py), c.px))
            })
        }
        _ => return None,
    };
    Some(frame)
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    #[test]
    fn every_illusion_renders_and_honors_tint() {
        for kind in GeneratorKind::ALL
            .into_iter()
            .filter(|k| k.category() == lumap_core::project::GeneratorCategory::Illusions)
        {
            // Through the door every look is drawn by, so an illusion kept in another file
            // (the Library's folder) is held to the same.
            let f = super::super::render_sized(kind, 1.25, [1.0, 1.0, 1.0, 1.0], 48, 48);
            assert_eq!((f.width, f.height), (48, 48));
            assert!(f.rgba.chunks_exact(4).any(|p| p[0] > 40), "{kind:?}");
            let tinted = super::super::render_sized(kind, 1.25, [0.0, 1.0, 0.0, 0.5], 16, 16);
            assert!(tinted
                .rgba
                .chunks_exact(4)
                .all(|p| p[0] == 0 && p[3] == 128));
        }
    }

    #[test]
    fn stripes_are_a_pixel_soft_where_they_meet() {
        let px = 0.1;
        assert_eq!(stripes(0.5, px), 0.0);
        assert_eq!(stripes(1.5, px), 1.0);
        assert_eq!(stripes(2.5, px), 0.0);
        assert_eq!(stripes(-0.5, px), 1.0, "and on below nought");
        // Half and half on the edge, from either side.
        assert_eq!(stripes(1.0, px), 0.5);
        assert!((stripes(1.0 - 1e-9, px) - 0.5).abs() < 1e-6);
        let (before, after) = (stripes(0.98, px), stripes(1.02, px));
        assert!(before > 0.0 && before < 0.5 && after > 0.5 && after < 1.0);
        assert!((before + after - 1.0).abs() < 1e-12, "the same either side");
        assert_eq!(mix([0.0; 3], [1.0, 0.5, 0.0], 0.5), [0.5, 0.25, 0.0]);
    }

    #[test]
    fn the_rows_of_the_cafe_wall_are_never_in_line() {
        for i in 0..2000 {
            let t = f64::from(i) * 0.013;
            // How far apart two neighbouring rows are pushed, in tiles (a tile is 0.25).
            let apart = (cafe_shift(0.0, t) - cafe_shift(1.0, t)) / 0.25;
            assert!((0.1..0.9).contains(&apart), "{apart} of a tile at {t} s");
            assert_eq!(cafe_shift(2.0, t), cafe_shift(0.0, t));
            assert_eq!(cafe_shift(3.0, t), -cafe_shift(0.0, t));
        }
    }

    #[test]
    fn the_gap_in_the_lilac_chaser_goes_round_without_a_blink() {
        // One disc is gone at a time, its neighbours are whole, and the gap is on the first
        // disc at the start.
        let start = lilac_discs(0.2);
        assert_eq!(start[0], 0.0);
        assert!(start[1..].iter().all(|d| *d == 1.0), "{start:?}");
        // A fifth of a second on it is passing from the first to the second.
        let passing = lilac_discs(0.4);
        assert!((passing[0] - 0.5).abs() < 1e-9 && (passing[1] - 0.5).abs() < 1e-9);
        // Round the ring in 4 s, and nothing ever changes by much in a frame.
        for i in 0..2400 {
            let t = f64::from(i) / 60.0;
            let (now, next) = (lilac_discs(t), lilac_discs(t + 1.0 / 60.0));
            for k in 0..10 {
                assert!((now[k] - next[k]).abs() < 0.2, "disc {k} at {t} s");
            }
            assert!(
                now.iter().sum::<f64>() > 8.9,
                "never more than a disc's worth gone"
            );
            let again = lilac_discs(t + 4.0);
            assert!((0..10).all(|k| (now[k] - again[k]).abs() < 1e-9));
        }
        // Backwards in time it is still a ring with one gap.
        assert!(lilac_discs(-0.2).iter().sum::<f64>() < 9.5);
    }

    #[test]
    fn the_waterfall_never_runs_backwards() {
        let mut last = waterfall_flow(-30.0);
        for i in 1..6000 {
            let t = -30.0 + f64::from(i) * 0.01;
            let flow = waterfall_flow(t);
            assert!(flow >= last - 1e-9, "{flow} after {last} at {t} s");
            assert!(
                flow - last < 0.011,
                "and never jumps: {flow} after {last} at {t} s"
            );
            last = flow;
        }
        assert_eq!(waterfall_flow(5.0), 5.0);
        assert_eq!(waterfall_flow(10.0), 9.0, "still");
        assert_eq!(waterfall_flow(12.0), 9.0, "and on from where it stopped");
        assert_eq!(waterfall_flow(13.5), 10.5);
        // The dot is there only while the water is still, and comes and goes softly.
        assert_eq!(waterfall_dot(4.0), 0.0);
        assert_eq!(waterfall_dot(9.0), 0.0);
        assert_eq!(waterfall_dot(10.5), 1.0);
        assert_eq!(waterfall_dot(12.0), 0.0);
        assert!((waterfall_dot(9.2) - 0.5).abs() < 1e-9);
        assert!((waterfall_dot(11.8) - 0.5).abs() < 1e-9);
    }

    #[test]
    fn the_dots_of_the_column_are_round() {
        // One dot, in the middle of a pixel: whole in its middle, a pixel soft at its edge,
        // and dark in the corners of the box it would fill if it were a square.
        let mut dots = vec![[0.0_f64; 3]; 21 * 21];
        stamp(&mut dots, 21, (10.5, 10.5), 3.2, [1.0, 0.5, 0.25]);
        let at = |x: usize, y: usize| dots[y * 21 + x];
        assert_eq!(at(10, 10), [1.0, 0.5, 0.25]);
        assert_eq!(at(12, 10), [1.0, 0.5, 0.25]);
        let edge = at(13, 10)[0];
        assert!(edge > 0.5 && edge < 1.0, "{edge}");
        assert_eq!(at(7, 10), at(13, 10));
        assert_eq!(at(10, 13), at(13, 10));
        assert_eq!(at(14, 10), [0.0; 3]);
        assert_eq!(at(13, 13), [0.0; 3], "round, not square");
        assert_eq!(at(7, 7), [0.0; 3]);
        assert_eq!(dots.iter().filter(|d| d[0] > 0.0).count(), 45);
        // The brighter of two dots shows, and one off the picture is no trouble.
        stamp(&mut dots, 21, (10.5, 10.5), 3.2, [0.5, 1.0, 0.0]);
        assert_eq!(dots[10 * 21 + 10], [1.0, 1.0, 0.25]);
        stamp(&mut dots, 21, (0.2, 20.9), 3.2, [1.0; 3]);
        assert_eq!(dots[20 * 21], [1.0; 3]);
        stamp(&mut dots, 21, (-50.0, 300.0), 3.2, [1.0; 3]);

        // The column: nothing outside it, something in it, on a square canvas and a wide one.
        let dots = column_dots(0.0, &Canvas::new(256, 256));
        assert_eq!(dots.len(), 256 * 256);
        assert!((0..256).all(|y| dots[y * 256 + 20] == [0.0; 3]));
        assert!(dots.iter().filter(|d| d[2] > 0.0).count() > 3000);
        let dots = column_dots(1.0, &Canvas::new(200, 100));
        let rows: Vec<usize> = (0..100usize)
            .filter(|y| (0..200).any(|x| dots[y * 200 + x][0] > 0.0))
            .collect();
        let (top, bottom) = (rows[0], rows[rows.len() - 1]);
        assert!(
            top >= 6 && bottom <= 93,
            "inside the column: {top}..{bottom}"
        );
        assert!(bottom - top > 60, "and most of the way up it");
    }
}
