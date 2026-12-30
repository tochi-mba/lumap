//! Patches of one colour on the photo, each with the plane its readings lie on.
use super::PlaneFit;
use crate::{
    correspondence::Correspondence,
    features::{blur, centres, label_regions, simplify, trace},
    find::Suggestion,
    homography::{self, RansacSettings},
    room_features::RoomFeature,
    room_model::RoomModel,
    screen::Wall,
    Gray, Rgba,
};
use lumap_core::geom::Vec2;

/// A coherent photographed face.
#[derive(Debug, Clone)]
pub struct Facet {
    /// Closed clockwise boundary polygon in projector pixels.
    pub outline: Vec<Vec2>,
    /// Area in projector square pixels.
    pub area: f64,
    /// Mean RGB colour across the facet.
    pub mean: [u8; 3],
    /// Share of pixels inside the facet with valid correspondence readings (`0..=1`).
    pub seen: f64,
    /// How well the correspondence readings inside the facet fit one plane (`0..=1`).
    pub flatness: f64,
}

/// A photographed facet together with its fitted planar homography when available.
#[derive(Debug, Clone)]
pub struct FacetPlane {
    /// Colour-segmented facet region.
    pub facet: Facet,
    /// Fitted planar homography from valid camera-to-projector correspondences.
    pub plane: Option<PlaneFit>,
}

/// Region-growing controls.
#[derive(Debug, Clone, Copy)]
pub struct FacetSettings {
    /// Colour quantisation bucket width for region growing.
    pub color_tolerance: f64,
    /// Minimum pixel area to keep a region.
    pub min_area: f64,
    /// Gradient boundary weight.
    pub edge_weight: f64,
}
impl Default for FacetSettings {
    fn default() -> Self {
        Self {
            color_tolerance: 18.0,
            min_area: 64.0,
            edge_weight: 1.0,
        }
    }
}

/// Segments a smoothed photograph into connected colour regions.
pub fn segment(photo: &Rgba, corr: Option<&[[f32; 2]]>, s: &FacetSettings) -> Vec<Facet> {
    segment_with_planes(photo, corr, s)
        .into_iter()
        .map(|fp| fp.facet)
        .collect()
}

/// Segments a photograph into colour regions and records each region's fitted plane.
pub fn segment_with_planes(
    photo: &Rgba,
    corr: Option<&[[f32; 2]]>,
    s: &FacetSettings,
) -> Vec<FacetPlane> {
    if !photo.is_consistent() || photo.width == 0 || photo.height == 0 {
        return Vec::new();
    }
    let w = photo.width as usize;
    let h = photo.height as usize;
    let step = s.color_tolerance.max(2.0);
    let [r_ch, g_ch, b_ch] = [0, 1, 2].map(|c| {
        let mut ch = Gray::new(photo.width, photo.height);
        for (dst, px) in ch.data.iter_mut().zip(photo.data.chunks_exact(4)) {
            *dst = px[c];
        }
        blur(&ch, 1.0)
    });
    let keys: Vec<u32> = (0..(w * h))
        .map(|i| {
            let r = (f64::from(r_ch.data[i]) / step) as u32;
            let g = (f64::from(g_ch.data[i]) / step) as u32;
            let b = (f64::from(b_ch.data[i]) / step) as u32;
            1 + r + g * 32 + b * 1024
        })
        .collect();
    let (labels, n) = label_regions(w, h, false, |i| keys[i]);
    let mut members = collect_large_regions(&labels, n, s.min_area);
    let mut out = Vec::new();
    for label in 1..=n {
        let ids = std::mem::take(&mut members[label as usize]);
        if let Some(fp) = build_facet_plane(photo, corr, &labels, label, &ids, w, h) {
            out.push(fp);
        }
    }
    out.sort_by(|a, b| b.facet.area.total_cmp(&a.facet.area));
    out
}

fn collect_large_regions(labels: &[u32], n: u32, min_area: f64) -> Vec<Vec<usize>> {
    // One pass to size the regions, one to gather the big ones' pixels: a real photo breaks
    // into many thousands of tiny regions, and a pass per region took over a minute.
    let mut areas = vec![0usize; n as usize + 1];
    for &l in labels {
        areas[l as usize] += 1;
    }
    let mut members: Vec<Vec<usize>> = vec![Vec::new(); n as usize + 1];
    for (i, &l) in labels.iter().enumerate() {
        if l > 0 && areas[l as usize] as f64 >= min_area {
            members[l as usize].push(i);
        }
    }
    members
}

fn build_facet_plane(
    photo: &Rgba,
    corr: Option<&[[f32; 2]]>,
    labels: &[u32],
    label: u32,
    ids: &[usize],
    w: usize,
    h: usize,
) -> Option<FacetPlane> {
    if ids.is_empty() {
        return None;
    }
    let area = ids.len() as f64;
    let outline = simplify(
        &centres(w, &trace(w, h, ids[0], |i| labels[i] == label)),
        2.0,
        true,
    );
    if outline.len() < 3 {
        return None;
    }
    let mut sum = [0u64; 3];
    let mut pairs = Vec::new();
    let valid = if let Some(m) = corr {
        let mut count = 0usize;
        for &i in ids {
            for (c, total) in sum.iter_mut().enumerate() {
                *total += u64::from(photo.data[i * 4 + c]);
            }
            if let Some(p) = m.get(i).filter(|p| p[0].is_finite() && p[1].is_finite()) {
                count += 1;
                pairs.push((
                    Vec2::new((i % w) as f64 + 0.5, (i / w) as f64 + 0.5),
                    Vec2::new(f64::from(p[0]), f64::from(p[1])),
                ));
            }
        }
        count
    } else {
        for &i in ids {
            for (c, total) in sum.iter_mut().enumerate() {
                *total += u64::from(photo.data[i * 4 + c]);
            }
        }
        ids.len()
    };
    let mean = sum.map(|v| (v / ids.len() as u64) as u8);
    let seen = corr.map_or(1.0, |_| valid as f64 / ids.len() as f64);
    let plane = corr.and_then(|_| fit_plane_pairs(&pairs));
    let flatness = if corr.is_none() {
        1.0
    } else {
        plane.map_or(0.0, |p| p.flat)
    };
    Some(FacetPlane {
        facet: Facet {
            outline,
            area,
            mean,
            seen,
            flatness,
        },
        plane,
    })
}

/// Fits one projective plane to `(camera, projector)` pairs inside a region and measures its real residual.
#[must_use]
pub fn fit_plane_pairs(pairs: &[(Vec2, Vec2)]) -> Option<PlaneFit> {
    const MAX_SAMPLES: usize = 128;
    if pairs.len() < 4 {
        return None;
    }
    let sampled: Vec<(Vec2, Vec2)> = if pairs.len() <= MAX_SAMPLES {
        pairs.to_vec()
    } else {
        // Rounded up, so that the samples come from the whole region and not from its top.
        let step = pairs.len().div_ceil(MAX_SAMPLES);
        pairs.iter().step_by(step).copied().collect()
    };
    let settings = RansacSettings {
        threshold: 3.0,
        iterations: 120,
        seed: 7,
    };
    let (h, inliers) = homography::ransac(&sampled, &settings)?;
    let mut inlier_count = 0usize;
    let mut sq_sum = 0.0_f64;
    for (&(cam, proj), &keep) in sampled.iter().zip(&inliers) {
        if keep {
            if let Some(mapped) = h.map(cam) {
                let d = mapped.distance(proj);
                if d.is_finite() {
                    sq_sum += d * d;
                    inlier_count += 1;
                }
            }
        }
    }
    if inlier_count == 0 {
        return None;
    }
    let share_fitting = inlier_count as f64 / sampled.len() as f64;
    let error_px = (sq_sum / inlier_count as f64).sqrt();
    let flat = (share_fitting / (1.0 + error_px * 0.25)).clamp(0.0, 1.0);
    Some(PlaneFit {
        map: h.matrix().0,
        error_px,
        readings: pairs.len(),
        share_fitting,
        flat,
    })
}

/// Bridges scan facets, finder suggestions, wall plane, and edges into a validated [`RoomModel`].
#[must_use]
pub fn to_room_model(
    scan_id: &str,
    camera_photo: &Rgba,
    projector_photo: &Rgba,
    corr: &Correspondence,
    wall: Option<&Wall>,
    suggestions: &[Suggestion],
    features: &[RoomFeature],
    source_name: &str,
) -> RoomModel {
    crate::room_model::build::from_scan_inputs(
        scan_id,
        camera_photo,
        projector_photo,
        corr,
        wall,
        suggestions,
        features,
        source_name,
    )
}

#[cfg(test)]
mod tests {
    #![allow(clippy::expect_used)]
    use super::*;

    #[test]
    fn segment_reports_seen_fraction_and_plane_flatness_separately() {
        let (w, h) = (40u32, 40u32);
        let photo = Rgba::from_fn(w, h, |x, y| {
            if (4..36).contains(&x) && (4..36).contains(&y) {
                [180, 180, 180, 255]
            } else {
                [20, 20, 20, 255]
            }
        });
        // Half the interior pixels lack readings, but all valid ones lie on one plane.
        let mut flat_half_seen = Vec::with_capacity((w * h) as usize);
        let mut split_planes = Vec::with_capacity((w * h) as usize);
        for y in 0..h {
            for x in 0..w {
                let fx = f32::from(x as u16) + 0.5;
                let fy = f32::from(y as u16) + 0.5;
                if (x + y) % 2 == 0 {
                    flat_half_seen.push([fx * 2.0, fy * 2.0]);
                } else {
                    flat_half_seen.push([f32::NAN, f32::NAN]);
                }
                if x < 20 {
                    split_planes.push([fx, fy]);
                } else {
                    split_planes.push([fx * 3.0 + 40.0, fy * 0.5 - 10.0]);
                }
            }
        }
        let s = FacetSettings {
            min_area: 100.0,
            ..Default::default()
        };
        let a = segment(&photo, Some(&flat_half_seen), &s);
        let Some(f_a) = a.iter().find(|f| f.mean[0] > 100) else {
            panic!("missing flat facet in {a:?}");
        };
        assert!((f_a.seen - 0.5).abs() < 0.05, "seen={}", f_a.seen);
        assert!(f_a.flatness > 0.95, "flatness={}", f_a.flatness);

        let b = segment(&photo, Some(&split_planes), &s);
        let Some(f_b) = b.iter().find(|f| f.mean[0] > 100) else {
            panic!("missing split facet in {b:?}");
        };
        assert!((f_b.seen - 1.0).abs() < 1e-6, "seen={}", f_b.seen);
        assert!(f_b.flatness < 0.65, "flatness={}", f_b.flatness);
    }

    #[test]
    fn a_plane_is_judged_by_the_whole_region_and_not_by_its_top() {
        // 200 readings: the lower 80 lie on another plane.
        let pairs: Vec<(Vec2, Vec2)> = (0..200)
            .map(|i| {
                let c = Vec2::new(f64::from(i % 10) * 3.0, f64::from(i / 10) * 3.0);
                let down = if i < 120 { 0.0 } else { 60.0 };
                (c, Vec2::new(c.x * 2.0 + down, c.y * 2.0))
            })
            .collect();
        let fit = fit_plane_pairs(&pairs).expect("a plane");
        assert!(
            (fit.share_fitting - 0.6).abs() < 0.05,
            "share {}",
            fit.share_fitting
        );
    }
}
