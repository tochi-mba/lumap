//! A scan's readings made ready for planes: each says how far off the room's reference plane
//! its place lies, a number that is linear on every flat face, and how finely it was read.
use super::moments::Moments;
use crate::correspondence::Correspondence;
use crate::homography::{self, RansacSettings, TwoViewRule};
use crate::lens::{fit_two_view_rule, LensDistortion};
use lumap_core::geom::{Homography, Mat3, Vec2};

/// No reading, or no plane.
pub(super) const NONE: u32 = u32::MAX;
/// The camera's picture that is read is cut into about this many cells across.
const ACROSS: f64 = 150.0;
/// Cells are from this to that many camera pixels wide.
const CELL: (f64, f64) = (5.0, 16.0);

/// How the camera and the projector see the room: the lens, and the rule that ties their pixels.
#[derive(Debug, Clone, Copy)]
pub(super) struct Eyes {
    pub lens: LensDistortion,
    pub rule: TwoViewRule,
    middle: Vec2,
    half: f64,
}

impl Eyes {
    /// The eyes of a scan. `rule` is the scan's own when it has one.
    fn new(
        corr: &Correspondence,
        lens: Option<&LensDistortion>,
        rule: Option<TwoViewRule>,
    ) -> Option<Self> {
        let identity = LensDistortion::identity(corr.cam_w, corr.cam_h);
        let lens = lens.copied().unwrap_or(identity);
        let rule = rule
            .or_else(|| fit_two_view_rule(corr, Some(&lens)))
            .or_else(|| from_main_plane(corr, &lens))?;
        Some(Self {
            lens,
            rule,
            middle: Vec2::new(f64::from(corr.cam_w), f64::from(corr.cam_h)) * 0.5,
            half: f64::from(corr.cam_w) * 0.5,
        })
    }

    /// The place `c` of the photo in the planes' own numbers: straight, about 0, about 1 wide.
    pub fn spot(&self, c: Vec2) -> Vec2 {
        (self.lens.undistort(c) - self.middle) * (1.0 / self.half)
    }

    /// The place of the photo a [`Self::spot`] stands for.
    pub fn photo(&self, spot: Vec2) -> Vec2 {
        self.lens.distort(self.middle + spot * self.half)
    }

    /// How many camera pixels one of a spot's units is.
    pub const fn unit(&self) -> f64 {
        self.half
    }

    /// The map from straightened camera pixels to projector pixels on `plane`.
    pub fn map(&self, plane: [f64; 3]) -> Option<Homography> {
        let [a, b, c] = plane;
        let (a, b) = (a / self.half, b / self.half);
        self.rule
            .plane_map([a, b, c - a * self.middle.x - b * self.middle.y])
    }

    /// How much relief one projector pixel is at `spot` on `plane`.
    pub fn step(&self, spot: Vec2, plane: [f64; 3]) -> Option<f64> {
        let cam = self.middle + spot * self.half;
        Some(self.rule.at_relief(cam, relief(plane, spot))?.1)
    }
}

/// The relief of `plane` at `spot`.
pub(super) fn relief(plane: [f64; 3], spot: Vec2) -> f64 {
    plane[0] * spot.x + plane[1] * spot.y + plane[2]
}

/// The rule of a room that is nearly all one plane.
fn from_main_plane(corr: &Correspondence, lens: &LensDistortion) -> Option<TwoViewRule> {
    let every = (corr.cam_w / 200).max(1);
    let mut seen: Vec<(Vec2, Vec2, u8)> = Vec::new();
    for y in (0..corr.cam_h).step_by(every as usize) {
        for x in (0..corr.cam_w).step_by(every as usize) {
            if let Some(p) = corr.get(x, y) {
                let c = lens.undistort(Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5));
                seen.push((c, p, corr.band((y * corr.cam_w + x) as usize)));
            }
        }
    }
    let some: Vec<_> = seen
        .iter()
        .step_by(seen.len().div_ceil(2500).max(1))
        .copied()
        .collect();
    let pairs: Vec<(Vec2, Vec2)> = some.iter().map(|r| (r.0, r.1)).collect();
    let weights: Vec<f64> = some
        .iter()
        .map(|r| Correspondence::band_weight(r.2))
        .collect();
    let limits: Vec<f64> = some
        .iter()
        .map(|r| Correspondence::band_tolerance(r.2))
        .collect();
    let settings = RansacSettings {
        threshold: 2.5,
        iterations: 400,
        seed: 7,
    };
    let (plane, _) = homography::ransac_weighted(&pairs, &weights, &limits, &settings)?;
    let off: Vec<(Vec2, Vec2, u8)> = seen
        .into_iter()
        .filter(|r| {
            plane
                .map(r.0)
                .is_none_or(|q| q.distance(r.1) > 4.0 * Correspondence::band_sigma(r.2))
        })
        .collect();
    let rule = TwoViewRule::from_plane(&plane, &off);
    if rule.e[2].abs() < 1e-9 || off.is_empty() {
        return Some(rule);
    }
    let parallel = parallel_rule(&plane, &off);
    let rms = |r: &TwoViewRule| {
        let (mut sum, mut n) = (0.0f64, 0.0f64);
        for &(cam, proj, band) in &off {
            let cap = 6.0 * Correspondence::band_sigma(band);
            let err = r
                .epipolar_error_px(cam, proj)
                .map_or(cap, |e| e.abs().min(cap));
            sum += err * err;
            n += 1.0;
        }
        (sum / n.max(1.0)).sqrt()
    };
    let (r_fin, r_par) = (rms(&rule), rms(&parallel));
    Some(if r_fin < 0.85 * r_par && r_par - r_fin > 0.25 {
        rule
    } else {
        parallel
    })
}

/// The rule with its epipole at infinity in the mean direction of `off` from `plane`.
fn parallel_rule(plane: &Homography, off: &[(Vec2, Vec2, u8)]) -> TwoViewRule {
    let (mut xx, mut xy, mut yy) = (0.0, 0.0, 0.0);
    for &(cam, proj, band) in off {
        let Some(q) = plane.map(cam).filter(|q| q.is_finite()) else {
            continue;
        };
        let allowed = 2.0 * Correspondence::band_sigma(band);
        let (x, y) = ((proj.x - q.x) / allowed, (proj.y - q.y) / allowed);
        xx += x * x;
        xy += x * y;
        yy += y * y;
    }
    let most = f64::midpoint(xx, yy) + f64::midpoint(xx, -yy).hypot(xy);
    let (one, two) = ([most - yy, xy], [xy, most - xx]);
    let dir = if one[0].hypot(one[1]) > two[0].hypot(two[1]) {
        one
    } else {
        two
    };
    let len = dir[0].hypot(dir[1]);
    let e = if len > 1e-300 {
        [dir[0] / len, dir[1] / len, 0.0]
    } else {
        [1.0, 0.0, 0.0]
    };
    let s = plane.matrix().0;
    let f = Mat3([0.0, 0.0, e[1], 0.0, 0.0, -e[0], -e[1], e[0], 0.0]).mul(&Mat3(s));
    TwoViewRule {
        f: f.0,
        e,
        s,
        median_err_px: 0.0,
        median_sigma: 0.0,
        off_plane_fraction: 0.0,
        misread_fraction: 0.0,
        samples: off.len(),
    }
}

/// One camera pixel's reading.
#[derive(Debug, Clone, Copy)]
pub(super) struct Reading {
    /// Its place, as [`Eyes::spot`] gives it.
    pub spot: Vec2,
    /// Its relief.
    pub k: f64,
    /// How much relief one projector pixel is here.
    pub step: f32,
    /// How far, in projector pixels, it lies off the line its place allows: no plane can help.
    pub aside: f32,
    /// How many of the finest stripes were not read.
    pub band: u8,
}

/// Every reading that can be right, and what is known of them all.
#[derive(Debug, Clone)]
pub(super) struct Readings {
    pub eyes: Eyes,
    pub width: usize,
    pub height: usize,
    pub all: Vec<Reading>,
    /// For every camera pixel, its place in `all`, or [`NONE`].
    pub at: Vec<u32>,
    /// Projector pixels to a camera pixel.
    pub scale: f64,
    /// Side of a cell, in camera pixels.
    pub cell: usize,
    /// How far, in projector pixels, a fine reading may be off its plane by noise alone.
    pub slack: f64,
    /// Planes that put the light this near each other, in projector pixels, are one.
    pub same: f64,
}

/// The width of the middle 96 % of `v`, and at least 1.
fn spread(mut v: Vec<f64>) -> f64 {
    v.sort_by(f64::total_cmp);
    let last = v.len().saturating_sub(1);
    let at = |part: usize| v.get(last * part / 100).copied().unwrap_or(0.0);
    (at(98) - at(2)).max(1.0)
}

impl Readings {
    /// `None` when the scan read too little to tell anything.
    pub fn new(
        corr: &Correspondence,
        lens: Option<&LensDistortion>,
        rule: Option<TwoViewRule>,
    ) -> Option<Self> {
        let (width, height) = (corr.cam_w as usize, corr.cam_h as usize);
        if corr.proj.len() != width * height || width < 8 || height < 8 {
            return None;
        }
        let mut sides: [Vec<f64>; 4] = Default::default();
        for y in (0..corr.cam_h).step_by(3) {
            for x in (0..corr.cam_w).step_by(3) {
                if let Some(p) = corr.get(x, y) {
                    for (side, v) in sides.iter_mut().zip([f64::from(x), f64::from(y), p.x, p.y]) {
                        side.push(v);
                    }
                }
            }
        }
        if sides[0].len() < 24 {
            return None;
        }
        let [x, y, px, py] = sides.map(spread);
        let scale = (px * py / (x * y)).sqrt().max(0.25);
        let mut out = Self {
            eyes: Eyes::new(corr, lens, rule)?,
            width,
            height,
            all: Vec::new(),
            at: vec![NONE; width * height],
            scale,
            cell: (x / ACROSS).round().clamp(CELL.0, CELL.1) as usize,
            slack: (0.3 * scale).max(0.4),
            same: (0.5 * scale).max(0.75),
        };
        out.fill(corr);
        (out.all.len() >= 24).then_some(out)
    }

    fn fill(&mut self, corr: &Correspondence) {
        for y in 0..self.height {
            for x in 0..self.width {
                let Some(p) = corr.get(x as u32, y as u32) else {
                    continue;
                };
                let i = y * self.width + x;
                let band = corr.band(i);
                let spot = self.eyes.spot(Vec2::new(x as f64 + 0.5, y as f64 + 0.5));
                let cam = self.eyes.middle + spot * self.eyes.half;
                let Some(r) = self.eyes.rule.relief(cam, p, band) else {
                    continue;
                };
                // Off its line by this much, it was read wrong whatever plane it is on.
                let most = 3.0 * Correspondence::band_sigma(band) + 0.5 * self.scale;
                if !r.k.is_finite() || !r.g.is_finite() || r.line_err_px.abs() > most {
                    continue;
                }
                self.at[i] = self.all.len() as u32;
                self.all.push(Reading {
                    spot,
                    k: r.k,
                    step: r.g as f32,
                    aside: r.line_err_px as f32,
                    band,
                });
            }
        }
    }

    /// The reading of camera pixel `i`.
    pub fn get(&self, i: usize) -> Option<&Reading> {
        self.all.get(*self.at.get(i)? as usize)
    }

    /// How far a reading may be off its plane, in projector pixels: one spread, its stripe's
    /// width and the noise together.
    pub fn allowed(&self, band: u8) -> f64 {
        if band <= 1 {
            return self.slack;
        }
        self.slack
            .hypot(Correspondence::band_width(band) / 12.0_f64.sqrt())
    }

    /// How much a reading counts: all the camera pixels in one unread stripe say one thing.
    pub fn counts(&self, band: u8) -> f64 {
        let across = self.scale / Correspondence::band_width(band);
        (across * across).min(1.0)
    }

    /// How far `r` is off `plane`, in [`Self::allowed`] spreads.
    pub fn off(&self, r: &Reading, plane: [f64; 3]) -> f64 {
        (r.k - relief(plane, r.spot)).abs() / (f64::from(r.step) * self.allowed(r.band))
    }

    /// Adds `r` to `sum`.
    pub fn add(&self, sum: &mut Moments, r: &Reading) {
        let counts = self.counts(r.band);
        let step = f64::from(r.step);
        let spread = step * self.allowed(r.band);
        sum.add(r.spot, r.k, counts / (spread * spread), counts, step);
    }
}
