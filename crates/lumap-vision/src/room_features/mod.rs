//! The edges of a room worth lighting, and the places to keep dark, from a projector's scan.
//!
//! The camera's photo is where an edge is sharp, so that is where it is looked for
//! ([`segments`]); the scan's map says what it is and where it lies in the projector's picture
//! (`evidence`). An edge counts as a thing to light when the room steps or folds there, the
//! projector's light really reaches it, and it is long enough to see from across the room.
//! Paint, shadows and whatever the scan cannot vouch for is kept apart
//! ([`RoomFeature::sure`]), with the reason. Every edge keeps its two real ends, at whatever
//! angle the projector hangs, and a name a person in the room would understand.

mod clutter;
mod evidence;
mod names;
pub mod segments;
#[cfg(test)]
mod tests;

use crate::correspondence::Correspondence;
use crate::image::{Gray, Rgba};
use crate::lens::LensDistortion;
use crate::screen::Wall;
use evidence::{Edge, Reads};
use lumap_core::geom::Vec2;
use segments::Segment;

/// Category of room feature found in a scan.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FeatureKind {
    /// A level edge: a shelf, a worktop, the top of a frame. Something can rest on it.
    Ledge,
    /// A narrow level face between two edges close together, like the front of a shelf.
    Lip,
    /// An upright edge: a door's frame, the side of a cabinet.
    Upright,
    /// Where a level edge meets an upright one.
    Corner,
    /// Many small edges every way (cables, bottles), best kept dark.
    Clutter,
}

impl FeatureKind {
    /// Stable lowercase name for JSON output (`/lab/scan/<id>/features.json`) and ids.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Ledge => "ledge",
            Self::Lip => "lip",
            Self::Upright => "upright",
            Self::Corner => "corner",
            Self::Clutter => "clutter",
        }
    }

    /// Human-readable label for lists and tooltips.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Ledge => "Ledge",
            Self::Lip => "Narrow ledge",
            Self::Upright => "Upright edge",
            Self::Corner => "Corner",
            Self::Clutter => "Clutter (keep dark)",
        }
    }

    /// Whether it runs along a line that light can lie on.
    #[must_use]
    pub const fn is_edge(self) -> bool {
        matches!(self, Self::Ledge | Self::Lip | Self::Upright)
    }
}

/// Why a feature is listed where it is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Why {
    /// The room steps there: one side stands in front of the other.
    StandsOut,
    /// Two faces of the room meet there.
    FacesMeet,
    /// It shows in the photo and has no depth.
    MaybePaint,
    /// Only the projector's light shows it.
    MaybeShadow,
    /// The projector is out of focus there.
    Blurry,
    /// Little of the projector's light lands there.
    Dim,
    /// It runs neither level nor upright.
    Slant,
    /// A real edge, with better ones before it.
    Shorter,
    /// A real edge close beside a better one.
    Beside,
    /// A spot, not an edge.
    Small,
    /// Too many small things for light to look good on.
    Messy,
}

impl Why {
    /// The reason in a short sentence.
    #[must_use]
    pub const fn say(self) -> &'static str {
        match self {
            Self::StandsOut => "It stands out from what is behind it.",
            Self::FacesMeet => "Two sides of something meet here.",
            Self::MaybePaint => {
                "It may only be paint, a pattern or a shadow: it does not stand out."
            }
            Self::MaybeShadow => "It may only be a shadow.",
            Self::Blurry => "The projector is out of focus here.",
            Self::Dim => "Little of the projector's light gets here.",
            Self::Slant => "It runs at a slant.",
            Self::Shorter => "A real edge, not as good as the ones above.",
            Self::Beside => "A real edge, right beside a better one.",
            Self::Small => "A small spot where two edges meet.",
            Self::Messy => "Cables or clutter: light looks messy here.",
        }
    }
}

/// One room feature in normalised projector coordinates `[0, 1]^2`.
#[derive(Debug, Clone, PartialEq)]
pub struct RoomFeature {
    /// Its id in this scan (`"ledge-2"`, `"upright-1"`), numbered as the list runs.
    pub id: String,
    /// What it is called: what it is and where (`"Long ledge, upper left"`).
    pub name: String,
    /// Feature kind.
    pub kind: FeatureKind,
    /// The shape light should have on it `[top_left, top_right, bottom_right, bottom_left]`:
    /// a strip that leans as the edge does.
    pub outline: Vec<Vec2>,
    /// The edge's own two ends: left then right, or top then bottom for an upright one.
    pub ends: [Vec2; 2],
    /// The way off the thing, square to the edge (unit length, y down).
    pub normal: [f64; 2],
    /// True when light should stay off it (clutter).
    pub keep_dark: bool,
    /// How good it is to light, 0 to 1.
    pub score: f64,
    /// Whether the scan vouches for it: the ones to offer first.
    pub sure: bool,
    /// Why it is where it is in the list.
    pub why: Why,
    /// Its shape in the camera's picture, normalised; empty when it was made without one.
    pub seen: Vec<Vec2>,
}

impl RoomFeature {
    /// A feature from its outline alone `[top_left, top_right, bottom_right, bottom_left]`, as
    /// a hand or a test makes one: sure, named after its kind, its ends in the middle of its
    /// short sides.
    #[must_use]
    pub fn from_outline(id: &str, kind: FeatureKind, outline: Vec<Vec2>) -> Self {
        let mid = |a: usize, b: usize| match (outline.get(a), outline.get(b)) {
            (Some(p), Some(q)) => p.lerp(*q, 0.5),
            _ => Vec2::ZERO,
        };
        let upright = match outline.as_slice() {
            [a, b, _, d, ..] => a.distance(*d) > a.distance(*b),
            _ => false,
        };
        let ends = match (kind, upright) {
            // Something rests on the top of a narrow ledge.
            (FeatureKind::Lip, _) if outline.len() >= 2 => [outline[0], outline[1]],
            (_, true) => [mid(0, 1), mid(3, 2)],
            (_, false) => [mid(0, 3), mid(1, 2)],
        };
        let clutter = kind == FeatureKind::Clutter;
        Self {
            id: id.to_string(),
            name: kind.label().to_string(),
            kind,
            ends,
            outline,
            normal: match kind {
                FeatureKind::Clutter => [0.0, 0.0],
                _ if upright => [1.0, 0.0],
                _ => [0.0, -1.0],
            },
            keep_dark: clutter,
            score: 0.8,
            sure: !clutter,
            why: if clutter { Why::Messy } else { Why::StandsOut },
            seen: Vec::new(),
        }
    }

    /// Whether `p` lies in its outline.
    #[must_use]
    pub fn covers(&self, p: Vec2) -> bool {
        let n = self.outline.len();
        let turn = |k: usize| {
            let (a, b) = (self.outline[k], self.outline[(k + 1) % n]);
            (b - a).cross(p - a)
        };
        n >= 3 && ((0..n).all(|k| turn(k) >= -1e-12) || (0..n).all(|k| turn(k) <= 1e-12))
    }

    /// Its middle.
    #[must_use]
    pub fn middle(&self) -> Vec2 {
        let n = self.outline.len().max(1) as f64;
        let sum = self.outline.iter().fold(Vec2::ZERO, |a, p| a + *p);
        sum.scale(1.0 / n)
    }

    /// The line along the middle of its strip, normalised.
    #[must_use]
    pub fn middle_line(&self) -> [Vec2; 2] {
        match self.outline.as_slice() {
            [a, b, c, d, ..] if a.distance(*d) > a.distance(*b) => {
                [a.lerp(*b, 0.5), d.lerp(*c, 0.5)]
            }
            [a, b, c, d, ..] => [a.lerp(*d, 0.5), b.lerp(*c, 0.5)],
            _ => self.ends,
        }
    }

    /// How thick its strip of light is, in pixels of a picture of `size`.
    #[must_use]
    pub fn thickness(&self, size: (f64, f64)) -> f64 {
        let px = |p: Vec2| Vec2::new(p.x * size.0, p.y * size.1);
        match self.outline.as_slice() {
            [a, b, _, d, ..] => px(*a).distance(px(*b)).min(px(*a).distance(px(*d))),
            _ => 0.0,
        }
    }
}

/// What a scan knows, as the features are found from it. All of it is the camera's picture.
#[derive(Debug, Clone, Copy)]
pub struct Scanned<'a> {
    /// The camera's view with the projector white.
    pub white: &'a Gray,
    /// The camera's view with the projector black.
    pub black: &'a Gray,
    /// Camera pixel to projector pixel.
    pub corr: &'a Correspondence,
    /// The main wall, to tell what stands in front of it.
    pub wall: Option<&'a Wall>,
    /// How sharp the projector is at each camera pixel (see [`crate::focus`]), when measured.
    pub sharp: Option<&'a Rgba>,
    /// The projector's reach in its own pixels (see [`crate::reach`]), when known: an edge
    /// that lies along its border is where the light ends, never an edge of the room.
    pub reach: Option<&'a crate::reach::Reach>,
    /// Camera lens bend, when measured: segments are straightened before fitting and merging,
    /// then projected back to raw camera coordinates for `RoomFeature::seen`.
    pub lens: Option<&'a LensDistortion>,
    /// Optional analysed metric 3D depth map aligned to the camera frame.
    pub metric_depth: Option<&'a crate::metric_depth::MetricDepthAnalysis>,
}

/// The most edges offered first, and the most behind them.
const SURE: usize = 6;
const MORE: usize = 10;
/// The most corners.
const CORNERS: usize = 6;
/// The least length of a level edge and of an upright one, as a share of what the projector
/// lights in the camera's picture.
const LEVEL_LEAST: f64 = 0.08;
const UPRIGHT_LEAST: f64 = 0.12;
/// An edge this far from the room's own level (or upright) is one of neither, in degrees.
const LEAN: f64 = 20.0;
/// How thick light lies along an edge, and how close two edges are one thing, as a share of
/// the projector's height.
const THICK: f64 = 0.014;
const ONE_THING: f64 = 0.045;
/// Of two edges that run side by side nearer than this only the better one is offered first: a
/// door's frame lit on both its sides is light on one place.
const CROWDED: f64 = 0.11;

/// The part of the line from `a` to `b` inside a picture of `size` pixels.
#[must_use]
pub fn clip(a: Vec2, b: Vec2, size: (f64, f64)) -> Option<[Vec2; 2]> {
    let d = b - a;
    let (mut from, mut to) = (0.0f64, 1.0f64);
    for (p, v, far) in [(a.x, d.x, size.0), (a.y, d.y, size.1)] {
        if v.abs() < 1e-9 {
            if p < 0.0 || p > far {
                return None;
            }
            continue;
        }
        let (s, t) = (-p / v, (far - p) / v);
        from = from.max(s.min(t));
        to = to.min(s.max(t));
    }
    (to > from).then(|| [a.lerp(b, from), a.lerp(b, to)])
}

/// Finds the edges worth lighting and the clutter to keep dark: the ones the scan vouches for
/// first, each part in the order a person reads the room (top to bottom, left to right).
#[must_use]
pub fn extract(scan: &Scanned<'_>) -> Vec<RoomFeature> {
    let (w, h) = (scan.white.width, scan.white.height);
    let fits = (scan.black.width, scan.black.height) == (w, h)
        && (scan.corr.cam_w, scan.corr.cam_h) == (w, h)
        && scan.corr.proj_w > 0
        && scan.corr.proj_h > 0;
    let Some(lit) = fits.then(|| lit_box(scan.corr)).flatten() else {
        return Vec::new();
    };
    let s_lit = straight_lit(lit, scan.lens);
    let across = s_lit[2] - s_lit[0];
    let least = (0.5 * LEVEL_LEAST * across).max(10.0);
    let (pieces, loose) = segments::find_with_lens(scan.white, least, scan.lens);
    let lines = segments::merge(pieces, 0.045 * across);
    let messy = clutter::find(&loose, lit);
    let (level, upright) = (room_angle(&lines, 0.0), room_angle(&lines, 90.0));
    let long_enough: Vec<Segment> = lines
        .iter()
        .filter(|s| s.seen >= 0.6)
        .filter(|s| {
            let (need, of) = if lean(s, upright) < lean(s, level) {
                (UPRIGHT_LEAST, s_lit[3] - s_lit[1])
            } else {
                (LEVEL_LEAST, across)
            };
            s.length() >= need * of
        })
        .copied()
        .collect();
    let typical = typical_lift(scan);
    let mut edges: Vec<Found> = long_enough
        .iter()
        .filter(|s| !(messy.holds_with_lens(s, scan.lens) && s.length() < 0.25 * across))
        .filter_map(|s| evidence::look(scan, s, room_beside(s, &long_enough)))
        .map(|e| judge(&e, (level, upright), typical, s_lit))
        .collect();
    edges.sort_by(|a, b| b.rank().total_cmp(&a.rank()));
    let edges = one_for_each_thing(edges, f64::from(scan.corr.proj_h));
    list(scan, edges, &messy, lit)
}

fn straight_lit(lit: [f64; 4], lens: Option<&LensDistortion>) -> [f64; 4] {
    let Some(l) = lens.filter(|l| !l.is_identity()) else {
        return lit;
    };
    let [x0, y0, x1, y1] = lit;
    let (xm, ym) = (0.5 * (x0 + x1), 0.5 * (y0 + y1));
    let samples = [
        (x0, y0),
        (xm, y0),
        (x1, y0),
        (x1, ym),
        (x1, y1),
        (xm, y1),
        (x0, y1),
        (x0, ym),
    ];
    let mut out = [f64::MAX, f64::MAX, f64::MIN, f64::MIN];
    for (x, y) in samples {
        let p = l.undistort(Vec2::new(x, y));
        out = [
            out[0].min(p.x),
            out[1].min(p.y),
            out[2].max(p.x),
            out[3].max(p.y),
        ];
    }
    out
}

fn distort_pt(p: Vec2, lens: Option<&LensDistortion>) -> Vec2 {
    lens.map_or(p, |l| l.distort(p))
}

fn distort_pts(pts: &[Vec2], lens: Option<&LensDistortion>) -> Vec<Vec2> {
    pts.iter().map(|p| distort_pt(*p, lens)).collect()
}

/// The box of the camera's picture the scan read, leaving out stray readings: left, top,
/// right, bottom.
fn lit_box(corr: &Correspondence) -> Option<[f64; 4]> {
    let (w, h) = (corr.cam_w as usize, corr.cam_h as usize);
    let (mut cols, mut rows) = (vec![0u32; w], vec![0u32; h]);
    for (i, p) in corr.proj.iter().enumerate() {
        if p[0].is_finite() {
            cols[i % w] += 1;
            rows[i / w] += 1;
        }
    }
    let span = |counts: &[u32]| {
        let all: u32 = counts.iter().sum();
        let mut sum = 0;
        let (mut lo, mut hi) = (None, 0);
        for (i, n) in counts.iter().enumerate() {
            sum += n;
            if lo.is_none() && f64::from(sum) >= 0.005 * f64::from(all) {
                lo = Some(i);
            }
            if f64::from(sum) <= 0.995 * f64::from(all) {
                hi = i;
            }
        }
        (all > 200).then(|| (lo.unwrap_or(0) as f64, hi as f64 + 1.0))
    };
    let ((l, r), (t, b)) = (span(&cols)?, span(&rows)?);
    (r - l >= 16.0 && b - t >= 16.0).then_some([l, t, r, b])
}

/// The projector's light where it is strong in this scan, grey levels. Only ever compared with
/// other places of the same scan: a phone's exposure moves between scans.
fn typical_lift(scan: &Scanned<'_>) -> f64 {
    let mut lifts: Vec<u8> = (0..scan.white.data.len())
        .step_by(7)
        .filter(|i| scan.corr.proj[*i][0].is_finite())
        .map(|i| scan.white.data[i].saturating_sub(scan.black.data[i]))
        .collect();
    lifts.sort_unstable();
    lifts
        .get(lifts.len() / 2)
        .map_or(1.0, |v| f64::from(*v).max(1.0))
}

/// A line's angle, 0 to 180 degrees.
fn angle(s: &Segment) -> f64 {
    let d = s.b - s.a;
    d.y.atan2(d.x).to_degrees().rem_euclid(180.0)
}

/// How far `s` leans from `way`, in degrees.
fn lean(s: &Segment, way: f64) -> f64 {
    let d = (angle(s) - way).rem_euclid(180.0);
    d.min(180.0 - d)
}

/// The room's own level (`about` 0) or upright (`about` 90): the angle most of the length of
/// the lines within 30 degrees of it runs at.
fn room_angle(lines: &[Segment], about: f64) -> f64 {
    let mut bins = [0.0f64; 61];
    for s in lines {
        let d = (angle(s) - about + 90.0).rem_euclid(180.0) - 90.0;
        if d.abs() <= 30.0 {
            bins[(d + 30.0).round() as usize] += s.length();
        }
    }
    let near = |i: usize| -> f64 { bins[i.saturating_sub(2)..=(i + 2).min(60)].iter().sum() };
    let best = (0..61usize).max_by(|a, b| {
        near(*a)
            .total_cmp(&near(*b))
            .then(b.abs_diff(30).cmp(&a.abs_diff(30)))
    });
    about
        + best
            .filter(|i| near(*i) > 0.0)
            .map_or(0.0, |i| i as f64 - 30.0)
}

/// How much room `s` has on its lighter and its darker side before the next edge that runs
/// beside it, in camera pixels.
fn room_beside(s: &Segment, all: &[Segment]) -> [f64; 2] {
    let (along, length) = (s.along(), s.length());
    let mut out = [f64::MAX; 2];
    for o in all {
        if along.cross(o.along()).abs() > 0.12 {
            continue;
        }
        let (a, b) = ((o.a - s.a).dot(along), (o.b - s.a).dot(along));
        if a.max(b).min(length) - a.min(b).max(0.0) < 0.3 * length {
            continue;
        }
        let d = (o.a.lerp(o.b, 0.5) - s.a).dot(s.light);
        if d > 1.0 {
            out[0] = out[0].min(d);
        } else if d < -1.0 {
            out[1] = out[1].min(-d);
        }
    }
    out
}

/// An edge with what it is worth.
#[derive(Debug, Clone, Copy)]
struct Found {
    edge: Edge,
    kind: FeatureKind,
    why: Why,
    sure: bool,
    score: f64,
    /// The other edge of the same narrow thing, in projector pixels.
    other: Option<[Vec2; 2]>,
}

impl Found {
    /// What decides between two that stand for one thing: being sure, then the score.
    fn rank(&self) -> f64 {
        self.score + if self.sure { 1.0 } else { 0.0 }
    }
}

/// Scores an edge: what it is first, then how long, how well lit and how sharp it is.
fn judge(e: &Edge, (level, upright): (f64, f64), typical: f64, lit: [f64; 4]) -> Found {
    let (off_level, off_upright) = (lean(&e.segment, level), lean(&e.segment, upright));
    let (kind, of) = if off_upright < off_level {
        (FeatureKind::Upright, lit[3] - lit[1])
    } else {
        (FeatureKind::Ledge, lit[2] - lit[0])
    };
    let long = (e.segment.length() / of / 0.35).min(1.0);
    let light = (e.lift / typical / 0.6).min(1.0);
    let sharp = match e.focus {
        Some(w) if w > 32 => 0.0,
        Some(w) if w > 16 => 0.6,
        _ => 1.0,
    };
    let real = match e.reads {
        Reads::Step => 1.0,
        Reads::Fold => 0.85,
        Reads::Flat => 0.35,
        Reads::Shadow => 0.1,
    };
    let why = match e.reads {
        Reads::Shadow => Why::MaybeShadow,
        Reads::Flat => Why::MaybePaint,
        _ if off_level.min(off_upright) > LEAN => Why::Slant,
        _ if sharp < 0.1 => Why::Blurry,
        _ if light < 0.4 => Why::Dim,
        Reads::Step => Why::StandsOut,
        Reads::Fold => Why::FacesMeet,
    };
    Found {
        edge: *e,
        kind,
        why,
        sure: matches!(why, Why::StandsOut | Why::FacesMeet),
        score: (0.4 * real + 0.25 * long + 0.2 * light + 0.1 * sharp + 0.05 * e.reached)
            .clamp(0.0, 1.0),
        other: None,
    }
}

/// Leaves one entry for one thing: two edges that run side by side close together are the two
/// sides of something narrow, which is lit between them, or an edge and its shadow.
fn one_for_each_thing(found: Vec<Found>, height: f64) -> Vec<Found> {
    let mut out: Vec<Found> = Vec::new();
    for f in found {
        let same = out
            .iter_mut()
            .find_map(|o| beside(&o.edge, &f.edge, ONE_THING * height).map(|b| (o, b)));
        let Some((o, (off, share))) = same else {
            out.push(f);
            continue;
        };
        // A narrow face has an edge either side, and each has the other on its own face.
        let middle = |e: &Edge| e.ends[0].lerp(e.ends[1], 0.5);
        let faces = o.edge.into.dot(f.edge.into) < 0.0
            && (middle(&f.edge) - middle(&o.edge)).dot(o.edge.into) > 0.0;
        if o.other.is_none()
            && o.sure
            && f.sure
            && faces
            && share >= 0.7
            && off >= 0.4 * THICK * height
        {
            o.other = Some(f.edge.ends);
        }
    }
    out
}

/// How far apart two edges that run side by side are, and how much of the first the second
/// covers; `None` when they are two different things.
fn beside(one: &Edge, two: &Edge, most: f64) -> Option<(f64, f64)> {
    let ([a, b], [c, d]) = (one.ends, two.ends);
    let (l, m) = (a.distance(b).max(1e-9), c.distance(d).max(1e-9));
    let u = (b - a).scale(1.0 / l);
    if (u.cross(d - c) / m).abs() > 0.1 {
        return None;
    }
    let (s, t) = ((c - a).dot(u), (d - a).dot(u));
    let shared = s.max(t).min(l) - s.min(t).max(0.0);
    let off = u.cross(c.lerp(d, 0.5) - a).abs();
    (shared >= 0.4 * m.min(l) && off <= most).then_some((off, shared / l))
}

/// The strip light has on `f`, in projector pixels `[top_left, top_right, bottom_right,
/// bottom_left]`, and the edge's two ends, left then right or top then bottom.
fn strip(f: &Found, height: f64) -> ([Vec2; 4], [Vec2; 2]) {
    let upright = f.kind == FeatureKind::Upright;
    let [a, b] = f.edge.ends;
    let into = f.edge.into;
    let thick = THICK * height;
    let (near, far) = if let Some([c, d]) = f.other {
        // Between the two edges, over the length of the one it stands for.
        let u = (d - c).scale(1.0 / c.distance(d).max(1e-9));
        let on = |p: Vec2| {
            let foot = c + u.scale((p - c).dot(u));
            p + into.scale((foot - p).dot(into).max(0.5 * thick))
        };
        ([a, b], [on(a), on(b)])
    } else {
        // A little over the edge, and the rest on the side that stands out.
        let at = |by: f64| [a + into.scale(by * thick), b + into.scale(by * thick)];
        (at(-0.25), at(0.75))
    };
    let quad = names::ordered(near, far, upright);
    let swap = if upright { a.y > b.y } else { a.x > b.x };
    let ends = match (f.other, swap) {
        // Something rests on the top of a narrow ledge, whichever edge was the better one.
        (Some(_), _) if !upright => [quad[0], quad[1]],
        (_, true) => [b, a],
        (_, false) => [a, b],
    };
    (quad, ends)
}

/// Turns what was found into named, ordered features.
fn list(
    scan: &Scanned<'_>,
    edges: Vec<Found>,
    messy: &clutter::Messy,
    lit: [f64; 4],
) -> Vec<RoomFeature> {
    let size = (f64::from(scan.corr.proj_w), f64::from(scan.corr.proj_h));
    let camera = (f64::from(scan.white.width), f64::from(scan.white.height));
    let (mut sure, mut more) = (0, 0);
    let mut kept: Vec<Found> = Vec::new();
    for mut f in edges {
        let crowds = |k: &Found| k.sure && beside(&k.edge, &f.edge, CROWDED * size.1).is_some();
        if f.sure && kept.iter().any(crowds) {
            f.sure = false;
            f.why = Why::Beside;
        } else if f.sure && sure >= SURE {
            f.sure = false;
            f.why = Why::Shorter;
        }
        let (n, most) = if f.sure {
            (&mut sure, SURE)
        } else {
            (&mut more, MORE)
        };
        if *n < most {
            *n += 1;
            kept.push(f);
        }
    }
    let mut out: Vec<names::Placed> = kept
        .iter()
        .map(|f| {
            let s = &f.edge.segment;
            let raw_ends = [distort_pt(s.a, scan.lens), distort_pt(s.b, scan.lens)];
            names::Placed::new(edge_feature(f, size, camera, scan.lens), raw_ends, lit)
        })
        .collect();
    out.extend(corners(&kept, size, camera, lit, scan.lens));
    for area in &messy.areas {
        let Some(quad) = clutter::in_projector(scan.corr, area) else {
            continue;
        };
        let [l, t, r, b] = *area;
        let seen = [(l, t), (r, t), (r, b), (l, b)].map(|(x, y)| Vec2::new(x, y));
        let mut f = RoomFeature::from_outline("", FeatureKind::Clutter, inside(&quad, size));
        f.seen = inside(&seen, camera);
        out.push(names::Placed::new(f, [seen[0], seen[2]], lit));
    }
    names::give(out)
}

/// `points` as shares of a picture of `size`, kept inside it.
fn inside(points: &[Vec2], size: (f64, f64)) -> Vec<Vec2> {
    points
        .iter()
        .map(|p| {
            Vec2::new(
                (p.x / size.0).clamp(0.0, 1.0),
                (p.y / size.1).clamp(0.0, 1.0),
            )
        })
        .collect()
}

/// One edge as a feature, still without its name.
fn edge_feature(
    f: &Found,
    size: (f64, f64),
    camera: (f64, f64),
    lens: Option<&LensDistortion>,
) -> RoomFeature {
    let upright = f.kind == FeatureKind::Upright;
    let (quad, ends) = strip(f, size.1);
    // The same strip in the camera's picture, as thick there as a projector pixel is.
    let s = &f.edge.segment;
    let scale = s.length() / f.edge.ends[0].distance(f.edge.ends[1]).max(1e-9);
    let side = if upright { quad[1] } else { quad[3] };
    let across = f.edge.near.scale((quad[0].distance(side) * scale).max(2.0));
    let seen = distort_pts(
        &names::ordered([s.a, s.b], [s.a + across, s.b + across], upright),
        lens,
    );
    let share = |p: Vec2| {
        Vec2::new(
            (p.x / size.0).clamp(0.0, 1.0),
            (p.y / size.1).clamp(0.0, 1.0),
        )
    };
    RoomFeature {
        id: String::new(),
        name: String::new(),
        kind: if f.other.is_some() && !upright {
            FeatureKind::Lip
        } else {
            f.kind
        },
        outline: inside(&quad, size),
        ends: ends.map(share),
        normal: [-f.edge.into.x, -f.edge.into.y],
        keep_dark: false,
        score: f.score,
        sure: f.sure,
        why: f.why,
        seen: inside(&seen, camera),
    }
}

/// The corners where a level edge meets an upright one, both of them real.
fn corners(
    edges: &[Found],
    size: (f64, f64),
    camera: (f64, f64),
    lit: [f64; 4],
    lens: Option<&LensDistortion>,
) -> Vec<names::Placed> {
    let reach = 0.02 * size.1;
    let mut made: Vec<Vec2> = Vec::new();
    let mut out = Vec::new();
    let sure = |k: FeatureKind| edges.iter().filter(move |f| f.sure && f.kind == k);
    for l in sure(FeatureKind::Ledge) {
        for u in sure(FeatureKind::Upright) {
            let (sl, su) = (&l.edge.segment, &u.edge.segment);
            let (Some(at), Some(seen)) = (
                meet(l.edge.ends, u.edge.ends, reach),
                meet([sl.a, sl.b], [su.a, su.b], 12.0),
            ) else {
                continue;
            };
            if made.len() >= CORNERS || made.iter().any(|p| p.distance(at) < 2.0 * reach) {
                continue;
            }
            made.push(at);
            let square = |p: Vec2, r: f64| {
                [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)]
                    .map(|(x, y)| Vec2::new(p.x + x * r, p.y + y * r))
            };
            let strip = square(at, 1.4 * THICK * size.1);
            let mut f = RoomFeature::from_outline("", FeatureKind::Corner, inside(&strip, size));
            // Out of the corner: away from both things.
            let away = (l.edge.into + u.edge.into).scale(-std::f64::consts::FRAC_1_SQRT_2);
            f.normal = [away.x, away.y];
            f.score = 0.5 * (l.score + u.score);
            f.sure = false;
            f.why = Why::Small;
            let raw_seen = distort_pt(seen, lens);
            f.seen = inside(&distort_pts(&square(seen, 6.0), lens), camera);
            out.push(names::Placed::new(f, [raw_seen, raw_seen], lit));
        }
    }
    out
}

/// Where the lines of two edges cross, when that is on both or within `reach` of their ends.
fn meet([a, b]: [Vec2; 2], [c, d]: [Vec2; 2], reach: f64) -> Option<Vec2> {
    let (u, v) = (b - a, d - c);
    let det = u.cross(v);
    if det.abs() < 1e-6 {
        return None;
    }
    let (s, t) = ((c - a).cross(v) / det, (c - a).cross(u) / det);
    let near = |s: f64, l: f64| s >= -reach / l && s <= 1.0 + reach / l;
    (near(s, u.length().max(1e-9)) && near(t, v.length().max(1e-9))).then(|| a.lerp(b, s))
}
