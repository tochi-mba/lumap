//! Places of a room an effect can hold on to: the shelves and lips water pools on and
//! fireflies perch on, the corners arcs jump between, the things that stand proudest of the
//! wall. They come from the features a scan named and from its relief, in the pixels the
//! effects draw in, so an effect never has to read a scan's outlines itself.

use super::{Field, RoomFields};
use crate::room_features::{FeatureKind, RoomFeature, Why};
use lumap_core::geom::Vec2;

/// The least relief (see `RoomFields::relief`) that counts as a peak.
const PEAK_LEAST: f32 = 0.15;
/// How far apart two peaks are at least, as a share of the frame's shorter side.
const PEAK_APART: f32 = 1.0 / 8.0;
/// The most peaks told.
const PEAKS: usize = 12;

/// A straight run to move along: the line of a ledge, or the top of a lip.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Rail {
    /// One end, in source pixels: the left end of a level rail, the top of an upright one.
    pub a: [f32; 2],
    /// The other end.
    pub b: [f32; 2],
    /// The way off the surface the scan gave it (unit length, y down, so `[0, -1]` is up), or
    /// zero where it gave none.
    pub normal: [f32; 2],
    /// How good it looked to the scan, 0 to 1.
    pub score: f32,
    /// Whether the scan is sure it stands out from the wall. One it doubts may be a shadow or
    /// paint: [`RoomAnchors::rails`] leaves it out.
    pub sure: bool,
}

impl Rail {
    /// How long the rail is, in source pixels.
    #[must_use]
    pub fn length(&self) -> f32 {
        (self.b[0] - self.a[0]).hypot(self.b[1] - self.a[1])
    }

    /// The point a share `t` of the way from `a` to `b` (0 to 1, kept within).
    #[must_use]
    pub fn at(&self, t: f32) -> [f32; 2] {
        let t = if t.is_finite() {
            t.clamp(0.0, 1.0)
        } else {
            0.0
        };
        [
            self.a[0] + (self.b[0] - self.a[0]) * t,
            self.a[1] + (self.b[1] - self.a[1]) * t,
        ]
    }

    /// Whether the rail runs more across than down: something can rest on it.
    #[must_use]
    pub fn is_level(&self) -> bool {
        (self.b[0] - self.a[0]).abs() >= (self.b[1] - self.a[1]).abs()
    }
}

/// A single place: where a ledge meets an upright edge.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Anchor {
    /// Where, in source pixels.
    pub at: [f32; 2],
    /// The way out of the corner the scan gave it (unit length), or zero.
    pub normal: [f32; 2],
    /// How sure the scan is of it, 0 to 1.
    pub score: f32,
}

/// A place that stands prouder of the wall than what is round it.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Peak {
    /// Where, in source pixels.
    pub at: [f32; 2],
    /// The relief there, 0 to 1.
    pub height: f32,
}

/// A geometric wall-to-wall, floor, ceiling, or step crease in projector coordinates.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Crease {
    /// Start endpoint in projector coordinates.
    pub a: [f32; 2],
    /// End endpoint in projector coordinates.
    pub b: [f32; 2],
    /// Unit normal perpendicular to the crease segment.
    pub normal: [f32; 2],
    /// Normalized geometric strength (`0..=1`).
    pub strength: f32,
    /// True when the join is a depth step rather than a dihedral fold.
    pub is_step: bool,
}

/// Everything of a room an effect can hold on to, in source pixels. What the scan marked to
/// be kept dark is never among it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RoomAnchors {
    /// The level and the upright edges, as the line each runs along, at the angle it leans:
    /// in the scan's order, the ones it is sure of first and then the ones it doubts.
    pub ledges: Vec<Rail>,
    /// The lips, as their top edge, doubted ones too.
    pub lips: Vec<Rail>,
    /// The corners.
    pub corners: Vec<Anchor>,
    /// What stands proudest of the wall, the broadest and highest first (see [`peaks`]).
    pub peaks: Vec<Peak>,
    /// Geometric wall-to-wall, floor, ceiling, and step creases in source pixels.
    pub creases: Vec<Crease>,
}

/// A direction at unit length; zero stays zero, and so does anything that is not a number.
fn unit(v: [f64; 2]) -> [f32; 2] {
    let len = v[0].hypot(v[1]);
    if len.is_finite() && len > 1e-9 {
        [(v[0] / len) as f32, (v[1] / len) as f32]
    } else {
        [0.0; 2]
    }
}

/// A place in source pixels, kept inside the frame. `None` when it is no number.
fn inside(p: Vec2, size: (u32, u32)) -> Option<[f32; 2]> {
    let (w, h) = (f64::from(size.0), f64::from(size.1));
    p.is_finite().then(|| {
        [
            (p.x * w).clamp(0.0, w) as f32,
            (p.y * h).clamp(0.0, h) as f32,
        ]
    })
}

impl RoomAnchors {
    /// The anchors the scan's `features` give, for a frame of `size` (the peaks are added
    /// from the relief, see [`peaks`]).
    #[must_use]
    pub fn from_features(features: &[RoomFeature], size: (u32, u32)) -> Self {
        let mut out = Self::default();
        for f in features {
            // A shadow is nothing to hold on to: it goes when the light does.
            if f.keep_dark || f.why == Why::MaybeShadow || f.outline.is_empty() {
                continue;
            }
            let (normal, score) = (unit(f.normal), f.score.clamp(0.0, 1.0) as f32);
            let (Some(a), Some(b)) = (inside(f.ends[0], size), inside(f.ends[1], size)) else {
                continue;
            };
            let rail = Rail {
                a,
                b,
                normal,
                score,
                sure: f.sure,
            };
            match f.kind {
                FeatureKind::Ledge | FeatureKind::Upright => out.ledges.push(rail),
                FeatureKind::Lip => out.lips.push(rail),
                FeatureKind::Corner => {
                    if let Some(at) = inside(f.middle(), size) {
                        out.corners.push(Anchor { at, normal, score });
                    }
                }
                FeatureKind::Clutter => {}
            }
        }
        out
    }

    /// Every rail the scan is sure of, ledges first and then lips: what an effect may put
    /// weight on. With none, Cascade and pool only rains, Room wave tank drops anywhere and
    /// Fireflies perch in corners and along edges.
    pub fn rails(&self) -> impl Iterator<Item = &Rail> {
        self.ledges.iter().chain(&self.lips).filter(|r| r.sure)
    }

    /// Every single place: the corners, both ends of every rail the scan is sure of, the peaks,
    /// and both ends of every geometric crease. What an effect strings something between.
    pub fn points(&self) -> impl Iterator<Item = [f32; 2]> + '_ {
        self.corners
            .iter()
            .map(|c| c.at)
            .chain(self.rails().flat_map(|r| [r.a, r.b]))
            .chain(self.peaks.iter().map(|p| p.at))
            .chain(self.creases.iter().flat_map(|c| [c.a, c.b]))
    }

    /// True when the scan gave nothing to hold on to that it is sure of.
    #[must_use]
    pub fn is_empty(&self) -> bool {
        self.points().next().is_none()
    }
}

/// A snapped, outward-oriented occluder boundary anchor shared by room effects.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct OccluderAnchor {
    /// Snapped position on the occluder boundary, in source pixels.
    pub at: [f32; 2],
    /// Unit outward normal pointing from the occluder into open projectable wall space.
    pub out: [f32; 2],
    /// Selection priority score (higher is better).
    pub score: f32,
    /// True when derived from a verified [`Rail`] anchor.
    pub from_rail: bool,
}

impl RoomFields {
    /// Universal snapped, outward-facing occluder anchors combining verified [`RoomAnchors::rails`],
    /// [`RoomAnchors::peaks`], and continuous [`RoomFields::unreached_edges`], all gated by
    /// [`RoomFields::snap_to_edge`], [`RoomFields::occluder_span_ok`], and
    /// [`RoomFields::projectable_at`].
    #[must_use]
    pub fn occluder_anchors(&self, radius: f32, max_count: usize) -> Vec<OccluderAnchor> {
        if max_count == 0 || self.width == 0 || self.height == 0 {
            return Vec::new();
        }
        let r = if radius.is_finite() && radius > 0.0 {
            radius.max(2.0)
        } else {
            (self.width.min(self.height) as f32 * 0.04).max(4.0)
        };
        let params = AnchorParams {
            radius: r,
            half_span: (r * 0.9).max(3.0),
            depth: (r * 0.35).clamp(2.5, 8.0),
            max_shift: (r * 0.45).clamp(2.0, 8.0),
        };
        let mut candidates = Vec::new();
        self.collect_rail_anchors(params, &mut candidates);
        self.collect_unreached_anchors(params, &mut candidates);
        self.collect_peak_anchors(params, &mut candidates);
        candidates.sort_by(|a, b| {
            b.score
                .total_cmp(&a.score)
                .then_with(|| b.from_rail.cmp(&a.from_rail))
                .then_with(|| a.at[1].total_cmp(&b.at[1]))
                .then_with(|| a.at[0].total_cmp(&b.at[0]))
        });
        let min_spacing = (r * 1.1).max(6.0);
        let mut chosen: Vec<OccluderAnchor> = Vec::with_capacity(max_count.min(candidates.len()));
        for cand in candidates {
            if chosen.len() >= max_count {
                break;
            }
            let far_enough = chosen.iter().all(|prev| {
                (prev.at[0] - cand.at[0]).hypot(prev.at[1] - cand.at[1]) >= min_spacing
            });
            if far_enough {
                chosen.push(cand);
            }
        }
        chosen
    }

    fn try_push_anchor(
        &self,
        raw_at: [f32; 2],
        raw_out: [f32; 2],
        score: f32,
        from_rail: bool,
        params: AnchorParams,
        out_list: &mut Vec<OccluderAnchor>,
    ) {
        let len = raw_out[0].hypot(raw_out[1]);
        if !len.is_finite() || len < 1e-6 {
            return;
        }
        let unit_dir = [raw_out[0] / len, raw_out[1] / len];
        let at = self.snap_to_edge(raw_at, unit_dir, params.max_shift);
        if !self.occluder_span_ok(at, unit_dir, params.half_span, params.depth) {
            return;
        }
        let front_x = at[0] + unit_dir[0] * params.depth;
        let front_y = at[1] + unit_dir[1] * params.depth;
        let proj = self.projectable_at(front_x, front_y, true);
        if proj <= 0.5 {
            return;
        }
        out_list.push(OccluderAnchor {
            at,
            out: unit_dir,
            score: score + 0.1 * proj,
            from_rail,
        });
    }

    fn collect_rail_anchors(&self, params: AnchorParams, out_list: &mut Vec<OccluderAnchor>) {
        for rail in self.anchors.rails() {
            let len = rail.length();
            if len < 2.0 {
                continue;
            }
            let stops: &[f32] = if len >= params.radius * 1.5 {
                &[0.25, 0.5, 0.75]
            } else {
                &[0.5]
            };
            let cand_normal = if rail.normal[0].hypot(rail.normal[1]) > 1e-4 {
                rail.normal
            } else {
                let dx = rail.b[0] - rail.a[0];
                let dy = rail.b[1] - rail.a[1];
                [-dy / len, dx / len]
            };
            let base_score = 0.9 + 0.25 * rail.score.clamp(0.0, 1.0);
            for &t in stops {
                let raw_at = rail.at(t);
                let (out, _) = self.orient_outward(raw_at, cand_normal, params.radius);
                self.try_push_anchor(raw_at, out, base_score, true, params, out_list);
            }
        }
    }

    fn collect_unreached_anchors(&self, params: AnchorParams, out_list: &mut Vec<OccluderAnchor>) {
        if self.unreached_edges.data.is_empty() {
            return;
        }
        let stride = ((params.radius * 0.5).round() as u32).max(2);
        // Sample every column on stride-spaced rows and every stride-spaced column on other rows
        // so 1-pixel-thin horizontal, vertical, and slanted rims are never skipped between grid
        // lines.
        for y in 0..self.height {
            let step_x = if y.is_multiple_of(stride) { 1 } else { stride };
            let mut x = 0_u32;
            while x < self.width {
                if self.unreached_edges.get(x, y) > 0.5 {
                    let (px, py) = (x as f32 + 0.5, y as f32 + 0.5);
                    if let Some(out) = self.unreached_outward(px, py) {
                        self.try_push_anchor([px, py], out, 0.7, false, params, out_list);
                    }
                }
                x += step_x;
            }
        }
    }

    fn collect_peak_anchors(&self, params: AnchorParams, out_list: &mut Vec<OccluderAnchor>) {
        let max_walk = (params.radius * 2.5).max(8.0);
        for peak in &self.anchors.peaks {
            let grad = self.relief_grad.sample(peak.at[0], peak.at[1]);
            let mut dirs = [
                [1.0_f32, 0.0],
                [-1.0, 0.0],
                [0.0, 1.0],
                [0.0, -1.0],
                [0.0, 0.0],
            ];
            let gl = grad[0].hypot(grad[1]);
            let dir_count = if gl.is_finite() && gl > 1e-4 {
                dirs[4] = [-grad[0] / gl, -grad[1] / gl];
                5
            } else {
                4
            };
            let base_score = 0.4 + 0.35 * peak.height.clamp(0.0, 1.0);
            for &dir in &dirs[..dir_count] {
                if let Some(rim_pt) = self.walk_to_relief_rim(peak.at, dir, max_walk) {
                    self.try_push_anchor(rim_pt, dir, base_score, false, params, out_list);
                }
            }
        }
    }

    fn walk_to_relief_rim(
        &self,
        start: [f32; 2],
        dir: [f32; 2],
        max_walk: f32,
    ) -> Option<[f32; 2]> {
        let mut d = 1.0_f32;
        let mut saw_high = self.relief.sample(start[0], start[1]) >= 0.12;
        while d <= max_walk {
            let (px, py) = (start[0] + dir[0] * d, start[1] + dir[1] * d);
            if !self.in_bounds_f(px, py) {
                return None;
            }
            let val = self.relief.sample(px, py);
            if saw_high && val < 0.12 {
                return Some([px, py]);
            }
            saw_high |= val >= 0.12;
            d += 1.0;
        }
        None
    }

    /// Enriches `self.anchors.corners` with deduplicated rail intersections and `extra_corners`.
    pub(super) fn enrich_corners(&mut self, extra_corners: &[[f32; 2]]) {
        if self.width == 0 || self.height == 0 {
            return;
        }
        let short = self.width.min(self.height) as f32;
        let min_sep = (short * 0.035).clamp(4.0, 12.0);
        let mut cands = self.collect_rail_intersections(short);
        for &p in extra_corners {
            if self.in_bounds_f(p[0], p[1]) {
                cands.push(Anchor {
                    at: p,
                    normal: [0.0, 0.0],
                    score: 0.85,
                });
            }
        }
        let mut kept = std::mem::take(&mut self.anchors.corners);
        for cand in cands {
            if !self.clutter_keep.data.is_empty()
                && self.clutter_keep.sample(cand.at[0], cand.at[1]) < 0.5
            {
                continue;
            }
            let far = kept
                .iter()
                .all(|prev| (prev.at[0] - cand.at[0]).hypot(prev.at[1] - cand.at[1]) >= min_sep);
            if far {
                kept.push(cand);
            }
        }
        self.anchors.corners = kept;
    }

    fn collect_rail_intersections(&self, short: f32) -> Vec<Anchor> {
        let rails: Vec<Rail> = self.anchors.rails().copied().collect();
        let mut out = Vec::new();
        for i in 0..rails.len() {
            let ra = rails[i];
            let da = [ra.b[0] - ra.a[0], ra.b[1] - ra.a[1]];
            let la = da[0].hypot(da[1]);
            if la < 1.0 {
                continue;
            }
            for rb in rails.iter().skip(i + 1) {
                let db = [rb.b[0] - rb.a[0], rb.b[1] - rb.a[1]];
                let lb = db[0].hypot(db[1]);
                if lb < 1.0 {
                    continue;
                }
                let dot = ((da[0] * db[0] + da[1] * db[1]) / (la * lb)).clamp(-1.0, 1.0);
                if dot.abs() > 0.82 {
                    continue;
                }
                let norm = unit([
                    f64::from(ra.normal[0] + rb.normal[0]),
                    f64::from(ra.normal[1] + rb.normal[1]),
                ]);
                let score = (ra.score + rb.score).clamp(0.0, 2.0) * 0.5;
                if let Some(hit) = rail_corner_point(ra, *rb, da, db, short * 0.06) {
                    if self.in_bounds_f(hit[0], hit[1]) {
                        out.push(Anchor {
                            at: hit,
                            normal: norm,
                            score,
                        });
                    }
                }
            }
        }
        out
    }
}

fn rail_corner_point(ra: Rail, rb: Rail, da: [f32; 2], db: [f32; 2], tol: f32) -> Option<[f32; 2]> {
    for pa in [ra.a, ra.b] {
        for pb in [rb.a, rb.b] {
            if (pa[0] - pb[0]).hypot(pa[1] - pb[1]) <= tol {
                return Some([(pa[0] + pb[0]) * 0.5, (pa[1] + pb[1]) * 0.5]);
            }
        }
    }
    let denom = da[0] * db[1] - da[1] * db[0];
    if denom.abs() > 1e-3 {
        let s = ((rb.a[0] - ra.a[0]) * db[1] - (rb.a[1] - ra.a[1]) * db[0]) / denom;
        let t = ((rb.a[0] - ra.a[0]) * da[1] - (rb.a[1] - ra.a[1]) * da[0]) / denom;
        if (-0.1..=1.1).contains(&s) && (-0.1..=1.1).contains(&t) {
            return Some([ra.a[0] + da[0] * s, ra.a[1] + da[1] * s]);
        }
    }
    None
}

#[derive(Clone, Copy)]
struct AnchorParams {
    radius: f32,
    half_span: f32,
    depth: f32,
    max_shift: f32,
}

/// What stands proudest of the wall in a smoothed `relief`: the place that is highest over
/// its surroundings, then the next such at least an eighth of the frame's shorter side from
/// every one before it, and so on, at most twelve. Something flat-topped gives its middle,
/// not its rim.
#[must_use]
pub fn peaks(relief: &Field) -> Vec<Peak> {
    let (w, h) = (relief.width as usize, relief.height as usize);
    let mut out: Vec<Peak> = Vec::new();
    if w == 0 || h == 0 || relief.data.len() != w * h || relief.max() < PEAK_LEAST {
        return out;
    }
    let apart = (relief.width.min(relief.height) as f32 * PEAK_APART).max(2.0);
    // Over a flat top every pixel is as high as the next: the wide mean is highest in its
    // middle, so that is where its peak is put.
    let wide = relief.blurred((apart / 2.0) as u32);
    let centre = |i: usize| [(i % w) as f32 + 0.5, (i / w) as f32 + 0.5];
    while out.len() < PEAKS {
        let mut best: Option<(usize, f32)> = None;
        for (i, height) in relief.data.iter().enumerate() {
            if *height < PEAK_LEAST || best.is_some_and(|(_, v)| wide.data[i] <= v) {
                continue;
            }
            let at = centre(i);
            let clear = out
                .iter()
                .all(|p| (p.at[0] - at[0]).hypot(p.at[1] - at[1]) >= apart);
            if clear {
                best = Some((i, wide.data[i]));
            }
        }
        let Some((i, _)) = best else {
            break;
        };
        out.push(Peak {
            at: centre(i),
            height: relief.data[i],
        });
    }
    out
}
