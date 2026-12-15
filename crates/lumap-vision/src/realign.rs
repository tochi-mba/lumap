//! Compare scans and move projector coordinates after a bump.
use crate::{
    correspondence::{Correspondence, ProjectorMap},
    Gray,
};
use lumap_core::geom::Vec2;
/// Drift summary in projector pixels.
#[derive(Debug, Clone, Copy, Default)]
pub struct Drift {
    /// Mean displacement across sampled projector points, in pixels.
    pub mean: f64,
    /// Peak displacement observed, in pixels.
    pub max: f64,
    /// Fraction of sampled projector points matched between scans.
    pub valid_fraction: f64,
}
/// Maps an old projector point through the fixed camera reference into the new scan.
pub fn realign_point(old: &ProjectorMap, new: &Correspondence, p: Vec2) -> Option<Vec2> {
    // The map gives the middle of a camera pixel, half a pixel in; `sample` takes its number.
    old.sample(p)
        .and_then(|c| new.sample(Vec2::new(c.x - 0.5, c.y - 0.5)))
}
/// Measures displacement between old and new scans.
///
/// The camera's lens does not come into it: both scans are read at the same camera pixel, so
/// whatever bend it has is in both and cancels out. Straightening the pixels first would change
/// nothing.
pub fn drift(old: &ProjectorMap, new: &Correspondence) -> Drift {
    let mut n = 0;
    let (mut sum, mut max) = (0.0f64, 0.0f64);
    for y in (0..old.proj_h).step_by(8) {
        for x in (0..old.proj_w).step_by(8) {
            let p = Vec2::new(f64::from(x) + 0.5, f64::from(y) + 0.5);
            if let Some(q) = realign_point(old, new, p) {
                let d = ((q.x - p.x).powi(2) + (q.y - p.y).powi(2)).sqrt();
                sum += d;
                max = max.max(d);
                n += 1;
            }
        }
    }
    Drift {
        mean: if n == 0 { 0.0 } else { sum / f64::from(n) },
        max,
        valid_fraction: f64::from(n)
            / f64::from((old.proj_w.div_ceil(8) * old.proj_h.div_ceil(8)).max(1)),
    }
}
/// Brightness-invariant view difference in `0..=1`.
pub fn camera_moved(a: &Gray, b: &Gray) -> f64 {
    if a.data.len() != b.data.len() || a.data.is_empty() {
        return 1.0;
    }
    let ma = a.data.iter().map(|&v| f64::from(v)).sum::<f64>() / a.data.len() as f64;
    let mb = b.data.iter().map(|&v| f64::from(v)).sum::<f64>() / b.data.len() as f64;
    let (mut dot, mut aa, mut bb) = (0.0, 0.0, 0.0);
    for (&x, &y) in a.data.iter().zip(&b.data) {
        let (dx, dy) = (f64::from(x) - ma, f64::from(y) - mb);
        dot += dx * dy;
        aa += dx * dx;
        bb += dy * dy;
    }
    if aa == 0.0 || bb == 0.0 {
        0.0
    } else {
        (1.0 - dot / (aa * bb).sqrt()).clamp(0.0, 1.0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A wide lens bends both scans the same way, so a moved projector is measured right.
    #[test]
    fn a_bent_lens_does_not_change_the_drift() {
        let (w, h) = (320u32, 180u32);
        let lens = crate::lens::LensDistortion {
            k1: -0.25,
            k2: 0.05,
            ..crate::lens::LensDistortion::identity(w, h)
        };
        // The projector's picture fills the camera's, two projector pixels to a camera pixel.
        let scan = |shift: f64| {
            let proj: Vec<[f32; 2]> = (0..h)
                .flat_map(|y| (0..w).map(move |x| Vec2::new(f64::from(x), f64::from(y))))
                .map(|c| {
                    let p = lens.undistort(c) * 2.0;
                    let q = Vec2::new(p.x + shift, p.y);
                    let inside = q.x >= 0.0
                        && q.y >= 0.0
                        && q.x < f64::from(2 * w)
                        && q.y < f64::from(2 * h);
                    if inside {
                        [q.x as f32, q.y as f32]
                    } else {
                        [f32::NAN; 2]
                    }
                })
                .collect();
            Correspondence {
                cam_w: w,
                cam_h: h,
                proj_w: 2 * w,
                proj_h: 2 * h,
                confidence: vec![200; proj.len()],
                proj,
                band: Vec::new(),
            }
        };
        let old = scan(0.0).invert();
        let still = drift(&old, &scan(0.0));
        // Under what the Go live check calls moved, and about one camera pixel.
        assert!(still.mean < 1.8, "{still:?}");
        let moved = drift(&old, &scan(6.0));
        assert!((moved.mean - 6.0).abs() < 1.5, "{moved:?}");
    }
}
