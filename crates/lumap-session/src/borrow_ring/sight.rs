//! Finding the ring in the camera's picture and reading its disc.
//!
//! With a scan, lumap knows where in the picture each spot of the wall is. Without one, or when
//! the camera has been moved since, the ring is found by its own light: what is brighter with
//! its disc lit than with it dark is the disc, and the oval that light makes says how it lies.

use super::place::{ring_size, Lie};
use crate::scan::eyes::Eye;
use lumap_core::borrow_colour::colour::to_linear;
use lumap_core::borrow_colour::ring::{RingView, GRID};
use lumap_core::borrow_colour::RING_DISC;
use lumap_core::geom::Vec2;
use lumap_sources::Frame;
use lumap_vision::correspondence::pixel_at;
use std::sync::OnceLock;

/// The share of the disc that is read: its border is blurred by the projector and the camera.
const READ: f32 = 0.90;
/// The least a spot of the disc brightens when it is lit, of 255. A camera's noise is 2 or 3.
const BRIGHTENS: f32 = 10.0;
/// The picture is searched for the ring at this many pixels across.
const SEARCH_WIDE: u32 = 240;

/// Where each cell of the ring's grid is in the camera's picture.
#[derive(Debug, Clone)]
pub(super) struct Spots {
    at: Vec<Option<Vec2>>,
    /// Pixels to each side of a spot that are read with it.
    around: i64,
    size: (u32, u32),
}

/// One row of linear light for each byte.
fn linear(byte: u8) -> f32 {
    static TABLE: OnceLock<Vec<f32>> = OnceLock::new();
    TABLE.get_or_init(|| {
        (0..=255_u8)
            .map(|v| to_linear(f32::from(v) / 255.0))
            .collect()
    })[usize::from(byte)]
}

fn light(px: [u8; 4]) -> f32 {
    0.2126 * f32::from(px[0]) + 0.7152 * f32::from(px[1]) + 0.0722 * f32::from(px[2])
}

/// The middles of the grid's cells, in ring radii.
fn cells() -> impl Iterator<Item = (f32, f32)> {
    let at = |k: usize| (k as f32 + 0.5) / GRID as f32 * 2.0 - 1.0;
    (0..GRID * GRID).map(move |i| (at(i % GRID), at(i / GRID)))
}

impl Spots {
    fn new(at: Vec<Option<Vec2>>, size: (u32, u32)) -> Self {
        // As far to each side as halfway to the next cell.
        let mut apart: Vec<f64> = at
            .chunks(GRID)
            .flat_map(|row| row.windows(2))
            .filter_map(|w| Some(w[0]?.distance(w[1]?)))
            .collect();
        apart.sort_by(f64::total_cmp);
        let step = apart.get(apart.len() / 2).copied().unwrap_or(1.0);
        Self {
            at,
            around: ((step * 0.5).floor() as i64).clamp(0, 4),
            size,
        }
    }

    /// The disc of the ring at `spot` on a picture that lies on the wall as `lie`, seen by `eye`
    /// in a picture of `size`. `None` for a camera picture of another shape than the scan's.
    pub(super) fn mapped(
        lie: &Lie<'_>,
        spot: [f32; 2],
        shape: f32,
        eye: &Eye<'_>,
        size: (u32, u32),
    ) -> Option<Self> {
        let (cw, ch) = (f64::from(eye.corr.cam_w), f64::from(eye.corr.cam_h));
        let (sx, sy) = (f64::from(size.0) / cw, f64::from(size.1) / ch);
        if !(sx > 0.0 && sy > 0.0) || (sx / sy - 1.0).abs() > 0.02 {
            return None;
        }
        let ring = ring_size(shape).map(|r| r * RING_DISC * READ);
        let (pw, ph) = (f64::from(eye.map.proj_w), f64::from(eye.map.proj_h));
        let at = cells()
            .map(|(x, y)| {
                if x.hypot(y) > 1.0 {
                    return None;
                }
                let (u, v) = (spot[0] + x * ring[0], spot[1] + y * ring[1]);
                let wall = lie.on_projector(f64::from(u), f64::from(v))?;
                let seen = eye.map.sample(Vec2::new(wall.x * pw, wall.y * ph))?;
                Some(Vec2::new(seen.x * sx, seen.y * sy))
            })
            .collect();
        Some(Self::new(at, size))
    }

    /// The disc found by its light: what is brighter in `lit` than in `dark`.
    pub(super) fn found(dark: &Frame, lit: &Frame) -> Option<Self> {
        let size = (lit.width, lit.height);
        if size != (dark.width, dark.height) || size.0 < 16 || size.1 < 16 {
            return None;
        }
        let oval = brightened(dark, lit)?;
        let at = cells()
            .map(|(x, y)| {
                (x.hypot(y) <= 1.0).then(|| oval.at(f64::from(x * READ), f64::from(y * READ)))
            })
            .collect();
        Some(Self::new(at, size))
    }

    /// True when the disc's light shows at these spots: it does not when the camera has moved
    /// since the scan, or somebody stands before it.
    pub(super) fn lit(&self, dark: &Frame, lit: &Frame) -> bool {
        if self.size != (lit.width, lit.height) || self.size != (dark.width, dark.height) {
            return false;
        }
        let (mut all, mut seen, mut bright) = (0_u32, 0_u32, 0_u32);
        for ((x, y), at) in cells().zip(&self.at) {
            if x.hypot(y) > 1.0 {
                continue;
            }
            all += 1;
            let Some((x, y)) = at.and_then(|p| pixel_at(p, self.size.0, self.size.1)) else {
                continue;
            };
            seen += 1;
            let (x, y) = (i64::from(x), i64::from(y));
            bright += u32::from(light(lit.pixel(x, y)) - light(dark.pixel(x, y)) >= BRIGHTENS);
        }
        seen * 10 >= all * 6 && bright * 10 >= seen * 7
    }

    /// The disc in `frame`, or `None` for a picture of another size than it was found in.
    pub(super) fn read(&self, frame: &Frame) -> Option<RingView> {
        if self.size != (frame.width, frame.height) {
            return None;
        }
        Some(RingView::from_fn(|x, y| {
            let cell = |v: f32| (((v + 1.0) * 0.5 * GRID as f32) as usize).min(GRID - 1);
            let at = self.at[cell(y) * GRID + cell(x)]?;
            let (cx, cy) = pixel_at(at, frame.width, frame.height)?;
            let (cx, cy) = (i64::from(cx), i64::from(cy));
            let (mut sum, mut n) = ([0.0_f32; 3], 0.0_f32);
            for dy in -self.around..=self.around {
                for dx in -self.around..=self.around {
                    let px = frame.pixel(cx + dx, cy + dy);
                    for (s, v) in sum.iter_mut().zip(px) {
                        *s += linear(v);
                    }
                    n += 1.0;
                }
            }
            Some(sum.map(|s| s / n))
        }))
    }
}

/// The oval a disc makes in a picture.
struct Oval {
    middle: Vec2,
    /// A step of one radius across and down the disc, in pixels.
    axes: [[f64; 2]; 2],
}

impl Oval {
    fn at(&self, x: f64, y: f64) -> Vec2 {
        let [[a, b], [c, d]] = self.axes;
        Vec2::new(self.middle.x + a * x + b * y, self.middle.y + c * x + d * y)
    }
}

/// The oval that is brighter in `lit` than in `dark`, when there is just one that looks like a
/// lit disc.
fn brightened(dark: &Frame, lit: &Frame) -> Option<Oval> {
    let step = lit.width.div_ceil(SEARCH_WIDE).max(1);
    let (w, h) = ((lit.width / step) as usize, (lit.height / step) as usize);
    let mut more = Vec::with_capacity(w * h);
    for y in 0..h {
        for x in 0..w {
            let (mut sum, mut n) = (0.0, 0.0);
            for dy in 0..step {
                for dx in 0..step {
                    let px = i64::from(x as u32 * step + dx);
                    let py = i64::from(y as u32 * step + dy);
                    sum += light(lit.pixel(px, py)) - light(dark.pixel(px, py));
                    n += 1.0;
                }
            }
            more.push(sum / n);
        }
    }
    // What the disc's light adds to the whole room is less than half of what it adds to itself.
    let mut sorted = more.clone();
    sorted.sort_by(f32::total_cmp);
    let top = sorted[sorted.len() - 1 - sorted.len() / 1000];
    let least = (0.5 * top).max(BRIGHTENS);
    let blob = largest(&more, w, least)?;
    let count = blob.len() as f64;
    // Smaller than this no colour can be read from it; larger it is a lamp that came on.
    if count < 30.0 || count > 0.25 * (w * h) as f64 {
        return None;
    }
    let mean = |f: &dyn Fn(usize) -> f64| blob.iter().map(|i| f(*i)).sum::<f64>() / count;
    let (px, py) = (
        |i: usize| (i % w) as f64 + 0.5,
        |i: usize| (i / w) as f64 + 0.5,
    );
    let (mx, my) = (mean(&px), mean(&py));
    let xx = mean(&|i| (px(i) - mx).powi(2));
    let yy = mean(&|i| (py(i) - my).powi(2));
    let xy = mean(&|i| (px(i) - mx) * (py(i) - my));
    // A full oval's variance is a quarter of its half axis squared; the root of the matrix is
    // the oval itself.
    let det = (xx * yy - xy * xy).max(0.0).sqrt();
    let trace = (xx + yy + 2.0 * det).sqrt();
    if trace <= 0.0 {
        return None;
    }
    // A wall looked at along itself makes an oval four times as long as it is wide; longer is a
    // person or a door.
    let area = std::f64::consts::PI * 4.0 * det;
    if !(0.80..=1.25).contains(&(count / area.max(1e-6))) || det < 0.2 * (xx + yy) {
        return None;
    }
    let scale = 2.0 / trace * f64::from(step);
    Some(Oval {
        middle: Vec2::new(mx * f64::from(step), my * f64::from(step)),
        axes: [
            [(xx + det) * scale, xy * scale],
            [xy * scale, (yy + det) * scale],
        ],
    })
}

/// The connected cells of at least `least` with the most of it together.
fn largest(values: &[f32], w: usize, least: f32) -> Option<Vec<usize>> {
    let mut taken = vec![false; values.len()];
    let mut best: (f32, Vec<usize>) = (0.0, Vec::new());
    for start in 0..values.len() {
        if taken[start] || values[start] < least {
            continue;
        }
        taken[start] = true;
        let (mut sum, mut cells, mut next) = (0.0, Vec::new(), vec![start]);
        while let Some(i) = next.pop() {
            sum += values[i];
            cells.push(i);
            let x = i % w;
            let around = [
                (x > 0).then(|| i - 1),
                (x + 1 < w).then_some(i + 1),
                i.checked_sub(w),
                Some(i + w).filter(|n| *n < values.len()),
            ];
            for n in around.into_iter().flatten() {
                if !taken[n] && values[n] >= least {
                    taken[n] = true;
                    next.push(n);
                }
            }
        }
        if sum > best.0 {
            best = (sum, cells);
        }
    }
    (!best.1.is_empty()).then_some(best.1)
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    /// A room of 640 by 360 with an oval lit on it, leaning, and a window that shines.
    fn room(lit: bool) -> Frame {
        Frame::from_fn(640, 360, |x, y| {
            let (dx, dy) = (f64::from(x) + 0.5 - 420.0, f64::from(y) + 0.5 - 150.0);
            let (a, b) = (0.8 * dx + 0.6 * dy, 0.8 * dy - 0.6 * dx);
            let disc = (a / 44.0).hypot(b / 30.0) <= 1.0;
            let v = if x < 90 && y < 120 { 200 } else { 50 };
            let v = if lit && disc {
                170
            } else {
                v + u8::from(lit) * 4
            };
            [v, v, v, 255]
        })
    }

    #[test]
    fn the_ring_is_found_by_its_own_light() {
        let (dark, lit) = (room(false), room(true));
        let spots = Spots::found(&dark, &lit).unwrap();
        assert!(spots.lit(&dark, &lit));
        let seen: Vec<Vec2> = spots.at.iter().flatten().copied().collect();
        let mean = |f: fn(&Vec2) -> f64| seen.iter().map(f).sum::<f64>() / seen.len() as f64;
        assert!((mean(|p| p.x) - 420.0).abs() < 1.5 && (mean(|p| p.y) - 150.0).abs() < 1.5);
        // Every cell reads the lit disc, and only that.
        let view = spots.read(&lit).unwrap();
        assert!(view.known() > 0.99);
        let full = linear(170);
        assert!((view.light() - full).abs() < 0.01, "{}", view.light());
        assert!(spots.read(&Frame::solid(320, 180, [0; 4])).is_none());
    }

    #[test]
    fn a_lamp_a_person_or_nothing_is_not_the_ring() {
        let dark = room(false);
        assert!(Spots::found(&dark, &dark).is_none());
        let lamp = Frame::solid(640, 360, [220, 220, 220, 255]);
        assert!(Spots::found(&dark, &lamp).is_none(), "the whole room");
        // A bright shirt comes in: tall, and not an oval.
        let person = Frame::from_fn(640, 360, |x, y| {
            let shirt = (300..340).contains(&x) && y > 60 || (300..460).contains(&x) && y > 300;
            if shirt {
                [220, 220, 220, 255]
            } else {
                dark.pixel(i64::from(x), i64::from(y))
            }
        });
        assert!(Spots::found(&dark, &person).is_none());
    }
}
