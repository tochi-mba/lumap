//! Brightness-normalised motion and presence zones.
use crate::Gray;
use lumap_core::geom::Vec2;
/// Running-background motion detector.
pub struct MotionDetector {
    background: Vec<f32>,
    motion: Gray,
    ready: bool,
}
impl MotionDetector {
    /// Creates a detector.
    pub fn new(w: u32, h: u32) -> Self {
        Self {
            background: vec![0.0; w as usize * h as usize],
            motion: Gray::new(w, h),
            ready: false,
        }
    }
    /// Updates from a camera frame while ignoring global exposure changes.
    pub fn update(&mut self, f: &Gray) {
        if f.width != self.motion.width || f.height != self.motion.height {
            *self = Self::new(f.width, f.height);
        }
        let mean = f.data.iter().map(|&v| f32::from(v)).sum::<f32>() / f.data.len().max(1) as f32;
        for (i, &v) in f.data.iter().enumerate() {
            let normal = f32::from(v) - mean + 128.0;
            if self.ready {
                let d = (normal - self.background[i]).abs();
                self.motion.data[i] = (d * 5.0).clamp(0.0, 255.0) as u8;
                self.background[i] = self.background[i] * 0.985 + normal * 0.015;
            } else {
                self.background[i] = normal;
            }
        }
        self.ready = true;
    }
    /// Motion amount inside a normalised polygon.
    pub fn zone(&self, poly: &[Vec2], sensitivity: f64) -> f64 {
        if poly.len() < 3 {
            return 0.0;
        }
        let mut sum = 0.0;
        let mut n = 0;
        for y in 0..self.motion.height {
            for x in 0..self.motion.width {
                let p = Vec2::new(
                    (f64::from(x) + 0.5) / f64::from(self.motion.width),
                    (f64::from(y) + 0.5) / f64::from(self.motion.height),
                );
                if inside(p, poly) {
                    sum += f64::from(self.motion.get(x, y)) / 255.0;
                    n += 1;
                }
            }
        }
        if n == 0 {
            0.0
        } else {
            (sum / f64::from(n) * sensitivity * 5.0).clamp(0.0, 1.0)
        }
    }
    /// Motion over the whole picture, `0..=1` (as [`Self::zone`] of the whole frame at
    /// sensitivity 1), and where it is: the motion-weighted centre in normalised picture
    /// coordinates, or `None` when nothing moves. What room presence reads, so it needs no
    /// zone of its own.
    pub fn presence(&self) -> (f64, Option<Vec2>) {
        let (w, h) = (self.motion.width, self.motion.height);
        let (mut sum, mut sx, mut sy) = (0.0, 0.0, 0.0);
        let mut n = 0u64;
        for y in 0..h {
            for x in 0..w {
                let v = f64::from(self.motion.get(x, y)) / 255.0;
                n += 1;
                // Faint sensor noise says nothing about where somebody is.
                if v >= 0.2 {
                    sum += v;
                    sx += v * (f64::from(x) + 0.5);
                    sy += v * (f64::from(y) + 0.5);
                }
            }
        }
        if n == 0 {
            return (0.0, None);
        }
        let all: f64 = self.motion.data.iter().map(|&v| f64::from(v) / 255.0).sum();
        #[allow(clippy::cast_precision_loss)]
        let energy = (all / n as f64 * 5.0).clamp(0.0, 1.0);
        let centre =
            (sum > 1e-9).then(|| Vec2::new(sx / sum / f64::from(w), sy / sum / f64::from(h)));
        (energy, centre)
    }

    /// Debug motion image.
    pub fn motion_image(&self) -> Gray {
        self.motion.clone()
    }
}
fn inside(p: Vec2, poly: &[Vec2]) -> bool {
    let mut yes = false;
    for i in 0..poly.len() {
        let (a, b) = (poly[i], poly[(i + 1) % poly.len()]);
        if (a.y > p.y) != (b.y > p.y) && p.x < (b.x - a.x) * (p.y - a.y) / (b.y - a.y) + a.x {
            yes = !yes;
        }
    }
    yes
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn presence_is_how_much_moves_and_where() {
        let mut m = MotionDetector::new(16, 8);
        let (still, nowhere) = m.presence();
        assert!(still.abs() < 1e-12 && nowhere.is_none());
        m.update(&Gray::from_fn(16, 8, |_, _| 50));
        let (first, none) = m.presence();
        assert!(
            first.abs() < 1e-12 && none.is_none(),
            "one frame shows no motion"
        );
        // Somebody appears in the bottom right corner.
        m.update(&Gray::from_fn(16, 8, |x, y| {
            if x >= 14 && y >= 6 {
                255
            } else {
                50
            }
        }));
        let (energy, centre) = m.presence();
        assert!(energy > 0.1, "{energy}");
        let c = centre.unwrap_or_else(|| panic!("it moved somewhere"));
        assert!((c.x - 15.0 / 16.0).abs() < 1e-6, "{c:?}");
        assert!((c.y - 7.0 / 8.0).abs() < 1e-6, "{c:?}");
    }
}
