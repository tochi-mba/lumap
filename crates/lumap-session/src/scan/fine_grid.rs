//! The *Fine grid from the scan*: thin lines close together, drawn through a projector's scan
//! instead of in its own pixels, so that a person can see on the wall whether the scan is true.
//!
//! The scan says which camera pixel every projector pixel is seen by, and the flat wall fitted
//! to the whole scan says where in the projector's picture that camera pixel belongs. A line is
//! drawn at the pixels that belong on it. Where the scan is right the two agree and the lines
//! are straight on the wall; a wave or a step in the readings, which the one plane cannot
//! follow, is a wave or a step in the lines, as large as the scan is wrong there.

use super::ScanData;
use crate::state::Editor;
use lumap_sources::Frame;
use lumap_vision::correspondence::ProjectorMap;
use lumap_vision::screen::Wall;
use std::sync::Arc;

/// What the test card is called.
pub const NAME: &str = "Fine grid from the scan";
/// Why there is no grid without a scan.
pub const NO_SCAN: &str = "This projector has no scan yet. Scan the room in Rig first.";
/// Why there is no grid while the scan is read from the disk or turned.
pub const LOADING: &str = "The scan is still being read. Try again in a moment.";
/// Why a scan that cannot be used gives no grid.
pub const UNUSABLE: &str = "This projector's scan cannot be used now. Scan again.";
/// Why the scan of a picture of another size gives no grid.
pub const OTHER_SIZE: &str = "The projector's size changed after its scan. Scan again.";
/// Why there is no grid without a flat wall.
pub const NO_WALL: &str = "The scan found no flat wall to draw the lines on. Scan again.";

/// Projector pixels from one line to the next.
const SPACING: f64 = 20.0;
/// Where the first line runs: the middle of the eleventh pixel.
const FIRST: f64 = 10.5;
/// Half as wide as a line, in projector pixels.
const HALF: f64 = 0.75;
/// How bright a line is, of 255: the lines of the *Grid* pattern.
const LEVEL: f64 = 200.0;

/// The scan the grid would be drawn through on `projector`, or why there is none.
pub fn scan_for(editor: &Editor, projector: &str) -> Result<Arc<ScanData>, &'static str> {
    let Some(scan) = editor.scans.get(projector) else {
        return Err(if editor.scans.loading(projector) {
            LOADING
        } else if editor.scans.error(projector).is_some() {
            UNUSABLE
        } else {
            NO_SCAN
        });
    };
    let size = editor
        .project
        .output(projector)
        .map(|o| (o.width, o.height));
    if size != Some((scan.map.proj_w, scan.map.proj_h)) {
        return Err(OTHER_SIZE);
    }
    if scan.wall.is_none() {
        return Err(NO_WALL);
    }
    Ok(scan)
}

/// The grid for `projector`, pixel for pixel, with the scan it is drawn through.
pub(crate) fn draw(
    editor: &Editor,
    projector: &str,
) -> Result<(Arc<ScanData>, Frame), &'static str> {
    let scan = scan_for(editor, projector)?;
    let frame = lines(&scan.map, scan.wall.as_ref().ok_or(NO_WALL)?);
    Ok((scan, frame))
}

/// The lines, on black. Black too where the camera read nothing: what is filled in between
/// readings would look better than the scan is.
fn lines(map: &ProjectorMap, wall: &Wall) -> Frame {
    // How much of a pixel at `v` across (or down) the picture the lines cover.
    let cover = |v: f64| {
        let past = (v - FIRST).rem_euclid(SPACING);
        (HALF + 0.5 - past.min(SPACING - past)).clamp(0.0, 1.0)
    };
    Frame::from_fn_scoped(map.proj_w, map.proj_h, |x, y| {
        let belongs = map.reading(x, y).and_then(|c| wall.to_projector(c));
        let share = belongs.map_or(0.0, |p| cover(p.x).max(cover(p.y)));
        let level = (LEVEL * share).round() as u8;
        [level, level, level, 255]
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::project::TestPattern;
    use lumap_vision::correspondence::Correspondence;
    use lumap_vision::screen;

    const SIZE: (u32, u32) = (320, 200);

    /// The grid through the scan of a flat wall seen square on by a camera of 400 by 300, one
    /// camera pixel to a projector pixel. `read` turns the projector pixel a camera pixel sees
    /// into what the scan says of it: `None` where it read nothing.
    fn grid(read: impl Fn(f64, f64) -> Option<(f64, f64)>) -> Frame {
        let (cam_w, cam_h) = (400u32, 300u32);
        let (w, h) = (f64::from(SIZE.0), f64::from(SIZE.1));
        let mut proj = Vec::new();
        for y in 0..cam_h {
            for x in 0..cam_w {
                let (px, py) = (f64::from(x) - 39.5, f64::from(y) - 49.5);
                let on = (0.0..w).contains(&px) && (0.0..h).contains(&py);
                let said = on.then(|| read(px, py)).flatten();
                proj.push(
                    said.filter(|(x, y)| (0.0..w).contains(x) && (0.0..h).contains(y))
                        .map_or([f32::NAN; 2], |(x, y)| [x as f32, y as f32]),
                );
            }
        }
        let corr = Correspondence {
            cam_w,
            cam_h,
            proj_w: SIZE.0,
            proj_h: SIZE.1,
            confidence: vec![255; proj.len()],
            band: Vec::new(),
            proj,
        };
        lines(&corr.invert(), &screen::wall(&corr).unwrap())
    }

    /// The column of the brightest pixel of row `y` within half a spacing of `near`.
    fn line_at(frame: &Frame, y: i64, near: i64) -> i64 {
        let reach = near - 9..=near + 9;
        let at = reach.max_by_key(|x| frame.pixel(*x, y)[0]).unwrap();
        assert!(frame.pixel(at, y)[0] > 90, "no line near {near} in row {y}");
        at
    }

    fn mean(frame: &Frame) -> f64 {
        let sum: f64 = frame.rgba.chunks_exact(4).map(|p| f64::from(p[0])).sum();
        sum / f64::from(frame.width * frame.height)
    }

    #[test]
    fn a_true_scan_draws_straight_lines_evenly_spaced() {
        let frame = grid(|x, y| Some((x, y)));
        assert_eq!((frame.width, frame.height), SIZE);
        // Rows half way between two lines across, so that only the lines down are met.
        for y in (20..=180).step_by(20) {
            for near in (30..=290).step_by(20) {
                let at = line_at(&frame, y, near);
                assert!((at - near).abs() <= 1, "row {y}: {at}, not {near}");
            }
            assert_eq!(frame.pixel(100, y)[0], 0, "black between the lines");
        }
    }

    #[test]
    fn a_step_in_the_scan_is_a_step_in_the_lines() {
        // Below row 150 every reading is 6 pixels too far to the right.
        let frame = grid(|x, y| Some((if y > 150.0 { x + 6.0 } else { x }, y)));
        for near in [110, 170, 230] {
            let above = line_at(&frame, 100, near);
            let below = line_at(&frame, 180, near);
            assert!((above - near).abs() <= 1, "{above}, not {near}");
            assert!((5..=7).contains(&(below - above)), "{above} to {below}");
        }
    }

    #[test]
    fn where_the_camera_read_nothing_there_are_no_lines() {
        let hole = |x: f64, y: f64| (100.0..200.0).contains(&x) && (60.0..140.0).contains(&y);
        let frame = grid(|x, y| (!hole(x, y)).then_some((x, y)));
        for y in 90..110 {
            for x in 130..170 {
                assert_eq!(frame.pixel(x, y), [0, 0, 0, 255], "at {x}, {y}");
            }
        }
        line_at(&frame, 100, 50);
    }

    #[test]
    fn it_is_no_brighter_than_the_grid_pattern() {
        let fine = grid(|x, y| Some((x, y)));
        let coarse = lumap_sources::pattern::generate(TestPattern::Grid, SIZE.0, SIZE.1);
        let peak = |f: &Frame| f.rgba.chunks_exact(4).map(|p| p[0]).max().unwrap();
        // The Grid pattern's own lines are 200; its border and circle are brighter.
        assert_eq!(peak(&fine), 200);
        assert!(peak(&fine) < peak(&coarse));
        let (fine, coarse) = (mean(&fine), mean(&coarse));
        assert!(fine > 5.0 && fine < coarse, "{fine} beside {coarse}");
    }
}
