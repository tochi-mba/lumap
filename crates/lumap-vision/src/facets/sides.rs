//! A face's outline on the photo: the border of its pixels as straight sides that cross in
//! corners, finer than a pixel.
use crate::features::{centres, label_regions, simplify, trace};
use lumap_core::geom::Vec2;

/// How far the border may stray from a straight side, in camera pixels.
const STRAY: f64 = 1.5;
/// The least border pixels that make a side of their own.
const LEAST: usize = 8;
/// A side this near the line two planes cross in is that line, in camera pixels.
const ON_CROSSING: f64 = 3.0;

/// A connected patch of one label.
pub(super) struct Patch {
    pub label: u32,
    pub outline: Vec<Vec2>,
    pub pixels: Vec<usize>,
}

/// The patches of `labels` with at least `least` pixels, the largest first. `crossings` are the
/// lines (on the photo) that sides should lie on.
pub(super) fn patches(
    labels: &[u32],
    (w, h): (usize, usize),
    least: usize,
    crossings: &[[Vec2; 2]],
) -> Vec<Patch> {
    // Label 0 is background there, and `NONE` is the largest number here.
    let (parts, n) = label_regions(w, h, false, |i| labels[i].wrapping_add(1));
    let mut pixels: Vec<Vec<usize>> = vec![Vec::new(); n as usize + 1];
    for (i, &p) in parts.iter().enumerate().filter(|(_, p)| **p > 0) {
        pixels[p as usize].push(i);
    }
    let mut out: Vec<Patch> = pixels
        .into_iter()
        .filter(|p| p.len() >= least.max(1))
        .filter_map(|pixels| {
            let part = parts[pixels[0]];
            let border = centres(w, &trace(w, h, pixels[0], |i| parts[i] == part));
            let outline: Vec<Vec2> = sides(&border, crossings)
                .into_iter()
                .map(|p| Vec2::new(p.x.clamp(0.0, w as f64), p.y.clamp(0.0, h as f64)))
                .collect();
            (outline.len() >= 3).then(|| Patch {
                label: labels[pixels[0]],
                outline,
                pixels,
            })
        })
        .collect();
    out.sort_by_key(|p| (std::cmp::Reverse(p.pixels.len()), p.pixels[0]));
    out
}

/// A straight line through `at`; `along` is one long.
#[derive(Debug, Clone, Copy)]
struct Straight {
    at: Vec2,
    along: Vec2,
}

impl Straight {
    /// The line nearest to `points`, running from the first to the last.
    fn through(points: &[Vec2]) -> Option<Self> {
        let n = points.len() as f64;
        let at = points.iter().fold(Vec2::ZERO, |a, &p| a + p) * (1.0 / n);
        let (mut xx, mut xy, mut yy) = (0.0, 0.0, 0.0);
        for p in points {
            let d = *p - at;
            xx += d.x * d.x;
            xy += d.x * d.y;
            yy += d.y * d.y;
        }
        let most = f64::midpoint(xx, yy) + (f64::midpoint(xx, -yy)).hypot(xy);
        let (one, two) = (Vec2::new(most - yy, xy), Vec2::new(xy, most - xx));
        let along = if one.length() > two.length() {
            one
        } else {
            two
        };
        let length = along.length();
        if length < 1e-9 {
            return None;
        }
        let run = *points.last()? - *points.first()?;
        let along = along * (if along.dot(run) < 0.0 { -1.0 } else { 1.0 } / length);
        Some(Self { at, along })
    }

    fn off(&self, p: Vec2) -> f64 {
        (p - self.at).cross(self.along).abs()
    }

    fn nearest(&self, p: Vec2) -> Vec2 {
        self.at + self.along * (p - self.at).dot(self.along)
    }

    fn meets(&self, o: &Self) -> Option<Vec2> {
        let turn = self.along.cross(o.along);
        (turn.abs() > 0.2).then(|| self.at + self.along * ((o.at - self.at).cross(o.along) / turn))
    }
}

/// Straight sides along `border` (pixel middles, clockwise on screen), and where they meet.
fn sides(border: &[Vec2], crossings: &[[Vec2; 2]]) -> Vec<Vec2> {
    let corners = simplify(border, STRAY, true);
    if corners.len() < 3 {
        return Vec::new();
    }
    // The corners are places of the border, in its order.
    let mut places = Vec::with_capacity(corners.len());
    let mut from = 0;
    for c in &corners {
        let Some(k) = border[from..].iter().position(|p| p.distance(*c) < 1e-9) else {
            return corners;
        };
        places.push(from + k);
        from += k + 1;
    }
    let n = corners.len();
    let straight: Vec<Option<Straight>> = (0..n)
        .map(|i| {
            let (a, b) = (places[i], places[(i + 1) % n]);
            let long = (b + border.len() - a) % border.len();
            if long < LEAST {
                return None;
            }
            // Next to a corner the border is rounded.
            let cut = long / 10 + 1;
            let run: Vec<Vec2> = (cut..=long - cut)
                .map(|k| border[(a + k) % border.len()])
                .collect();
            let ends = [corners[i], corners[(i + 1) % n]];
            let crossing = crossings
                .iter()
                .filter_map(|c| Straight::through(c))
                .find(|c| ends.iter().chain(&run).all(|p| c.off(*p) <= ON_CROSSING));
            crossing.or_else(|| {
                let mut line = Straight::through(&run)?;
                // The pixels' middles are half a pixel inside the face's edge.
                line.at = line.at + Vec2::new(line.along.y, -line.along.x) * 0.5;
                Some(line)
            })
        })
        .collect();
    let mut out: Vec<Vec2> = Vec::with_capacity(n);
    for (i, &c) in corners.iter().enumerate() {
        let corner = match (straight[(i + n - 1) % n], straight[i]) {
            (Some(a), Some(b)) => a
                .meets(&b)
                .filter(|p| p.distance(c) <= 2.0 * STRAY + ON_CROSSING)
                .unwrap_or_else(|| a.nearest(c).lerp(b.nearest(c), 0.5)),
            (Some(a), None) | (None, Some(a)) => a.nearest(c),
            (None, None) => c,
        };
        if out.last().is_none_or(|p| p.distance(corner) > 0.5) {
            out.push(corner);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_slanting_face_gets_its_corners_to_a_fraction_of_a_pixel() {
        let (w, h) = (120_usize, 90_usize);
        let corners = [
            Vec2::new(20.3, 15.2),
            Vec2::new(95.6, 22.9),
            Vec2::new(90.1, 74.4),
            Vec2::new(26.8, 66.7),
        ];
        let labels: Vec<u32> = (0..w * h)
            .map(|i| {
                let p = Vec2::new((i % w) as f64 + 0.5, (i / w) as f64 + 0.5);
                let inside = crate::features::point_in_polygon(p, &corners);
                if inside {
                    4
                } else {
                    u32::MAX
                }
            })
            .collect();
        let found = patches(&labels, (w, h), 50, &[]);
        assert_eq!(found.len(), 1);
        assert_eq!(found[0].label, 4);
        assert_eq!(found[0].outline.len(), 4, "{:?}", found[0].outline);
        for c in corners {
            let near = found[0]
                .outline
                .iter()
                .map(|p| p.distance(c))
                .fold(f64::INFINITY, f64::min);
            assert!(near < 0.5, "{c:?} is {near:.2} px from a corner");
        }
    }
}
