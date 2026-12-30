//! What a scan says about every pixel of a room effect's frame, worked out once per scan so
//! that an effect only ever reads it: how far the nearest real edge is and which way, how far
//! things stand off the wall and which way that rises, where the room steps back, where the
//! projector's light never reached, what is to be kept dark, how light or dark the wall is,
//! how sharp the projector is there, and the ledges, lips, corners and peaks to hold on to.
//!
//! Near the border of the projector's reach (see [`crate::reach`]) the scan knows nothing, so
//! nothing here is made there: no edge, depth step or rim of an unreached patch runs along it
//! within its band, and nothing stands off the wall outside it. Every effect reads the same
//! fields, so none of them can find the projector's rectangle in them.
//!
//! The app hands the scan's layers over already in the effect's pixels ([`Layers`]);
//! [`RoomFields::compute`] does the rest. Everything here is read with the `sample` and `at`
//! of [`Field`] and [`VecField`] (no allocation), or through the helpers on [`RoomFields`].
//!
//! Apart from them, and at the projector's own size, [`GivesBack`] measures how much of each
//! colour every spot gives back.

mod anchors;
pub mod clean_mask;
mod distance;
mod field;
mod gives_back;
pub mod light_fade;
#[cfg(test)]
mod tests;
pub mod wall_return;

pub use anchors::{peaks, Anchor, Crease, OccluderAnchor, Peak, Rail, RoomAnchors};
pub use distance::{distance, Distance};
pub use field::{Field, VecField};
pub use gives_back::{ColourPhotos, GivesBack};

use crate::image::{Gray, Rgba};
use crate::reach::Reach;
use crate::room_features::{FeatureKind, RoomFeature};
use lumap_core::optics::BlurField;

/// The relief is smoothed over this share of the frame's shorter side (at least a pixel), so
/// its gradient follows the shape of what stands off the wall and not the scan's cells.
const RELIEF_SMOOTH: f32 = 1.0 / 60.0;
/// What is kept dark fades back in over this share of the frame's shorter side (at least two
/// pixels), so light never stops at a hard line beside clutter.
const CLUTTER_FEATHER: f32 = 1.0 / 40.0;
/// The luma read where the photo saw nothing.
const UNSEEN_LUMA: f32 = 0.5;
/// How hard the relief turns what runs down the wall: a slope of one eighth (relief per pixel)
/// turns it as far aside as gravity pulls it down.
const DOWNHILL_TURN: f32 = 8.0;

/// A scan's layers at the size an effect draws at, as the app hands them over. A layer of the
/// wrong size (an empty one, say, for a scan that lacks it) reads as nothing there.
#[derive(Debug, Clone, Copy)]
pub struct Layers<'a> {
    /// The frame's size in pixels.
    pub size: (u32, u32),
    /// Every edge the scan found (anything above 0).
    pub edges: &'a Gray,
    /// How far what each pixel lands on stands off the wall, 0 (on it) to 1 (far off).
    pub off_wall: &'a Field,
    /// Where the room steps back (anything above 0): a depth step the scan measured.
    pub steps: &'a Gray,
    /// Where the projector's light never reached (anything above 0): its cast shadows.
    pub unreached: &'a Gray,
    /// The features the scan named, in normalised projector coordinates.
    pub features: &'a [RoomFeature],
    /// What the projector sees, at any size: the camera's photo in its pixels. Transparent
    /// pixels are ones the camera never saw.
    pub photo: &'a Rgba,
    /// How far the projector smears its picture, in projector pixels, on a coarse grid over
    /// its picture; `None` for a scan that did not measure it.
    pub blur: Option<&'a BlurField>,
    /// Projector pixels to one pixel of the frame (what [`Layers::blur`] is divided by).
    pub projector_per_px: f32,
    /// The projector's reach at this size. With `None`, or one of another size, only the
    /// frame's own border is the border of the reach.
    pub reach: Option<&'a Reach>,
}

/// Every field of a scan an effect reads, at the size it draws at: see the module's notes.
/// Directions are `[x, y]` with y down; distances are in the frame's pixels.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct RoomFields {
    /// Width in pixels.
    pub width: u32,
    /// Height in pixels.
    pub height: u32,
    /// How far the nearest edge the scan found is (0 on one).
    pub edge_dt: Field,
    /// The unit direction from the nearest edge to each pixel (zero on an edge): the way out.
    pub edge_grad: VecField,
    /// How far things stand off the wall, 0 to 1, smoothed.
    pub relief: Field,
    /// Which way the relief rises and how steeply (relief per pixel): water runs against it,
    /// light rakes across it.
    pub relief_grad: VecField,
    /// 1 where the room steps back (a depth step the scan measured, carried into the
    /// projector's pixels), 0 elsewhere.
    pub steps_proj: Field,
    /// 1 where the projector's light never reached, 0 where it did.
    pub unreached_mask: Field,
    /// 1 on the rim of an unreached patch (an unreached pixel beside a reached one), else 0.
    pub unreached_edges: Field,
    /// How far the rim of the nearest unreached patch is (the frame's width plus its height
    /// when there is none).
    pub unreached_dt: Field,
    /// The unit direction from that rim to each pixel; [`RoomFields::unreached_mask`] says which
    /// side it is on.
    pub unreached_grad: VecField,
    /// How much light each pixel may take where the show keeps clutter dark: 0 inside what
    /// the scan marked to keep dark, rising to 1 a short way outside it.
    pub clutter_keep: Field,
    /// How light the wall is under the projector, 0 to 1 (what its photo saw).
    pub albedo_luma: Field,
    /// How much a dark thing would rather be there: 1 on the darkest part of the wall, 0 on
    /// the lightest (0.5 everywhere on an even one).
    pub darkness_pref: Field,
    /// How far the projector smears its picture there, in the frame's pixels (0 where it is
    /// sharp or was not measured).
    pub blur_px: Field,
    /// How far the nearest geometric crease is (the frame's width plus height when none).
    pub crease_dt: Field,
    /// The unit direction from the nearest geometric crease to each pixel.
    pub crease_grad: VecField,
    /// Distance transform of structural room boundaries (creases, vouched rails, `steps_proj`,
    /// and `unreached_edges`). Falls back to `edge_dt` when the structural mask is empty.
    pub structural_edge_dt: Field,
    /// The ledges, lips, corners and peaks to hold on to.
    pub anchors: RoomAnchors,
    /// The projector's reach at this size: how far each pixel is from its border, and how much
    /// light a room effect keeps there.
    pub reach: Reach,
}

/// The layer `g` as 0 and 1, or all 0 when it is not `size`.
fn ones(g: &Gray, size: (u32, u32)) -> Field {
    let mut out = Field::new(size.0, size.1);
    if g.width == size.0 && g.height == size.1 && g.is_consistent() {
        for (o, v) in out.data.iter_mut().zip(&g.data) {
            *o = if *v > 0 { 1.0 } else { 0.0 };
        }
    }
    out
}

/// A layer of `size` (or an empty one in its place when it is not), for the distance.
fn sized(g: &Gray, size: (u32, u32)) -> Gray {
    if g.width == size.0 && g.height == size.1 && g.is_consistent() {
        g.clone()
    } else {
        Gray::new(size.0, size.1)
    }
}

/// The rim of `mask`: its marked pixels with an unmarked one beside them (four ways; the
/// frame's border does not count as unmarked).
fn rim(mask: &Gray) -> Gray {
    let mut out = Gray::new(mask.width, mask.height);
    let (w, h) = (i64::from(mask.width), i64::from(mask.height));
    for y in 0..h {
        for x in 0..w {
            if mask.at(x, y) == 0 {
                continue;
            }
            let open = [(1, 0), (-1, 0), (0, 1), (0, -1)].iter().any(|(dx, dy)| {
                let (xx, yy) = (x + dx, y + dy);
                xx >= 0 && yy >= 0 && xx < w && yy < h && mask.at(xx, yy) == 0
            });
            if open {
                out.set(x as u32, y as u32, 255);
            }
        }
    }
    out
}

/// What the scan marked to keep dark, as boxes round the features' outlines.
fn clutter_mask(features: &[RoomFeature], size: (u32, u32)) -> Gray {
    let mut out = Gray::new(size.0, size.1);
    if size.0 == 0 || size.1 == 0 {
        return out;
    }
    let (w, h) = (f64::from(size.0), f64::from(size.1));
    for f in features
        .iter()
        .filter(|f| f.keep_dark || f.kind == FeatureKind::Clutter)
    {
        let pts: Vec<_> = f.outline.iter().filter(|p| p.is_finite()).collect();
        if pts.is_empty() {
            continue;
        }
        let (mut l, mut t, mut r, mut b) = (f64::MAX, f64::MAX, f64::MIN, f64::MIN);
        for p in pts {
            (l, t, r, b) = (l.min(p.x), t.min(p.y), r.max(p.x), b.max(p.y));
        }
        // Every pixel whose centre the box covers.
        let x0 = (l * w - 0.5).ceil().clamp(0.0, w) as u32;
        let x1 = (r * w - 0.5).floor().clamp(-1.0, w - 1.0);
        let y0 = (t * h - 0.5).ceil().clamp(0.0, h) as u32;
        let y1 = (b * h - 0.5).floor().clamp(-1.0, h - 1.0);
        if x1 < 0.0 || y1 < 0.0 {
            continue;
        }
        for y in y0..=y1 as u32 {
            for x in x0..=x1 as u32 {
                out.set(x, y, 255);
            }
        }
    }
    out
}

/// The photo's luma at `size`, each pixel the mean of the photo's seen pixels under it.
fn luma(photo: &Rgba, size: (u32, u32)) -> Field {
    let (w, h) = size;
    if photo.width == 0 || photo.height == 0 || !photo.is_consistent() {
        return Field::filled(w, h, UNSEEN_LUMA);
    }
    let (pw, ph) = (u64::from(photo.width), u64::from(photo.height));
    Field::from_fn(w, h, |x, y| {
        let span = |i: u32, n: u32, of: u64| {
            let a = u64::from(i) * of / u64::from(n);
            let b = (u64::from(i + 1) * of / u64::from(n)).max(a + 1).min(of);
            a..b
        };
        let (mut sum, mut count) = (0.0f64, 0u32);
        for py in span(y, h, ph) {
            for px in span(x, w, pw) {
                let [r, g, b, a] = photo.get(px as u32, py as u32);
                if a > 0 {
                    sum += 0.2126 * f64::from(r) + 0.7152 * f64::from(g) + 0.0722 * f64::from(b);
                    count += 1;
                }
            }
        }
        if count == 0 {
            UNSEEN_LUMA
        } else {
            (sum / f64::from(count) / 255.0) as f32
        }
    })
}

/// 1 on the darkest part of `luma` (blurred broadly), 0 on the lightest; 0.5 on an even one.
fn darkness(luma: &Field, radius: u32) -> Field {
    let soft = luma.blurred(radius);
    let (lo, hi) = soft
        .data
        .iter()
        .fold((f32::MAX, f32::MIN), |(lo, hi), v| (lo.min(*v), hi.max(*v)));
    let range = hi - lo;
    let mut out = soft;
    for v in &mut out.data {
        *v = if range > 1e-4 { (hi - *v) / range } else { 0.5 };
    }
    out
}

/// Drops any 4-connected component of `mask` whose pixels all lie within `reach.margin` of
/// the reach border. No-op when `reach.whole` is true or sizes disagree.
fn drop_border_unreached(mask: &mut Gray, reach: &Reach) {
    if reach.whole
        || mask.width == 0
        || mask.height == 0
        || reach.dt.width != mask.width
        || reach.dt.height != mask.height
        || reach.dt.data.len() != mask.data.len()
    {
        return;
    }
    let (w, h) = (mask.width as usize, mask.height as usize);
    let mut seen = vec![false; w * h];
    let mut queue = Vec::new();
    let mut comp = Vec::new();
    for start in 0..w * h {
        if mask.data[start] == 0 || seen[start] {
            continue;
        }
        seen[start] = true;
        queue.clear();
        comp.clear();
        queue.push(start);
        let mut all_in_margin = true;
        let mut head = 0;
        while head < queue.len() {
            let idx = queue[head];
            head += 1;
            comp.push(idx);
            if reach.dt.data[idx] > reach.margin {
                all_in_margin = false;
            }
            let (x, y) = (idx % w, idx / w);
            for (nx, ny) in [
                (x.wrapping_sub(1), y),
                (x + 1, y),
                (x, y.wrapping_sub(1)),
                (x, y + 1),
            ] {
                if nx < w && ny < h {
                    let ni = ny * w + nx;
                    if !seen[ni] && mask.data[ni] > 0 {
                        seen[ni] = true;
                        queue.push(ni);
                    }
                }
            }
        }
        if all_in_margin {
            for &idx in &comp {
                mask.data[idx] = 0;
            }
        }
    }
}

/// Rasterizes a finite line segment `(a, b)` into `mask` at value 255.
fn rasterize_segment(mask: &mut Gray, a: [f32; 2], b: [f32; 2]) {
    if !a[0].is_finite() || !a[1].is_finite() || !b[0].is_finite() || !b[1].is_finite() {
        return;
    }
    let (w, h) = (mask.width as f32, mask.height as f32);
    if w <= 0.0 || h <= 0.0 {
        return;
    }
    let steps = (b[0] - a[0]).abs().max((b[1] - a[1]).abs()).ceil().max(1.0) as u32;
    for k in 0..=steps {
        let t = k as f32 / steps as f32;
        let x = a[0] + (b[0] - a[0]) * t;
        let y = a[1] + (b[1] - a[1]) * t;
        if x >= 0.0 && y >= 0.0 && x < w && y < h {
            mask.set(x as u32, y as u32, 255);
        }
    }
}

/// Filters `creases` to valid finite segments in frame coordinates.
fn valid_creases(creases: &[Crease], size: (u32, u32)) -> Vec<Crease> {
    let (w, h) = (size.0 as f32, size.1 as f32);
    creases
        .iter()
        .copied()
        .filter(|c| {
            c.a[0].is_finite()
                && c.a[1].is_finite()
                && c.b[0].is_finite()
                && c.b[1].is_finite()
                && c.strength.is_finite()
                && c.strength > 0.0
                && (c.b[0] - c.a[0]).hypot(c.b[1] - c.a[1]) >= 0.5
        })
        .map(|mut c| {
            c.a = [c.a[0].clamp(0.0, w), c.a[1].clamp(0.0, h)];
            c.b = [c.b[0].clamp(0.0, w), c.b[1].clamp(0.0, h)];
            let nl = c.normal[0].hypot(c.normal[1]);
            c.normal = if nl.is_finite() && nl > 1e-6 {
                [c.normal[0] / nl, c.normal[1] / nl]
            } else {
                [0.0, 0.0]
            };
            c
        })
        .collect()
}

/// Builds the structural distance field from creases, vouched rails, `steps`, and `unreached_rim`,
/// falling back to `edge_dt` when the combined structural mask is empty.
fn structural_dt(
    crease_mask: &Gray,
    anchors: &RoomAnchors,
    steps: &Gray,
    unreached_rim: &Gray,
    edge_dt: &Field,
) -> Field {
    let mut mask = crease_mask.clone();
    for rail in anchors.rails() {
        rasterize_segment(&mut mask, rail.a, rail.b);
    }
    for (m, (&s, &u)) in mask
        .data
        .iter_mut()
        .zip(steps.data.iter().zip(&unreached_rim.data))
    {
        if s > 0 || u > 0 {
            *m = 255;
        }
    }
    if mask.data.iter().any(|&v| v > 0) {
        distance(&mask).dt
    } else {
        edge_dt.clone()
    }
}

/// Computes the projector blur field in frame pixels.
fn blur_field(layers: &Layers<'_>) -> Field {
    let (w, h) = layers.size;
    let per = if layers.projector_per_px.is_finite() && layers.projector_per_px > 0.0 {
        layers.projector_per_px
    } else {
        1.0
    };
    Field::from_fn(w, h, |x, y| {
        let (u, v) = (
            (f64::from(x) + 0.5) / f64::from(w.max(1)),
            (f64::from(y) + 0.5) / f64::from(h.max(1)),
        );
        layers
            .blur
            .and_then(|b| b.at(u, v))
            .filter(|b| b.is_finite())
            .map_or(0.0, |b| b.max(0.0) / per)
    })
}

impl RoomFields {
    /// Works every field out from a scan's `layers`. A few milliseconds for a frame a third of
    /// a projector's size: do it once per scan, off the render loop's hot path.
    #[must_use]
    pub fn compute(layers: &Layers<'_>) -> Self {
        Self::compute_with_geometry(layers, &[], &[])
    }

    /// Works every field out from `layers` enriched with geometric `creases` and
    /// `extra_corners` (both in `layers.size` pixel coordinates).
    #[must_use]
    pub fn compute_with_geometry(
        layers: &Layers<'_>,
        creases: &[Crease],
        extra_corners: &[[f32; 2]],
    ) -> Self {
        let (w, h) = layers.size;
        let short = w.min(h) as f32;
        let reach = layers
            .reach
            .filter(|r| (r.width, r.height) == layers.size)
            .map_or_else(|| Reach::whole(w, h), Reach::clone);
        let edges = distance(&reach.keep_room_edges(&sized(layers.edges, layers.size)));
        let mut off = if layers.off_wall.width == w
            && layers.off_wall.height == h
            && layers.off_wall.data.len() == w as usize * h as usize
        {
            layers.off_wall.clone()
        } else {
            Field::new(w, h)
        };
        for (o, d) in off.data.iter_mut().zip(&reach.dt.data) {
            if *d <= 0.0 {
                *o = 0.0;
            }
        }
        let smooth = ((short * RELIEF_SMOOTH).round() as u32).max(1);
        let relief = off.blurred(smooth).blurred(smooth);
        let relief_grad = relief.gradient();
        let mut unreached_mask =
            clean_mask::clean_unreached_mask(&sized(layers.unreached, layers.size));
        drop_border_unreached(&mut unreached_mask, &reach);
        let unreached_rim = reach.keep_room_edges(&rim(&unreached_mask));
        let unreached_at = distance(&unreached_rim);
        let steps_clean = reach.keep_room_edges(&sized(layers.steps, layers.size));
        let clutter = distance(&clutter_mask(layers.features, layers.size));
        let feather = (short * CLUTTER_FEATHER).max(2.0);
        let mut clutter_keep = clutter.dt;
        for v in &mut clutter_keep.data {
            *v = (*v / feather).clamp(0.0, 1.0);
        }
        let albedo_luma = luma(layers.photo, layers.size);
        let darkness_pref = darkness(&albedo_luma, smooth * 4);
        let blur_px = blur_field(layers);
        let kept_creases = valid_creases(creases, layers.size);
        let mut crease_mask = Gray::new(w, h);
        for c in &kept_creases {
            rasterize_segment(&mut crease_mask, c.a, c.b);
        }
        if !reach.whole {
            crease_mask = reach.keep_room_edges(&crease_mask);
        }
        let crease_dist = distance(&crease_mask);
        let mut anchors = RoomAnchors::from_features(layers.features, layers.size);
        anchors.creases = kept_creases;
        anchors.peaks = peaks(&relief)
            .into_iter()
            .filter(|p| clutter_keep.sample(p.at[0], p.at[1]) >= 0.5)
            .collect();
        let structural_edge_dt = structural_dt(
            &crease_mask,
            &anchors,
            &steps_clean,
            &unreached_rim,
            &edges.dt,
        );
        let mut out = Self {
            width: w,
            height: h,
            edge_dt: edges.dt,
            edge_grad: edges.grad,
            relief,
            relief_grad,
            steps_proj: ones(&steps_clean, layers.size),
            unreached_mask: ones(&unreached_mask, layers.size),
            unreached_edges: ones(&unreached_rim, layers.size),
            unreached_dt: unreached_at.dt,
            unreached_grad: unreached_at.grad,
            clutter_keep,
            albedo_luma,
            darkness_pref,
            blur_px,
            crease_dt: crease_dist.dt,
            crease_grad: crease_dist.grad,
            structural_edge_dt,
            anchors,
            reach,
        };
        out.orient_rails((short * 0.06).max(6.0));
        out.enrich_corners(extra_corners);
        out
    }

    /// Re-orients every ledge and lip normal that points into an occluder using majority vote
    /// across `0.25`, `0.5`, and `0.75` along the rail.
    fn orient_rails(&mut self, span: f32) {
        let flips = |rails: &[Rail]| -> Vec<bool> {
            rails
                .iter()
                .map(|rail| {
                    if rail.normal == [0.0, 0.0] {
                        return false;
                    }
                    let votes = [0.25_f32, 0.5, 0.75]
                        .into_iter()
                        .filter(|&t| self.orient_outward(rail.at(t), rail.normal, span).1)
                        .count();
                    votes >= 2
                })
                .collect()
        };
        let ledge_flips = flips(&self.anchors.ledges);
        let lip_flips = flips(&self.anchors.lips);
        for (rail, flip) in self.anchors.ledges.iter_mut().zip(ledge_flips) {
            if flip {
                rail.normal = [-rail.normal[0], -rail.normal[1]];
            }
        }
        for (rail, flip) in self.anchors.lips.iter_mut().zip(lip_flips) {
            if flip {
                rail.normal = [-rail.normal[0], -rail.normal[1]];
            }
        }
    }

    fn in_bounds_f(&self, x: f32, y: f32) -> bool {
        x.is_finite()
            && y.is_finite()
            && x >= 0.0
            && y >= 0.0
            && x < self.width as f32
            && y < self.height as f32
    }

    fn reach_at(&self, x: f32, y: f32) -> f32 {
        if self.reach.fade.data.is_empty() {
            1.0
        } else {
            self.reach.fade.sample(x, y).clamp(0.0, 1.0)
        }
    }

    fn has_albedo_contrast(&self) -> bool {
        if self.albedo_luma.data.is_empty() {
            return false;
        }
        let (lo, hi) = self
            .albedo_luma
            .data
            .iter()
            .fold((f32::MAX, f32::MIN), |(lo, hi), &v| (lo.min(v), hi.max(v)));
        hi - lo > 0.08
    }

    /// Outward unit normal at an unreached rim pixel `(x, y)` pointing from the unreached
    /// patch into open reached wall space, estimated with a 16-direction multi-radius gradient.
    /// Returns `None` when degenerate or inconsistent.
    #[must_use]
    pub fn unreached_outward(&self, x: f32, y: f32) -> Option<[f32; 2]> {
        if self.unreached_mask.data.is_empty() || !x.is_finite() || !y.is_finite() {
            return None;
        }
        let mut sum = [0.0_f32; 2];
        for k in 0..16_u8 {
            let angle = f32::from(k) * std::f32::consts::FRAC_PI_8;
            let (s, c) = angle.sin_cos();
            let dir = [c, s];
            for radius in [2.0_f32, 5.0, 9.0, 14.0] {
                let (sx, sy) = (x + dir[0] * radius, y + dir[1] * radius);
                if !self.in_bounds_f(sx, sy) {
                    continue;
                }
                let unreached = self.unreached_mask.sample(sx, sy);
                let reach = self.reach_at(sx, sy);
                if unreached < 0.5 && reach <= 0.25 {
                    continue;
                }
                let weight = 1.0 - 2.0 * unreached;
                sum[0] += dir[0] * weight;
                sum[1] += dir[1] * weight;
            }
        }
        let len = sum[0].hypot(sum[1]);
        if !len.is_finite() || len < 1e-4 {
            return None;
        }
        let out = [sum[0] / len, sum[1] / len];
        let (fx, fy) = (x + out[0] * 3.0, y + out[1] * 3.0);
        let (bx, by) = (x - out[0] * 3.0, y - out[1] * 3.0);
        if !self.in_bounds_f(fx, fy) || !self.in_bounds_f(bx, by) {
            return None;
        }
        let front_ok = self.unreached_mask.sample(fx, fy) < 0.5 && self.reach_at(fx, fy) > 0.25;
        let back_ok = self.unreached_mask.sample(bx, by) >= 0.5;
        (front_ok && back_ok).then_some(out)
    }

    /// True when a real occluder spans behind `at` (along `-out`) and open projectable wall
    /// spans in front (along `+out`), verified at 4 of 5 tangent offsets across `half_span`.
    #[must_use]
    pub fn occluder_span_ok(
        &self,
        at: [f32; 2],
        out: [f32; 2],
        half_span: f32,
        depth: f32,
    ) -> bool {
        if !at[0].is_finite()
            || !at[1].is_finite()
            || !out[0].is_finite()
            || !out[1].is_finite()
            || !half_span.is_finite()
            || !depth.is_finite()
            || half_span < 0.0
            || depth <= 0.0
        {
            return false;
        }
        let len = out[0].hypot(out[1]);
        if !len.is_finite() || len < 1e-6 {
            return false;
        }
        let n = [out[0] / len, out[1] / len];
        let side = [-n[1], n[0]];
        let mut back_ok = 0_u8;
        let mut front_ok = 0_u8;
        for k in [-0.85_f32, -0.45, 0.0, 0.45, 0.85] {
            let ox = side[0] * (k * half_span);
            let oy = side[1] * (k * half_span);
            let (bx, by) = (at[0] - n[0] * depth + ox, at[1] - n[1] * depth + oy);
            if self.in_bounds_f(bx, by) {
                let unreached = !self.unreached_mask.data.is_empty()
                    && self.unreached_mask.sample(bx, by) >= 0.5;
                let relief = !self.relief.data.is_empty() && self.relief.sample(bx, by) >= 0.12;
                let clutter =
                    !self.clutter_keep.data.is_empty() && self.clutter_keep.sample(bx, by) <= 0.5;
                if unreached || relief || clutter {
                    back_ok += 1;
                }
            }
            let (fx, fy) = (at[0] + n[0] * depth + ox, at[1] + n[1] * depth + oy);
            if self.in_bounds_f(fx, fy) {
                let open =
                    self.unreached_mask.data.is_empty() || self.unreached_mask.sample(fx, fy) < 0.5;
                let reached = self.reach_at(fx, fy) > 0.25;
                let allowed = self.light_allowed([fx, fy], true) > 0.5;
                if open && reached && allowed {
                    front_ok += 1;
                }
            }
        }
        back_ok >= 4 && front_ok >= 4
    }

    /// Walks `-max_shift..=max_shift` in `0.5` px steps along `out` to snap `at` onto the
    /// sharpest boundary (`unreached_edges > 0.5` or steepest `albedo_luma`/`relief` step),
    /// falling back to `at` when no clearer edge exists.
    #[must_use]
    pub fn snap_to_edge(&self, at: [f32; 2], out: [f32; 2], max_shift: f32) -> [f32; 2] {
        if !at[0].is_finite()
            || !at[1].is_finite()
            || !out[0].is_finite()
            || !out[1].is_finite()
            || !max_shift.is_finite()
            || max_shift <= 0.0
        {
            return at;
        }
        let len = out[0].hypot(out[1]);
        if !len.is_finite() || len < 1e-6 {
            return at;
        }
        let n = [out[0] / len, out[1] / len];
        let limit = max_shift.min((self.width + self.height) as f32);
        let half_steps = (limit * 2.0).floor().max(0.0);
        let mut t = -half_steps * 0.5;
        let end = half_steps * 0.5 + 1e-4;
        let mut best_score = 0.05_f32;
        let mut best_abs = f32::INFINITY;
        let mut best_pt = at;
        while t <= end {
            let (px, py) = (at[0] + n[0] * t, at[1] + n[1] * t);
            if self.in_bounds_f(px, py) {
                let rim = if self.unreached_edges.data.is_empty() {
                    0.0
                } else {
                    let v = self.unreached_edges.sample(px, py);
                    if v > 0.5 {
                        10.0 + v
                    } else {
                        0.0
                    }
                };
                let (ax, ay) = (px + n[0], py + n[1]);
                let (bx, by) = (px - n[0], py - n[1]);
                let both_in = self.in_bounds_f(ax, ay) && self.in_bounds_f(bx, by);
                let luma_diff = if both_in && !self.albedo_luma.data.is_empty() {
                    (self.albedo_luma.sample(ax, ay) - self.albedo_luma.sample(bx, by)).abs()
                } else {
                    0.0
                };
                let relief_diff = if both_in && !self.relief.data.is_empty() {
                    (self.relief.sample(ax, ay) - self.relief.sample(bx, by)).abs()
                } else {
                    0.0
                };
                let score = rim + luma_diff + 2.0 * relief_diff;
                let dist = t.abs();
                if score > best_score + 1e-5
                    || ((score - best_score).abs() <= 1e-5 && score > 0.05 && dist < best_abs)
                {
                    best_score = score;
                    best_abs = dist;
                    best_pt = [px, py];
                }
            }
            t += 0.5;
        }
        best_pt
    }

    /// Projectability factor in `0.0..=1.0` at `(x, y)`:
    /// `light_allowed * reach_fade * (1.0 - unreached_mask)`.
    #[must_use]
    pub fn projectable_at(&self, x: f32, y: f32, respect_clutter: bool) -> f32 {
        if !self.in_bounds_f(x, y) {
            return 0.0;
        }
        let allowed = self.light_allowed([x, y], respect_clutter);
        let reach = self.reach_at(x, y);
        let reached = if self.unreached_mask.data.is_empty() {
            1.0
        } else {
            (1.0 - self.unreached_mask.sample(x, y)).clamp(0.0, 1.0)
        };
        (allowed * reach * reached).clamp(0.0, 1.0)
    }

    /// How open and projectable the wall is along `dir` from `at` over `span` pixels (`0..=1`).
    #[must_use]
    pub fn side_openness(&self, at: [f32; 2], dir: [f32; 2], span: f32) -> f32 {
        let len = dir[0].hypot(dir[1]);
        if !len.is_finite() || len < 1e-6 || !at[0].is_finite() || !at[1].is_finite() {
            return 0.0;
        }
        let n = [dir[0] / len, dir[1] / len];
        let span = span.max(4.0);
        let mut total = 0.0_f32;
        for mult in [0.35_f32, 0.75, 1.25, 1.75] {
            let (sx, sy) = (at[0] + n[0] * span * mult, at[1] + n[1] * span * mult);
            if !self.in_bounds_f(sx, sy) {
                continue;
            }
            let reach = self.reach_at(sx, sy);
            let reached = if self.unreached_mask.data.is_empty() {
                1.0
            } else {
                (1.0 - self.unreached_mask.sample(sx, sy)).clamp(0.0, 1.0)
            };
            let clutter = if self.clutter_keep.data.is_empty() {
                1.0
            } else {
                self.clutter_keep.sample(sx, sy).clamp(0.0, 1.0)
            };
            let flat = if self.relief.data.is_empty() {
                1.0
            } else {
                (1.0 - self.relief.sample(sx, sy)).clamp(0.0, 1.0)
            };
            let luma = if self.albedo_luma.data.is_empty() {
                0.5
            } else {
                self.albedo_luma.sample(sx, sy).clamp(0.0, 1.0)
            };
            total += 0.25 * reach + 0.30 * reached + 0.20 * clutter + 0.15 * flat + 0.10 * luma;
        }
        total * 0.25
    }

    /// Physical occluder evidence along `dir` from `at` over `span` pixels (relief elevation,
    /// unreached cutouts, clutter, and dark-object contrast on non-uniform photos).
    #[must_use]
    pub fn side_occluder(&self, at: [f32; 2], dir: [f32; 2], span: f32) -> f32 {
        let len = dir[0].hypot(dir[1]);
        if !len.is_finite() || len < 1e-6 || !at[0].is_finite() || !at[1].is_finite() {
            return 0.0;
        }
        let n = [dir[0] / len, dir[1] / len];
        let span = span.max(4.0);
        let albedo_varies = self.has_albedo_contrast();
        let mut total = 0.0_f32;
        for mult in [0.35_f32, 0.75, 1.25, 1.75] {
            let (sx, sy) = (at[0] + n[0] * span * mult, at[1] + n[1] * span * mult);
            if !self.in_bounds_f(sx, sy) {
                continue;
            }
            let relief = if self.relief.data.is_empty() {
                0.0
            } else {
                self.relief.sample(sx, sy).clamp(0.0, 1.0)
            };
            let unreached = if self.unreached_mask.data.is_empty() {
                0.0
            } else {
                self.unreached_mask.sample(sx, sy).clamp(0.0, 1.0)
            };
            let clutter = if self.clutter_keep.data.is_empty() {
                0.0
            } else {
                (1.0 - self.clutter_keep.sample(sx, sy)).clamp(0.0, 1.0)
            };
            let dark = if albedo_varies {
                (0.55 - self.albedo_luma.sample(sx, sy)).max(0.0)
            } else {
                0.0
            };
            total += relief + unreached + clutter + dark;
        }
        total * 0.25
    }

    /// Chooses whether `candidate` or its opposite points outward into open wall space away
    /// from an occluder. Returns `(unit_dir, flipped)`.
    #[must_use]
    pub fn orient_outward(&self, at: [f32; 2], candidate: [f32; 2], span: f32) -> ([f32; 2], bool) {
        let len = candidate[0].hypot(candidate[1]);
        if !len.is_finite() || len < 1e-6 {
            return ([0.0, 0.0], false);
        }
        let n = [candidate[0] / len, candidate[1] / len];
        let neg = [-n[0], -n[1]];
        let score_pos = self.side_openness(at, n, span) + 0.85 * self.side_occluder(at, neg, span);
        let score_neg = self.side_openness(at, neg, span) + 0.85 * self.side_occluder(at, n, span);
        if score_neg > score_pos + 0.12 {
            (neg, true)
        } else {
            (n, false)
        }
    }

    /// True when physical occluder evidence lies behind `at` (along `-out`) compared to `+out`.
    #[must_use]
    pub fn has_occluder_behind(&self, at: [f32; 2], out: [f32; 2], span: f32) -> bool {
        let len = out[0].hypot(out[1]);
        if !len.is_finite() || len < 1e-6 || !at[0].is_finite() || !at[1].is_finite() {
            return false;
        }
        let n = [out[0] / len, out[1] / len];
        let span = span.max(4.0);
        let mean = |f: &Field, dir: [f32; 2]| -> f32 {
            if f.data.is_empty() {
                return 0.0;
            }
            let sum: f32 = [0.35_f32, 0.75, 1.25]
                .into_iter()
                .map(|m| f.sample(at[0] + dir[0] * span * m, at[1] + dir[1] * span * m))
                .sum();
            sum / 3.0
        };
        let neg = [-n[0], -n[1]];
        if !self.relief.data.is_empty() {
            let r_back = mean(&self.relief, neg);
            let r_front = mean(&self.relief, n);
            if r_back - r_front >= 0.05 || r_back >= 0.14 {
                return true;
            }
        }
        if !self.unreached_mask.data.is_empty() {
            let u_back = mean(&self.unreached_mask, neg);
            let near_u = self
                .unreached_mask
                .sample(at[0] + neg[0] * 2.0, at[1] + neg[1] * 2.0);
            let deep_u = self
                .unreached_mask
                .sample(at[0] + neg[0] * 0.6 * span, at[1] + neg[1] * 0.6 * span);
            if u_back >= 0.45 && near_u >= 0.5 && deep_u >= 0.5 {
                return true;
            }
        }
        if !self.clutter_keep.data.is_empty() && mean(&self.clutter_keep, neg) <= 0.55 {
            return true;
        }
        if self.has_albedo_contrast() {
            let a_front = mean(&self.albedo_luma, n);
            let a_back = mean(&self.albedo_luma, neg);
            let has_step =
                !self.steps_proj.data.is_empty() && self.steps_proj.sample(at[0], at[1]) > 0.25;
            let has_edge = !self.edge_dt.data.is_empty() && self.edge_dt.sample(at[0], at[1]) < 1.5;
            if a_front - a_back >= 0.15 && (has_step || has_edge) {
                return true;
            }
        }
        false
    }

    /// The nearest point on an edge the scan found to `p` and how far it is, read from the
    /// distance field (to within a pixel); `None` when the scan found no edge.
    #[must_use]
    pub fn nearest_edge(&self, p: [f32; 2]) -> Option<([f32; 2], f32)> {
        let far = (self.width + self.height) as f32;
        let (x, y) = (p[0].floor() as i64, p[1].floor() as i64);
        let d = self.edge_dt.at(x, y);
        if !p[0].is_finite() || !p[1].is_finite() || self.edge_dt.data.is_empty() || d >= far {
            return None;
        }
        let g = self.edge_grad.at(x, y);
        Some(([p[0] - g[0] * d, p[1] - g[1] * d], d))
    }

    /// How much light an effect may put at `p`: 1, or [`RoomFields::clutter_keep`] there when
    /// the show keeps clutter dark (`respect_clutter`).
    #[must_use]
    pub fn light_allowed(&self, p: [f32; 2], respect_clutter: bool) -> f32 {
        if respect_clutter && !self.clutter_keep.data.is_empty() {
            self.clutter_keep.sample(p[0], p[1]).clamp(0.0, 1.0)
        } else {
            1.0
        }
    }

    /// The way something poured at `p` runs: down the slope of the relief, and straight down
    /// the wall where it is flat. A unit vector.
    #[must_use]
    pub fn downhill(&self, p: [f32; 2]) -> [f32; 2] {
        let g = self.relief_grad.sample(p[0], p[1]);
        // Gravity pulls down the wall; what stands proud of it turns the flow aside.
        let v = [-g[0] * DOWNHILL_TURN, 1.0 - g[1] * DOWNHILL_TURN];
        let len = v[0].hypot(v[1]);
        if len.is_finite() && len > 1e-6 {
            [v[0] / len, v[1] / len]
        } else {
            [0.0, 1.0]
        }
    }
}
