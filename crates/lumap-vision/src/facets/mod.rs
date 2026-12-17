//! Flat faces of the room from a scan's correspondences and the photo's shading.
use crate::{
    features::{centres, label_regions, simplify, trace},
    homography::{self, RansacSettings},
    Rgba,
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
    if !photo.is_consistent() || photo.width == 0 || photo.height == 0 {
        return Vec::new();
    }
    let w = photo.width as usize;
    let h = photo.height as usize;
    let step = s.color_tolerance.max(2.0);
    let keys: Vec<u32> = photo
        .data
        .chunks_exact(4)
        .map(|p| {
            let r = (f64::from(p[0]) / step) as u32;
            let g = (f64::from(p[1]) / step) as u32;
            let b = (f64::from(p[2]) / step) as u32;
            1 + r + g * 32 + b * 1024
        })
        .collect();
    let (labels, n) = label_regions(w, h, false, |i| keys[i]);
    // One pass to size the regions, one to gather the big ones' pixels: a real photo breaks
    // into many thousands of tiny regions, and a pass per region took over a minute.
    let mut areas = vec![0usize; n as usize + 1];
    for &l in &labels {
        areas[l as usize] += 1;
    }
    let mut members: Vec<Vec<usize>> = vec![Vec::new(); n as usize + 1];
    for (i, &l) in labels.iter().enumerate() {
        if l > 0 && areas[l as usize] as f64 >= s.min_area {
            members[l as usize].push(i);
        }
    }
    let mut out = Vec::new();
    for label in 1..=n {
        let ids = std::mem::take(&mut members[label as usize]);
        let area = ids.len() as f64;
        if ids.is_empty() || area < s.min_area {
            continue;
        }
        let outline = simplify(
            &centres(w, &trace(w, h, ids[0], |i| labels[i] == label)),
            2.0,
            true,
        );
        if outline.len() < 3 {
            continue;
        }
        let mut sum = [0u64; 3];
        let mut pairs = Vec::new();
        let valid = if let Some(m) = corr {
            let mut count = 0usize;
            for &i in &ids {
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
            for &i in &ids {
                for (c, total) in sum.iter_mut().enumerate() {
                    *total += u64::from(photo.data[i * 4 + c]);
                }
            }
            ids.len()
        };
        let mean = sum.map(|v| (v / ids.len() as u64) as u8);
        let seen = corr.map_or(1.0, |_| valid as f64 / ids.len() as f64);
        let flatness = if corr.is_none() {
            1.0
        } else {
            plane_flatness(&pairs)
        };
        out.push(Facet {
            outline,
            area,
            mean,
            seen,
            flatness,
        });
    }
    out.sort_by(|a, b| b.area.total_cmp(&a.area));
    out
}

/// Share of `(image, correspondence)` readings inside a facet that fit one projective plane.
fn plane_flatness(pairs: &[(Vec2, Vec2)]) -> f64 {
    const MAX_SAMPLES: usize = 128;
    if pairs.len() < 4 {
        return 0.0;
    }
    let sampled: Vec<(Vec2, Vec2)> = if pairs.len() <= MAX_SAMPLES {
        pairs.to_vec()
    } else {
        let step = pairs.len() / MAX_SAMPLES;
        pairs
            .iter()
            .step_by(step)
            .take(MAX_SAMPLES)
            .copied()
            .collect()
    };
    let settings = RansacSettings {
        threshold: 3.0,
        iterations: 120,
        seed: 7,
    };
    homography::ransac(&sampled, &settings).map_or(0.0, |(_, inliers)| {
        inliers.iter().filter(|&&v| v).count() as f64 / sampled.len() as f64
    })
}

#[cfg(test)]
mod tests {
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
}
