//! A scan's [`RoomFields`] at the size room effects draw at, worked out the first time an
//! effect asks and then shared: every room source on the same projector reads the same
//! fields, and a new scan (a new `Arc<ScanData>`) gets its own.
//!
//! This is where the scan's camera-space layers (how far things stand off the wall, the depth
//! steps, the unreached patches, the part of the picture the camera read) are carried into the
//! projector's pixels at the effects' size; `lumap_vision::room_fields` works out the rest.

use super::solids::shrink_edges;
use crate::scan::data::RELIEF_FAR;
use crate::scan::ScanData;
use lumap_core::geom::Vec2;
use lumap_vision::room_fields::{Crease, Field, Layers, RoomFields};
use lumap_vision::Gray;
use std::sync::{Arc, Mutex, OnceLock, PoisonError, Weak};

/// A scan's fields at one size, kept while the scan lives.
struct Kept {
    scan: Weak<ScanData>,
    size: (u32, u32),
    fields: Arc<RoomFields>,
}

fn kept() -> &'static Mutex<Vec<Kept>> {
    static KEPT: OnceLock<Mutex<Vec<Kept>>> = OnceLock::new();
    KEPT.get_or_init(|| Mutex::new(Vec::new()))
}

/// The fields kept for `scan` at `size`, forgetting those of scans that are gone.
fn find(scan: &Arc<ScanData>, size: (u32, u32)) -> Option<Arc<RoomFields>> {
    let mut all = kept().lock().unwrap_or_else(PoisonError::into_inner);
    all.retain(|k| k.scan.strong_count() > 0);
    all.iter()
        .find(|k| k.size == size && std::ptr::eq(k.scan.as_ptr(), Arc::as_ptr(scan)))
        .map(|k| Arc::clone(&k.fields))
}

/// The room fields of `scan` at `size` (the source size room effects draw at, see
/// [`super::source_size`]): worked out the first time they are asked for (a few milliseconds,
/// on the asking room source's own thread) and shared from then on while the scan lives.
pub fn fields_for(scan: &Arc<ScanData>, size: (u32, u32)) -> Arc<RoomFields> {
    if let Some(found) = find(scan, size) {
        return found;
    }
    // Worked out without the lock held, so other room sources are never kept waiting; two
    // that ask at once may both work them out, and the first one kept is the one shared.
    let fields = Arc::new(compute(scan, size));
    let mut all = kept().lock().unwrap_or_else(PoisonError::into_inner);
    if let Some(k) = all
        .iter()
        .find(|k| k.size == size && std::ptr::eq(k.scan.as_ptr(), Arc::as_ptr(scan)))
    {
        return Arc::clone(&k.fields);
    }
    all.push(Kept {
        scan: Arc::downgrade(scan),
        size,
        fields: Arc::clone(&fields),
    });
    fields
}

/// Scales geometric creases from projector coordinates to source pixel coordinates.
fn scale_creases(scan: &ScanData, sx: f64, sy: f64) -> Vec<Crease> {
    let (inv_x, inv_y) = (1.0 / sx as f32, 1.0 / sy as f32);
    scan.creases
        .iter()
        .copied()
        .map(|mut c| {
            c.a = [c.a[0] * inv_x, c.a[1] * inv_y];
            c.b = [c.b[0] * inv_x, c.b[1] * inv_y];
            let nx = c.normal[0] * sx as f32;
            let ny = c.normal[1] * sy as f32;
            let len = nx.hypot(ny);
            c.normal = if len.is_finite() && len > 1e-6 {
                [nx / len, ny / len]
            } else {
                [0.0, 0.0]
            };
            c
        })
        .collect()
}

/// Fuses camera-aligned metric depth masks (`relief`, `step_mask`, `crease_mask`) into the
/// projector-space `off_wall`, `steps`, and `edges` layers when present.
fn fuse_metric_analysis(
    scan: &ScanData,
    size: (u32, u32),
    sx: f64,
    sy: f64,
    off_wall: &mut Field,
    steps: &mut Gray,
    edges: &mut Gray,
) {
    let Some(ma) = scan.metric_analysis.as_ref() else {
        return;
    };
    let (w, h) = size;
    let (pw, ph) = (scan.map.proj_w.max(1), scan.map.proj_h.max(1));
    let ma_relief = (ma.relief.width > 0
        && ma.relief.height > 0
        && ma.relief.data.len() == ma.relief.width as usize * ma.relief.height as usize)
        .then_some(&ma.relief);
    let ma_steps =
        (ma.step_mask.width > 0 && ma.step_mask.height > 0 && ma.step_mask.is_consistent())
            .then_some(&ma.step_mask);
    let ma_creases =
        (ma.crease_mask.width > 0 && ma.crease_mask.height > 0 && ma.crease_mask.is_consistent())
            .then_some(&ma.crease_mask);
    for y in 0..h {
        let py = (((f64::from(y) + 0.5) * sy) as u32).min(ph - 1);
        for x in 0..w {
            let px = (((f64::from(x) + 0.5) * sx) as u32).min(pw - 1);
            let Some(cam) = scan.map.get(px, py) else {
                continue;
            };
            if let Some(mr) = ma_relief {
                if cam.x >= 0.0
                    && cam.y >= 0.0
                    && cam.x < f64::from(mr.width)
                    && cam.y < f64::from(mr.height)
                {
                    let r = mr.sample(cam.x as f32, cam.y as f32);
                    if r.is_finite() {
                        let i = y as usize * w as usize + x as usize;
                        off_wall.data[i] = off_wall.data[i].max(r.clamp(0.0, 1.0));
                    }
                }
            }
            let (cx, cy) = (cam.x.floor() as i64, cam.y.floor() as i64);
            if ma_steps.is_some_and(|ms| ms.at(cx, cy) > 0) {
                steps.set(x, y, 255);
            }
            if ma_creases.is_some_and(|mc| mc.at(cx, cy) > 0) {
                edges.set(x, y, 255);
            }
        }
    }
}

/// Works out the room fields of `scan` at `size`, uncached.
#[must_use]
pub fn compute(scan: &ScanData, size: (u32, u32)) -> RoomFields {
    let (w, h) = size;
    let (pw, ph) = (scan.map.proj_w.max(1), scan.map.proj_h.max(1));
    let (sx, sy) = (
        f64::from(pw) / f64::from(w.max(1)),
        f64::from(ph) / f64::from(h.max(1)),
    );
    let projector = |x: u32, y: u32| {
        (
            (((f64::from(x) + 0.5) * sx) as u32).min(pw - 1),
            (((f64::from(y) + 0.5) * sy) as u32).min(ph - 1),
        )
    };
    let far = pw.max(ph) as f32 * RELIEF_FAR;
    let mut off_wall = Field::from_fn(w, h, |x, y| {
        let (px, py) = projector(x, y);
        match scan.off_wall(px, py) {
            Some((off, true)) if off.is_finite() => (off.abs() / far).clamp(0.0, 1.0),
            _ => 0.0,
        }
    });
    let mut steps = Gray::from_fn(w, h, |x, y| {
        let p = Vec2::new((f64::from(x) + 0.5) * sx, (f64::from(y) + 0.5) * sy);
        if scan.map.sample(p).is_some_and(|c| scan.steps.is_step(c)) {
            255
        } else {
            0
        }
    });
    let mut edges = shrink_edges(&scan.edges, size);
    fuse_metric_analysis(scan, size, sx, sy, &mut off_wall, &mut steps, &mut edges);
    let shadow = &scan.unreached.mask;
    let unreached = Gray::from_fn(w, h, |x, y| {
        if shadow.width == 0 || shadow.height == 0 {
            return 0;
        }
        let (px, py) = projector(x, y);
        let Some(cam) = scan.map.get(px, py) else {
            return 0;
        };
        shadow.at(cam.x.floor() as i64, cam.y.floor() as i64)
    });
    let (inv_x, inv_y) = (1.0 / sx as f32, 1.0 / sy as f32);
    let creases = scale_creases(scan, sx, sy);
    let extra_corners: Vec<[f32; 2]> = scan
        .plane_corners
        .iter()
        .map(|p| [p[0] * inv_x, p[1] * inv_y])
        .collect();
    let optics = scan.room_optics();
    RoomFields::compute_with_geometry(
        &Layers {
            size,
            edges: &edges,
            off_wall: &off_wall,
            steps: &steps,
            unreached: &unreached,
            features: &scan.features,
            photo: &scan.photo,
            blur: Some(&optics.blur),
            projector_per_px: sx as f32,
            reach: Some(&scan.wall_reach_at(size)),
        },
        &creases,
        &extra_corners,
    )
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use lumap_vision::room_features::{FeatureKind, RoomFeature};

    #[test]
    fn a_scan_s_fields_are_worked_out_once_and_shared_while_it_lives() {
        let mut scan = crate::scan::leaning_scan("left");
        let mut edges = Gray::new(scan.map.proj_w, scan.map.proj_h);
        for y in 0..scan.map.proj_h {
            edges.set(150, y, 255);
        }
        scan.edges = edges;
        // Clutter over the right quarter of the picture.
        scan.features = vec![RoomFeature {
            normal: [0.0, 0.0],
            score: 1.0,
            ..RoomFeature::from_outline(
                "clutter-1",
                FeatureKind::Clutter,
                vec![
                    Vec2::new(0.75, 0.0),
                    Vec2::new(1.0, 0.0),
                    Vec2::new(1.0, 1.0),
                    Vec2::new(0.75, 1.0),
                ],
            )
        }];
        let scan = Arc::new(scan);
        let size = super::super::source_size(Some(&scan));
        // A third of the 320 by 180 projector.
        assert_eq!(size, (106, 60));
        let first = fields_for(&scan, size);
        assert!(Arc::ptr_eq(&first, &fields_for(&scan, size)), "shared");
        assert_eq!((first.width, first.height), size);
        // The edge at projector x 150 is at source x 49 (150 * 106 / 320, rounded down).
        assert_eq!(first.edge_dt.get(49, 30), 0.0);
        assert_eq!(first.edge_dt.get(54, 30), 5.0);
        assert_eq!(first.edge_grad.get(54, 30), [1.0, 0.0]);
        // Clutter from source x 79.5 on: dark inside, lit well clear of it.
        assert_eq!(first.clutter_keep.get(100, 30), 0.0);
        assert_eq!(first.clutter_keep.get(40, 30), 1.0);
        // Another size is worked out on its own; so is a new scan.
        let small = fields_for(&scan, (53, 30));
        assert_eq!((small.width, small.height), (53, 30));
        let again = Arc::new(crate::scan::leaning_scan("left"));
        assert!(!Arc::ptr_eq(&first, &fields_for(&again, size)));
        assert!(first
            .unreached_mask
            .data
            .iter()
            .all(|v| *v == 0.0 || *v == 1.0));
        assert!(first.relief.data.iter().all(|v| (0.0..=1.0).contains(v)));
        assert!(first
            .blur_px
            .data
            .iter()
            .all(|v| v.is_finite() && *v >= 0.0));
    }
}
