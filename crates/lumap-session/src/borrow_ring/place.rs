//! Where a Borrow a Colour lies on the wall: its picture to the projector's, the room's real
//! edges on it, and a plain spot for its ring.

use crate::room::fields::fields_for;
use crate::room::source_size;
use crate::scan::ScanData;
use lumap_core::borrow_colour::{read_borrow_colour_state, RingPlacement, RING_RADIUS};
use lumap_core::geom::{Homography, Vec2};
use lumap_core::project::{Crop, Project, Surface};
use lumap_core::warp::{BezierMesh, WarpKind};
use lumap_sources::borrow_colour_src::EdgeDistanceMap;
use lumap_sources::{shown_aspect, size_at_aspect};
use std::sync::{Arc, Weak};

/// The edges are handed over on a grid with as many cells as a square this wide: a cell is
/// about 1.5 cm on a wall two metres across.
const CELLS: u32 = 128;

/// The surface that shows `source` on the wall: a visible one, on a projector that is on.
pub(crate) fn surface_of<'a>(project: &'a Project, source: &str) -> Option<&'a Surface> {
    project.surfaces.iter().find(|s| {
        s.source == source
            && s.visible
            && s.opacity > 0.0
            && project.output(&s.output).is_some_and(|o| o.enabled)
    })
}

/// A source's picture laid on the wall by its surface.
pub(crate) enum Lie<'a> {
    Flat(Homography, Crop),
    Curved(&'a BezierMesh, Crop),
}

impl<'a> Lie<'a> {
    pub(crate) fn of(surface: &'a Surface) -> Option<Self> {
        match &surface.warp {
            WarpKind::Quad(q) => Some(Self::Flat(q.homography().ok()?, surface.crop)),
            WarpKind::Bezier(b) => Some(Self::Curved(b, surface.crop)),
        }
    }

    /// The point `(u, v)` of the picture on the projector, all `0..=1`; `None` for a point the
    /// surface crops away.
    pub(crate) fn on_projector(&self, u: f64, v: f64) -> Option<Vec2> {
        let (Self::Flat(_, crop) | Self::Curved(_, crop)) = self;
        let at = Vec2::new((u - crop.x) / crop.w, (v - crop.y) / crop.h);
        if !((-1e-6..=1.000_001).contains(&at.x) && (-1e-6..=1.000_001).contains(&at.y)) {
            return None;
        }
        match self {
            Self::Flat(h, _) => h.map(at),
            Self::Curved(b, _) => Some(b.evaluate(at.x, at.y)),
        }
    }
}

/// What is worked out once for a surface, its scan and the place asked for.
#[derive(Clone)]
pub(super) struct Placed {
    surface: Surface,
    other: Option<Surface>,
    ring: RingPlacement,
    aspect: Option<f64>,
    scan: Weak<ScanData>,
    pub(super) edges: Option<Arc<EdgeDistanceMap>>,
    /// The ring's middle, `0..=1` across and down the picture.
    pub(super) spot: [f32; 2],
}

impl Placed {
    /// The place of `source` on the wall, or `None` when no surface shows it. `before` is given
    /// back when nothing it was made from has changed.
    pub(super) fn of(
        project: &Project,
        source: &str,
        scan: Option<&Arc<ScanData>>,
        before: Option<Self>,
    ) -> Option<Self> {
        let surface = surface_of(project, source)?;
        let ring = read_borrow_colour_state(project).ring;
        let other = match &ring {
            RingPlacement::Surface(id) if *id != surface.id => project.surface(id).cloned(),
            _ => None,
        };
        let aspect = shown_aspect(project, source);
        if let Some(kept) = before {
            let same_scan = match (kept.scan.upgrade(), scan) {
                (Some(a), Some(b)) => Arc::ptr_eq(&a, b),
                (None, None) => true,
                _ => false,
            };
            if same_scan
                && kept.surface == *surface
                && kept.other == other
                && kept.ring == ring
                && kept.aspect == aspect
            {
                return Some(kept);
            }
        }
        let size = size_at_aspect(aspect.unwrap_or(1.0), CELLS);
        let edges = scan
            .and_then(|scan| edges_on(surface, scan, size))
            .map(Arc::new);
        let shape = (f64::from(size.0) / f64::from(size.1)) as f32;
        let wanted = other
            .as_ref()
            .and_then(|o| middle_of(o, surface))
            .map_or_else(|| ring.spot(shape), |at| kept_in(at, shape));
        // Somebody who names a surface means it: only a side of the wall leaves lumap a choice.
        let spot = match (&edges, &ring) {
            (Some(edges), RingPlacement::Left | RingPlacement::Right) => {
                plainest(edges, wanted, shape)
            }
            _ => wanted,
        };
        Some(Self {
            surface: surface.clone(),
            other,
            ring,
            aspect,
            scan: scan.map_or_else(Weak::new, Arc::downgrade),
            edges,
            spot,
        })
    }
}

/// The ring's radius across and down a picture `shape` times as wide as it is tall, of the
/// picture's own size.
pub(super) fn ring_size(shape: f32) -> [f32; 2] {
    [
        RING_RADIUS / shape.max(1.0),
        RING_RADIUS / (1.0 / shape).max(1.0),
    ]
}

/// `at`, moved as little as it takes for the whole ring to lie on the picture.
fn kept_in(at: [f32; 2], shape: f32) -> [f32; 2] {
    let size = ring_size(shape);
    [0, 1].map(|c| {
        let inset = (1.1 * size[c]).min(0.5);
        at[c].clamp(inset, 1.0 - inset)
    })
}

/// The middle of the surface `of` on the picture that `on` shows, when it lies on it.
fn middle_of(of: &Surface, on: &Surface) -> Option<[f32; 2]> {
    if of.output != on.output {
        return None;
    }
    let wall = of.warp.uv_to_output(Vec2::new(0.5, 0.5));
    let at = on.warp.output_to_uv(wall)?;
    let inside = (0.0..=1.0).contains(&at.x) && (0.0..=1.0).contains(&at.y);
    inside.then(|| {
        [
            (on.crop.x + at.x * on.crop.w) as f32,
            (on.crop.y + at.y * on.crop.h) as f32,
        ]
    })
}

/// The scan's edges on the picture `surface` shows, on a grid of `size`.
fn edges_on(surface: &Surface, scan: &Arc<ScanData>, size: (u32, u32)) -> Option<EdgeDistanceMap> {
    let fields = fields_for(scan, source_size(Some(scan)));
    let field = &fields.edge_dt;
    let (fw, fh) = (f64::from(field.width), f64::from(field.height));
    let (w, h) = size;
    let lie = Lie::of(surface)?;
    // How many of the field's pixels one cell spans, about the middle of the surface.
    let px = |u: f64, v: f64| {
        lie.on_projector(u, v)
            .map(|p| Vec2::new(p.x * fw, p.y * fh))
    };
    let crop = surface.crop;
    let across = px(crop.x + 0.25 * crop.w, crop.y + 0.5 * crop.h)?
        .distance(px(crop.x + 0.75 * crop.w, crop.y + 0.5 * crop.h)?);
    let span = across / (0.5 * crop.w * f64::from(w));
    if !span.is_finite() || span <= 0.0 {
        return None;
    }
    // Far from every edge, for what the surface crops away.
    let clear = w.max(h) as f32;
    let mut edge_dt = Vec::with_capacity(w as usize * h as usize);
    for y in 0..h {
        for x in 0..w {
            let u = (f64::from(x) + 0.5) / f64::from(w);
            let v = (f64::from(y) + 0.5) / f64::from(h);
            let on_wall = px(u, v).filter(|p| (0.0..fw).contains(&p.x) && (0.0..fh).contains(&p.y));
            edge_dt.push(on_wall.map_or(clear, |p| {
                let d = field.sample(p.x as f32, p.y as f32) / span as f32;
                if d.is_finite() {
                    d.clamp(0.0, clear)
                } else {
                    clear
                }
            }));
        }
    }
    Some(EdgeDistanceMap {
        width: w,
        height: h,
        edge_dt,
    })
}

/// A spot near `wanted` where the ring lies on bare wall, clear of the room's edges: `wanted`
/// itself when it is clear, else the first clear one near it, else the clearest.
fn plainest(edges: &EdgeDistanceMap, wanted: [f32; 2], shape: f32) -> [f32; 2] {
    let short = edges.width.min(edges.height) as f32;
    let clear = |at: [f32; 2]| {
        let p = Vec2::new(
            f64::from(at[0]) * f64::from(edges.width),
            f64::from(at[1]) * f64::from(edges.height),
        );
        let (x, y) = lumap_vision::correspondence::pixel_near(p, edges.width, edges.height);
        edges.edge_dt[(y * edges.width + x) as usize] / short
    };
    let inward = if wanted[0] < 0.5 { 1.0 } else { -1.0 };
    let mut best = (clear(wanted), wanted);
    for dx in [0.0, 0.05, 0.10, 0.16] {
        for dy in [0.0, -0.08, 0.08, -0.16, 0.16] {
            let at = kept_in([wanted[0] + inward * dx, wanted[1] + dy], shape);
            let room = clear(at);
            if room >= 1.05 * RING_RADIUS {
                return at;
            }
            if room > best.0 + 0.01 {
                best = (room, at);
            }
        }
    }
    best.1
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;

    #[test]
    fn the_ring_goes_to_bare_wall_near_where_it_was_asked_for() {
        let (w, h) = (160_u32, 90_u32);
        let map = |line: f32| EdgeDistanceMap {
            width: w,
            height: h,
            edge_dt: (0..w * h)
                .map(|i| ((i / w) as f32 + 0.5 - line).abs())
                .collect(),
        };
        let shape = 16.0 / 9.0;
        // A shelf far below: the ring stays where it was asked for.
        assert_eq!(plainest(&map(85.0), [0.86, 0.5], shape), [0.86, 0.5]);
        // A shelf through the middle: it moves off it, and stays on its side of the wall.
        let [x, y] = plainest(&map(45.0), [0.86, 0.5], shape);
        assert!((y - 0.5).abs() > 0.14 && x > 0.6, "{x} {y}");
        let [_, ry] = ring_size(shape);
        assert!(y >= ry && y <= 1.0 - ry);
    }
}
