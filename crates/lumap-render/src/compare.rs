//! Image comparison metrics for golden and cross-renderer tests.

use image::RgbaImage;

/// Summary of the per-channel absolute differences between two images.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Diff {
    /// Largest single-channel difference, 0–255.
    pub max: u8,
    /// Mean difference across all channels.
    pub mean: f64,
    /// Fraction of pixels where any channel differs by more than `tolerance`.
    pub fraction_over: f64,
    /// Tolerance used for `fraction_over` and `max_cluster`.
    pub tolerance: u8,
    /// Number of over-tolerance pixels in the largest 4-connected group (touching left, right,
    /// up, or down).
    pub max_cluster: u64,
}

/// Compares two same-sized images. Returns `None` when sizes differ.
pub fn diff(a: &RgbaImage, b: &RgbaImage, tolerance: u8) -> Option<Diff> {
    if a.dimensions() != b.dimensions() {
        return None;
    }
    let (width, height) = a.dimensions();
    let mut max = 0u8;
    let mut sum = 0u64;
    let mut over_indices = Vec::new();
    for (idx, (pa, pb)) in a.pixels().zip(b.pixels()).enumerate() {
        let mut pixel_max = 0u8;
        for c in 0..3 {
            let d = pa.0[c].abs_diff(pb.0[c]);
            sum += u64::from(d);
            pixel_max = pixel_max.max(d);
        }
        max = max.max(pixel_max);
        if pixel_max > tolerance {
            over_indices.push(idx);
        }
    }
    let pixels = u64::from(width) * u64::from(height);
    let over = u64::try_from(over_indices.len()).unwrap_or(u64::MAX);
    let w = usize::try_from(width).unwrap_or(0);
    let h = usize::try_from(height).unwrap_or(0);
    let max_cluster = largest_cluster(w, h, &over_indices);
    Some(Diff {
        max,
        mean: sum as f64 / (pixels * 3).max(1) as f64,
        fraction_over: over as f64 / pixels.max(1) as f64,
        tolerance,
        max_cluster,
    })
}

/// Size of the largest 4-connected component (left, right, up, down) among `over_indices`.
fn largest_cluster(width: usize, height: usize, over_indices: &[usize]) -> u64 {
    if over_indices.len() <= 1 || width == 0 || height == 0 {
        return u64::try_from(over_indices.len()).unwrap_or(u64::MAX);
    }
    let Some(total) = width.checked_mul(height) else {
        return 0;
    };
    let mut pending = vec![false; total];
    for &idx in over_indices {
        if let Some(slot) = pending.get_mut(idx) {
            *slot = true;
        }
    }
    let mut stack = Vec::new();
    let mut best = 0u64;
    for &start in over_indices {
        let Some(slot) = pending.get_mut(start).filter(|p| **p) else {
            continue;
        };
        *slot = false;
        stack.push(start);
        let mut count = 0u64;
        while let Some(idx) = stack.pop() {
            count += 1;
            let x = idx % width;
            let y = idx / width;
            if x > 0 {
                visit_neighbor(&mut pending, &mut stack, idx - 1);
            }
            if x + 1 < width {
                visit_neighbor(&mut pending, &mut stack, idx + 1);
            }
            if y > 0 {
                visit_neighbor(&mut pending, &mut stack, idx - width);
            }
            if y + 1 < height {
                visit_neighbor(&mut pending, &mut stack, idx + width);
            }
        }
        best = best.max(count);
    }
    best
}

fn visit_neighbor(pending: &mut [bool], stack: &mut Vec<usize>, idx: usize) {
    if let Some(slot) = pending.get_mut(idx).filter(|p| **p) {
        *slot = false;
        stack.push(idx);
    }
}

/// Acceptance thresholds for a comparison.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Thresholds {
    /// Per-channel tolerance for counting a pixel as "off".
    pub tolerance: u8,
    /// Maximum allowed fraction of off pixels.
    pub max_fraction_over: f64,
    /// Maximum allowed mean difference.
    pub max_mean: f64,
    /// Maximum allowed number of off pixels in the largest 4-connected group.
    pub max_cluster: u64,
}

impl Thresholds {
    /// Software renderer against its own golden: only libm rounding may differ.
    pub const EXACT: Self = Self {
        tolerance: 2,
        max_fraction_over: 0.0,
        max_mean: 0.05,
        max_cluster: 0,
    };
    /// GPU against the software oracle: texture filtering and 8-bit intermediates differ.
    ///
    /// `max_cluster` bounds the largest 4-connected patch of over-tolerance pixels so a
    /// localized wrong region cannot pass inside the 1% pixel budget. This initial cap is
    /// unmeasured: calibrate it from lavapipe (Linux CI) and DX12 WARP (Windows CI) runs
    /// and record those measured values here before closing the cluster bound task.
    pub const GPU: Self = Self {
        tolerance: 24,
        max_fraction_over: 0.01,
        max_mean: 1.0,
        max_cluster: 64,
    };

    /// Checks a diff against these thresholds.
    pub fn accepts(&self, d: &Diff) -> bool {
        d.fraction_over <= self.max_fraction_over
            && d.mean <= self.max_mean
            && d.max_cluster <= self.max_cluster
    }
}

/// Writes an image showing where two images differ (white = different), for debugging.
pub fn diff_image(a: &RgbaImage, b: &RgbaImage, tolerance: u8) -> Option<RgbaImage> {
    if a.dimensions() != b.dimensions() {
        return None;
    }
    let mut out = RgbaImage::new(a.width(), a.height());
    for ((pa, pb), po) in a.pixels().zip(b.pixels()).zip(out.pixels_mut()) {
        let d = (0..3).map(|c| pa.0[c].abs_diff(pb.0[c])).max().unwrap_or(0);
        let v = if d > tolerance {
            255
        } else {
            d.saturating_mul(4)
        };
        *po = image::Rgba([v, v, v, 255]);
    }
    Some(out)
}

#[cfg(test)]
#[allow(clippy::float_cmp, clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn identical_images_have_zero_diff() {
        let a = RgbaImage::from_pixel(4, 4, image::Rgba([10, 20, 30, 255]));
        let d = diff(&a, &a, 0).unwrap();
        assert_eq!(
            d,
            Diff {
                max: 0,
                mean: 0.0,
                fraction_over: 0.0,
                tolerance: 0,
                max_cluster: 0,
            }
        );
        assert!(Thresholds::EXACT.accepts(&d));
        assert!(Thresholds::GPU.accepts(&d));
    }

    #[test]
    fn differences_are_measured_and_alpha_ignored() {
        let a = RgbaImage::from_pixel(2, 1, image::Rgba([0, 0, 0, 255]));
        let mut b = a.clone();
        b.put_pixel(1, 0, image::Rgba([30, 0, 0, 0]));
        let d = diff(&a, &b, 10).unwrap();
        assert_eq!(d.max, 30);
        assert_eq!(d.fraction_over, 0.5);
        assert_eq!(d.max_cluster, 1);
        assert!((d.mean - 5.0).abs() < 1e-12);
        assert!(!Thresholds::EXACT.accepts(&d));
        let t = Thresholds {
            tolerance: 10,
            max_fraction_over: 0.5,
            max_mean: 5.0,
            max_cluster: 1,
        };
        assert!(t.accepts(&d));
        let img = diff_image(&a, &b, 10).unwrap();
        assert_eq!(img.get_pixel(1, 0).0, [255, 255, 255, 255]);
        assert_eq!(img.get_pixel(0, 0).0, [0, 0, 0, 255]);
        let small = diff_image(
            &a,
            &RgbaImage::from_pixel(2, 1, image::Rgba([3, 0, 0, 255])),
            10,
        )
        .unwrap();
        assert_eq!(small.get_pixel(0, 0).0[0], 12);
    }

    #[test]
    fn size_mismatch_is_none() {
        let a = RgbaImage::new(2, 2);
        let b = RgbaImage::new(3, 2);
        assert!(diff(&a, &b, 0).is_none());
        assert!(diff_image(&a, &b, 0).is_none());
        let empty = diff(&RgbaImage::new(0, 0), &RgbaImage::new(0, 0), 0).unwrap();
        assert_eq!(empty.mean, 0.0);
        assert_eq!(empty.max_cluster, 0);
    }

    #[test]
    fn scattered_pixels_pass_while_touching_patch_is_rejected() {
        let black = image::Rgba([0, 0, 0, 255]);
        let white = image::Rgba([255, 0, 0, 255]);
        let base = RgbaImage::from_pixel(10, 10, black);
        let t = Thresholds {
            tolerance: 24,
            max_fraction_over: 0.1,
            max_mean: 10.0,
            max_cluster: 3,
        };

        // Diagonal neighbors do not touch orthogonally under 4-connectivity.
        let mut scattered = base.clone();
        for (x, y) in [(0, 0), (1, 1), (2, 0), (3, 1)] {
            scattered.put_pixel(x, y, white);
        }
        let d_scattered = diff(&base, &scattered, t.tolerance).unwrap();
        assert_eq!(d_scattered.max_cluster, 1);
        assert!(t.accepts(&d_scattered));

        // Same fraction_over and mean, but packed into a 2x2 touching patch.
        let mut patch = base.clone();
        for (x, y) in [(4, 4), (5, 4), (4, 5), (5, 5)] {
            patch.put_pixel(x, y, white);
        }
        let d_patch = diff(&base, &patch, t.tolerance).unwrap();
        assert_eq!(d_patch.fraction_over, d_scattered.fraction_over);
        assert_eq!(d_patch.mean, d_scattered.mean);
        assert_eq!(d_patch.max_cluster, 4);
        assert!(!t.accepts(&d_patch));
    }

    #[test]
    fn largest_cluster_handles_multiple_components_borders_and_full_frame() {
        let black = image::Rgba([0, 0, 0, 255]);
        let bright = image::Rgba([40, 0, 0, 255]);
        let base = RgbaImage::from_pixel(8, 5, black);

        // L-shape of 5 pixels on top-left border + 2-pixel bar on bottom-right border.
        let mut img = base.clone();
        for (x, y) in [(0, 0), (1, 0), (2, 0), (0, 1), (0, 2), (6, 4), (7, 4)] {
            img.put_pixel(x, y, bright);
        }
        assert_eq!(diff(&base, &img, 24).unwrap().max_cluster, 5);

        // Tolerance boundary: equal to tolerance is not over; one above counts.
        let edge = RgbaImage::from_pixel(2, 1, image::Rgba([24, 0, 0, 255]));
        let edge_base = RgbaImage::from_pixel(2, 1, black);
        assert_eq!(diff(&edge_base, &edge, 24).unwrap().max_cluster, 0);

        // All pixels over tolerance form a single cluster of width * height.
        let full = RgbaImage::from_pixel(8, 5, bright);
        assert_eq!(diff(&base, &full, 24).unwrap().max_cluster, 40);
    }

    #[test]
    fn gpu_thresholds_keep_existing_limits_and_reject_oversized_patch() {
        assert_eq!(Thresholds::EXACT.tolerance, 2);
        assert_eq!(Thresholds::EXACT.max_fraction_over, 0.0);
        assert_eq!(Thresholds::EXACT.max_mean, 0.05);
        assert_eq!(Thresholds::EXACT.max_cluster, 0);

        assert_eq!(Thresholds::GPU.tolerance, 24);
        assert_eq!(Thresholds::GPU.max_fraction_over, 0.01);
        assert_eq!(Thresholds::GPU.max_mean, 1.0);
        let gpu = std::hint::black_box(Thresholds::GPU);
        assert!(gpu.max_cluster > 0);

        // Place a solid strip of max_cluster + 1 pixels just over tolerance in a frame large
        // enough that fraction_over <= 0.01 and mean <= 1.0 still pass.
        let needed = Thresholds::GPU.max_cluster + 1;
        let width = u32::try_from(needed).unwrap();
        let height = 200u32;
        let base = RgbaImage::from_pixel(width, height, image::Rgba([0, 0, 0, 255]));
        let mut patched = base.clone();
        for x in 0..width {
            patched.put_pixel(x, 10, image::Rgba([25, 0, 0, 255]));
        }
        let d = diff(&base, &patched, Thresholds::GPU.tolerance).unwrap();
        assert_eq!(d.max_cluster, needed);
        assert!(d.fraction_over <= Thresholds::GPU.max_fraction_over);
        assert!(d.mean <= Thresholds::GPU.max_mean);
        assert!(!Thresholds::GPU.accepts(&d));
    }
}
