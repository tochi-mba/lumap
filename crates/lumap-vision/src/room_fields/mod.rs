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
mod distance;
mod field;
mod gives_back;
pub mod light_fade;
#[cfg(test)]
mod tests;
pub mod wall_return;

pub use anchors::{peaks, Anchor, Peak, Rail, RoomAnchors};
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

impl RoomFields {
    /// Works every field out from a scan's `layers`. A few milliseconds for a frame a third of
    /// a projector's size: do it once per scan, off the render loop's hot path.
    #[must_use]
    pub fn compute(layers: &Layers<'_>) -> Self {
        let (w, h) = layers.size;
        let short = w.min(h) as f32;
        let reach = layers
            .reach
            .filter(|r| (r.width, r.height) == layers.size)
            .map_or_else(|| Reach::whole(w, h), Reach::clone);
        // The edges again without the border of the reach, whoever found them.
        let edges = distance(&reach.keep_room_edges(&sized(layers.edges, layers.size)));
        let mut off = if layers.off_wall.width == w
            && layers.off_wall.height == h
            && layers.off_wall.data.len() == w as usize * h as usize
        {
            layers.off_wall.clone()
        } else {
            Field::new(w, h)
        };
        // Outside the reach the scan read nothing: what it says there is a guess.
        for (o, d) in off.data.iter_mut().zip(&reach.dt.data) {
            if *d <= 0.0 {
                *o = 0.0;
            }
        }
        let smooth = ((short * RELIEF_SMOOTH).round() as u32).max(1);
        let relief = off.blurred(smooth).blurred(smooth);
        let relief_grad = relief.gradient();
        let unreached_mask = sized(layers.unreached, layers.size);
        // A patch's rim that runs along the border of the reach is where the light ends, not a
        // shadow's edge; one that runs across it (a shadow down to the floor) is kept.
        let unreached_rim = reach.keep_room_edges(&rim(&unreached_mask));
        let unreached_at = distance(&unreached_rim);
        let clutter = distance(&clutter_mask(layers.features, layers.size));
        let feather = (short * CLUTTER_FEATHER).max(2.0);
        let mut clutter_keep = clutter.dt;
        for v in &mut clutter_keep.data {
            *v = (*v / feather).clamp(0.0, 1.0);
        }
        let albedo_luma = luma(layers.photo, layers.size);
        let darkness_pref = darkness(&albedo_luma, smooth * 4);
        let per = if layers.projector_per_px.is_finite() && layers.projector_per_px > 0.0 {
            layers.projector_per_px
        } else {
            1.0
        };
        let blur_px = Field::from_fn(w, h, |x, y| {
            let (u, v) = (
                (f64::from(x) + 0.5) / f64::from(w.max(1)),
                (f64::from(y) + 0.5) / f64::from(h.max(1)),
            );
            layers
                .blur
                .and_then(|b| b.at(u, v))
                .filter(|b| b.is_finite())
                .map_or(0.0, |b| b.max(0.0) / per)
        });
        let mut anchors = RoomAnchors::from_features(layers.features, layers.size);
        anchors.peaks = peaks(&relief)
            .into_iter()
            .filter(|p| clutter_keep.sample(p.at[0], p.at[1]) >= 0.5)
            .collect();
        Self {
            width: w,
            height: h,
            edge_dt: edges.dt,
            edge_grad: edges.grad,
            relief,
            relief_grad,
            steps_proj: ones(
                &reach.keep_room_edges(&sized(layers.steps, layers.size)),
                layers.size,
            ),
            unreached_mask: ones(&unreached_mask, layers.size),
            unreached_edges: ones(&unreached_rim, layers.size),
            unreached_dt: unreached_at.dt,
            unreached_grad: unreached_at.grad,
            clutter_keep,
            albedo_luma,
            darkness_pref,
            blur_px,
            anchors,
            reach,
        }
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
