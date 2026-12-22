//! Where a new surface goes when another one already has exactly its shape.

use super::Project;
use crate::geom::Vec2;
use crate::warp::WarpKind;

/// How far down and right of the surface it would hide a new one lands, in projector pixels:
/// enough to see and take hold of both.
const STEP_PX: f64 = 24.0;

/// Closer than this, in shares of the picture, two points are the same.
const SAME: f64 = 1e-6;

impl Project {
    /// `warp`, moved down and right by 24 projector pixels as often as it takes to have the exact
    /// shape of no surface on `output`. Where its middle would leave the picture it goes the other
    /// way.
    #[must_use]
    pub fn beside_the_others(&self, output: &str, warp: WarpKind) -> WarpKind {
        let (width, height) = self.output(output).map_or((1920.0, 1080.0), |o| {
            (f64::from(o.width.max(1)), f64::from(o.height.max(1)))
        });
        let taken: Vec<Vec<Vec2>> = self
            .surfaces
            .iter()
            .filter(|s| s.output == output)
            .map(|s| s.warp.points())
            .collect();
        let centre = warp.centre();
        let inside = |at: f64, by: f64| if at + by > 1.0 { -by } else { by };
        // Every step is a place of its own, so one more than there are surfaces is enough.
        let mut steps = std::iter::successors(Some(0.0), |n| Some(n + 1.0)).take(taken.len() + 1);
        let free = steps.find_map(|n| {
            let by = Vec2::new(
                inside(centre.x, n * STEP_PX / width),
                inside(centre.y, n * STEP_PX / height),
            );
            let moved = warp.map_points(|p| p + by);
            let points = moved.points();
            let hides = taken.iter().any(|other| {
                other.len() == points.len()
                    && other
                        .iter()
                        .zip(&points)
                        .all(|(a, b)| a.distance(*b) < SAME)
            });
            (!hides).then_some(moved)
        });
        free.unwrap_or(warp)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use crate::project::demo_project;
    use crate::warp::Quad;

    /// How far the first corner of `b` is from that of `a`, in pixels of a 1920 x 1080 picture.
    fn px(a: &WarpKind, b: &WarpKind) -> (f64, f64) {
        let by = b.points()[0] - a.points()[0];
        let whole = |v: f64| (v * 1000.0).round() / 1000.0;
        (whole(by.x * 1920.0), whole(by.y * 1080.0))
    }

    #[test]
    fn a_shape_nobody_has_stays_where_it_is() {
        let p = demo_project();
        // `wall-right` fills the picture of the other projector: that is no reason to move.
        let full = WarpKind::default();
        assert_eq!(p.beside_the_others("left", full.clone()), full);
    }

    #[test]
    fn every_copy_lands_24_pixels_from_the_one_before() {
        let mut p = demo_project();
        let original = p.surface("logo").unwrap().warp.clone();
        for n in 1..=3 {
            let copy = p.duplicate_surface("logo").unwrap();
            let warp = &p.surface(&copy).unwrap().warp;
            let want = 24.0 * f64::from(n);
            assert_eq!(px(&original, warp), (want, want), "copy {n}");
        }
        assert_eq!(p.surface("logo").unwrap().warp, original);
    }

    #[test]
    fn a_copy_of_one_in_the_far_corner_comes_back_into_the_picture() {
        let mut p = demo_project();
        let corner = WarpKind::Quad(Quad {
            corners: [
                Vec2::new(0.98, 0.98),
                Vec2::new(1.0, 0.98),
                Vec2::new(1.0, 1.0),
                Vec2::new(0.98, 1.0),
            ],
        });
        p.surface_mut("logo").unwrap().warp = corner.clone();
        let copy = p.duplicate_surface("logo").unwrap();
        assert_eq!(px(&corner, &p.surface(&copy).unwrap().warp), (-24.0, -24.0));
    }
}
