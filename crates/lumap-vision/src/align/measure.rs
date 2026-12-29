//! Where each side's projected line landed against the object's real edge, in camera pixels.

use super::code::{AreaBounds, CodePlan};
use super::{inset, median, Side};
use crate::features::prepared::Prepared;
use crate::features::shapes::{edge_offset_step, Step};
use crate::image::{Gray, Rgba};
use crate::lens::LensDistortion;
use crate::outline::BLOWN;
use crate::response::CameraResponse;
use lumap_core::geom::Vec2;

/// Assumed 1-sigma single-edge noise before dual-inset extrapolation amplification (camera px).
const BASE_EDGE_SIGMA_PX: f64 = 0.02;

/// Samples along a straight side.
const STRAIGHT_SAMPLES: usize = 16;
/// A straight side is sampled over this middle share of it, away from the corners, where the
/// neighbouring sides' lines are.
const MIDDLE: (f64, f64) = (0.08, 0.92);
/// The fewest samples a straight side is measured from (as `end_offsets` wanted).
const LEAST_STRAIGHT: usize = 5;
/// Camera pixels between samples along a curved side.
const CURVE_SPACING: f64 = 4.0;
/// The shortest side measured, in camera pixels.
const SHORTEST: f64 = 12.0;
/// The share of a side's samples the scan must place in the camera's picture.
const IN_CAMERA: f64 = 0.6;
/// The share of a side's samples that must find the object's edge.
const EDGE_SHARE: f64 = 0.5;
/// The share of a curved side's samples that must see the line.
const LINE_SHARE: f64 = 0.4;
/// The two halves of a straight side whose offsets agree within this many camera pixels give
/// it one offset (a line moved, not slanted).
const FLAT: f64 = 0.4;
/// How far inside the edge the object is looked at for being over-exposed.
const INSIDE: f64 = 3.0;

/// How the check looks.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Settings {
    /// How far either side of where the line should be the object's edge is looked for, in
    /// camera pixels.
    pub edge_reach: f64,
    /// How far either side of the edge the line is looked for, in camera pixels.
    pub line_reach: f64,
    /// The line counts as seen where it adds this many grey levels.
    pub least: f64,
    /// A side within this many camera pixels of its edge, at both ends, is aligned.
    pub tolerance: f64,
    /// Which way the brightness steps across the object's edge, going outwards.
    pub step: Step,
    /// A side within this many projector pixels of the picture's edge runs along the frame.
    pub frame_margin: f64,
}

impl Default for Settings {
    fn default() -> Self {
        Self {
            edge_reach: 4.0,
            line_reach: 8.0,
            least: 12.0,
            tolerance: 1.0,
            step: Step::Either,
            frame_margin: 2.0,
        }
    }
}

/// Why a side was not measured.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    /// It runs along the projector's own frame: the light stops there whatever is on the wall.
    OnFrame,
    /// The room scan cannot place it in the camera's picture.
    NotInCamera,
    /// It is too short in the camera's picture.
    TooShort,
    /// No edge of the object was found along it.
    NoEdge,
    /// Its line was not seen.
    NoLine,
    /// The object is over-exposed along it: a line blooms on white and cannot be placed.
    OverExposed,
    /// The surface is too narrow for inset-light checking.
    TooNarrow,
    /// Observed inset spacing or on/off code disagreed with this surface.
    WrongTarget,
}

impl Why {
    /// A short name for scripts.
    pub fn code(self) -> &'static str {
        match self {
            Self::OnFrame => "on_frame",
            Self::NotInCamera => "not_in_camera",
            Self::TooShort => "too_short",
            Self::NoEdge => "no_edge",
            Self::NoLine => "no_line",
            Self::OverExposed => "over_exposed",
            Self::TooNarrow => "too_narrow",
            Self::WrongTarget => "wrong_target",
        }
    }

    /// Why, in words.
    pub fn text(self) -> &'static str {
        match self {
            Self::OnFrame => "it runs along the projector's frame, not an edge of the object",
            Self::NotInCamera => "the room scan cannot place it in the camera's picture",
            Self::TooShort => "it is too short in the camera's picture",
            Self::NoEdge => "no edge of the object was found along it",
            Self::NoLine => "its projected line was not seen",
            Self::OverExposed => "the object is over-exposed there, so the line cannot be placed",
            Self::TooNarrow => "too narrow to check",
            Self::WrongTarget => "the light fell on something else",
        }
    }
}

/// One place along a side where the line was seen.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Sample {
    /// How far along the side, 0 to 1, as [`Side::at`] counts it.
    pub s: f64,
    /// The object's edge there, in camera pixels.
    pub edge: Vec2,
    /// The outward normal there, in the camera's picture.
    pub normal: Vec2,
    /// Where the line landed, camera pixels along `normal` from the edge (negative: inside).
    /// On a curved side, the median of five neighbours, so one stray reading cannot kink it.
    pub offset: f64,
}

/// A measured side.
#[derive(Debug, Clone, PartialEq)]
pub struct Reading {
    /// Where the line was seen.
    pub samples: Vec<Sample>,
    /// A straight side's offsets carried out to its two ends, camera pixels.
    pub ends: Option<(f64, f64)>,
    /// The median offset, with its sign.
    pub median: f64,
    /// The largest offset, without its sign: at an end for a straight side.
    pub worst: f64,
}

/// What became of one side.
#[derive(Debug, Clone, PartialEq)]
pub enum Measure {
    /// It was measured.
    Measured(Reading),
    /// It was not, and why.
    Not(Why),
}

/// One side checked.
#[derive(Debug, Clone, PartialEq)]
pub struct Check {
    /// Where it is in the camera's picture (its edge where one was found), for drawing.
    pub cam: Vec<Vec2>,
    /// What was found.
    pub result: Measure,
}

impl Check {
    fn not(cam: Vec<Vec2>, why: Why) -> Self {
        Self {
            cam,
            result: Measure::Not(why),
        }
    }

    /// The reading, when the side was measured.
    pub fn reading(&self) -> Option<&Reading> {
        match &self.result {
            Measure::Measured(r) => Some(r),
            Measure::Not(_) => None,
        }
    }

    /// Why it was not measured.
    pub fn why(&self) -> Option<Why> {
        match self.result {
            Measure::Measured(_) => None,
            Measure::Not(w) => Some(w),
        }
    }

    /// Whether it is within `tolerance` camera pixels; `None` when it was not measured.
    pub fn within(&self, tolerance: f64) -> Option<bool> {
        self.reading().map(|r| r.worst <= tolerance)
    }
}

/// The two photos: the wall under plain grey, and the line alone
/// ([`crate::outline::line_alone`]: the photo with the lines on, less the plain one).
pub struct Photos<'a> {
    /// The wall with the grey field and no lines.
    pub plain: &'a Rgba,
    /// The lines alone.
    pub line: &'a Gray,
    /// How the camera's lens bends both, when the room scan measured it: a straight edge is
    /// straight only once that is taken out.
    pub lens: Option<LensDistortion>,
}

/// The coded inset photo pairs for one projector wall.
pub struct CodedPhotos<'a> {
    /// `(A, B)` camera frames for each pair index in the [`CodePlan`].
    pub pairs: &'a [(Gray, Gray)],
    /// Black reference frame from the room scan (subtracted in linear light when provided).
    pub black: Option<&'a Gray>,
    /// Camera response curve used to linearize pixels (gamma 2.2 fallback when `None`).
    pub response: Option<&'a CameraResponse>,
    /// Optional lens distortion measured by the scan.
    pub lens: Option<LensDistortion>,
}

/// Result of measuring every side of one surface with coded inset light.
#[derive(Debug, Clone, PartialEq)]
pub struct CodedReading {
    /// Per-side checks aligned with the input `sides`.
    pub checks: Vec<Check>,
    /// Estimated 1-sigma uncertainty (camera px) per measured side.
    pub sigma_px: Vec<Option<f64>>,
}

/// Measures every side of `area_idx` using coded inset photo pairs in linear light.
#[allow(clippy::too_many_arguments)] // Keep the captured inputs explicit at the call site.
pub fn measure_coded(
    sides: &[Side],
    area_idx: usize,
    areas: &[AreaBounds],
    plan: &CodePlan,
    frame: (u32, u32),
    photos: &CodedPhotos<'_>,
    to_cam: &dyn Fn(Vec2) -> Option<Vec2>,
    scale_at: &dyn Fn(Vec2) -> Option<f64>,
    settings: &Settings,
) -> CodedReading {
    let outward = winding(sides, to_cam);
    let cam_of =
        |side: &Side| -> Vec<Vec2> { side.points.iter().filter_map(|p| to_cam(*p)).collect() };
    let all_not = |why: Why| CodedReading {
        checks: sides.iter().map(|s| Check::not(cam_of(s), why)).collect(),
        sigma_px: vec![None; sides.len()],
    };
    let (Some(area), Some(assign)) = (areas.get(area_idx), plan.assignments.get(area_idx)) else {
        return all_not(Why::NoLine);
    };
    let Some((inset_small, inset_large)) = inset::choose_insets(inset::min_width_px(&area.poly))
    else {
        return all_not(Why::TooNarrow);
    };
    let min_width = inset::min_width_px(&area.poly);
    if assign.pairs.is_empty() || photos.pairs.len() < plan.pair_count {
        return all_not(Why::NoLine);
    }
    if let Some(Err(why)) = verify_area_code(area_idx, areas, plan, inset_small, photos, to_cam) {
        return all_not(why);
    }
    let ctx = CodedLook {
        photos,
        assign_pairs: &assign.pairs,
        insets: (inset_small, inset_large),
        min_width,
        outward,
        settings,
        to_cam,
        scale_at,
    };
    let mut checks = Vec::with_capacity(sides.len());
    let mut sigmas = Vec::with_capacity(sides.len());
    for side in sides {
        if side.points.len() < 2 {
            checks.push(Check::not(Vec::new(), Why::TooShort));
            sigmas.push(None);
        } else if on_frame(side, frame, settings.frame_margin) {
            checks.push(Check::not(cam_of(side), Why::OnFrame));
            sigmas.push(None);
        } else {
            let (check, sigma) = ctx.side(side);
            checks.push(check);
            sigmas.push(sigma);
        }
    }
    CodedReading {
        checks,
        sigma_px: sigmas,
    }
}

fn verify_area_code(
    area_idx: usize,
    areas: &[AreaBounds],
    plan: &CodePlan,
    inset_small: f64,
    photos: &CodedPhotos<'_>,
    to_cam: &dyn Fn(Vec2) -> Option<Vec2>,
) -> Option<Result<(), Why>> {
    let area = &areas[area_idx];
    let inner = inset::inset_polygon(&area.poly, inset_small).unwrap_or_else(|| area.poly.clone());
    let n = inner.len();
    if n == 0 {
        return None;
    }
    let centroid = inner.iter().fold(Vec2::ZERO, |acc, p| acc + *p) * (1.0 / n as f64);
    let mut candidates = vec![centroid];
    for p in &inner {
        candidates.push(centroid.lerp(*p, 0.5));
    }
    let cam_pts: Vec<Vec2> = candidates
        .into_iter()
        .filter(|&p| {
            !areas.iter().enumerate().any(|(j, other)| {
                j != area_idx && other.z > area.z && inset::point_in_polygon(p, &other.poly)
            })
        })
        .filter_map(to_cam)
        .collect();
    if cam_pts.is_empty() {
        return None;
    }
    let mut observed = Vec::with_capacity(plan.pair_count);
    let mut max_signal = 0.0_f64;
    for pair in photos.pairs.iter().take(plan.pair_count) {
        let diffs: Vec<f64> = cam_pts
            .iter()
            .map(|&c| {
                inset::sample_linear(&pair.0, c, photos.response)
                    - inset::sample_linear(&pair.1, c, photos.response)
            })
            .collect();
        let med = median(diffs);
        max_signal = max_signal.max(med.abs());
        observed.push(med > 0.0);
    }
    if max_signal < 1e-4 {
        return Some(Err(Why::NoLine));
    }
    if plan.verify_code(area_idx, &observed) {
        Some(Ok(()))
    } else {
        Some(Err(Why::WrongTarget))
    }
}

struct CodedLook<'a> {
    photos: &'a CodedPhotos<'a>,
    assign_pairs: &'a [usize],
    insets: (f64, f64),
    min_width: f64,
    outward: f64,
    settings: &'a Settings,
    to_cam: &'a dyn Fn(Vec2) -> Option<Vec2>,
    scale_at: &'a dyn Fn(Vec2) -> Option<f64>,
}

impl CodedLook<'_> {
    fn normal(&self, d: Vec2) -> Option<Vec2> {
        let len = d.length();
        (len > 1e-9 && len.is_finite()).then(|| Vec2::new(d.y, -d.x) * (self.outward / len))
    }

    fn sample_crossing(
        &self,
        pair_idx: usize,
        edge: Vec2,
        n: Vec2,
        positions: &[f64],
    ) -> Option<f64> {
        let pair = self.photos.pairs.get(pair_idx)?;
        let mut a_lin = Vec::with_capacity(positions.len());
        let mut b_lin = Vec::with_capacity(positions.len());
        let mut blk = Vec::with_capacity(positions.len());
        for &o in positions {
            let p = edge + n * o;
            a_lin.push(inset::sample_linear(&pair.0, p, self.photos.response));
            b_lin.push(inset::sample_linear(&pair.1, p, self.photos.response));
            let bl = self.photos.black.map_or(0.0, |img| {
                inset::sample_linear(img, p, self.photos.response)
            });
            blk.push(bl);
        }
        inset::zero_crossing(&a_lin, &b_lin, &blk, positions)
    }

    fn offset_at(&self, edge: Vec2, n: Vec2) -> Result<f64, inset::InsetWhy> {
        let sc = (self.scale_at)(edge)
            .filter(|v| v.is_finite() && *v > 0.0)
            .unwrap_or(1.0);
        let (inset_small, inset_large) = self.insets;
        let reach = self.settings.line_reach.clamp(2.0, 24.0);
        let inner_cap = -(self.min_width * 0.5 * sc).max(2.0);
        let window_for = |inset_d: f64| -> Vec<f64> {
            let center = -inset_d * sc;
            let lo = (center - reach).max(inner_cap).min(center - 1.0);
            let hi = center + reach;
            let step = 0.25_f64.max((hi - lo) / 128.0);
            let mut pos = Vec::new();
            let mut o = lo;
            while o <= hi + 1e-9 {
                pos.push(o);
                o += step;
            }
            pos
        };
        let dual = self.assign_pairs.len() >= 2;
        let l_small = self.sample_crossing(self.assign_pairs[0], edge, n, &window_for(inset_small));
        if !dual {
            let ls = l_small.ok_or(inset::InsetWhy::NoCrossing)?;
            return inset::estimate_single_inset_edge(ls, inset_small, sc)
                .ok_or(inset::InsetWhy::NoCrossing);
        }
        let l_large = self.sample_crossing(self.assign_pairs[1], edge, n, &window_for(inset_large));
        let reading = inset::measure_inset_pair(
            l_small,
            l_large,
            -inset_small,
            -inset_large,
            sc,
            BASE_EDGE_SIGMA_PX,
            true,
        )?;
        Ok(reading.edge_pos)
    }

    fn side(&self, side: &Side) -> (Check, Option<f64>) {
        let (a, b) = (side.points[0], side.points[side.points.len() - 1]);
        let (Some(ca), Some(cb)) = ((self.to_cam)(a), (self.to_cam)(b)) else {
            let cam = [a, b].iter().filter_map(|p| (self.to_cam)(*p)).collect();
            return (Check::not(cam, Why::NotInCamera), None);
        };
        let len = ca.distance(cb);
        if len.is_nan() || len < SHORTEST {
            return (Check::not(vec![ca, cb], Why::TooShort), None);
        }
        let Some(n) = self.normal(cb - ca) else {
            return (Check::not(vec![ca, cb], Why::TooShort), None);
        };
        let count = if side.straight {
            STRAIGHT_SAMPLES
        } else {
            (len / CURVE_SPACING).ceil().clamp(6.0, 64.0) as usize
        };
        let (s0, s1) = if side.straight { MIDDLE } else { (0.05, 0.95) };
        let probes: Vec<(f64, Vec2)> = (0..count)
            .filter_map(|k| {
                let s = s0 + (s1 - s0) * k as f64 / (count - 1).max(1) as f64;
                (self.to_cam)(side.at(s)).map(|c| (s, c))
            })
            .collect();
        if (probes.len() as f64) < IN_CAMERA * count as f64 {
            return (Check::not(vec![ca, cb], Why::NotInCamera), None);
        }
        let mut samples = Vec::new();
        let mut mismatches = 0usize;
        let m = probes.len();
        for (i, (s, c)) in probes.iter().enumerate() {
            let local_n = if side.straight {
                n
            } else {
                let d = probes[(i + 1).min(m - 1)].1 - probes[i.saturating_sub(1)].1;
                self.normal(d).unwrap_or(n)
            };
            match self.offset_at(*c, local_n) {
                Ok(offset) => samples.push(Sample {
                    s: *s,
                    edge: *c,
                    normal: local_n,
                    offset,
                }),
                Err(inset::InsetWhy::ScaleMismatch | inset::InsetWhy::WrongCode) => {
                    mismatches += 1;
                }
                Err(_) => {}
            }
        }
        let cam = if side.straight {
            vec![ca, cb]
        } else {
            probes.iter().map(|p| p.1).collect()
        };
        let need = if side.straight { LEAST_STRAIGHT } else { 4 };
        if samples.len() < need {
            let why = if mismatches > samples.len() && mismatches > 0 {
                Why::WrongTarget
            } else {
                Why::NoLine
            };
            return (Check::not(cam, why), None);
        }
        let noise_amp = if self.assign_pairs.len() >= 2 {
            inset::noise_amplification(self.insets.0, self.insets.1)
        } else {
            1.0
        };
        finish_coded_side(side.straight, cam, samples, BASE_EDGE_SIGMA_PX * noise_amp)
    }
}

fn finish_coded_side(
    straight: bool,
    cam: Vec<Vec2>,
    mut samples: Vec<Sample>,
    floor_sigma: f64,
) -> (Check, Option<f64>) {
    let vals: Vec<f64> = samples.iter().map(|x| x.offset).collect();
    let sigma = side_sigma(&vals, floor_sigma);
    if straight {
        let pairs: Vec<(f64, f64)> = samples.iter().map(|x| (x.s, x.offset)).collect();
        let (ka, kb) = end_offsets(&pairs);
        return (
            Check {
                cam,
                result: Measure::Measured(Reading {
                    median: median(vals),
                    worst: ka.abs().max(kb.abs()),
                    ends: Some((ka, kb)),
                    samples,
                }),
            },
            Some(sigma),
        );
    }
    let raw: Vec<Option<f64>> = samples.iter().map(|x| Some(x.offset)).collect();
    for (x, o) in samples.iter_mut().zip(running_median(&fill_line(&raw), 2)) {
        x.offset = o;
    }
    let smoothed: Vec<f64> = samples.iter().map(|x| x.offset).collect();
    (
        Check {
            cam,
            result: Measure::Measured(Reading {
                median: median(smoothed.clone()),
                worst: smoothed.iter().map(|v| v.abs()).fold(0.0, f64::max),
                ends: None,
                samples,
            }),
        },
        Some(sigma),
    )
}

fn side_sigma(offsets: &[f64], floor_sigma: f64) -> f64 {
    if offsets.len() < 2 {
        return floor_sigma;
    }
    let n = offsets.len() as f64;
    let mean = offsets.iter().sum::<f64>() / n;
    let var = offsets.iter().map(|v| (v - mean).powi(2)).sum::<f64>() / (n - 1.0);
    (var.sqrt() / n.sqrt()).max(floor_sigma)
}

/// Measures every side of one outline. `frame` is the projector's size in pixels; `to_cam`
/// carries a projector pixel to where the camera sees it (the room scan).
pub fn measure(
    sides: &[Side],
    frame: (u32, u32),
    photos: &Photos<'_>,
    to_cam: &dyn Fn(Vec2) -> Option<Vec2>,
    settings: &Settings,
) -> Vec<Check> {
    measure_with_response(sides, frame, photos, None, to_cam, settings)
}

/// Same as [`measure`], linearizing `photos.plain` in `f32` via `response` when provided so
/// edges are measured in true linear light rather than curved 8-bit brightness.
pub fn measure_with_response(
    sides: &[Side],
    frame: (u32, u32),
    photos: &Photos<'_>,
    response: Option<&CameraResponse>,
    to_cam: &dyn Fn(Vec2) -> Option<Vec2>,
    settings: &Settings,
) -> Vec<Check> {
    let prep = response.map_or_else(
        || Prepared::grey(photos.plain),
        |r| Prepared::linear_grey(photos.plain, r),
    );
    let look = Look {
        prep,
        plain: Gray::from_rgba(photos.plain),
        line: photos.line,
        lens: photos.lens,
        settings,
        outward: winding(sides, to_cam),
        to_cam,
    };
    sides
        .iter()
        .map(|side| {
            if side.points.len() < 2 {
                return Check::not(Vec::new(), Why::TooShort);
            }
            if on_frame(side, frame, settings.frame_margin) {
                let cam = side.points.iter().filter_map(|p| to_cam(*p)).collect();
                return Check::not(cam, Why::OnFrame);
            }
            if side.straight {
                look.straight(side)
            } else {
                look.curved(side)
            }
        })
        .collect()
}

/// Which way out of the outline is, in the camera's picture: `1` when the outward normal of a
/// side going `d` is `(d.y, -d.x)`, `-1` when it is the other way.
fn winding(sides: &[Side], to_cam: &dyn Fn(Vec2) -> Option<Vec2>) -> f64 {
    let ring = |f: &dyn Fn(Vec2) -> Option<Vec2>| -> Vec<Vec2> {
        sides
            .iter()
            .flat_map(|s| s.points.iter().take(s.points.len().saturating_sub(1)))
            .filter_map(|p| f(*p))
            .collect()
    };
    let mut points = ring(to_cam);
    if points.len() < 3 {
        points = ring(&|p| Some(p));
    }
    let n = points.len();
    let turning: f64 = (0..n).map(|i| points[i].cross(points[(i + 1) % n])).sum();
    if turning < 0.0 {
        -1.0
    } else {
        1.0
    }
}

/// Whether most of a side lies within `margin` pixels of the projector's frame.
fn on_frame(side: &Side, frame: (u32, u32), margin: f64) -> bool {
    let (w, h) = (f64::from(frame.0), f64::from(frame.1));
    let count = 20;
    let near = (0..count)
        .map(|k| side.at(k as f64 / (count - 1) as f64))
        .filter(|p| p.x <= margin || p.y <= margin || p.x >= w - margin || p.y >= h - margin)
        .count();
    near * 2 >= count
}

/// What the line looked like at one place.
enum Seen {
    At(f64),
    Blown,
    Nothing,
}

/// The photos, ready to look at.
struct Look<'a> {
    prep: Prepared,
    plain: Gray,
    line: &'a Gray,
    lens: Option<LensDistortion>,
    settings: &'a Settings,
    outward: f64,
    to_cam: &'a dyn Fn(Vec2) -> Option<Vec2>,
}

impl Look<'_> {
    /// The outward normal of a direction `d` (not necessarily unit) in the camera's picture.
    fn normal(&self, d: Vec2) -> Option<Vec2> {
        let len = d.length();
        (len > 1e-9 && len.is_finite()).then(|| Vec2::new(d.y, -d.x) * (self.outward / len))
    }

    /// The edge's offset along `n` from `p`, where one is found.
    fn edge(&self, p: Vec2, n: Vec2) -> Option<f64> {
        let s = self.settings;
        edge_offset_step(&self.prep, p, n, s.edge_reach, s.step).or_else(|| {
            if (s.edge_reach - 4.0).abs() < 1e-6 {
                edge_offset_step(&self.prep, p, n, 8.0, s.step)
            } else {
                None
            }
        })
    }

    /// Where the line is along `n` from the edge point `q`: the centre of its light over the
    /// bright run round its peak, down to half the peak. Nothing when the run reaches the end
    /// of the search (the line is further away, or something else is lit).
    fn line_at(&self, q: Vec2, n: Vec2) -> Seen {
        let inside = q - n * INSIDE;
        if self.plain.sample(inside.x, inside.y) >= f64::from(BLOWN) {
            return Seen::Blown;
        }
        let steps = (self.settings.line_reach.clamp(1.0, 24.0) * 4.0).round() as i64;
        let profile: Vec<(f64, f64)> = (-steps..=steps)
            .map(|k| {
                let o = k as f64 * 0.25;
                let p = q + n * o;
                (o, self.line.sample(p.x, p.y))
            })
            .collect();
        let Some((peak, top)) = profile
            .iter()
            .enumerate()
            .map(|(i, (_, v))| (i, *v))
            .max_by(|a, b| a.1.total_cmp(&b.1))
        else {
            return Seen::Nothing;
        };
        if top < self.settings.least {
            return Seen::Nothing;
        }
        let (mut lo, mut hi) = (peak, peak);
        while lo > 0 && profile[lo - 1].1 > top / 2.0 {
            lo -= 1;
        }
        while hi + 1 < profile.len() && profile[hi + 1].1 > top / 2.0 {
            hi += 1;
        }
        if lo == 0 || hi + 1 == profile.len() {
            return Seen::Nothing;
        }
        // Weighted by the light above half the peak, so where the run is cut off matters little.
        let run = &profile[lo..=hi];
        let weight: f64 = run.iter().map(|(_, v)| v - top / 2.0).sum();
        if weight <= 0.0 {
            return Seen::Nothing;
        }
        Seen::At(run.iter().map(|(o, v)| o * (v - top / 2.0)).sum::<f64>() / weight)
    }

    /// A straight side: one edge line fitted along it, the line measured at every sample, and
    /// the samples carried out to the side's two ends.
    fn straight(&self, side: &Side) -> Check {
        let (a, b) = (side.points[0], side.points[side.points.len() - 1]);
        let (Some(ca), Some(cb)) = ((self.to_cam)(a), (self.to_cam)(b)) else {
            let cam = [a, b].iter().filter_map(|p| (self.to_cam)(*p)).collect();
            return Check::not(cam, Why::NotInCamera);
        };
        let len = ca.distance(cb);
        if len.is_nan() || len < SHORTEST {
            return Check::not(vec![ca, cb], Why::TooShort);
        }
        let Some(n) = self.normal(cb - ca) else {
            return Check::not(vec![ca, cb], Why::TooShort);
        };
        let probes: Vec<(f64, Vec2)> = (0..STRAIGHT_SAMPLES)
            .filter_map(|k| {
                let s = MIDDLE.0 + (MIDDLE.1 - MIDDLE.0) * k as f64 / (STRAIGHT_SAMPLES - 1) as f64;
                (self.to_cam)(side.at(s)).map(|c| (s, c))
            })
            .collect();
        if (probes.len() as f64) < IN_CAMERA * STRAIGHT_SAMPLES as f64 {
            return Check::not(vec![ca, cb], Why::NotInCamera);
        }
        let found: Vec<Vec2> = probes
            .iter()
            .filter_map(|(_, c)| self.edge(*c, n).map(|e| *c + n * e))
            .collect();
        if (found.len() as f64) < EDGE_SHARE * probes.len() as f64 {
            return Check::not(vec![ca, cb], Why::NoEdge);
        }
        // The edge is straight on the object and bent in the picture: the line is fitted with
        // the lens's bend taken out, and bent again to say where in the picture it is.
        let flat = |p: Vec2| self.lens.map_or(p, |l| l.undistort(p));
        let bent = |p: Vec2| self.lens.map_or(p, |l| l.distort(p));
        let found: Vec<Vec2> = found.into_iter().map(flat).collect();
        let Some((centre, dir)) = fit_trimmed(&found) else {
            return Check::not(vec![ca, cb], Why::NoEdge);
        };
        let Some(across) = self.normal(flat(cb) - flat(ca)) else {
            return Check::not(vec![ca, cb], Why::TooShort);
        };
        // The edge's normal, and how far along the side's from a point the edge line is.
        let en = Vec2::new(-dir.y, dir.x);
        let facing = across.dot(en);
        // An edge more than 30 degrees off the side is another edge.
        if facing.abs() < 0.87 {
            return Check::not(vec![ca, cb], Why::NoEdge);
        }
        let onto = |p: Vec2| {
            let p = flat(p);
            bent(p + across * ((centre - p).dot(en) / facing))
        };
        let mut samples = Vec::new();
        let mut blown = 0;
        for (s, c) in &probes {
            let edge = onto(*c);
            match self.line_at(edge, n) {
                Seen::At(offset) => samples.push(Sample {
                    s: *s,
                    edge,
                    normal: n,
                    offset,
                }),
                Seen::Blown => blown += 1,
                Seen::Nothing => {}
            }
        }
        let cam = vec![onto(ca), onto(cb)];
        if samples.len() < LEAST_STRAIGHT {
            let why = if blown * 2 >= probes.len() {
                Why::OverExposed
            } else {
                Why::NoLine
            };
            return Check::not(cam, why);
        }
        let pairs: Vec<(f64, f64)> = samples.iter().map(|x| (x.s, x.offset)).collect();
        let (ka, kb) = end_offsets(&pairs);
        Check {
            cam,
            result: Measure::Measured(Reading {
                median: median(pairs.iter().map(|p| p.1).collect()),
                worst: ka.abs().max(kb.abs()),
                ends: Some((ka, kb)),
                samples,
            }),
        }
    }

    /// A curved side: the edge and the line found at a sample every few camera pixels.
    fn curved(&self, side: &Side) -> Check {
        let last = side.points.len() - 1;
        let mut probes: Vec<(f64, Vec2)> = Vec::new();
        let mut wanted = 0usize;
        for k in 0..last {
            let (pa, pb) = (side.points[k], side.points[k + 1]);
            let pieces = match ((self.to_cam)(pa), (self.to_cam)(pb)) {
                (Some(a), Some(b)) => (a.distance(b) / CURVE_SPACING).ceil().clamp(1.0, 64.0),
                _ => 4.0,
            } as usize;
            for j in 0..pieces {
                let s = (k as f64 + j as f64 / pieces as f64) / last as f64;
                wanted += 1;
                if let Some(c) = (self.to_cam)(side.at(s)) {
                    probes.push((s, c));
                }
            }
        }
        wanted += 1;
        if let Some(c) = (self.to_cam)(side.points[last]) {
            probes.push((1.0, c));
        }
        let cam: Vec<Vec2> = probes.iter().map(|p| p.1).collect();
        if probes.len() < 3 || (probes.len() as f64) < IN_CAMERA * wanted as f64 {
            return Check::not(cam, Why::NotInCamera);
        }
        let length: f64 = cam.windows(2).map(|w| w[0].distance(w[1])).sum();
        if length.is_nan() || length < SHORTEST {
            return Check::not(cam, Why::TooShort);
        }
        let m = probes.len();
        let normals: Vec<Option<Vec2>> = (0..m)
            .map(|i| self.normal(cam[(i + 1).min(m - 1)] - cam[i.saturating_sub(1)]))
            .collect();
        let found: Vec<Option<f64>> = (0..m)
            .map(|i| normals[i].and_then(|n| self.edge(cam[i], n)))
            .collect();
        let hits = found.iter().flatten().count();
        if (hits as f64) < EDGE_SHARE * m as f64 {
            return Check::not(cam, Why::NoEdge);
        }
        let edges = running_median(&fill_line(&found), 2);
        let mut seen: Vec<Sample> = Vec::new();
        let mut blown = 0;
        for i in 0..m {
            let Some(n) = normals[i] else { continue };
            let edge = cam[i] + n * edges[i];
            match self.line_at(edge, n) {
                Seen::At(offset) => seen.push(Sample {
                    s: probes[i].0,
                    edge,
                    normal: n,
                    offset,
                }),
                Seen::Blown => blown += 1,
                Seen::Nothing => {}
            }
        }
        let drawn: Vec<Vec2> = (0..m)
            .map(|i| normals[i].map_or(cam[i], |n| cam[i] + n * edges[i]))
            .collect();
        if seen.len() < 4 || (seen.len() as f64) < LINE_SHARE * m as f64 {
            let why = if blown * 2 >= m {
                Why::OverExposed
            } else {
                Why::NoLine
            };
            return Check::not(drawn, why);
        }
        let raw: Vec<Option<f64>> = seen.iter().map(|x| Some(x.offset)).collect();
        for (x, o) in seen.iter_mut().zip(running_median(&fill_line(&raw), 2)) {
            x.offset = o;
        }
        Check {
            cam: drawn,
            result: Measure::Measured(Reading {
                median: median(seen.iter().map(|x| x.offset).collect()),
                worst: seen.iter().map(|x| x.offset.abs()).fold(0.0, f64::max),
                ends: None,
                samples: seen,
            }),
        }
    }
}

/// A side's samples `(s, offset)` as the offsets at its two ends, so a line that landed slanted
/// is straightened and not only moved: the medians of its two halves carried out to the ends.
/// One offset for both when the halves agree within [`FLAT`] or either has fewer than three.
pub(crate) fn end_offsets(samples: &[(f64, f64)]) -> (f64, f64) {
    let all = || median(samples.iter().map(|p| p.1).collect());
    let lo: Vec<(f64, f64)> = samples.iter().copied().filter(|p| p.0 < 0.5).collect();
    let hi: Vec<(f64, f64)> = samples.iter().copied().filter(|p| p.0 >= 0.5).collect();
    if lo.len() < 3 || hi.len() < 3 {
        let k = all();
        return (k, k);
    }
    let ka = median(lo.iter().map(|p| p.1).collect());
    let kb = median(hi.iter().map(|p| p.1).collect());
    if (ka - kb).abs() < FLAT {
        let k = all();
        return (k, k);
    }
    let ta = lo.iter().map(|p| p.0).sum::<f64>() / lo.len() as f64;
    let tb = hi.iter().map(|p| p.0).sum::<f64>() / hi.len() as f64;
    let slope = (kb - ka) / (tb - ta);
    (ka - slope * ta, kb + slope * (1.0 - tb))
}

/// The line through some points that fits them best (total least squares), refitted twice
/// without the points far off it: its centre and unit direction.
fn fit_trimmed(points: &[Vec2]) -> Option<(Vec2, Vec2)> {
    let mut pts = points.to_vec();
    for _ in 0..3 {
        let (c, d) = fit_line(&pts)?;
        let dist: Vec<f64> = pts.iter().map(|p| (*p - c).cross(d).abs()).collect();
        let cut = (2.5 * median(dist.clone())).max(0.5);
        let kept: Vec<Vec2> = pts
            .iter()
            .zip(&dist)
            .filter(|(_, e)| **e <= cut)
            .map(|(p, _)| *p)
            .collect();
        if kept.len() < LEAST_STRAIGHT || kept.len() == pts.len() {
            break;
        }
        pts = kept;
    }
    fit_line(&pts)
}

/// Total least squares: the centre of the points and the direction they spread along.
fn fit_line(points: &[Vec2]) -> Option<(Vec2, Vec2)> {
    if points.len() < 2 {
        return None;
    }
    let n = points.len() as f64;
    let c = points.iter().fold(Vec2::ZERO, |a, p| a + *p) * (1.0 / n);
    let (mut sxx, mut syy, mut sxy) = (0.0, 0.0, 0.0);
    for p in points {
        let d = *p - c;
        sxx += d.x * d.x;
        syy += d.y * d.y;
        sxy += d.x * d.y;
    }
    let th = 0.5 * (2.0 * sxy).atan2(sxx - syy);
    Some((c, Vec2::new(th.cos(), th.sin())))
}

/// Fills the gaps in a run of readings from the nearest readings either side, in proportion
/// to how near each is; the ends take the nearest. All zero when there are none.
pub(crate) fn fill_line(found: &[Option<f64>]) -> Vec<f64> {
    let n = found.len();
    (0..n)
        .map(|i| {
            if let Some(v) = found[i] {
                return v;
            }
            let before = (0..i).rev().find_map(|j| found[j].map(|v| (i - j, v)));
            let after = (i + 1..n).find_map(|j| found[j].map(|v| (j - i, v)));
            match (before, after) {
                (Some((da, a)), Some((db, b))) => {
                    (a * db as f64 + b * da as f64) / (da + db) as f64
                }
                (Some((_, v)), None) | (None, Some((_, v))) => v,
                (None, None) => 0.0,
            }
        })
        .collect()
}

/// The median of each value and `span` neighbours either side (fewer at the ends).
pub(crate) fn running_median(values: &[f64], span: usize) -> Vec<f64> {
    let n = values.len();
    (0..n)
        .map(|i| {
            let lo = i.saturating_sub(span);
            let hi = (i + span + 1).min(n);
            median(values[lo..hi].to_vec())
        })
        .collect()
}
