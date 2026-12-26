//! A fine grid drawn through a scan's own map of a flat wall.
//!
//! For each projector pixel `(px, py)`, follows the scan's [`ProjectorMap`] to the camera pixel
//! it landed on and projects that camera pixel onto the fitted flat-wall plane
//! ([`Wall::to_projector`]). Thin monochrome lines are drawn every [`SPACING`] projector pixels
//! in those wall coordinates, with no numbers or labels. On a true scan of a flat wall the lines
//! stay straight and evenly spaced; any wave or step in the scan's map bends or breaks them.

use lumap_core::geom::Vec2;
use lumap_sources::Frame;
use lumap_vision::correspondence::ProjectorMap;
use lumap_vision::screen::Wall;

/// Line spacing in projector pixels on the fitted flat wall.
pub const SPACING: f64 = 20.0;
/// Dark background so the card stays low-key rather than a bright field.
const BACKGROUND: [u8; 4] = [10, 10, 10, 255];
/// Thin monochrome grid line colour (lines only, no numbers or names).
const LINE: [u8; 4] = [190, 190, 190, 255];

/// True when wall coordinate `v` falls within the half-open 1 px band centred on a grid line.
fn on_line(v: f64) -> bool {
    let f = (v - 0.5).rem_euclid(SPACING);
    !(0.5..SPACING - 0.5).contains(&f)
}

/// Renders the fine grid at projector resolution `(width, height)` through `map` and `wall`.
/// Pixels the scan did not read stay dark.
#[must_use]
pub fn render(map: &ProjectorMap, wall: &Wall, width: u32, height: u32) -> Frame {
    let (w, h) = (width.max(1), height.max(1));
    let sx = f64::from(map.proj_w.max(1)) / f64::from(w);
    let sy = f64::from(map.proj_h.max(1)) / f64::from(h);
    Frame::from_fn_scoped(w, h, |x, y| {
        let p = Vec2::new((f64::from(x) + 0.5) * sx, (f64::from(y) + 0.5) * sy);
        let Some(cam) = map.sample(p) else {
            return BACKGROUND;
        };
        let Some(wpos) = wall.to_projector(cam) else {
            return BACKGROUND;
        };
        if !(wpos.x.is_finite() && wpos.y.is_finite()) {
            return BACKGROUND;
        }
        if on_line(wpos.x) || on_line(wpos.y) {
            LINE
        } else {
            BACKGROUND
        }
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::geom::Homography;

    fn identity_scan(w: u32, h: u32) -> (ProjectorMap, Wall) {
        let mut cam = Vec::with_capacity((w * h) as usize);
        for y in 0..h {
            for x in 0..w {
                cam.push([x as f32 + 0.5, y as f32 + 0.5]);
            }
        }
        let map = ProjectorMap {
            proj_w: w,
            proj_h: h,
            cam,
            filled: Vec::new(),
            guessed: Vec::new(),
        };
        let wall = Wall {
            map: Homography::identity(),
            lens: None,
            step: 8,
            size: (1, 1),
            cells: Vec::new(),
            off: Vec::new(),
        };
        (map, wall)
    }

    #[test]
    fn perfect_map_draws_straight_evenly_spaced_thin_lines() {
        let (w, h) = (160, 120);
        let (map, wall) = identity_scan(w, h);
        let frame = render(&map, &wall, w, h);
        assert!(frame.is_consistent());
        let mut lit = 0usize;
        for y in 0..h {
            for x in 0..w {
                let expected = if x % 20 == 0 || y % 20 == 0 {
                    lit += 1;
                    LINE
                } else {
                    BACKGROUND
                };
                assert_eq!(
                    frame.pixel(i64::from(x), i64::from(y)),
                    expected,
                    "at ({x},{y})"
                );
            }
        }
        let share = lit as f64 / f64::from(w * h);
        assert!(share < 0.12, "grid should stay thin, got {share:.3}");
    }

    #[test]
    fn planted_step_in_map_shifts_the_grid_lines() {
        let (w, h) = (160, 120);
        let (mut map, wall) = identity_scan(w, h);
        for y in 0..h {
            for x in 80..w {
                map.cam[(y * w + x) as usize][0] += 6.0;
            }
        }
        let frame = render(&map, &wall, w, h);
        let row = 50i64;
        let left_cols: Vec<u32> = (0..78)
            .filter(|&x| frame.pixel(i64::from(x), row) == LINE)
            .collect();
        let right_cols: Vec<u32> = (82..w)
            .filter(|&x| frame.pixel(i64::from(x), row) == LINE)
            .collect();
        assert_eq!(left_cols, vec![0, 20, 40, 60]);
        assert_eq!(right_cols, vec![94, 114, 134, 154]);
    }

    #[test]
    fn unread_pixels_stay_dark() {
        let (w, h) = (80, 60);
        let (mut map, wall) = identity_scan(w, h);
        for y in 15..25 {
            for x in 15..25 {
                map.cam[(y * w + x) as usize] = [f32::NAN, f32::NAN];
            }
        }
        let frame = render(&map, &wall, w, h);
        for y in 16..24 {
            for x in 16..24 {
                assert_eq!(frame.pixel(i64::from(x), i64::from(y)), BACKGROUND);
            }
        }
    }
}
