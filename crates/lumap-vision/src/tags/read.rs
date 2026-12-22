//! Reading the tags in a camera's picture: what is dark against its surroundings, the four-sided
//! things among that, a line fitted to each side, and the dots inside.

use super::{Tag, TagGrid, TILE};
use crate::features::shapes::{quad_from_outline, Line};
use crate::features::{convex_hull, label_regions, polygon_area};
use crate::image::Gray;
use lumap_core::geom::{Homography, Vec2};

/// The least the brightness must differ round a place for a pixel to be called dark there.
const CONTRAST: u8 = 20;
/// The least the brightness must rise across a side, and from a tag's border to its quiet edge.
const RISE: f64 = 12.0;
/// The smallest dark thing looked at, in square camera pixels: a border about 10 across.
const SMALLEST: f64 = 100.0;
/// The most the hull of a dark thing may be larger than the four-sided shape in it. A small tag
/// seen at a slant has steps for corners and reaches 1.13; a circle has 1.57.
const ROUNDEST: f64 = 1.25;
/// How far apart, in camera pixels, the brightness is read across a side.
const STEP: f64 = 0.25;
/// The share of a side's places that must show its edge.
const AGREE: f64 = 0.6;
/// How far, in camera pixels, the places along a side may stray from a straight line (root mean
/// square). More is a side bent over the edge of a box, and where two such sides cross is not
/// where the corner is: over a pixel out at 0.5.
const STRAY: f64 = 0.3;

impl TagGrid {
    /// The tags `photo` shows, by number. A tag that is blurred, cut off, plainly bent over an
    /// edge or seen twice (in something shiny) is left out. One bent so little that its sides
    /// still pass for straight is not, and its corners can then be most of a pixel out.
    #[must_use]
    pub fn read(&self, photo: &Gray) -> Vec<Tag> {
        if photo.width == 0 || photo.height == 0 || !photo.is_consistent() {
            return Vec::new();
        }
        let mut found: Vec<Tag> = dark_things(photo)
            .iter()
            .filter_map(|ends| self.tag(photo, square(photo, ends)?))
            .collect();
        found.sort_by_key(|t| t.number);
        found
            .chunk_by(|a, b| a.number == b.number)
            .filter(|same| same.len() == 1)
            .flatten()
            .copied()
            .collect()
    }

    /// The tag whose dark border has these corners (clockwise, from any of them).
    fn tag(&self, photo: &Gray, corners: [Vec2; 4]) -> Option<Tag> {
        for turn in 0..4 {
            let camera: [Vec2; 4] = std::array::from_fn(|i| corners[(i + turn) % 4]);
            let bits = dots(photo, camera)?;
            if let Ok(i) = self.codes.binary_search_by_key(&bits, |c| c.0) {
                let number = self.codes[i].1;
                return Some(Tag {
                    number,
                    projector: self.corners(number),
                    camera,
                });
            }
        }
        None
    }
}

/// The dots inside a border with these corners, the first its top-left, as `pattern` has them.
/// `None` when it is no tag: the ring round the dots must be dark, and what is outside it light.
fn dots(photo: &Gray, corners: [Vec2; 4]) -> Option<u64> {
    let (near, far) = (1.0, f64::from(TILE - 1));
    let border = [
        Vec2::new(near, near),
        Vec2::new(far, near),
        Vec2::new(far, far),
        Vec2::new(near, far),
    ];
    let to_photo = Homography::from_points(border, corners).ok()?;
    let (mut ring, mut quiet, mut inside) = (Vec::new(), Vec::new(), Vec::new());
    for y in 0..TILE {
        for x in 0..TILE {
            let p = to_photo.map(Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5))?;
            let v = photo.sample(p.x, p.y);
            // Dots from the tag's nearest side.
            match x.min(y).min(TILE - 1 - x).min(TILE - 1 - y) {
                0 => quiet.push(v),
                1 => ring.push(v),
                _ => inside.push(v),
            }
        }
    }
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
    let (dark, light) = (mean(&ring), mean(&quiet));
    let middle = f64::midpoint(dark, light);
    if light - dark < RISE || ring.iter().any(|&v| v >= middle) {
        return None;
    }
    Some(
        inside
            .iter()
            .enumerate()
            .filter(|(_, &v)| v > middle)
            .fold(0_u64, |bits, (i, _)| bits | (1_u64 << i)),
    )
}

/// The dark things in the photo, each as the pixels its rows begin and end with: all its hull
/// needs.
fn dark_things(photo: &Gray) -> Vec<Vec<Vec2>> {
    let (w, h) = (photo.width as usize, photo.height as usize);
    let dark = dark(photo);
    let (labels, count) = label_regions(w, h, true, |i| u32::from(dark[i]));
    let mut things = vec![Vec::new(); count as usize];
    for (y, row) in labels.chunks_exact(w).enumerate() {
        for (x, &label) in row.iter().enumerate() {
            let same = |other: Option<&u32>| other == Some(&label);
            let ends = !same(x.checked_sub(1).and_then(|i| row.get(i))) || !same(row.get(x + 1));
            if label != 0 && ends {
                things[label as usize - 1].push(Vec2::new(x as f64 + 0.5, y as f64 + 0.5));
            }
        }
    }
    things
}

/// Which pixels are nearer to the darkest than to the brightest of what is round them. Blur
/// leaves that boundary where the edge is, and light that falls off across the wall does not
/// move it. Where all is alike nothing is dark.
fn dark(photo: &Gray) -> Vec<bool> {
    let (w, h) = (photo.width as usize, photo.height as usize);
    // A dot of the finest tags in a picture this wide is about as large as a block.
    let block = (w / 320).max(4);
    let (across, down) = (w.div_ceil(block), h.div_ceil(block));
    let cell = |i: usize| (i / w) / block * across + (i % w) / block;
    let mut blocks = vec![(u8::MAX, u8::MIN); across * down];
    for (i, &v) in photo.data.iter().enumerate() {
        let b = &mut blocks[cell(i)];
        *b = (b.0.min(v), b.1.max(v));
    }
    let round: Vec<(u8, u8)> = (0..blocks.len())
        .map(|i| {
            let (x, y) = (i % across, i / across);
            let mut range = (u8::MAX, u8::MIN);
            for by in y.saturating_sub(1)..=(y + 1).min(down - 1) {
                for b in &blocks[by * across..][x.saturating_sub(1)..=(x + 1).min(across - 1)] {
                    range = (range.0.min(b.0), range.1.max(b.1));
                }
            }
            range
        })
        .collect();
    photo
        .data
        .iter()
        .enumerate()
        .map(|(i, &v)| {
            let (low, high) = round[cell(i)];
            high - low >= CONTRAST && 2 * u16::from(v) < u16::from(low) + u16::from(high)
        })
        .collect()
}

/// The corners of a dark four-sided thing, clockwise, each where the lines fitted to its two
/// sides cross. `None` when it is another shape, or a side is not one straight edge.
fn square(photo: &Gray, ends: &[Vec2]) -> Option<[Vec2; 4]> {
    let hull = convex_hull(ends);
    if polygon_area(&hull) < SMALLEST {
        return None;
    }
    let fit = quad_from_outline(&hull).filter(|f| f.ratio <= ROUNDEST)?;
    let mut quad = fit.quad;
    // The second time from the first time's sides: those of the outline are half a pixel in.
    for _ in 0..2 {
        let dot = polygon_area(&quad).sqrt() / f64::from(TILE - 2);
        let line = |i: usize| side(photo, quad[i], quad[(i + 1) % 4], dot);
        let sides = [line(0)?, line(1)?, line(2)?, line(3)?];
        quad = [
            sides[3].intersect(&sides[0])?,
            sides[0].intersect(&sides[1])?,
            sides[1].intersect(&sides[2])?,
            sides[2].intersect(&sides[3])?,
        ];
    }
    Some(quad)
}

/// The straight edge along the side `a` to `b` of a dark thing whose corners run clockwise, away
/// from the corners themselves. `dot` is the size of a tag's dot here, in camera pixels.
fn side(photo: &Gray, a: Vec2, b: Vec2, dot: f64) -> Option<Line> {
    let len = a.distance(b);
    if len < 1.0 {
        return None;
    }
    let along = (b - a) * (1.0 / len);
    let out = Vec2::new(along.y, -along.x);
    let places = ((len * 0.8).ceil() as usize).max(8);
    let mut points: Vec<Vec2> = (0..places)
        .filter_map(|i| {
            let p = a.lerp(b, 0.1 + 0.8 * (i as f64 + 0.5) / places as f64);
            Some(p + out * edge(photo, p, out, dot)?)
        })
        .collect();
    let least = AGREE * places as f64;
    if (points.len() as f64) < least {
        return None;
    }
    let line = Line::fit(&points)?;
    points.retain(|&p| line.distance(p) <= 1.0);
    if (points.len() as f64) < least {
        return None;
    }
    let line = Line::fit(&points)?;
    let square: f64 = points.iter().map(|&p| line.distance(p).powi(2)).sum();
    (square <= STRAY * STRAY * points.len() as f64).then_some(line)
}

/// How far from `p` along `out` the brightness passes half way from the dark of the border to
/// the light of the quiet edge. It looks no further than a dot either way: past that the tag's
/// pattern begins. `None` when it rises too little, or passes half way more than once.
fn edge(photo: &Gray, p: Vec2, out: Vec2, dot: f64) -> Option<f64> {
    let reach = ((0.9 * dot).clamp(1.5, 12.0) / STEP) as usize;
    let at = |k: usize| (k as f64 - reach as f64) * STEP;
    let seen: Vec<f64> = (0..=2 * reach)
        .map(|k| {
            let q = p + out * at(k);
            photo.sample(q.x, q.y)
        })
        .collect();
    let by_light = |i: &usize, j: &usize| seen[*i].total_cmp(&seen[*j]);
    let dark = (0..=reach).min_by(by_light)?;
    let light = (reach..=2 * reach).max_by(by_light)?;
    if seen[light] - seen[dark] < RISE {
        return None;
    }
    let half = f64::midpoint(seen[dark], seen[light]);
    let mut passes = (dark..light).filter(|&k| seen[k] < half && seen[k + 1] >= half);
    let k = passes.next()?;
    if passes.next().is_some() {
        return None;
    }
    Some(at(k) + STEP * (half - seen[k]) / (seen[k + 1] - seen[k]))
}
