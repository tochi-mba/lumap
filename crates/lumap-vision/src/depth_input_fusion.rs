//! Fusion helpers bridging external depth/silhouette frames into zones and camera-sized masks.

use super::DepthMaskFrame;
use crate::Gray;
use lumap_core::geom::Vec2;

impl DepthMaskFrame {
    /// Computes normalised silhouette coverage inside `poly` (0..=1 coords), scaled smoothly by
    /// `sensitivity` into `0.0..=1.0` to match [`crate::motion::MotionDetector::zone`].
    #[must_use]
    pub fn zone_coverage(&self, poly: &[Vec2], sensitivity: f64) -> f64 {
        if poly.len() < 3 || !self.is_valid() || !sensitivity.is_finite() || sensitivity <= 0.0 {
            return 0.0;
        }
        let (w, h) = (self.width as usize, self.height as usize);
        if w == 0 || h == 0 {
            return 0.0;
        }
        let mut min_x = f64::INFINITY;
        let mut max_x = f64::NEG_INFINITY;
        let mut min_y = f64::INFINITY;
        let mut max_y = f64::NEG_INFINITY;
        for p in poly {
            if !p.x.is_finite() || !p.y.is_finite() {
                return 0.0;
            }
            min_x = min_x.min(p.x);
            max_x = max_x.max(p.x);
            min_y = min_y.min(p.y);
            max_y = max_y.max(p.y);
        }
        let x0 = ((min_x.clamp(0.0, 1.0) * w as f64).floor() as usize).min(w - 1);
        let x1 = ((max_x.clamp(0.0, 1.0) * w as f64).ceil() as usize).min(w);
        let y0 = ((min_y.clamp(0.0, 1.0) * h as f64).floor() as usize).min(h - 1);
        let y1 = ((max_y.clamp(0.0, 1.0) * h as f64).ceil() as usize).min(h);
        if x0 >= x1 || y0 >= y1 {
            return 0.0;
        }
        let mut hits = 0usize;
        let mut total = 0usize;
        for y in y0..y1 {
            let py = (y as f64 + 0.5) / h as f64;
            let row = y * w;
            for x in x0..x1 {
                let px = (x as f64 + 0.5) / w as f64;
                if point_in_poly(Vec2::new(px, py), poly) {
                    total += 1;
                    if self.silhouette[row + x] > 0 {
                        hits += 1;
                    }
                }
            }
        }
        if total == 0 {
            0.0
        } else {
            ((hits as f64 / total as f64) * sensitivity * 5.0).clamp(0.0, 1.0)
        }
    }

    /// Nearest-neighbour resamples the silhouette bytes into a [`Gray`] image of `(width, height)`.
    #[must_use]
    pub fn to_gray(&self, width: u32, height: u32) -> Gray {
        if width == 0 || height == 0 || !self.is_valid() {
            return Gray::new(width, height);
        }
        let (sw, sh) = (self.width as usize, self.height as usize);
        let (dw, dh) = (width as usize, height as usize);
        let Some(total) = dw.checked_mul(dh).filter(|&n| n <= 4096 * 4096) else {
            return Gray::new(0, 0);
        };
        let mut data = vec![0u8; total];
        for dy in 0..dh {
            let sy = (dy * sh) / dh;
            let srow = sy * sw;
            let drow = dy * dw;
            for dx in 0..dw {
                let sx = (dx * sw) / dw;
                data[drow + dx] = self.silhouette[srow + sx];
            }
        }
        Gray {
            width,
            height,
            data,
        }
    }
}

fn point_in_poly(p: Vec2, poly: &[Vec2]) -> bool {
    let mut inside = false;
    let mut j = poly.len() - 1;
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[j]);
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            inside = !inside;
        }
        j = i;
    }
    inside
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect_poly(x0: f64, y0: f64, x1: f64, y1: f64) -> Vec<Vec2> {
        vec![
            Vec2::new(x0, y0),
            Vec2::new(x1, y0),
            Vec2::new(x1, y1),
            Vec2::new(x0, y1),
        ]
    }

    #[test]
    fn zone_coverage_measures_polygon_occupancy_and_scales_with_sensitivity() {
        let mut sil = vec![0u8; 10 * 10];
        for y in 0..10 {
            for x in 0..5 {
                sil[y * 10 + x] = 255;
            }
        }
        let frame = DepthMaskFrame::new(10, 10, sil);
        let left = rect_poly(0.0, 0.0, 0.5, 1.0);
        let right = rect_poly(0.5, 0.0, 1.0, 1.0);
        let whole = rect_poly(0.0, 0.0, 1.0, 1.0);

        assert!((frame.zone_coverage(&left, 1.0) - 1.0).abs() < 1e-12);
        assert!((frame.zone_coverage(&right, 1.0) - 0.0).abs() < 1e-12);
        // 50% filled at sensitivity 0.1 -> 0.5 * 0.1 * 5.0 = 0.25.
        assert!((frame.zone_coverage(&whole, 0.1) - 0.25).abs() < 1e-12);
        assert!((frame.zone_coverage(&whole, 0.0) - 0.0).abs() < 1e-12);
        assert!((frame.zone_coverage(&left[..2], 1.0) - 0.0).abs() < 1e-12);

        let invalid = DepthMaskFrame::new(4, 4, vec![255u8; 3]);
        assert!((invalid.zone_coverage(&whole, 1.0) - 0.0).abs() < 1e-12);
    }

    #[test]
    fn to_gray_resamples_nearest_neighbour_and_rejects_invalid_inputs() {
        let frame = DepthMaskFrame::new(2, 2, vec![0, 200, 128, 255]);
        let same = frame.to_gray(2, 2);
        assert_eq!(same.data, vec![0, 200, 128, 255]);

        let up = frame.to_gray(4, 4);
        assert_eq!(up.width, 4);
        assert_eq!(up.height, 4);
        assert_eq!(up.get(0, 0), 0);
        assert_eq!(up.get(1, 1), 0);
        assert_eq!(up.get(2, 0), 200);
        assert_eq!(up.get(0, 2), 128);
        assert_eq!(up.get(3, 3), 255);

        let down = up.width;
        assert_eq!(down, 4);
        let tiny = frame.to_gray(1, 1);
        assert_eq!(tiny.data, vec![0]);

        let empty = frame.to_gray(0, 4);
        assert_eq!(empty.data.len(), 0);
        let bad = DepthMaskFrame::new(3, 3, vec![1, 2]);
        assert!(bad.to_gray(4, 4).data.iter().all(|&v| v == 0));
    }
}
