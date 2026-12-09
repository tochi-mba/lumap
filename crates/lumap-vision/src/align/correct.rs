//! The readings carried into projector pixels: how far to move each side, and which way.

use super::measure::{Check, Sample};
use lumap_core::geom::Vec2;

/// How far one side's points move, in projector pixels, along the side.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Shift {
    /// The move at places along the side (`s`, 0 to 1, as [`super::Side::at`] counts), in
    /// order. Empty when the side stays where it is.
    pub at: Vec<(f64, Vec2)>,
}

impl Shift {
    /// Whether the side stays where it is.
    pub fn is_none(&self) -> bool {
        self.at.is_empty()
    }

    /// The move a share `s` of the way along the side: straight between the places it was
    /// measured, the nearest one's beyond them.
    pub fn at(&self, s: f64) -> Vec2 {
        let Some(first) = self.at.first() else {
            return Vec2::ZERO;
        };
        if s <= first.0 {
            return first.1;
        }
        for w in self.at.windows(2) {
            let ((sa, a), (sb, b)) = (w[0], w[1]);
            if s <= sb {
                let t = if sb > sa { (s - sa) / (sb - sa) } else { 0.0 };
                return a.lerp(b, t);
            }
        }
        self.at.last().map_or(Vec2::ZERO, |l| l.1)
    }

    /// The largest move, in projector pixels.
    pub fn largest(&self) -> f64 {
        self.at.iter().map(|(_, d)| d.length()).fold(0.0, f64::max)
    }
}

/// How the projector moves per camera pixel near a camera point: `[[du/dx, du/dy], [dv/dx,
/// dv/dy]]`, from the room scan.
pub type Slope<'a> = &'a dyn Fn(Vec2) -> Option<[[f64; 2]; 2]>;

/// A camera move carried into projector pixels.
fn carry(j: [[f64; 2]; 2], d: Vec2) -> Vec2 {
    Vec2::new(j[0][0] * d.x + j[0][1] * d.y, j[1][0] * d.x + j[1][1] * d.y)
}

/// The slope at `at`, or at the nearest of `samples` where there is one.
fn slope_near(slope: Slope<'_>, at: Vec2, samples: &[Sample]) -> Option<[[f64; 2]; 2]> {
    slope(at).or_else(|| {
        let mut by_distance: Vec<&Sample> = samples.iter().collect();
        by_distance.sort_by(|a, b| a.edge.distance(at).total_cmp(&b.edge.distance(at)));
        by_distance.iter().find_map(|x| slope(x.edge))
    })
}

/// How to move each side so its line lands on its edge: every offset taken back along its
/// normal and carried into projector pixels by the scan's local `slope`. The scan is used only
/// for a difference over a few pixels, so what it has wrong about where things are does not
/// come into it. A side that was not measured, or that the scan cannot carry, does not move.
pub fn shifts(checks: &[Check], slope: Slope<'_>) -> Vec<Shift> {
    checks
        .iter()
        .map(|check| {
            let Some(reading) = check.reading() else {
                return Shift::default();
            };
            let samples = &reading.samples;
            if let (Some((ka, kb)), [ea, .., eb]) = (reading.ends, check.cam.as_slice()) {
                let Some(n) = samples.first().map(|x| x.normal) else {
                    return Shift::default();
                };
                let (Some(ja), Some(jb)) = (
                    slope_near(slope, *ea, samples),
                    slope_near(slope, *eb, samples),
                ) else {
                    return Shift::default();
                };
                return Shift {
                    at: vec![(0.0, carry(ja, n * -ka)), (1.0, carry(jb, n * -kb))],
                };
            }
            let mut last = None;
            let at = samples
                .iter()
                .filter_map(|x| {
                    let j = slope(x.edge).or(last)?;
                    last = Some(j);
                    Some((x.s, carry(j, x.normal * -x.offset)))
                })
                .collect();
            Shift { at }
        })
        .collect()
}
