//! Whether a projector still lights the part of the room its scan saw it light.
//!
//! A scan maps camera pixels to projector pixels, so it holds only while both stay put. The
//! camera's own move is found from the room ([`crate::shift`]); a projector that was knocked,
//! re-zoomed or keystoned shows instead as its light landing somewhere else. This compares two
//! footprints (from [`crate::framing::check`]: 255 where the projector's light lands): the
//! scan's, and one from photos of the projector white and black now, with the camera's shift
//! taken out.

use crate::Gray;

/// The footprint's centre may wander this far (camera pixels) before it counts as moved.
pub const MOVED_PX: f64 = 4.0;
/// The least share of the two footprints that must agree (intersection over union).
pub const OVERLAP_LEAST: f64 = 0.85;
/// How far the footprint's size may change, as a share, before it counts as moved.
pub const SIZE_CHANGE: f64 = 0.1;

/// How the projector's footprint now compares with the scan's.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placed {
    /// Intersection over union of the two footprints, 0 to 1.
    pub overlap: f64,
    /// How far the footprint's centre moved across, camera pixels, the camera's shift taken out.
    pub dx: f64,
    /// And down.
    pub dy: f64,
    /// The footprint's size now over its size at the scan.
    pub size: f64,
    /// The projector no longer lights what it lit at the scan.
    pub moved: bool,
}

/// Compares the footprint `now` with the one `then`, when the camera has shifted by `camera`
/// (what was at `(x, y)` then is at `(x + dx, y + dy)` now). `None` when they differ in size
/// or either is empty.
pub fn compare(then: &Gray, now: &Gray, camera: (f64, f64)) -> Option<Placed> {
    if then.width != now.width || then.height != now.height {
        return None;
    }
    let (cx, cy) = (camera.0.round() as i64, camera.1.round() as i64);
    let (mut both, mut was, mut is) = (0usize, 0usize, 0usize);
    let (mut sx0, mut sy0, mut sx1, mut sy1) = (0.0, 0.0, 0.0, 0.0);
    for y in 0..then.height {
        for x in 0..then.width {
            let lit_then = then.get(x, y) > 0;
            if lit_then {
                was += 1;
                sx0 += f64::from(x);
                sy0 += f64::from(y);
                if now.at(i64::from(x) + cx, i64::from(y) + cy) > 0 {
                    both += 1;
                }
            }
            if now.get(x, y) > 0 {
                is += 1;
                sx1 += f64::from(x);
                sy1 += f64::from(y);
            }
        }
    }
    if was == 0 || is == 0 {
        return None;
    }
    let (was_f, is_f) = (was as f64, is as f64);
    let overlap = both as f64 / (was + is - both) as f64;
    let dx = sx1 / is_f - sx0 / was_f - camera.0;
    let dy = sy1 / is_f - sy0 / was_f - camera.1;
    let size = is_f / was_f;
    let moved =
        overlap < OVERLAP_LEAST || dx.hypot(dy) > MOVED_PX || (size - 1.0).abs() > SIZE_CHANGE;
    Some(Placed {
        overlap,
        dx,
        dy,
        size,
        moved,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect(r: [u32; 4]) -> Gray {
        Gray::from_fn(200, 120, |x, y| {
            if x >= r[0] && x < r[2] && y >= r[1] && y < r[3] {
                255
            } else {
                0
            }
        })
    }

    #[test]
    fn a_projector_that_stayed_put_is_placed_even_when_the_camera_moved() {
        let then = rect([40, 20, 160, 100]);
        let p = compare(&then, &then, (0.0, 0.0)).unwrap_or_else(|| panic!("footprints"));
        assert!(!p.moved);
        assert!((p.overlap - 1.0).abs() < 1e-9);
        // A ragged pixel round the edge, as two photos give, is not a move.
        let p = compare(&then, &rect([41, 20, 160, 101]), (0.0, 0.0)).unwrap_or_else(|| panic!());
        assert!(!p.moved, "{p:?}");
        // The camera nudged 6 px right and 3 down: the light is where it was in the room.
        let p = compare(&then, &rect([46, 23, 166, 103]), (6.0, 3.0)).unwrap_or_else(|| panic!());
        assert!(!p.moved, "{p:?}");
        assert!(p.dx.abs() < 0.5 && p.dy.abs() < 0.5, "{p:?}");
    }

    #[test]
    fn a_knocked_or_rezoomed_projector_is_said_to_have_moved() {
        let then = rect([40, 20, 160, 100]);
        // Knocked 8 px left.
        let p = compare(&then, &rect([32, 20, 152, 100]), (0.0, 0.0)).unwrap_or_else(|| panic!());
        assert!(p.moved, "{p:?}");
        assert!((p.dx + 8.0).abs() < 0.5, "{p:?}");
        // Zoomed in about its centre: the same place, a smaller picture.
        let p = compare(&then, &rect([50, 26, 150, 94]), (0.0, 0.0)).unwrap_or_else(|| panic!());
        assert!(p.moved, "{p:?}");
        assert!(p.size < 0.8, "{p:?}");
        // The camera moved, and the light moved further than it did.
        let p = compare(&then, &rect([56, 23, 176, 103]), (6.0, 3.0)).unwrap_or_else(|| panic!());
        assert!(p.moved && (p.dx - 10.0).abs() < 0.5, "{p:?}");
        // Nothing lit, or a picture of another size, cannot be compared.
        assert_eq!(compare(&then, &rect([0, 0, 0, 0]), (0.0, 0.0)), None);
        assert_eq!(compare(&then, &Gray::new(10, 10), (0.0, 0.0)), None);
    }
}
