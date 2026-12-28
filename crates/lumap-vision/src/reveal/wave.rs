//! How a pulse spreads through a scanned room: how far each pixel of a projector's picture is
//! from where the pulse starts, measured along the pulse.
//!
//! On a bare wall that is the plain distance, so the front is a true circle on it. What stands
//! off the wall is met first, slows the pulse as it crosses, and so leaves a dent in the front
//! behind it that closes as the pulse comes round both sides.

use crate::room_fields::{Field, RoomFields};
use lumap_core::geom::{Homography, Vec2};

/// The pulse is worked out on a grid about this many cells wide: finer than the relief is.
const GRID: u32 = 320;
/// How many times slower the pulse crosses something fully off the wall, less one.
const SLOW: f32 = 1.4;
/// How much sooner what is fully off the wall is met, in room units (a picture's height).
const LEAD: f32 = 0.09;
/// The least relief worth bending a pulse for.
const FLAT: f32 = 0.03;

/// How far every pixel of `fields` is from `start` along the pulse, in room units. `to_room`
/// takes a pixel of the picture to the room's flat map, which is where `start` is; the start
/// may lie outside the picture (the pulse then comes in over its border).
pub(super) fn spread(fields: &RoomFields, to_room: &Homography, start: Vec2) -> Field {
    let (w, h) = (fields.width, fields.height);
    let far = |x: f64, y: f64| {
        to_room
            .map(Vec2::new(x, y))
            .filter(|p| p.is_finite())
            .map_or(f32::MAX, |p| p.distance(start) as f32)
    };
    let mut out = Field::from_fn(w, h, |x, y| far(f64::from(x) + 0.5, f64::from(y) + 0.5));
    if fields.relief.max() < FLAT || w < 8 || h < 8 {
        return out;
    }
    let late = lateness(fields, to_room, start);
    for y in 0..h {
        for x in 0..w {
            let i = y as usize * w as usize + x as usize;
            let relief = fields.relief.data[i].clamp(0.0, 1.0);
            let (gx, gy) = (
                (x as f32 + 0.5) * late.width as f32 / w as f32,
                (y as f32 + 0.5) * late.height as f32 / h as f32,
            );
            let d = out.data[i] + late.sample(gx, gy) * (1.0 - relief) - LEAD * relief;
            out.data[i] = d.max(0.0);
        }
    }
    out
}

/// How much later than over a bare wall the pulse reaches each cell of a coarse grid, in room
/// units. Both are worked out the same way, so the grid's own small error cancels out.
fn lateness(fields: &RoomFields, to_room: &Homography, start: Vec2) -> Field {
    let gw = fields.width.min(GRID);
    let gh = (fields.height * gw / fields.width.max(1)).max(2);
    let cell = f64::from(fields.width) / f64::from(gw);
    let slow: Vec<f32> = (0..gh)
        .flat_map(|y| (0..gw).map(move |x| (x, y)))
        .map(|(x, y)| {
            let at = |v: u32| ((f64::from(v) + 0.5) * cell) as f32;
            1.0 + SLOW * fields.relief.sample(at(x), at(y)).clamp(0.0, 1.0)
        })
        .collect();
    let from = to_room.unmap(start).map(|p| p * (1.0 / cell));
    let Some(from) = from.filter(|p| p.is_finite()) else {
        return Field::new(gw, gh);
    };
    // Room units to a cell, across the middle of the picture.
    let middle = f64::from(fields.height) / 2.0;
    let ends = [0.0, f64::from(fields.width)].map(|x| to_room.map(Vec2::new(x, middle)));
    let [Some(l), Some(r)] = ends else {
        return Field::new(gw, gh);
    };
    let unit = (l.distance(r) / f64::from(gw)) as f32;
    let bent = travel(&slow, from, gw, gh);
    let bare = travel(&vec![1.0; slow.len()], from, gw, gh);
    Field {
        width: gw,
        height: gh,
        data: bent
            .iter()
            .zip(&bare)
            .map(|(a, b)| ((a - b) * unit).clamp(0.0, 1.0))
            .collect(),
    }
}

/// The time a front starting at `from` (in cells) takes to each cell when crossing a cell takes
/// `slow` (fast sweeping over the eikonal equation).
fn travel(slow: &[f32], from: Vec2, w: u32, h: u32) -> Vec<f32> {
    let (cols, rows) = (w as usize, h as usize);
    let inside = (0.0..f64::from(w)).contains(&from.x) && (0.0..f64::from(h)).contains(&from.y);
    let mut time = vec![f32::MAX; cols * rows];
    let mut fixed = vec![false; cols * rows];
    for y in 0..rows {
        for x in 0..cols {
            let d = Vec2::new(x as f64 + 0.5, y as f64 + 0.5).distance(from) as f32;
            let border = x == 0 || y == 0 || x + 1 == cols || y + 1 == rows;
            if (inside && d < 3.0) || (!inside && border) {
                time[y * cols + x] = d;
                fixed[y * cols + x] = true;
            }
        }
    }
    for pass in 0..8 {
        let (down, right) = (pass & 1 == 0, pass & 2 == 0);
        for yy in 0..rows {
            let y = if down { yy } else { rows - 1 - yy };
            for xx in 0..cols {
                let x = if right { xx } else { cols - 1 - xx };
                let i = y * cols + x;
                if fixed[i] {
                    continue;
                }
                let least = |a: Option<f32>, b: Option<f32>| {
                    a.unwrap_or(f32::MAX).min(b.unwrap_or(f32::MAX))
                };
                let a = least(
                    (x > 0).then(|| time[i - 1]),
                    (x + 1 < cols).then(|| time[i + 1]),
                );
                let b = least(
                    (y > 0).then(|| time[i - cols]),
                    (y + 1 < rows).then(|| time[i + cols]),
                );
                let (near, other, s) = (a.min(b), a.max(b), slow[i]);
                if near >= f32::MAX {
                    continue;
                }
                let t = if other - near >= s {
                    near + s
                } else {
                    let gap = other - near;
                    0.5 * (near + other + (2.0 * s * s - gap * gap).max(0.0).sqrt())
                };
                time[i] = time[i].min(t);
            }
        }
    }
    time
}
