//! The second batch of generators: the ones the built-in looks are made of. Edge effects for
//! mapped boxes and frames, façade effects, nature and party. Every one is a pure function of
//! `t` at a given size so the oracle can test it, and keeps its per-frame setup (drop points,
//! stars, blocks) outside the per-pixel closure with no allocation inside it.

use super::{hash, tint_px, value_noise, Lattice};
use crate::Frame;
use lumap_core::project::GeneratorKind;
use std::f64::consts::{PI, TAU};
use std::sync::Arc;

/// The square of a star's radius, in the picture's own unit (its side is 1).
const STAR_REACH: f64 = 0.0002;

/// The stars of the night sky: where each is (`0..1` across and down), how fast it twinkles
/// and where in its twinkle it starts.
fn stars() -> [(f64, f64, f64, f64); 120] {
    std::array::from_fn(|i| {
        let k = i as i64;
        (
            hash(k, 21, 1),
            hash(k, 23, 2),
            0.5 + hash(k, 29, 3) * 3.0,
            hash(k, 31, 4) * TAU,
        )
    })
}

/// How bright the star at `(sx, sy)` makes the point `(u, v)` of a sky that has drifted
/// sideways by `drift`: `0` outside its disc, `1` in its middle. The sky wraps around
/// sideways.
fn starlight(u: f64, v: f64, sx: f64, sy: f64, drift: f64) -> f64 {
    let dx = ((u - sx - drift).rem_euclid(1.0) + 0.5).rem_euclid(1.0) - 0.5;
    let dy = v - sy;
    let d2 = dx * dx + dy * dy;
    if d2 < STAR_REACH {
        1.0 - d2 / STAR_REACH
    } else {
        0.0
    }
}

/// The brightness of every pixel of the night sky at time `t`, row by row. Each star is drawn
/// into the pixels around it. Asking every pixel about every star gives the same picture a
/// hundred times slower, and a look is drawn again on every frame of a show.
fn night_sky(t: f64, n: u32) -> Vec<f64> {
    let s = f64::from(n);
    let (side, last) = (n as usize, i64::from(n) - 1);
    let drift = t * 0.004;
    // How many pixels a star's disc reaches from the pixel its middle is in, and two to spare.
    let reach = (STAR_REACH.sqrt() * s).ceil() as i64 + 2;
    let mut sky = vec![0.0_f64; side * side];
    for (sx, sy, rate, phase) in stars() {
        let twinkle = (t * rate + phase).sin().mul_add(0.4, 0.6);
        let (cx, cy) = (((sx + drift).rem_euclid(1.0) * s) as i64, (sy * s) as i64);
        for y in (cy - reach).max(0)..=(cy + reach).min(last) {
            let v = (y as f64 + 0.5) / s;
            for across in -reach..=reach {
                let x = (cx + across).rem_euclid(i64::from(n));
                let u = (x as f64 + 0.5) / s;
                let slot = &mut sky[y as usize * side + x as usize];
                *slot = slot.max(starlight(u, v, sx, sy, drift) * twinkle);
            }
        }
    }
    sky
}

#[inline]
fn uv_at(x: u32, y: u32, s: f64) -> (f64, f64) {
    ((f64::from(x) + 0.5) / s, (f64::from(y) + 0.5) / s)
}

/// Renders one of the look generators, or `None` for a kind this module does not draw.
/// `color` tints each brightness value in `0..=1`.
// One short, self-contained arm per generator; splitting them up would only scatter them.
#[allow(clippy::too_many_lines)]
pub(super) fn render(kind: GeneratorKind, t: f64, n: u32, color: [f32; 4]) -> Option<Frame> {
    if let Some(frame) = super::scenes::render(kind, t, n, color) {
        return Some(frame);
    }
    if let Some(frame) = super::illusions::render(kind, t, n, color) {
        return Some(frame);
    }
    let s = f64::from(n);
    let frame = match kind {
        GeneratorKind::EdgeChase => {
            let head = (t * 1.2).rem_euclid(4.0);
            Frame::from_fn_shared(n, n, move |x, y| {
                let (u, v) = uv_at(x, y, s);
                let edge = u.min(v).min(1.0 - u).min(1.0 - v);
                if edge > 0.06 {
                    return tint_px(0.0, color);
                }
                // Position along the perimeter, 0..4, clockwise from the top-left corner.
                let along = if v <= u && v <= 1.0 - u {
                    u
                } else if u >= 1.0 - v && u >= v {
                    1.0 + v
                } else if v >= u {
                    2.0 + (1.0 - u)
                } else {
                    3.0 + (1.0 - v)
                };
                let behind = (head - along).rem_euclid(4.0);
                let glow = (1.0 - behind / 1.2).clamp(0.0, 1.0).powi(2);
                tint_px(0.08 + 0.92 * glow, color)
            })
        }
        GeneratorKind::Outline => {
            let width = 0.03 + 0.07 * (t * 1.5).sin().mul_add(0.5, 0.5);
            Frame::from_fn_shared(n, n, move |x, y| {
                let (u, v) = uv_at(x, y, s);
                let edge = u.min(v).min(1.0 - u).min(1.0 - v);
                let band = ((width - edge) / 0.015).clamp(0.0, 1.0);
                tint_px(0.04 + 0.96 * band, color)
            })
        }
        GeneratorKind::Scan => {
            let phase = (t * 0.5).rem_euclid(2.0);
            let horiz = phase < 1.0;
            let pos = if horiz { phase } else { phase - 1.0 };
            Frame::from_fn_shared(n, n, move |x, y| {
                let (u, v) = uv_at(x, y, s);
                let coord = if horiz { u } else { v };
                let d = (coord - pos).abs();
                let bar = (1.0 - d / 0.06).clamp(0.0, 1.0).powi(2);
                let trail = if coord < pos {
                    (1.0 - (pos - coord) / 0.35).clamp(0.0, 1.0) * 0.25
                } else {
                    0.0
                };
                tint_px(0.03 + bar + trail, color)
            })
        }
        GeneratorKind::Bricks => Frame::from_fn_shared(n, n, move |x, y| {
            let (u, v) = uv_at(x, y, s);
            let rows = 8.0;
            let row = (v * rows).floor();
            let offset = if row as i64 % 2 == 0 { 0.0 } else { 0.125 };
            let col = ((u + offset) * 4.0).floor();
            let (fu, fv) = (((u + offset) * 4.0).fract(), (v * rows).fract());
            let mortar = fu < 0.05 || fv < 0.1;
            let breathe = (t * 1.3 - (col + row * 0.5) * 0.6).sin().mul_add(0.35, 0.6);
            tint_px(if mortar { 0.03 } else { breathe }, color)
        }),
        GeneratorKind::Windows => {
            let lit: [f64; 30] = std::array::from_fn(|idx| {
                let col = (idx % 6) as i64;
                let row = (idx / 6) as i64;
                let clock = t * 0.25 + hash(col, row, 7) * 10.0;
                let lvl = value_noise(col as f64 * 3.1, row as f64 * 2.7, clock);
                ((lvl - 0.45) / 0.2).clamp(0.0, 1.0)
            });
            Frame::from_fn_shared(n, n, move |x, y| {
                let (u, v) = uv_at(x, y, s);
                let (cols, rows) = (6.0, 5.0);
                let (col, row) = ((u * cols) as usize, (v * rows) as usize);
                let (fu, fv) = ((u * cols).fract(), (v * rows).fract());
                let frame = !(0.15..0.85).contains(&fu) || !(0.15..0.85).contains(&fv);
                if frame {
                    return tint_px(0.02, color);
                }
                let v_lit = lit[row.min(4) * 6 + col.min(5)];
                let glass = 0.85 + 0.15 * (fv * PI).sin();
                tint_px(0.05 + 0.95 * v_lit * glass, color)
            })
        }
        GeneratorKind::Blocks => {
            let cols = 10u32;
            let cell = s / f64::from(cols);
            // The stack grows one block every 0.5 s and clears every 20 s; one falling block at a time.
            let cycle = (t * 2.0).rem_euclid(40.0);
            let landed = cycle.floor() as u32;
            let fall = cycle.fract();
            let mut heights = [0u32; 10];
            for i in 0..landed {
                let c = (hash(i64::from(i), 1, 3) * f64::from(cols)) as usize;
                heights[c.min(9)] += 1;
            }
            let falling_col = (hash(i64::from(landed), 1, 3) * f64::from(cols)) as u32;
            let land_row = heights[(falling_col as usize).min(9)];
            let fall_y = (f64::from(cols) - 1.0 - f64::from(land_row)) * fall;
            Frame::from_fn_shared(n, n, move |x, y| {
                let c = (f64::from(x) / cell) as u32;
                let r_from_bottom = ((s - f64::from(y) - 0.5) / cell) as u32;
                let fy = f64::from(y) / cell;
                let in_column = (f64::from(x) / cell).fract() > 0.08;
                let in_cell = in_column && (fy.fract() > 0.08);
                let stacked = r_from_bottom < heights[(c as usize).min(9)];
                // The falling block keeps its own gap so it reads as one block between rows.
                let into = fy - fall_y;
                let falling = c == falling_col && (0.08..1.0).contains(&into);
                let shade = 0.55 + 0.45 * hash(i64::from(c), i64::from(r_from_bottom), 5);
                tint_px(
                    if falling && in_column {
                        1.0
                    } else if !in_cell {
                        0.0
                    } else if stacked {
                        shade
                    } else {
                        0.02
                    },
                    color,
                )
            })
        }
        GeneratorKind::Wireframe => {
            // A unit cube rotated and projected; drawn as distance to its twelve edges.
            let (a, b) = (t * 0.7, t * 0.45);
            let (sa, ca, sb, cb) = (a.sin(), a.cos(), b.sin(), b.cos());
            let project = |p: [f64; 3]| {
                let (x, y, z) = (p[0], p[1], p[2]);
                let (x1, z1) = (x * ca - z * sa, x * sa + z * ca);
                let (y2, z2) = (y * cb - z1 * sb, y * sb + z1 * cb);
                let d = 3.2 + z2;
                (0.5 + 0.62 * x1 / d, 0.5 + 0.62 * y2 / d)
            };
            let corners: [[f64; 3]; 8] = [
                [-1.0, -1.0, -1.0],
                [1.0, -1.0, -1.0],
                [1.0, 1.0, -1.0],
                [-1.0, 1.0, -1.0],
                [-1.0, -1.0, 1.0],
                [1.0, -1.0, 1.0],
                [1.0, 1.0, 1.0],
                [-1.0, 1.0, 1.0],
            ];
            let pts: [(f64, f64); 8] = std::array::from_fn(|i| project(corners[i]));
            let edges: [(usize, usize); 12] = [
                (0, 1),
                (1, 2),
                (2, 3),
                (3, 0),
                (4, 5),
                (5, 6),
                (6, 7),
                (7, 4),
                (0, 4),
                (1, 5),
                (2, 6),
                (3, 7),
            ];
            Frame::from_fn_shared(n, n, move |x, y| {
                let (u, v) = uv_at(x, y, s);
                let mut best = f64::MAX;
                for (i, j) in edges {
                    let (ax, ay) = pts[i];
                    let (bx, by) = pts[j];
                    let (dx, dy) = (bx - ax, by - ay);
                    let len2 = dx * dx + dy * dy;
                    let tt = if len2 > 0.0 {
                        ((u - ax) * dx + (v - ay) * dy) / len2
                    } else {
                        0.0
                    }
                    .clamp(0.0, 1.0);
                    let (px, py) = (ax + dx * tt, ay + dy * tt);
                    best = best.min(((u - px).powi(2) + (v - py).powi(2)).sqrt());
                }
                tint_px(0.02 + 0.98 * (1.0 - best / 0.012).clamp(0.0, 1.0), color)
            })
        }
        GeneratorKind::Water => {
            let drops: [(f64, f64, f64); 6] = std::array::from_fn(|i| {
                let k = i as i64;
                (
                    0.15 + 0.7 * hash(k, 11, 1),
                    0.15 + 0.7 * hash(k, 13, 2),
                    hash(k, 17, 3) * 5.0,
                )
            });
            Frame::from_fn_shared(n, n, move |x, y| {
                let (u, v) = uv_at(x, y, s);
                let mut h = 0.0;
                for (cx, cy, phase) in drops {
                    let r = ((u - cx).powi(2) + (v - cy).powi(2)).sqrt();
                    h += (r * 40.0 - t * 3.0 - phase).sin() * (1.0 - r).clamp(0.0, 1.0)
                        / (1.0 + r * 6.0);
                }
                tint_px((h * 0.35 + 0.5).clamp(0.0, 1.0) * 0.9 + 0.05, color)
            })
        }
        GeneratorKind::Fire => {
            // The noise's lattice for this frame, hashed once (the same values as hashing it
            // at every pixel, at a fraction of the cost).
            let coarse = Arc::new(Lattice::over((0.0, 5.0), (t * 1.8, 2.5 + t * 1.8), t * 0.3));
            let fine = Arc::new(Lattice::over(
                (0.0, 11.0),
                (t * 3.5, 6.0 + t * 3.5),
                t * 0.6,
            ));
            Frame::from_fn_shared(n, n, move |x, y| {
                let (u, v) = uv_at(x, y, s);
                // Noise stretched upwards and scrolled up, so it reads as tongues of flame,
                // hottest at the bottom and burning out towards the top.
                let flame = coarse.noise(u * 5.0, v * 2.5 + t * 1.8, t * 0.3) * 0.7
                    + fine.noise(u * 11.0, v * 6.0 + t * 3.5, t * 0.6) * 0.3;
                let heat = (flame - (1.0 - v) * 1.2 + 0.45).clamp(0.0, 1.0);
                tint_px(heat * heat.sqrt(), color)
            })
        }
        GeneratorKind::Aurora => {
            let field = Arc::new(Lattice::over(
                (t * 0.15, 3.0 + t * 0.15),
                (0.0, 1.5),
                t * 0.1,
            ));
            Frame::from_fn_shared(n, n, move |x, y| {
                let (u, v) = uv_at(x, y, s);
                let curtain = field.noise(u * 3.0 + t * 0.15, v * 1.5, t * 0.1);
                let bands = (u * 20.0 + curtain * 8.0 + t * 0.4).sin().mul_add(0.5, 0.5);
                let fade = (1.0 - (v - 0.45).abs() * 1.6).clamp(0.0, 1.0);
                tint_px((0.02 + 1.8 * curtain * bands * fade).min(1.0), color)
            })
        }
        GeneratorKind::Stars => {
            let sky = Arc::new(night_sky(t, n));
            let side = n as usize;
            Frame::from_fn_shared(n, n, move |x, y| {
                tint_px(0.01 + 0.99 * sky[y as usize * side + x as usize], color)
            })
        }
        GeneratorKind::Disco => {
            let beat = (t * 2.0).floor() as i64;
            let fade = 1.0 - (t * 2.0).fract() * 0.5;
            Frame::from_fn_shared(n, n, move |x, y| {
                let (u, v) = uv_at(x, y, s);
                let (col, row) = ((u * 8.0).floor() as i64, (v * 8.0).floor() as i64);
                let on = hash(col, row, beat) > 0.55;
                let gap = (u * 8.0).fract() < 0.06 || (v * 8.0).fract() < 0.06;
                tint_px(
                    if gap {
                        0.0
                    } else if on {
                        fade
                    } else {
                        0.08
                    },
                    color,
                )
            })
        }
        GeneratorKind::Kaleidoscope => Frame::from_fn_shared(n, n, move |x, y| {
            let (u, v) = uv_at(x, y, s);
            let (dx, dy) = (u - 0.5, v - 0.5);
            let r = (dx * dx + dy * dy).sqrt();
            let wedge = TAU / 6.0;
            let mut angle = dy.atan2(dx).rem_euclid(wedge);
            if angle > wedge / 2.0 {
                angle = wedge - angle;
            }
            let (px, py) = (r * angle.cos(), r * angle.sin());
            let p = (px * 14.0 + t).sin()
                + (py * 11.0 - t * 1.4).sin()
                + ((px + py) * 9.0 + t * 0.6).sin();
            tint_px(
                p.mul_add(1.0 / 6.0, 0.5).clamp(0.0, 1.0) * (1.0 - r).clamp(0.0, 1.0),
                color,
            )
        }),
        GeneratorKind::Hearts => {
            // Fourteen hearts rising at their own pace, swaying a little, all beating together.
            let beat = (t * 1.1 * TAU).sin().max(0.0).powi(6) * 0.12;
            let hearts: [(f64, f64, f64); 14] = std::array::from_fn(|i| {
                let k = i as i64;
                let size = 0.045 + hash(k, 41, 1) * 0.05;
                let rise = 0.06 + hash(k, 43, 2) * 0.08;
                let phase = hash(k, 47, 3);
                let y = 1.15 - (t * rise + phase * 1.3).rem_euclid(1.3);
                let x = 0.08 + 0.84 * hash(k, 53, 4) + 0.04 * (t * 0.7 + phase * TAU).sin();
                (x, y, size * (1.0 + beat))
            });
            Frame::from_fn_shared(n, n, move |x, y| {
                let (u, v) = uv_at(x, y, s);
                let mut best: f64 = 0.0;
                for (cx, cy, size) in hearts {
                    // The heart curve (x² + y² − 1)³ − x²y³ ≤ 0, y pointing up.
                    let hx = (u - cx) / size;
                    let hy = -(v - cy) / size + 0.25;
                    if hx.abs() > 1.6 || hy.abs() > 1.8 {
                        continue;
                    }
                    let f = (hx * hx + hy * hy - 1.0).powi(3) - hx * hx * hy.powi(3);
                    let glow = if f <= 0.0 {
                        (0.75 + (-f / 0.4).min(1.0) * 0.25).min(1.0)
                    } else {
                        (1.0 - f / 0.5).clamp(0.0, 1.0) * 0.35
                    };
                    best = best.max(glow);
                }
                // A faint warm wash so the wall is never fully dark between hearts.
                tint_px(0.04 + 0.96 * best, color)
            })
        }
        _ => return None,
    };
    Some(frame)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn the_look_generators_render_and_the_first_batch_kinds_do_not() {
        for kind in GeneratorKind::ALL {
            let drawn = render(kind, 1.0, 24, [1.0; 4]);
            assert_eq!(
                drawn.is_some(),
                kind.category() != lumap_core::project::GeneratorCategory::Classic,
                "{kind:?}"
            );
            if let Some(f) = drawn {
                assert_eq!((f.width, f.height), (24, 24));
                assert!(
                    f.rgba.chunks_exact(4).any(|p| p[0] > 40),
                    "{kind:?} draws something"
                );
            }
        }
        // The edge chase lights the border and leaves the middle dark.
        let f = render(GeneratorKind::EdgeChase, 0.3, 64, [1.0; 4]).unwrap();
        assert!(f.pixel(32, 32)[0] < 10);
        assert!((0..64).any(|x| f.pixel(x, 1)[0] > 200));
    }

    /// The night sky the slow way: every pixel asks every star. On a real show this took a
    /// tenth of a second a frame and the whole show stuttered while the stars were out.
    fn every_pixel_asks_every_star(t: f64, n: u32) -> Vec<f64> {
        let s = f64::from(n);
        let drift = t * 0.004;
        let mut sky = Vec::new();
        for y in 0..n {
            for x in 0..n {
                let (u, v) = ((f64::from(x) + 0.5) / s, (f64::from(y) + 0.5) / s);
                let mut best: f64 = 0.0;
                for (sx, sy, rate, phase) in stars() {
                    let twinkle = (t * rate + phase).sin().mul_add(0.4, 0.6);
                    best = best.max(starlight(u, v, sx, sy, drift) * twinkle);
                }
                sky.push(best);
            }
        }
        sky
    }

    #[test]
    #[allow(clippy::float_cmp)]
    fn the_night_sky_drawn_star_by_star_is_the_same_picture() {
        // Small pictures, where a star's reach wraps right round; the size the show uses; and
        // times that drift the sky across the seam, backwards too.
        for n in [2, 3, 24, 64, 256] {
            for t in [0.0, 1.0, 37.5, 249.9, 612.3, -80.0, 12_345.6] {
                assert_eq!(
                    night_sky(t, n),
                    every_pixel_asks_every_star(t, n),
                    "size {n} at {t} s"
                );
            }
        }
        let sky = night_sky(1.0, 256);
        assert!(sky.iter().any(|v| *v > 0.5), "there are stars");
        assert!(
            sky.iter().filter(|v| **v == 0.0).count() > sky.len() / 2,
            "and most of the sky is dark"
        );
    }
}

/// Renders every look generator to `docs/images/looks/<kind>.png` at three moments side by
/// side, for the README, the website and tuning by eye. Ignored by default because it writes
/// into the repository: `cargo test -p lumap-sources -- --ignored render_look_previews`.
#[cfg(test)]
#[test]
#[ignore = "writes docs/images/looks; run on purpose after changing a generator"]
#[allow(clippy::unwrap_used)]
fn render_look_previews() {
    let out = std::path::PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("../../docs/images/looks");
    std::fs::create_dir_all(&out).unwrap();
    let size = 192u32;
    for kind in GeneratorKind::ALL {
        if kind.category() == lumap_core::project::GeneratorCategory::Classic {
            continue;
        }
        // Each preview in the colour of the first look that uses the generator.
        let color = lumap_core::looks::LOOKS
            .iter()
            .find(|l| l.kind == kind)
            .map_or([0.84, 1.0, 0.25, 1.0], |l| l.color);
        let shots: Vec<Frame> = [0.7, 2.3, 4.1]
            .iter()
            .map(|&t| super::render(kind, t, color, size))
            .collect();
        let mut img = image::RgbaImage::new(size * 3 + 8, size);
        for (i, f) in shots.iter().enumerate() {
            for y in 0..size {
                for x in 0..size {
                    let p = f.pixel(i64::from(x), i64::from(y));
                    img.put_pixel(x + i as u32 * (size + 4), y, image::Rgba(p));
                }
            }
        }
        let name = kind.label().to_lowercase().replace(' ', "-");
        img.save(out.join(format!("{name}.png"))).unwrap();
    }
}
