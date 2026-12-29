//! The alignment check: does every side of a surface sit on the real edge it was mapped to?
//!
//! Each surface's outline is projected as a thin line over a plain grey field and photographed,
//! once with the lines and once without. For every side, the object's real edge is found in the
//! plain photo and the line in the difference of the two; how far the line landed from the edge
//! is measured sample by sample along the side, in camera pixels ([`measure`]). A straight side's
//! samples become the offsets at its two ends, so a line that landed slanted is straightened and
//! not only moved; a curved side keeps a reading at every sample. [`shifts`] carries the
//! readings into projector pixels through the room scan's local slope, and [`apply`] moves the
//! surface's corners, mask points or mesh boundary by them.
//!
//! Sides that cannot be measured say why ([`Why`]): one along the projector's own frame, one the
//! scan cannot place in the camera's picture, one with no edge or no line seen along it. They are
//! never counted as aligned.
//!
//! This is the loop the show skill ran by hand (`showtools.py`: `side_samples`, `end_offsets`,
//! `adjusted_line`, `curve_offsets`, `nudge_curve`), here in one place with tests.

pub mod code;
mod correct;
pub mod inset;
mod measure;
pub mod score;
pub mod solve;
mod surface;
#[cfg(test)]
mod tests;

use lumap_core::geom::Vec2;

pub use correct::{shifts, Shift};
pub use measure::{
    measure, measure_coded, measure_with_response, Check, CodedPhotos, CodedReading, Measure,
    Photos, Reading, Sample, Settings, Why,
};
pub use surface::{
    apply, move_shared_corner, outline_of, shared_corner_followers, Mismatch, Outline, Shape,
};

/// One side of a surface's outline, in projector pixels. The sides of an outline follow each
/// other round it: each one starts where the one before it ends.
#[derive(Debug, Clone, PartialEq)]
pub struct Side {
    /// Its points, from its first corner to its last: two for a straight side, as many as it
    /// takes to follow a curved one.
    pub points: Vec<Vec2>,
    /// A straight side is measured as a line, with an offset at each end; a curved one point by
    /// point.
    pub straight: bool,
}

impl Side {
    /// The point a share `s` (0 to 1) of the way along the side, counted in its points: point
    /// `k` of `n` is at `k / (n - 1)`, and between two points the side runs straight.
    pub fn at(&self, s: f64) -> Vec2 {
        along(&self.points, s)
    }
}

/// The point a share `s` of the way along `points`, counted in points.
pub(crate) fn along(points: &[Vec2], s: f64) -> Vec2 {
    match points.len() {
        0 => Vec2::ZERO,
        1 => points[0],
        n => {
            let f = s.clamp(0.0, 1.0) * (n - 1) as f64;
            let k = (f.floor() as usize).min(n - 2);
            points[k].lerp(points[k + 1], f - k as f64)
        }
    }
}

/// The median of some numbers; zero for none.
pub(crate) fn median(mut values: Vec<f64>) -> f64 {
    if values.is_empty() {
        return 0.0;
    }
    values.sort_by(f64::total_cmp);
    let n = values.len();
    if n % 2 == 1 {
        values[n / 2]
    } else {
        0.5 * (values[n / 2 - 1] + values[n / 2])
    }
}
