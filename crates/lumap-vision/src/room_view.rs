//! Designing on the room as the camera sees it.
//!
//! A room view is content laid out over the camera's picture of the room. Each projector shows
//! its share: a grid over its own pixels, each node carrying the camera position the scan says
//! that projector pixel lands on. Drawn as a mesh, the projector picks up exactly the part of
//! the camera's picture it lights, so one piece of content runs across every surface and every
//! projector.
//!
//! Along a depth step (the edge of something standing in front of the wall) two projector
//! pixels side by side land on places far apart in the camera's picture. A cell across that
//! gap would smear the content between them over the step, so such cells are left out: the
//! ones whose sides stretch more than [`STEP`] camera pixels past a usual cell's. Where the
//! scan found a step deeper than that ([`crate::depth::Steps`]) a jump may be shared by two
//! cells, or the scan may have filled in wall the camera never saw (its cells squeezed into a
//! sliver of the camera's picture), so there a cell is left out when it is out of shape at all:
//! stretched by half a step, or squeezed to under half a usual cell's area or side. A cell turned over
//! in the camera's picture (the filled-in map folding back) is always left out, and so is a
//! cell with a corner the scan only guessed ([`ProjectorMap::is_guessed`]: wall the camera
//! never saw, behind something or in the projector's shadow). Gaps the camera saw but whose
//! stripes it missed (gloss, blur) are filled between readings and kept.
//!
//! The scan's readings land on whole pixels, so each node takes the mean of the readings
//! around it that agree with it, and the content runs smooth instead of wobbling.
//!
//! The room's edges for room-view content come from the scan's photo with the projector dark
//! ([`edges`]), with the lit photo's edges and the room's depth steps laid over it
//! ([`blended_edges`]): a dark room's photo shows next to nothing by itself. A projector that
//! shows black still leaks light, so its own rectangle stands out in that photo; the edges
//! fade to nothing before it, as every room effect does ([`crate::reach`]).

use crate::correspondence::{Correspondence, ProjectorMap};
use crate::depth::{Steps, JUMP};
use crate::features::{blur, canny};
use crate::reach::Reach;
use crate::Gray;
use lumap_core::geom::Vec2;
use lumap_core::warp::WarpMesh;

/// A cell that straddles a depth jump of more than this many camera pixels is left out.
pub const STEP: f64 = 14.0;
/// Cells across the projector's width, about.
pub const CELLS_ACROSS: u32 = 96;

/// One projector's share of the room view.
#[derive(Debug, Clone, PartialEq)]
pub struct RoomMesh {
    /// Positions in the projector's normalised output space, texture coordinates in the
    /// camera's (`0..1` across its picture).
    pub mesh: WarpMesh,
    /// Cells drawn.
    pub cells: usize,
    /// Cells left out because they straddle a depth step.
    pub stepped: usize,
    /// Cells left out because the camera did not see a corner: no value there, or only a guess
    /// ([`ProjectorMap::is_guessed`]).
    pub unseen: usize,
}

/// The grid nodes along one side: `0, cell, 2 cell, …, size`.
fn nodes(size: u32, cell: u32) -> Vec<u32> {
    let mut v: Vec<u32> = (0..size).step_by(cell.max(1) as usize).collect();
    v.push(size);
    v
}

fn median(mut v: Vec<f64>) -> Option<f64> {
    if v.is_empty() {
        return None;
    }
    v.sort_by(f64::total_cmp);
    Some(v[v.len() / 2])
}

/// The camera position projector pixel `(x, y)` sees: a plane fitted to the readings within
/// `r` pixels of it that agree with its own (within `r + 2` camera pixels), read at the pixel.
/// `None` where it has no reading.
fn smoothed(map: &ProjectorMap, x: u32, y: u32, r: u32) -> Option<Vec2> {
    let own = map.get(x, y)?;
    // Normal equations of p = a + b dx + c dy, for both coordinates.
    let mut m = [[0.0f64; 3]; 3];
    let mut rhs = [[0.0f64; 3]; 2];
    for yy in y.saturating_sub(r)..=(y + r).min(map.proj_h - 1) {
        for xx in x.saturating_sub(r)..=(x + r).min(map.proj_w - 1) {
            let Some(p) = map.get(xx, yy) else { continue };
            if p.distance(own) > 2.0 + f64::from(r) {
                continue;
            }
            let row = [
                1.0,
                f64::from(xx) - f64::from(x),
                f64::from(yy) - f64::from(y),
            ];
            for i in 0..3 {
                for j in 0..3 {
                    m[i][j] += row[i] * row[j];
                }
                rhs[0][i] += row[i] * (p.x - own.x);
                rhs[1][i] += row[i] * (p.y - own.y);
            }
        }
    }
    let solve = |b: [f64; 3]| -> Option<f64> {
        let det = |m: &[[f64; 3]; 3]| {
            m[0][0] * (m[1][1] * m[2][2] - m[1][2] * m[2][1])
                - m[0][1] * (m[1][0] * m[2][2] - m[1][2] * m[2][0])
                + m[0][2] * (m[1][0] * m[2][1] - m[1][1] * m[2][0])
        };
        let d = det(&m);
        if d.abs() < 1e-9 {
            return None;
        }
        // Cramer's rule for the constant term: the fitted value at the pixel itself.
        let mut first = m;
        for (row, v) in first.iter_mut().zip(b) {
            row[0] = v;
        }
        Some(det(&first) / d)
    };
    match (solve(rhs[0]), solve(rhs[1])) {
        (Some(dx), Some(dy)) => Some(Vec2::new(own.x + dx, own.y + dy)),
        _ => Some(own),
    }
}

/// Builds a projector's share of the room view from its scan: `map` (projector pixel to camera
/// pixel), the steps found in its camera picture, and the camera picture's size.
pub fn mesh(map: &ProjectorMap, steps: &Steps, cam_w: u32, cam_h: u32) -> RoomMesh {
    let (pw, ph) = (map.proj_w.max(1), map.proj_h.max(1));
    let cell = pw.div_ceil(CELLS_ACROSS).max(2);
    let (xs, ys) = (nodes(pw, cell), nodes(ph, cell));
    let (nx, ny) = (xs.len(), ys.len());
    // The camera position each node sees.
    let cam: Vec<Option<Vec2>> = ys
        .iter()
        .flat_map(|&y| xs.iter().map(move |&x| (x, y)))
        .map(|(x, y)| smoothed(map, x.min(pw - 1), y.min(ph - 1), cell))
        .collect();
    let at = |i: usize, j: usize| cam[j * nx + i];
    let length = |a: Option<Vec2>, b: Option<Vec2>| Some(a?.distance(b?));
    // How long a cell's sides usually are in the camera's picture.
    let across = median(
        (0..ny)
            .flat_map(|j| (0..nx - 1).map(move |i| (i, j)))
            .filter_map(|(i, j)| length(at(i, j), at(i + 1, j)))
            .collect(),
    );
    let down = median(
        (0..ny - 1)
            .flat_map(|j| (0..nx).map(move |i| (i, j)))
            .filter_map(|(i, j)| length(at(i, j), at(i, j + 1)))
            .collect(),
    );
    // Projector pixels per camera pixel, to read the steps (measured in projector pixels).
    let scale = match across {
        Some(a) if a > 1e-9 => f64::from(cell) / a,
        _ => 1.0,
    };
    let (across, down) = (across.unwrap_or(0.0), down.unwrap_or(0.0));
    // A usual cell's area in the camera's picture, and which way round it is: a camera that
    // sees the projection mirrored turns every cell over.
    let areas: Vec<f64> = (0..ny - 1)
        .flat_map(|j| (0..nx - 1).map(move |i| (i, j)))
        .filter_map(|(i, j)| {
            let (a, b, c, d) = (at(i, j)?, at(i + 1, j)?, at(i + 1, j + 1)?, at(i, j + 1)?);
            Some((c - a).cross(d - b) / 2.0)
        })
        .collect();
    let typical = median(areas).unwrap_or(0.0);
    let (sign, usual) = (if typical < 0.0 { -1.0 } else { 1.0 }, typical.abs());
    let deep = |p: Vec2| steps.at(p).is_some_and(|j| f64::from(j) / scale > STEP);
    let mut out = RoomMesh {
        mesh: WarpMesh {
            positions: Vec::new(),
            texcoords: Vec::new(),
            indices: Vec::new(),
        },
        cells: 0,
        stepped: 0,
        unseen: 0,
    };
    let (fw, fh) = (f64::from(pw), f64::from(ph));
    let (cw, ch) = (f64::from(cam_w.max(1)), f64::from(cam_h.max(1)));
    for j in 0..ny - 1 {
        for i in 0..nx - 1 {
            let corners = [at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1)];
            let places = [(i, j), (i + 1, j), (i + 1, j + 1), (i, j + 1)];
            let guessed = places
                .iter()
                .any(|&(pi, pj)| map.is_guessed(xs[pi].min(pw - 1), ys[pj].min(ph - 1)));
            let [Some(a), Some(b), Some(c), Some(d)] = corners else {
                out.unseen += 1;
                continue;
            };
            let stretch = [
                a.distance(b) - across,
                d.distance(c) - across,
                a.distance(d) - down,
                b.distance(c) - down,
            ]
            .into_iter()
            .fold(f64::NEG_INFINITY, f64::max);
            // The cell's area in the camera's picture, signed the way a usual cell's is.
            let area = ((c - a).cross(d - b) / 2.0) * sign;
            let shortest = [a.distance(b) / across, d.distance(c) / across]
                .into_iter()
                .chain([a.distance(d) / down, b.distance(c) / down])
                .fold(f64::INFINITY, f64::min);
            let out_of_shape = stretch > STEP / 2.0 || area < usual / 2.0 || shortest < 0.5;
            let middle = (a + b + c + d).scale(0.25);
            let on_step = || [a, b, c, d, middle].into_iter().any(deep);
            if stretch > STEP || area <= 0.0 || (out_of_shape && on_step()) {
                out.stepped += 1;
                continue;
            }
            // Wall the camera never saw: the scan only guessed where it lands.
            if guessed {
                out.unseen += 1;
                continue;
            }
            let base = out.mesh.positions.len() as u32;
            for ((pi, pj), q) in places.into_iter().zip([a, b, c, d]) {
                out.mesh
                    .positions
                    .push(Vec2::new(f64::from(xs[pi]) / fw, f64::from(ys[pj]) / fh));
                out.mesh.texcoords.push([q.x / cw, q.y / ch, 1.0]);
            }
            out.mesh
                .indices
                .extend([base, base + 1, base + 2, base, base + 2, base + 3]);
            out.cells += 1;
        }
    }
    out
}

/// The room's edges in the scan's photo with the projector dark: how strongly each camera
/// pixel is on an edge, 0 to 255, lines about three pixels wide with soft sides.
pub fn edges(black: &Gray) -> Gray {
    if !black.is_consistent() || black.data.is_empty() {
        return Gray::new(black.width, black.height);
    }
    // A dark photo uses a sliver of the range: stretch it, but never so far that the noise of a
    // photo with nothing in it turns into edges.
    let mut sorted = black.data.clone();
    sorted.sort_unstable();
    let pick = |q: f64| f64::from(sorted[((sorted.len() - 1) as f64 * q) as usize]);
    let (lo, hi) = (pick(0.02), pick(0.98));
    let range = (hi - lo).max(24.0);
    let stretched = Gray::from_fn(black.width, black.height, |x, y| {
        ((f64::from(black.get(x, y)) - lo) / range * 255.0).clamp(0.0, 255.0) as u8
    });
    let thin = canny(&blur(&stretched, 1.5), 30.0, 80.0);
    // Widen each one-pixel line: full on the line, less beside it.
    Gray::from_fn(black.width, black.height, |x, y| {
        let mut best = 0u8;
        for dy in -2i64..=2 {
            for dx in -2i64..=2 {
                if thin.at(i64::from(x) + dx, i64::from(y) + dy) == 0 {
                    continue;
                }
                let v = match dx.abs().max(dy.abs()) {
                    0 => 255,
                    1 => 170,
                    _ => 60,
                };
                best = best.max(v);
            }
        }
        best
    })
}

/// What [`edges`] finds in the dark photo, faded to nothing before the border of the light the
/// projector leaks when it shows black. `reach` is [`Reach::in_photo`]; one of another size
/// than the photo fades nothing.
#[must_use]
pub fn room_edges(black: &Gray, reach: &Reach) -> Gray {
    let mut out = edges(black);
    fade(&mut out, reach);
    out
}

/// Takes `lines` down by the fade of `reach`, when it is of their size.
fn fade(lines: &mut Gray, reach: &Reach) {
    if (reach.width, reach.height) == (lines.width, lines.height) {
        for (v, f) in lines.data.iter_mut().zip(&reach.fade.data) {
            *v = (f32::from(*v) * f).round() as u8;
        }
    }
}

/// How many spots in from each side of a step's band its middle starts. The planes compared
/// lie three spots apart, so the band around a step is about six spots wide; what is left two
/// spots in from every side of it lies along the step itself.
const CREST: i64 = 2;
/// How strongly the middle of a step lights: as much as the soft side of a line.
const STEP_LIGHT: u8 = 170;

/// The room's edges for a projector to light, in the camera's picture: what [`edges`] finds in
/// the photo with the projector dark, with what the scan knows besides laid over it. A dark
/// room's photo shows next to nothing, so the edges found in the lit photo count too (`lit`: a
/// thin edge map in projector pixels, reached through `corr`; left out when it is not the
/// size `corr` maps to), and so do the places where the room steps back (`steps`), which are
/// edges even where a white box stands in front of a white wall and no photo shows a line.
/// All of it fades to nothing before the border of the projector's light, which is no edge.
pub fn blended_edges(black: &Gray, lit: &Gray, corr: &Correspondence, steps: &Steps) -> Gray {
    let mut out = edges(black);
    let crest = crests(steps);
    let spacing = steps.spacing.max(1);
    let fits = lit.is_consistent() && (lit.width, lit.height) == (corr.proj_w, corr.proj_h);
    for y in 0..out.height {
        for x in 0..out.width {
            let mut v = out.get(x, y);
            if fits {
                if let Some(p) = corr.get(x, y) {
                    v = v.max(beside(lit, p));
                }
            }
            let (cx, cy) = ((x / spacing) as usize, (y / spacing) as usize);
            if cx < steps.size.0 && crest.get(cy * steps.size.0 + cx) == Some(&true) {
                v = v.max(STEP_LIGHT);
            }
            out.set(x, y, v);
        }
    }
    fade(&mut out, &Reach::in_photo(corr));
    out
}

/// How strongly a thin edge map lights the point `p` of it: full on a line, less beside it.
fn beside(thin: &Gray, p: Vec2) -> u8 {
    if !p.is_finite() {
        return 0;
    }
    let (px, py) = (p.x.floor() as i64, p.y.floor() as i64);
    let mut best = 0u8;
    for dy in -2i64..=2 {
        for dx in -2i64..=2 {
            let (x, y) = (px + dx, py + dy);
            let inside =
                x >= 0 && y >= 0 && x < i64::from(thin.width) && y < i64::from(thin.height);
            if !inside || thin.at(x, y) == 0 {
                continue;
            }
            best = best.max(match dx.abs().max(dy.abs()) {
                0 => 255,
                1 => 170,
                _ => 60,
            });
        }
    }
    best
}

/// The spots in the middle of each step's band: those with a step at every spot within
/// [`CREST`] of them. Empty when the scan kept no steps.
fn crests(steps: &Steps) -> Vec<bool> {
    let (w, h) = (steps.size.0 as i64, steps.size.1 as i64);
    if w == 0 || h == 0 || steps.jump.len() != steps.size.0 * steps.size.1 {
        return Vec::new();
    }
    let step = |x: i64, y: i64| {
        x >= 0
            && y >= 0
            && x < w
            && y < h
            && steps.jump[(y * w + x) as usize].is_some_and(|j| f64::from(j) >= JUMP)
    };
    (0..h)
        .flat_map(|y| (0..w).map(move |x| (x, y)))
        .map(|(x, y)| (-CREST..=CREST).all(|dy| (-CREST..=CREST).all(|dx| step(x + dx, y + dy))))
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::correspondence::Correspondence;
    use crate::depth;

    /// A 1:1 camera-to-projector room over 192 by 108 projector pixels and a 96 by 54 camera
    /// (two projector pixels per camera pixel), with a box over camera x 30..60, y 15..40
    /// that the projector lights `shift` projector pixels right of the wall behind it.
    fn room(shift: f64) -> (Correspondence, ProjectorMap) {
        let (cw, ch) = (96u32, 54u32);
        let proj = (0..ch)
            .flat_map(|y| (0..cw).map(move |x| (x, y)))
            .map(|(x, y)| {
                let on_box = (30..60).contains(&x) && (15..40).contains(&y);
                let s = if on_box { shift } else { 0.0 };
                [
                    (2.0 * (f64::from(x) + 0.5) + s) as f32,
                    (2.0 * (f64::from(y) + 0.5)) as f32,
                ]
            })
            .collect();
        let corr = Correspondence {
            cam_w: cw,
            cam_h: ch,
            proj_w: 192,
            proj_h: 108,
            proj,
            confidence: vec![200; (cw * ch) as usize],
            band: Vec::new(),
        };
        let map = corr.invert();
        (corr, map)
    }

    #[test]
    fn a_flat_wall_is_one_unbroken_grid_onto_the_camera_picture() {
        let (corr, map) = room(0.0);
        let found = mesh(&map, &depth::steps(&corr), 96, 54);
        assert_eq!(found.stepped, 0, "{found:?}");
        assert_eq!(found.unseen, 0);
        assert_eq!(found.cells, 96 * 54);
        assert!(found.mesh.is_well_formed());
        assert_eq!(found.mesh.triangle_count(), 2 * found.cells);
        // Projector pixel (100, 50) is camera (50, 25).
        let k = found
            .mesh
            .positions
            .iter()
            .position(|p| p.distance(Vec2::new(100.0 / 192.0, 50.0 / 108.0)) < 1e-9)
            .unwrap_or_else(|| unreachable!());
        let t = found.mesh.texcoords[k];
        assert!(
            (t[0] - 50.0 / 96.0).abs() < 0.01 && (t[1] - 25.0 / 54.0).abs() < 0.01,
            "{t:?}"
        );
    }

    #[test]
    fn cells_across_a_deep_step_are_left_out_and_a_shallow_one_is_kept() {
        let (corr, map) = room(60.0);
        let deep = mesh(&map, &depth::steps(&corr), 96, 54);
        assert!(deep.stepped > 10, "{deep:?}");
        assert!(deep.mesh.is_well_formed());
        // No cell drawn spans the gap: every triangle's camera corners stay close together.
        for tri in deep.mesh.indices.chunks_exact(3) {
            let p = |k: u32| {
                let t = deep.mesh.texcoords[k as usize];
                Vec2::new(t[0] * 96.0, t[1] * 54.0)
            };
            let (a, b, c) = (p(tri[0]), p(tri[1]), p(tri[2]));
            let widest = a.distance(b).max(b.distance(c)).max(a.distance(c));
            assert!(widest < 2.0 + STEP, "{widest}");
        }
        let (corr, map) = room(6.0);
        let shallow = mesh(&map, &depth::steps(&corr), 96, 54);
        assert_eq!(shallow.stepped, 0, "{shallow:?}");
    }

    #[test]
    fn what_the_camera_missed_is_left_out() {
        let (corr, mut map) = room(0.0);
        for p in map.cam.iter_mut().take(192 * 20) {
            *p = [f32::NAN; 2];
        }
        let found = mesh(&map, &depth::steps(&corr), 96, 54);
        assert!(found.unseen >= 96 * 10, "{found:?}");
        assert!(found.cells > 0);
        let empty = ProjectorMap {
            proj_w: 4,
            proj_h: 4,
            cam: vec![[f32::NAN; 2]; 16],
            filled: Vec::new(),
            guessed: Vec::new(),
        };
        let none = mesh(&empty, &depth::steps(&corr), 96, 54);
        assert_eq!(none.cells, 0);
        assert!(none.mesh.indices.is_empty());
    }

    #[test]
    fn wall_hidden_behind_the_box_is_left_out_not_guessed_at() {
        let (corr, map) = room(60.0);
        assert!(!map.guessed.is_empty(), "the box hides some wall");
        let found = mesh(&map, &depth::steps(&corr), 96, 54);
        assert!(found.unseen > 0, "{found:?}");
        // No drawn cell has a corner the camera never saw.
        for p in &found.mesh.positions {
            let (x, y) = ((p.x * 192.0).round() as u32, (p.y * 108.0).round() as u32);
            assert!(!map.is_guessed(x.min(191), y.min(107)), "({x}, {y})");
        }
        // A flat wall hides nothing.
        let (_, flat) = room(0.0);
        assert!(flat.guessed.is_empty());
    }

    #[test]
    fn edges_follow_what_stands_out_in_the_dark_photo() {
        // A dim room: a lighter box on a darker wall.
        let black = Gray::from_fn(120, 80, |x, y| {
            if (40..80).contains(&x) && (20..60).contains(&y) {
                40
            } else {
                12
            }
        });
        let e = edges(&black);
        assert_eq!((e.width, e.height), (120, 80));
        assert!(e.get(40, 40) > 100 || e.get(39, 40) > 100, "left side");
        assert_eq!(e.get(60, 40), 0, "the box's face");
        assert_eq!(e.get(10, 10), 0, "the wall");
        // Nothing to see is no edges, not stretched noise.
        let noise = Gray::from_fn(120, 80, |x, y| ((x * 7 + y * 13) % 5) as u8);
        assert!(edges(&noise).data.iter().all(|&v| v == 0));
        assert!(edges(&Gray::new(0, 0)).data.is_empty());
    }

    #[test]
    fn the_lit_photo_and_the_steps_show_edges_a_dark_photo_misses() {
        // A dark room: the photo with the projector dark shows nothing at all.
        let black = Gray::from_fn(96, 54, |_, _| 10);
        assert!(edges(&black).data.iter().all(|&v| v == 0));
        let (corr, _) = room(0.0);
        let none = Steps {
            spacing: 6,
            size: (0, 0),
            jump: Vec::new(),
        };
        // The lit photo found a line down projector column 101: camera column 50.
        let mut lit = Gray::new(192, 108);
        for y in 0..108 {
            lit.set(101, y, 255);
        }
        let e = blended_edges(&black, &lit, &corr, &none);
        assert_eq!((e.width, e.height), (96, 54));
        assert_eq!(e.get(50, 20), 255, "on the line");
        assert_eq!((e.get(49, 20), e.get(51, 20)), (60, 60), "beside it");
        assert_eq!((e.get(47, 20), e.get(10, 20)), (0, 0), "the wall");
        // A white box in front of a white wall: no line in any photo, but the room steps
        // back in a band six spots wide down its side, and the middle of the band lights.
        let mut jump = vec![None; 16 * 9];
        for y in 0..9 {
            for x in 5..=10 {
                jump[y * 16 + x] = Some(20.0);
            }
        }
        let steps = Steps {
            spacing: 6,
            size: (16, 9),
            jump,
        };
        let e = blended_edges(&black, &Gray::new(192, 108), &corr, &steps);
        assert_eq!((e.get(45, 20), e.get(53, 41)), (170, 170), "spots 7 and 8");
        assert_eq!((e.get(41, 20), e.get(54, 20)), (0, 0), "the band's sides");
        assert_eq!((e.get(45, 11), e.get(45, 42)), (0, 0), "the band's ends");
        // Everything together is the strongest of each.
        let both = blended_edges(&black, &lit, &corr, &steps);
        assert_eq!((both.get(50, 20), both.get(45, 20)), (255, 170));
        // A lit photo of another size than the scan maps to is left out, not misread.
        let odd = blended_edges(&black, &Gray::from_fn(10, 10, |_, _| 255), &corr, &none);
        assert!(odd.data.iter().all(|&v| v == 0));
        assert!(blended_edges(&Gray::new(0, 0), &lit, &corr, &none)
            .data
            .is_empty());
    }
}
