//! Straight edges of a photo, at any angle.
//!
//! The gradient is thinned to its ridges, and from the strongest ridge pixel on, neighbours
//! whose gradient points the same way are gathered for as long as they lie on one line: the
//! region growing of Grompone von Gioi's line segment detector (2010) over the chains of
//! Akinlar and Topal's `EDLines` (2011), written from the papers. Each ridge is placed between
//! pixels, so a line's angle and place are far finer than a pixel. A wide lens bends a long edge
//! into an arc: the ridges are taken through it, when it is known, before any line is fitted. A
//! bottle or a lead crossing an edge breaks it in pieces: [`merge`] puts pieces of one line back
//! together.

use crate::lens::LensDistortion;
use crate::Gray;
use lumap_core::geom::Vec2;

/// Two gradients this far apart, as the cosine of the angle (22.5 degrees), are one edge.
const ALIGNED: f32 = 0.924;
/// A pixel further than this from the line gathered so far, in pixels, is not on it.
const STRAY: f64 = 1.4;
/// The fewest ridge pixels that make a piece.
const FEWEST: usize = 9;
/// A step this weak, grey levels across the edge, is not looked at.
const FAINT: f32 = 4.0;
/// The share of a step's height its gradient peaks at once the photo is smoothed.
const PEAK: f32 = 0.28;

/// One straight edge, in the photo's pixels (the middle of pixel 0 is 0.5), straightened when
/// it was found through a lens.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Segment {
    /// One end.
    pub a: Vec2,
    /// The other.
    pub b: Vec2,
    /// Across it, towards the lighter side, at unit length.
    pub light: Vec2,
    /// The share of its length the photo shows an edge on, 0 to 1.
    pub seen: f64,
}

impl Segment {
    /// How long it is.
    #[must_use]
    pub fn length(&self) -> f64 {
        self.a.distance(self.b)
    }

    /// Its direction at unit length, from `a` to `b`.
    #[must_use]
    pub fn along(&self) -> Vec2 {
        let l = self.length().max(1e-9);
        (self.b - self.a).scale(1.0 / l)
    }

    /// How far `p` is from the line it lies on.
    fn off(&self, p: Vec2) -> f64 {
        self.along().cross(p - self.a).abs()
    }
}

/// A photo in floating point, smoothed so its noise does not set the edges' angles.
fn smooth(g: &Gray) -> Vec<f32> {
    let (w, h) = (g.width as usize, g.height as usize);
    let taps = [
        1.0f32 / 16.0,
        4.0 / 16.0,
        6.0 / 16.0,
        4.0 / 16.0,
        1.0 / 16.0,
    ];
    let mut across = vec![0.0f32; w * h];
    for (row, out) in g.data.chunks_exact(w).zip(across.chunks_exact_mut(w)) {
        for (x, o) in out.iter_mut().enumerate() {
            *o = taps
                .iter()
                .enumerate()
                .map(|(k, t)| t * f32::from(row[(x + k).saturating_sub(2).min(w - 1)]))
                .sum();
        }
    }
    let mut down = vec![0.0f32; w * h];
    for (y, out) in down.chunks_exact_mut(w).enumerate() {
        for (k, t) in taps.iter().enumerate() {
            let yy = (y + k).saturating_sub(2).min(h - 1);
            for (o, v) in out.iter_mut().zip(&across[yy * w..yy * w + w]) {
                *o += t * v;
            }
        }
    }
    down
}

/// One ridge pixel: where the edge crosses it, and the way its gradient points.
#[derive(Clone, Copy)]
struct Ridge {
    at: [f32; 2],
    way: [f32; 2],
    height: f32,
}

impl Ridge {
    fn point(&self) -> Vec2 {
        Vec2::new(f64::from(self.at[0]), f64::from(self.at[1]))
    }

    /// Where it would be, and point, had `lens` not bent the photo. The edge runs across the
    /// gradient, so a short step along it is taken through the lens to turn the gradient too.
    fn straightened(self, lens: &LensDistortion) -> Self {
        let p = self.point();
        let step = Vec2::new(-f64::from(self.way[1]), f64::from(self.way[0])).scale(0.5);
        let at = lens.undistort(p);
        let d = lens.undistort(p + step) - lens.undistort(p - step);
        let l = d.length().max(1e-9);
        Self {
            at: [at.x as f32, at.y as f32],
            way: [(d.y / l) as f32, (-d.x / l) as f32],
            ..self
        }
    }
}

/// The ridges of the gradient, by pixel.
fn ridges(g: &Gray) -> Vec<Option<Ridge>> {
    let (w, h) = (g.width as usize, g.height as usize);
    let s = smooth(g);
    let mut grad = vec![[0.0f32; 2]; w * h];
    let mut size = vec![0.0f32; w * h];
    for y in 1..h - 1 {
        for x in 1..w - 1 {
            let i = y * w + x;
            let v = [(s[i + 1] - s[i - 1]) * 0.5, (s[i + w] - s[i - w]) * 0.5];
            grad[i] = v;
            size[i] = v[0].hypot(v[1]);
        }
    }
    let least = FAINT * PEAK;
    let mut out = vec![None; w * h];
    for y in 2..h - 2 {
        for x in 2..w - 2 {
            let i = y * w + x;
            let m = size[i];
            if m < least {
                continue;
            }
            let way = [grad[i][0] / m, grad[i][1] / m];
            // The gradient a pixel either way along itself, between the pixels round it.
            let beside = |k: f32| {
                let (fx, fy) = (x as f32 + way[0] * k, y as f32 + way[1] * k);
                let (x0, y0) = (fx.floor(), fy.floor());
                let (tx, ty) = (fx - x0, fy - y0);
                let j = y0 as usize * w + x0 as usize;
                (size[j] * (1.0 - tx) + size[j + 1] * tx) * (1.0 - ty)
                    + (size[j + w] * (1.0 - tx) + size[j + w + 1] * tx) * ty
            };
            let (before, after) = (beside(-1.0), beside(1.0));
            if m < before || m <= after {
                continue;
            }
            // The top of the parabola through the three.
            let bend = before - 2.0 * m + after;
            let shift = if bend < -1e-6 {
                (0.5 * (before - after) / bend).clamp(-0.5, 0.5)
            } else {
                0.0
            };
            out[i] = Some(Ridge {
                at: [
                    x as f32 + 0.5 + way[0] * shift,
                    y as f32 + 0.5 + way[1] * shift,
                ],
                way,
                height: m,
            });
        }
    }
    out
}

/// The line through points, kept up as they are added.
#[derive(Clone, Copy, Default)]
struct Fit {
    n: f64,
    sum: Vec2,
    xx: f64,
    xy: f64,
    yy: f64,
}

impl Fit {
    fn push(&mut self, p: Vec2, weight: f64) {
        self.n += weight;
        self.sum = self.sum + p.scale(weight);
        self.xx += weight * p.x * p.x;
        self.xy += weight * p.x * p.y;
        self.yy += weight * p.y * p.y;
    }

    fn middle(&self) -> Vec2 {
        self.sum.scale(1.0 / self.n.max(1e-9))
    }

    /// The direction the points spread furthest in.
    fn along(&self) -> Vec2 {
        let m = self.middle();
        let (xx, xy, yy) = (
            self.xx / self.n - m.x * m.x,
            self.xy / self.n - m.x * m.y,
            self.yy / self.n - m.y * m.y,
        );
        let turn = 0.5 * (2.0 * xy).atan2(xx - yy);
        Vec2::new(turn.cos(), turn.sin())
    }
}

/// The straight edges of `g`, longest first, with the ridge pixels that belong to none of
/// them longer than `long` left in the mask that comes with them (255 where there is one):
/// what clutter is made of. The edges are straightened with the camera's `lens` when it is
/// known; the mask is the photo's own pixels.
#[must_use]
pub fn find(g: &Gray, lens: Option<&LensDistortion>, long: f64) -> (Vec<Segment>, Gray) {
    let (w, h) = (g.width as usize, g.height as usize);
    let mut loose = Gray::new(g.width, g.height);
    if w < 16 || h < 16 || !g.is_consistent() {
        return (Vec::new(), loose);
    }
    let lens = lens.filter(|l| !l.is_identity());
    let mut ridge = ridges(g);
    if let Some(lens) = lens {
        for r in ridge.iter_mut().flatten() {
            *r = r.straightened(lens);
        }
    }
    let mut order: Vec<usize> = (0..w * h).filter(|i| ridge[*i].is_some()).collect();
    let height = |i: usize| ridge[i].map_or(0.0, |r| r.height);
    order.sort_by(|a, b| height(*b).total_cmp(&height(*a)).then(a.cmp(b)));
    let mut used = vec![false; w * h];
    let mut out = Vec::new();
    let mut members: Vec<usize> = Vec::new();
    for seed in order {
        if used[seed] {
            continue;
        }
        gather(&ridge, &mut used, (w, h), seed, &mut members);
        let piece = (members.len() >= FEWEST)
            .then(|| straight(&ridge, &members, lens))
            .flatten();
        if piece.is_none_or(|s: Segment| s.length() < long) {
            for &i in &members {
                // A weak lone ridge is grain, not clutter.
                if height(i) > 3.0 * FAINT * PEAK {
                    loose.data[i] = 255;
                }
            }
        }
        out.extend(piece);
    }
    out.sort_by(|a, b| b.length().total_cmp(&a.length()));
    (out, loose)
}

/// Gathers the ridge pixels that run on from `seed` in one straight line into `members`.
fn gather(
    ridge: &[Option<Ridge>],
    used: &mut [bool],
    (w, h): (usize, usize),
    seed: usize,
    members: &mut Vec<usize>,
) {
    members.clear();
    let Some(first) = ridge[seed] else { return };
    let mut way = first.way;
    let mut fit = Fit::default();
    members.push(seed);
    used[seed] = true;
    fit.push(first.point(), 1.0);
    let mut next = 0;
    while next < members.len() {
        let i = members[next];
        next += 1;
        let (x, y) = (i % w, i / w);
        for yy in y.saturating_sub(2)..=(y + 2).min(h - 1) {
            for xx in x.saturating_sub(2)..=(x + 2).min(w - 1) {
                let j = yy * w + xx;
                if used[j] {
                    continue;
                }
                let Some(r) = ridge[j] else { continue };
                if r.way[0] * way[0] + r.way[1] * way[1] < ALIGNED {
                    continue;
                }
                let p = r.point();
                let from = p - fit.middle();
                // Across the gradient while there are few, across the line once there is one.
                let off = if members.len() < 12 {
                    from.dot(Vec2::new(f64::from(way[0]), f64::from(way[1])))
                        .abs()
                } else {
                    fit.along().cross(from).abs()
                };
                if off > STRAY {
                    continue;
                }
                used[j] = true;
                members.push(j);
                fit.push(p, 1.0);
                // The way they all point, by their mean.
                let n = members.len() as f32;
                let mean = [
                    way[0] + (r.way[0] - way[0]) / n,
                    way[1] + (r.way[1] - way[1]) / n,
                ];
                let l = mean[0].hypot(mean[1]).max(1e-6);
                way = [mean[0] / l, mean[1] / l];
            }
        }
    }
}

/// The segment through ridge pixels already known to lie on a line.
fn straight(
    ridge: &[Option<Ridge>],
    members: &[usize],
    lens: Option<&LensDistortion>,
) -> Option<Segment> {
    let mut fit = Fit::default();
    let mut way = Vec2::ZERO;
    let points: Vec<Vec2> = members
        .iter()
        .filter_map(|i| ridge[*i])
        .map(|r| {
            let p = r.point();
            fit.push(p, f64::from(r.height));
            way = way + Vec2::new(f64::from(r.way[0]), f64::from(r.way[1]));
            p
        })
        .collect();
    let (middle, along) = (fit.middle(), fit.along());
    let (lo, hi) = points
        .iter()
        .map(|p| (*p - middle).dot(along))
        .fold((f64::MAX, f64::MIN), |(l, h), t| (l.min(t), h.max(t)));
    let length = hi - lo;
    if length.partial_cmp(&(FEWEST as f64 - 2.0)) != Some(std::cmp::Ordering::Greater) {
        return None;
    }
    let across = Vec2::new(-along.y, along.x);
    let light = if across.dot(way) >= 0.0 {
        across
    } else {
        across.scale(-1.0)
    };
    let (a, b) = (middle + along.scale(lo), middle + along.scale(hi));
    // Its pixels are the photo's, so they are counted against its length there.
    let shown = lens.map_or(length, |l| l.distort(a).distance(l.distort(b)));
    Some(Segment {
        a,
        b,
        light,
        seen: (points.len() as f64 / shown).min(1.0),
    })
}

/// Puts the pieces of one line together: pieces that lie on each other's line, with a gap
/// between them no longer than `gap` pixels and no longer than half of what they span.
#[must_use]
pub fn merge(mut pieces: Vec<Segment>, gap: f64) -> Vec<Segment> {
    pieces.sort_by(|a, b| b.length().total_cmp(&a.length()));
    let mut out: Vec<Segment> = Vec::new();
    let mut taken = vec![false; pieces.len()];
    for i in 0..pieces.len() {
        if taken[i] {
            continue;
        }
        taken[i] = true;
        let mut line = pieces[i];
        loop {
            let mut grown = false;
            for j in i + 1..pieces.len() {
                if taken[j] {
                    continue;
                }
                if let Some(joined) = join(&line, &pieces[j], gap) {
                    line = joined;
                    taken[j] = true;
                    grown = true;
                }
            }
            if !grown {
                break;
            }
        }
        out.push(line);
    }
    out.sort_by(|a, b| b.length().total_cmp(&a.length()));
    out
}

/// `a` and `b` as one line, when they are pieces of one.
fn join(a: &Segment, b: &Segment, gap: f64) -> Option<Segment> {
    let (long, short) = if a.length() >= b.length() {
        (a, b)
    } else {
        (b, a)
    };
    let (d, l) = (long.along(), long.length());
    // A short piece's angle is loose: what its two ends stray from the long line counts.
    let leans = d.cross(short.along()).abs();
    if leans > (2.0f64 / short.length().max(1.0)).clamp(0.03, 0.16) {
        return None;
    }
    let (s, t) = ((short.a - long.a).dot(d), (short.b - long.a).dot(d));
    let (lo, hi) = (s.min(t), s.max(t));
    let between = (lo - l).max(-hi).max(0.0);
    // Two that lie side by side for most of the short one are two lines.
    let beside = (hi.min(l) - lo.max(0.0)).max(0.0);
    if beside > 0.5 * short.length() && long.off(short.a).max(long.off(short.b)) > 1.0 {
        return None;
    }
    if between > gap || between > 0.5 * (hi.max(l) - lo.min(0.0)) {
        return None;
    }
    let slack = 1.2 + between * 0.012;
    if long.off(short.a) > slack || long.off(short.b) > slack {
        return None;
    }
    // The line through both, each weighed by its length.
    let mut fit = Fit::default();
    for s in [long, short] {
        for k in 0..=8 {
            fit.push(s.a.lerp(s.b, f64::from(k) / 8.0), s.length());
        }
    }
    let (middle, along) = (fit.middle(), fit.along());
    let (lo, hi) = [long.a, long.b, short.a, short.b]
        .iter()
        .map(|p| (*p - middle).dot(along))
        .fold((f64::MAX, f64::MIN), |(l, h), t| (l.min(t), h.max(t)));
    let across = Vec2::new(-along.y, along.x);
    let side = long.light.scale(long.length()) + short.light.scale(short.length());
    let light = if across.dot(side) >= 0.0 {
        across
    } else {
        across.scale(-1.0)
    };
    let length = (hi - lo).max(1e-9);
    Some(Segment {
        a: middle + along.scale(lo),
        b: middle + along.scale(hi),
        light,
        seen: ((long.seen * long.length() + short.seen * short.length()) / length).min(1.0),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A photo lighter above a line through `at` that leans `degrees`, between `x0` and `x1`.
    fn leaning(degrees: f64, at: Vec2, x0: f64, x1: f64) -> Gray {
        let (s, c) = degrees.to_radians().sin_cos();
        Gray::from_fn(320, 200, |x, y| {
            let mut v = 0.0;
            for k in 0..16 {
                let p = Vec2::new(
                    f64::from(x) + (f64::from(k % 4) + 0.5) / 4.0,
                    f64::from(y) + (f64::from(k / 4) + 0.5) / 4.0,
                );
                let d = p - at;
                let (t, off) = (d.x * c + d.y * s, d.y * c - d.x * s);
                v += if off > 0.0 && (x0..x1).contains(&t) {
                    90.0
                } else {
                    130.0
                };
            }
            (v / 16.0) as u8
        })
    }

    #[test]
    fn an_edge_is_found_at_any_angle_and_to_a_fraction_of_a_pixel() {
        for degrees in [0.0f64, 3.0, 12.0, 47.0, -20.0] {
            let at = Vec2::new(160.0, 90.0);
            let (found, _) = find(&leaning(degrees, at, -70.0, 70.0), None, 40.0);
            let best = found
                .iter()
                .filter(|s| s.length() > 100.0)
                .min_by(|a, b| a.off(at).total_cmp(&b.off(at)));
            let Some(best) = best else {
                panic!("{degrees}: {found:?}");
            };
            let lean = best.along().y.atan2(best.along().x).to_degrees();
            let apart = (lean - degrees).rem_euclid(180.0);
            assert!(apart.min(180.0 - apart) < 0.4, "{degrees}: {lean}");
            assert!(best.off(at) < 0.3, "{degrees}: {}", best.off(at));
            assert!((best.length() - 140.0).abs() < 6.0, "{}", best.length());
        }
    }

    /// A long level edge near the top of the photo, bent into an arc 6 px deep.
    #[test]
    fn a_long_edge_a_wide_lens_bends_is_one_straight_edge_once_the_lens_is_known() {
        let lens = LensDistortion {
            k1: 0.03,
            ..LensDistortion::identity(960, 540)
        };
        let photo = Gray::from_fn(960, 540, |x, y| {
            let mut v = 0.0;
            for k in 0..16 {
                let p = lens.undistort(Vec2::new(
                    f64::from(x) + (f64::from(k % 4) + 0.5) / 4.0,
                    f64::from(y) + (f64::from(k / 4) + 0.5) / 4.0,
                ));
                v += if p.y > 36.0 && (40.0..920.0).contains(&p.x) {
                    90.0
                } else {
                    130.0
                };
            }
            (v / 16.0) as u8
        });
        let longest = |lens| merge(find(&photo, lens, 40.0).0, 40.0)[0];
        let told = longest(Some(&lens));
        assert!((told.length() - 880.0).abs() < 8.0, "{told:?}");
        for end in [told.a, told.b] {
            assert!((end.y - 36.0).abs() < 0.5, "{told:?}");
        }
        assert!(told.seen > 0.9, "{told:?}");
        // What this is for: fitted as the photo has it, the arc breaks.
        let untold = longest(None);
        assert!(untold.length() < 750.0, "{untold:?}");
    }

    #[test]
    fn pieces_of_one_edge_join_and_parallel_edges_do_not() {
        let piece = |x0: f64, x1: f64, y: f64| Segment {
            a: Vec2::new(x0, y),
            b: Vec2::new(x1, y + (x1 - x0) * 0.05),
            light: Vec2::new(0.0, -1.0),
            seen: 1.0,
        };
        let halves = vec![piece(0.0, 100.0, 50.0), piece(112.0, 200.0, 55.6)];
        let joined = merge(halves, 20.0);
        assert_eq!(joined.len(), 1);
        assert!((joined[0].length() - 200.0).abs() < 1.0);
        assert!(joined[0].seen > 0.9);
        // Too far apart, and side by side: two edges.
        assert_eq!(
            merge(
                vec![piece(0.0, 60.0, 50.0), piece(140.0, 200.0, 57.0)],
                20.0
            )
            .len(),
            2
        );
        assert_eq!(
            merge(vec![piece(0.0, 100.0, 50.0), piece(0.0, 100.0, 58.0)], 20.0).len(),
            2
        );
    }

    #[test]
    fn an_empty_or_flat_photo_has_no_edges() {
        assert!(find(&Gray::new(0, 0), None, 10.0).0.is_empty());
        let (found, loose) = find(&Gray::from_fn(64, 64, |_, _| 120), None, 10.0);
        assert!(found.is_empty());
        assert!(loose.data.iter().all(|v| *v == 0));
    }
}
