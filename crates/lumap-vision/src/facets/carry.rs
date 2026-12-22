//! Which plane carries a place, also where the camera read nothing there: a dark door panel lies
//! in its door, a black switch on its wall.
use super::border::ON;
use super::planes::Planes;
use super::readings::{relief, Reading, NONE};
use crate::features::{point_in_polygon, polygon_area};
use lumap_core::geom::{Homography, Mat3, Vec2};

/// The least readings that hold a plane by themselves.
const ENOUGH: usize = 12;
/// The least readings that say anything against a borrowed plane.
const SOME: usize = 3;
/// The share of the readings in a place that must lie on a plane for it to be the place's own.
const OWN: f64 = 0.6;
/// The way round an outline is cut into this many parts, to see on how many sides a plane is.
const PARTS: usize = 16;
/// A plane is around a place when it is beside at least this many of them.
const AROUND: usize = 4;

/// Where the plane of a place comes from, the best first.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Borrowed {
    /// Its own readings lie on it.
    No,
    /// It has readings of its own that no plane of the room fits, too few to hold a plane by
    /// themselves: they shift and tilt the plane around it.
    Steadied,
    /// It was read too little; this is the plane next to it, on most sides.
    Around,
    /// Nothing near it was read either: the main plane of the room.
    Room,
}

/// The plane that carries a place.
#[derive(Debug, Clone)]
pub struct Carried {
    /// The plane, by number in [`Planes::flat`]; for [`Borrowed::Steadied`] the one it began as.
    pub plane: usize,
    /// Where it was borrowed from.
    pub from: Borrowed,
    /// Its own readings on the plane.
    pub readings: usize,
    /// The share (0 to 1) of its own readings on the plane; 0 when it has none. Well under 1
    /// says the outline runs over more than one face.
    pub share: f64,
    /// On how much of the way round it the plane was read (0 to 1), for a borrowed one.
    pub around: f64,
    /// How far off its worst corner may be in projector pixels, if this is the right plane.
    pub corner_px: f64,
    /// How sure it is, 0 to 1.
    pub sure: f64,
    /// From straightened camera pixels to projector pixels.
    pub map: Homography,
    /// The outline in the projector's picture, corner by corner. It may reach past its border.
    pub lit: Vec<Vec2>,
}

/// The plane next to a place, and on how much of the way round.
struct Near {
    plane: usize,
    around: f64,
}

impl Planes {
    /// Which plane carries `outline` (places on the camera's photo), and from where it was
    /// borrowed when the camera did not read enough inside. `None` for fewer than three
    /// corners, or an outline no plane can put in front of the projector.
    #[must_use]
    pub fn carries(&self, outline: &[Vec2]) -> Option<Carried> {
        if outline.len() < 3 || outline.iter().any(|p| !p.is_finite()) || self.flat.is_empty() {
            return None;
        }
        let inside = self.inside(outline);
        let (best, on) = self.most(&inside);
        let share = on as f64 / inside.len().max(1) as f64;
        if on >= ENOUGH && share >= OWN {
            return self.carried(outline, best, Borrowed::No, (on, share), 0.0);
        }
        let near = self.beside(outline);
        let (plane, from, around) = near.map_or((0, Borrowed::Room, 0.0), |n| {
            (n.plane, Borrowed::Around, n.around)
        });
        let own: Vec<&Reading> = inside.iter().map(|r| r.0).collect();
        let fits = |plane: [f64; 3]| {
            let on = own.iter().filter(|r| self.readings.off(r, plane) <= ON);
            on.count()
        };
        let agree = fits(self.flat[plane].plane);
        let against = own.len() >= SOME && (agree as f64) < OWN * own.len() as f64;
        if against {
            if let Some((own_plane, doubt)) = self.steadied(outline, &own, plane) {
                let on = fits(own_plane);
                if on >= SOME && on as f64 >= OWN * own.len() as f64 {
                    let share = on as f64 / own.len() as f64;
                    return self.with(
                        outline,
                        (own_plane, Some(&doubt)),
                        Carried {
                            plane,
                            from: Borrowed::Steadied,
                            readings: on,
                            share,
                            around,
                            corner_px: 0.0,
                            sure: share,
                            map: Homography::identity(),
                            lit: Vec::new(),
                        },
                    );
                }
            }
            // Its readings hold no plane together: more than one face, or strays.
            if on >= ENOUGH {
                return self.carried(outline, best, Borrowed::No, (on, share), 0.0);
            }
        }
        let share = agree as f64 / own.len().max(1) as f64;
        self.carried(outline, plane, from, (agree, share), around)
    }

    /// [`Self::carries`] for an outline in the projector's picture.
    #[must_use]
    pub fn carries_lit(&self, lit: &[Vec2]) -> Option<Carried> {
        if lit.len() < 3 || lit.iter().any(|p| !p.is_finite()) || self.flat.is_empty() {
            return None;
        }
        // Each plane puts the outline somewhere else on the photo: right is the one that was
        // read there, or, where none was, the one that is around it.
        let on_photo = |n: usize| -> Option<Vec<Vec2>> {
            let photo = |p: &Vec2| self.to_photo(n, *p).filter(|q| q.is_finite());
            lit.iter().map(photo).collect()
        };
        let mut best: Option<(usize, usize, Vec<Vec2>)> = None;
        for n in 0..self.flat.len() {
            let Some(photo) = on_photo(n) else { continue };
            let there = self
                .inside(&photo)
                .iter()
                .filter(|r| r.1 == n as u32)
                .count();
            if best.as_ref().is_none_or(|b| there > b.0) {
                best = Some((there, n, photo));
            }
        }
        let (_, n, photo) = best?;
        let first = self.carries(&photo)?;
        if first.plane == n {
            return Some(first);
        }
        on_photo(first.plane)
            .and_then(|photo| self.carries(&photo))
            .or(Some(first))
    }

    /// The readings inside `outline` and the plane of each; a large place is sampled.
    fn inside(&self, outline: &[Vec2]) -> Vec<(&Reading, u32)> {
        let r = &self.readings;
        let step = ((polygon_area(outline) / 20_000.0).sqrt().ceil() as usize).max(1);
        let mut out = Vec::new();
        self.each_near(outline, 0.0, step, |i, p| {
            if let Some(reading) = r.get(i).filter(|_| point_in_polygon(p, outline)) {
                out.push((reading, self.read[i]));
            }
        });
        out
    }

    /// Every `step`th camera pixel of the upright box round `outline`, `by` pixels wider.
    fn each_near(&self, outline: &[Vec2], by: f64, step: usize, mut to: impl FnMut(usize, Vec2)) {
        let (w, h) = (self.readings.width, self.readings.height);
        let (mut lo, mut hi) = (outline[0], outline[0]);
        for p in outline {
            lo = Vec2::new(lo.x.min(p.x), lo.y.min(p.y));
            hi = Vec2::new(hi.x.max(p.x), hi.y.max(p.y));
        }
        let held = |v: f64, most: usize| v.clamp(0.0, most as f64) as usize;
        for y in (held(lo.y - by, h)..held(hi.y + by + 1.0, h)).step_by(step) {
            for x in (held(lo.x - by, w)..held(hi.x + by + 1.0, w)).step_by(step) {
                to(y * w + x, Vec2::new(x as f64 + 0.5, y as f64 + 0.5));
            }
        }
    }

    /// The plane with the most of `readings`, and how many.
    fn most(&self, readings: &[(&Reading, u32)]) -> (usize, usize) {
        let mut count = vec![0_usize; self.flat.len()];
        for (_, l) in readings {
            if let Some(c) = count.get_mut(*l as usize) {
                *c += 1;
            }
        }
        let mut best = (0, 0);
        for (n, &c) in count.iter().enumerate() {
            if c > best.1 {
                best = (n, c);
            }
        }
        best
    }

    /// The plane that was read beside `outline` on the most of its way round, looked for close
    /// by first.
    fn beside(&self, outline: &[Vec2]) -> Option<Near> {
        let cell = self.readings.cell as f64;
        let furthest = 16.0 * cell;
        let sides: Vec<(Vec2, Vec2, f64)> = {
            let mut way = 0.0;
            (0..outline.len())
                .map(|i| {
                    let (a, b) = (outline[i], outline[(i + 1) % outline.len()]);
                    let from = way;
                    way += a.distance(b);
                    (a, b, from)
                })
                .collect()
        };
        let whole = sides.last().map_or(0.0, |s| s.2 + s.0.distance(s.1));
        if whole <= 0.0 {
            return None;
        }
        let mut seen: Vec<(f64, usize, usize)> = Vec::new();
        self.each_near(outline, furthest, 2, |i, p| {
            let l = self.read[i];
            if l == NONE || l as usize >= self.flat.len() || point_in_polygon(p, outline) {
                return;
            }
            let mut best = (f64::INFINITY, 0.0);
            for (a, b, from) in &sides {
                let run = *b - *a;
                let t = ((p - *a).dot(run) / run.dot(run).max(1e-12)).clamp(0.0, 1.0);
                let away = p.distance(*a + run * t);
                if away < best.0 {
                    best = (away, from + t * run.length());
                }
            }
            if best.0 <= furthest {
                let part = (best.1 / whole * PARTS as f64) as usize;
                seen.push((best.0, part.min(PARTS - 1), l as usize));
            }
        });
        for reach in [1.0, 2.0, 4.0, 8.0, 16.0].map(|k| k * cell) {
            let mut there = vec![[0_u32; PARTS]; self.flat.len()];
            for (_, part, l) in seen.iter().filter(|s| s.0 <= reach) {
                there[*l][*part] += 1;
            }
            let best = there
                .iter()
                .enumerate()
                .map(|(n, parts)| {
                    let beside = parts.iter().filter(|c| **c > 0).count();
                    let all: u32 = parts.iter().sum();
                    (beside, all, std::cmp::Reverse(n))
                })
                .max()?;
            if best.0 >= AROUND {
                return Some(Near {
                    plane: best.2 .0,
                    around: best.0 as f64 / PARTS as f64,
                });
            }
        }
        None
    }

    /// The plane through a few readings, held near plane `from` where they say little: it may
    /// move freely enough to follow them, but tilts only as far as they insist.
    fn steadied(
        &self,
        outline: &[Vec2],
        own: &[&Reading],
        from: usize,
    ) -> Option<([f64; 3], Mat3)> {
        let r = &self.readings;
        let base = self.flat[from].plane;
        let n = outline.len() as f64;
        let spots: Vec<Vec2> = outline.iter().map(|p| r.eyes.spot(*p)).collect();
        let middle = spots.iter().fold(Vec2::ZERO, |a, &p| a + p) * (1.0 / n);
        let size = spots
            .iter()
            .map(|p| p.distance(middle))
            .fold(1e-9, f64::max);
        let step = f64::from(own.first()?.step);
        // In projector pixels: how far the plane may be moved, and tilted at the corners.
        let held = [4.0, 4.0, 40.0].map(|px: f64| 1.0 / (px * r.scale).powi(2));
        let mut kept: Vec<&Reading> = own.to_vec();
        let mut found = None;
        for _ in 0..3 {
            let mut a = [0.0_f64; 9];
            let mut b = [0.0_f64; 3];
            for (i, h) in held.iter().enumerate() {
                a[i * 4] = *h;
            }
            for q in &kept {
                let d = (q.spot - middle) * (1.0 / size);
                let x = [d.x, d.y, 1.0];
                let off = (q.k - relief(base, q.spot)) / step;
                let w = r.counts(q.band) / r.allowed(q.band).powi(2);
                for (i, u) in x.iter().enumerate() {
                    b[i] += w * u * off;
                    for (j, v) in x.iter().enumerate() {
                        a[i * 3 + j] += w * u * v;
                    }
                }
            }
            let inverse = Mat3(a).inverse()?;
            let t: [f64; 3] =
                std::array::from_fn(|i| (0..3).map(|j| inverse.at(i, j) * b[j]).sum::<f64>());
            let (u, v) = (t[0] * step / size, t[1] * step / size);
            let plane = [
                base[0] + u,
                base[1] + v,
                base[2] + t[2] * step - u * middle.x - v * middle.y,
            ];
            // The same doubt in the numbers of the planes: `x' = T x` turns `C` to `T' C T`.
            let turn = Mat3([
                step / size,
                0.0,
                -middle.x * step / size,
                0.0,
                step / size,
                -middle.y * step / size,
                0.0,
                0.0,
                step,
            ]);
            let m = turn.0;
            let back = Mat3([m[0], m[3], m[6], m[1], m[4], m[7], m[2], m[5], m[8]]);
            found = Some((plane, back.mul(&inverse).mul(&turn)));
            let before = kept.len();
            kept.retain(|q| r.off(q, plane) <= ON);
            if kept.len() == before || kept.len() < SOME {
                break;
            }
        }
        found
    }

    fn carried(
        &self,
        outline: &[Vec2],
        n: usize,
        from: Borrowed,
        (readings, share): (usize, f64),
        around: f64,
    ) -> Option<Carried> {
        let p = &self.flat[n];
        let sure = match from {
            Borrowed::No | Borrowed::Steadied => p.sure * share,
            // Beside it on every side is a good reason; one side is a guess.
            Borrowed::Around => p.sure * (0.2 + 0.6 * around),
            Borrowed::Room => p.sure * 0.15,
        };
        let out = Carried {
            plane: n,
            from,
            readings,
            share,
            around,
            corner_px: 0.0,
            sure,
            map: p.map,
            lit: Vec::new(),
        };
        self.with(outline, (p.plane, p.doubt.as_ref()), out)
    }

    /// Fills in what follows from the plane itself.
    fn with(
        &self,
        outline: &[Vec2],
        (plane, doubt): ([f64; 3], Option<&Mat3>),
        mut out: Carried,
    ) -> Option<Carried> {
        let eyes = &self.readings.eyes;
        out.map = eyes.map(plane)?;
        let lit: Option<Vec<Vec2>> = outline
            .iter()
            .map(|p| {
                out.map
                    .map(eyes.lens.undistort(*p))
                    .filter(|q| q.is_finite())
            })
            .collect();
        out.lit = lit?;
        out.corner_px = self.corner_px(outline, plane, doubt);
        if out.from == Borrowed::Steadied {
            out.sure /= 1.0 + out.corner_px / 4.0;
        }
        Some(out)
    }
}
