//! Whether a projector still lights the part of the room its scan saw it light.
//!
//! A scan maps camera pixels to projector pixels, so it holds only while both stay put. The
//! camera's own move is found from the room ([`crate::shift`]); a projector that was knocked,
//! re-zoomed or keystoned shows instead as its light landing somewhere else. This compares two
//! footprints (from [`crate::framing::check`]: 255 where the projector's light lands): the
//! scan's, and one from photos of the projector white and black now, with the camera's shift
//! taken out.
//!
//! Somebody in the light changes its footprint too, so each of its sides is asked on its own
//! ([`crate::sides`]): the projector moved only when opposite sides say the same.
//!
//! By day the camera sees the projector's light only where the room is dark: on pale paint it
//! brightens a wall by a few levels while the phone's exposure moves by more. The footprint
//! then shrinks to the dark surfaces, which is not a move. So the light seen now is first
//! checked to land inside the scan's footprint; when it covers only part of it, the
//! brightening itself (white minus black, now and at the scan) is matched to find any shift.

use crate::correspondence::Correspondence;
use crate::sides::{self, Answer};
use crate::Gray;

/// Where only part of the light is seen, it may shift this far (camera pixels) before it counts
/// as moved.
pub const MOVED_PX: f64 = 4.0;
/// The least share of the light seen now that must land inside the scan's footprint.
pub const INSIDE_LEAST: f64 = 0.85;
/// Camera pixels the brightening is searched over for a shift.
const REACH: u32 = 80;
/// A pixel that brightens by less than this share of what it did at the scan has lost the light.
const FADED: f64 = 0.35;
/// With this share of the footprint faded it is not somebody in the light but the room's own
/// light over all of it (or a projector knocked far away).
pub const MOSTLY_FADED: f64 = 0.5;

/// How the projector's footprint now compares with the scan's.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Placed {
    /// Intersection over union of the two footprints, 0 to 1.
    pub overlap: f64,
    /// The share of the light seen now that lands inside the scan's footprint.
    pub inside: f64,
    /// The share of the scan's footprint seen lit now: somebody in the light, or the room's own
    /// light, hides the rest.
    pub seen: f64,
    /// How far the projector's light moved across, camera pixels, the camera's shift taken out.
    pub dx: f64,
    /// And down.
    pub dy: f64,
    /// The footprint's size now over its size at the scan.
    pub size: f64,
    /// The share of the scan's footprint that hardly brightens any more.
    pub faded: f64,
    /// The projector no longer lights what it lit at the scan; `None` when that cannot be told:
    /// the light seen now is too little, or something stands in it.
    pub moved: Option<bool>,
    /// What the four sides of the light say. Only [`Answer::Moved`] may move anything by
    /// itself; by day it is [`Answer::CannotTell`].
    pub answer: Answer,
    /// The fewest projector pixels one camera pixel spans along its sides: two checks may
    /// differ by about that much with nothing moved.
    pub grain: f64,
}

/// The two views of the projector's light, at the scan or now.
pub struct View<'a> {
    /// Where its light lands (255 inside).
    pub footprint: &'a Gray,
    /// How much it brightens each camera pixel: white minus black.
    pub lift: &'a Gray,
}

/// White minus black.
pub fn lift(white: &Gray, black: &Gray) -> Gray {
    Gray::from_fn(white.width, white.height, |x, y| {
        white
            .get(x, y)
            .saturating_sub(black.at(i64::from(x), i64::from(y)))
    })
}

/// The white and black photos of one check, with the box its light fills.
pub struct Photos<'a> {
    /// The projector full white.
    pub white: &'a Gray,
    /// The projector black.
    pub black: &'a Gray,
    /// The footprint's bounds: left, top, right, bottom.
    pub bounds: Option<[u32; 4]>,
}

/// The camera's own shift between the photos `then` and `now`, in camera pixels, searched up to
/// `reach` away: from the black photos, where only the room shows, or in a dark room from the
/// middle of the white ones, where the projector lights the wall but none of its edges are.
/// `None` when neither shows enough to tell: then a moved camera cannot be told from a moved
/// projector.
pub fn camera_shift(then: &Photos<'_>, now: &Photos<'_>, reach: u32) -> Option<(f64, f64)> {
    let sure = |a: &Gray, b: &Gray| {
        crate::shift::estimate(a, b, reach)
            .filter(crate::shift::Shift::sure)
            .map(|s| (s.dx, s.dy))
    };
    sure(then.black, now.black).or_else(|| {
        let (a, b) = (then.bounds?, now.bounds?);
        let (left, top) = (a[0].max(b[0]), a[1].max(b[1]));
        let (right, bottom) = (a[2].min(b[2]), a[3].min(b[3]));
        let (w, h) = (right.checked_sub(left)?, bottom.checked_sub(top)?);
        let (x, y) = (left + w / 8, top + h / 8);
        let (w, h) = (w - w / 4, h - h / 4);
        let middle =
            |g: &Gray| Gray::from_fn(w, h, |i, j| g.at(i64::from(x + i), i64::from(y + j)));
        sure(&middle(then.white), &middle(now.white))
    })
}

/// Compares the view `now` with the one `then`, when the camera has shifted by `camera`
/// (what was at `(x, y)` then is at `(x + dx, y + dy)` now). `map` is the scan's, for saying in
/// projector pixels how far the light moved. `None` when they differ in size or either
/// footprint is empty.
pub fn compare(
    then: &View<'_>,
    now: &View<'_>,
    map: &Correspondence,
    camera: (f64, f64),
) -> Option<Placed> {
    let (a, b) = (then.footprint, now.footprint);
    if a.width != b.width || a.height != b.height {
        return None;
    }
    let (cx, cy) = (camera.0.round() as i64, camera.1.round() as i64);
    let (mut both, mut was, mut is, mut is_inside) = (0usize, 0usize, 0usize, 0usize);
    let (mut sx0, mut sy0, mut sx1, mut sy1) = (0.0, 0.0, 0.0, 0.0);
    let mut faded = 0usize;
    for y in 0..a.height {
        for x in 0..a.width {
            if a.get(x, y) > 0 {
                was += 1;
                sx0 += f64::from(x);
                sy0 += f64::from(y);
                let at = (i64::from(x) + cx, i64::from(y) + cy);
                if b.at(at.0, at.1) > 0 {
                    both += 1;
                }
                let was_lift = f64::from(then.lift.at(i64::from(x), i64::from(y)));
                if f64::from(now.lift.at(at.0, at.1)) < was_lift * FADED {
                    faded += 1;
                }
            }
            if b.get(x, y) > 0 {
                is += 1;
                sx1 += f64::from(x);
                sy1 += f64::from(y);
                if a.at(i64::from(x) - cx, i64::from(y) - cy) > 0 {
                    is_inside += 1;
                }
            }
        }
    }
    if was == 0 || is == 0 {
        return None;
    }
    let (was_f, is_f) = (was as f64, is as f64);
    let four = sides::sides(a, b, map, camera);
    let asked = sides::answer(&four);
    let mut p = Placed {
        overlap: both as f64 / (was + is - both) as f64,
        inside: is_inside as f64 / is_f,
        seen: both as f64 / was_f,
        dx: sx1 / is_f - sx0 / was_f - camera.0,
        dy: sy1 / is_f - sy0 / was_f - camera.1,
        size: is_f / was_f,
        faded: faded as f64 / was_f,
        moved: None,
        answer: Answer::CannotTell,
        grain: four.grain(),
    };
    if p.faded < MOSTLY_FADED {
        // Most of the light is there: somebody in it hides a part, and the sides tell.
        p.answer = asked;
        p.moved = match asked {
            Answer::Still => Some(false),
            Answer::Moved { .. } | Answer::Reshaped => Some(true),
            Answer::InTheWay | Answer::CannotTell => None,
        };
    } else if p.inside < INSIDE_LEAST {
        // It lands where the scan saw none.
        p.answer = asked;
        p.moved = Some(true);
    } else if let Some(s) =
        crate::shift::estimate(then.lift, now.lift, REACH).filter(super::shift::Shift::sure)
    {
        // Only part of it is seen: where it is, has it shifted?
        p.dx = s.dx - camera.0;
        p.dy = s.dy - camera.1;
        p.moved = Some(p.dx.hypot(p.dy) > MOVED_PX);
    } else {
        p.dx = 0.0;
        p.dy = 0.0;
    }
    Some(p)
}

/// Minimum shift (camera px) before two-camera diagnosis considers a view shifted.
pub const CAM_SHIFT_PX: f64 = 2.0;

/// Per-camera observation fed into two-camera movement diagnosis.
#[derive(Debug, Clone, PartialEq)]
pub struct CameraObservation {
    /// Camera identifier (for example `"main"` or `"side"`).
    pub camera_id: String,
    /// Horizontal image shift in camera pixels.
    pub dx: f64,
    /// Vertical image shift in camera pixels.
    pub dy: f64,
    /// Whether the image correlation score was confident enough to trust.
    pub sure: bool,
    /// Whether ambient room brightness changed noticeably since the scan.
    pub light_changed: bool,
}

impl CameraObservation {
    /// Euclidean shift magnitude in camera pixels.
    #[must_use]
    pub fn distance(&self) -> f64 {
        self.dx.hypot(self.dy)
    }
}

/// Disambiguated cause when watching multiple cameras against their baseline scans.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MoveCause {
    /// Nothing shifted and light stayed steady.
    Steady,
    /// Every camera saw the projection shift: the projector itself moved (rescan all).
    ProjectorMoved,
    /// Only one camera saw a shift while another stayed steady: rescan only that camera.
    CameraMoved {
        /// Camera whose view shifted.
        camera_id: String,
    },
    /// Multiple cameras saw inconsistent shifts (rescan affected views).
    MultipleCamerasMoved(Vec<String>),
    /// Neither camera shifted, only ambient room light / daylight changed.
    DaylightChanged,
}

impl MoveCause {
    /// Live notice sentence shown in the status bar and lab state when action is needed.
    #[must_use]
    pub fn sentence(&self) -> Option<String> {
        match self {
            Self::Steady => None,
            Self::ProjectorMoved => {
                Some("The projector moved (both cameras saw the light shift); scan again.".into())
            }
            Self::CameraMoved { camera_id } => Some(format!(
                "Camera {camera_id:?} moved while the other held still; rescan only it."
            )),
            Self::MultipleCamerasMoved(ids) => Some(format!(
                "Multiple cameras moved ({}); rescan affected views.",
                ids.join(", ")
            )),
            Self::DaylightChanged => {
                Some("Room light changed (daylight): neither camera nor projector moved.".into())
            }
        }
    }
}

/// Disambiguates projector movement, single-camera bump, and daylight change across cameras.
#[must_use]
pub fn classify_two_camera_move(observations: &[CameraObservation]) -> MoveCause {
    let shifted: Vec<&CameraObservation> = observations
        .iter()
        .filter(|o| o.sure && o.distance() >= CAM_SHIFT_PX)
        .collect();
    let steady_count = observations
        .iter()
        .filter(|o| o.sure && o.distance() < CAM_SHIFT_PX)
        .count();

    if shifted.len() >= 2 && steady_count == 0 {
        let a = shifted[0];
        let b = shifted[1];
        // Both views moved in consistent direction (dot >= 0 and comparable scale): projector moved.
        let dot = a.dx * b.dx + a.dy * b.dy;
        if dot >= 0.0
            || a.dx.abs() >= CAM_SHIFT_PX && b.dx.abs() >= CAM_SHIFT_PX && a.dx * b.dx > 0.0
        {
            return MoveCause::ProjectorMoved;
        }
        return MoveCause::MultipleCamerasMoved(
            shifted.iter().map(|o| o.camera_id.clone()).collect(),
        );
    }
    if shifted.len() >= 2 {
        return MoveCause::ProjectorMoved;
    }
    if shifted.len() == 1 {
        return MoveCause::CameraMoved {
            camera_id: shifted[0].camera_id.clone(),
        };
    }
    if observations.iter().any(|o| o.light_changed) {
        return MoveCause::DaylightChanged;
    }
    MoveCause::Steady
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

    /// A 1920 by 1080 projector over camera pixels 40 to 160 across and 20 to 100 down.
    fn map() -> Correspondence {
        let mut proj = vec![[f32::NAN; 2]; 200 * 120];
        for y in 20..100u32 {
            for x in 40..160u32 {
                proj[(y * 200 + x) as usize] = [(x - 40) as f32 * 16.0, (y - 20) as f32 * 13.5];
            }
        }
        Correspondence {
            cam_w: 200,
            cam_h: 120,
            proj_w: 1920,
            proj_h: 1080,
            proj,
            confidence: vec![255; 200 * 120],
            band: Vec::new(),
        }
    }

    /// Compares rectangles whose lift is their footprint.
    fn cmp(then: [u32; 4], now: [u32; 4], camera: (f64, f64)) -> Placed {
        let (a, b) = (rect(then), rect(now));
        let then = View {
            footprint: &a,
            lift: &a,
        };
        let now = View {
            footprint: &b,
            lift: &b,
        };
        compare(&then, &now, &map(), camera).unwrap_or_else(|| panic!("footprints"))
    }

    #[test]
    fn a_projector_that_stayed_put_is_placed_even_when_the_camera_moved() {
        let then = [40, 20, 160, 100];
        let p = cmp(then, then, (0.0, 0.0));
        assert_eq!(p.moved, Some(false));
        assert!((p.overlap - 1.0).abs() < 1e-9);
        // A ragged pixel round the edge, as two photos give, is not a move.
        assert_eq!(cmp(then, [41, 20, 160, 101], (0.0, 0.0)).moved, Some(false));
        // The camera nudged 6 px right and 3 down: the light is where it was in the room.
        let p = cmp(then, [46, 23, 166, 103], (6.0, 3.0));
        assert_eq!(p.moved, Some(false), "{p:?}");
        assert!(p.dx.abs() < 0.5 && p.dy.abs() < 0.5, "{p:?}");
    }

    #[test]
    fn a_knocked_or_rezoomed_projector_is_said_to_have_moved() {
        let then = [40, 20, 160, 100];
        // Knocked 8 px left.
        let p = cmp(then, [32, 20, 152, 100], (0.0, 0.0));
        assert_eq!(p.moved, Some(true), "{p:?}");
        assert!((p.dx + 8.0).abs() < 0.5, "{p:?}");
        let Answer::Moved { dx, dy } = p.answer else {
            panic!("{p:?}");
        };
        assert!((dx + 128.0).abs() < 1.0 && dy.abs() < 1.0, "{p:?}");
        // Zoomed in about its centre: the same place, a smaller picture, and the room dark
        // enough to see it all.
        let p = cmp(then, [50, 26, 150, 94], (0.0, 0.0));
        assert!(p.size < 0.8 && p.moved == Some(true), "{p:?}");
        assert_eq!(p.answer, Answer::Reshaped, "no slide puts a zoom right");
        // The camera moved, and the light moved further than it did.
        let p = cmp(then, [56, 23, 176, 103], (6.0, 3.0));
        assert!(p.moved == Some(true) && (p.dx - 10.0).abs() < 0.5, "{p:?}");
        // Knocked far: its light lands where the scan saw none.
        assert_eq!(cmp(then, [100, 60, 190, 115], (0.0, 0.0)).moved, Some(true));
        // Nothing lit, or a picture of another size, cannot be compared.
        let (a, z) = (rect(then), rect([0, 0, 0, 0]));
        let v = |g| View {
            footprint: g,
            lift: g,
        };
        assert_eq!(compare(&v(&a), &v(&z), &map(), (0.0, 0.0)), None);
        let small = Gray::new(10, 10);
        assert_eq!(compare(&v(&a), &v(&small), &map(), (0.0, 0.0)), None);
    }

    #[test]
    fn somebody_in_the_light_is_not_a_moved_projector() {
        let whole = rect([40, 20, 160, 100]);
        let without = |gap: [u32; 4]| {
            let hole = rect(gap);
            Gray::from_fn(200, 120, |x, y| {
                whole.get(x, y).saturating_sub(hole.get(x, y))
            })
        };
        let see = |now: &Gray| {
            let v = |g| View {
                footprint: g,
                lift: g,
            };
            compare(&v(&whole), &v(now), &map(), (0.0, 0.0)).unwrap_or_else(|| panic!())
        };
        // Sitting at the left edge: the middle of the light shifts by 6 camera pixels (96 of
        // the projector's), and no side moved.
        let p = see(&without([40, 45, 62, 100]));
        assert!(p.dx > 4.0, "{p:?}");
        assert_eq!((p.moved, p.answer), (None, Answer::InTheWay), "{p:?}");
        // In the middle, every side still says where it is.
        let p = see(&without([80, 50, 100, 100]));
        assert_eq!((p.moved, p.answer), (Some(false), Answer::Still), "{p:?}");
    }

    #[test]
    fn a_dark_rooms_camera_is_placed_by_what_the_projector_lights() {
        // Pictures on a wall only the projector lights: its black photo shows nothing.
        let photo = |light: [u32; 4], (cx, cy): (u32, u32), plain: bool| {
            Gray::from_fn(200, 120, |x, y| {
                if x < light[0] || x >= light[2] || y < light[1] || y >= light[3] {
                    return 2;
                }
                let (rx, ry) = (x.wrapping_sub(cx), y.wrapping_sub(cy));
                let block = (rx / 9).wrapping_mul(2_654_435_761) ^ (ry / 7).wrapping_mul(40_503);
                let paint = (block.wrapping_mul(2_246_822_519) >> 27) as u8 * 3;
                120 + if plain { 0 } else { paint }
            })
        };
        let dark = Gray::from_fn(200, 120, |_, _| 2);
        let shift = |light: [u32; 4], camera, plain| {
            let scan = photo([40, 20, 160, 100], (0, 0), plain);
            let now = photo(light, camera, plain);
            let of = |white, bounds| Photos {
                white,
                black: &dark,
                bounds: Some(bounds),
            };
            camera_shift(&of(&scan, [40, 20, 160, 100]), &of(&now, light), 20)
        };
        // The projector slid: what hangs on the wall did not.
        let (dx, dy) = shift([48, 20, 168, 100], (0, 0), false).unwrap_or((9.0, 9.0));
        assert!(dx.abs() < 1.0 && dy.abs() < 1.0, "{dx}, {dy}");
        // The camera was nudged: all of it moved.
        let (dx, dy) = shift([46, 23, 166, 103], (6, 3), false).unwrap_or((0.0, 0.0));
        assert!(
            (dx - 6.0).abs() < 1.0 && (dy - 3.0).abs() < 1.0,
            "{dx}, {dy}"
        );
        // A bare wall in the dark tells nothing.
        assert_eq!(shift([48, 20, 168, 100], (0, 0), true), None);
    }

    #[test]
    fn daylight_that_hides_the_pale_wall_is_not_a_move() {
        // At the scan the whole wall lit up, the door darker than the pale paint. By day only
        // the dark door shows the projector's light: a small part of the footprint, inside it.
        let door = |x: u32, y: u32| (70..110).contains(&x) && (30..95).contains(&y);
        let lit = |x: u32, y: u32| (40..160).contains(&x) && (20..100).contains(&y);
        let then_lift = Gray::from_fn(200, 120, |x, y| match (lit(x, y), door(x, y)) {
            (true, true) => 150,
            (true, false) => 60,
            _ => 0,
        });
        let then_fp = rect([40, 20, 160, 100]);
        let day = |dx: u32| {
            Gray::from_fn(200, 120, |x, y| {
                let (x, y) = (x.wrapping_sub(dx), y);
                if door(x, y) {
                    120
                } else if lit(x, y) {
                    4
                } else {
                    0
                }
            })
        };
        let (now_lift, now_fp) = (day(0), rect([70, 30, 110, 95]));
        let then = View {
            footprint: &then_fp,
            lift: &then_lift,
        };
        let p = compare(
            &then,
            &View {
                footprint: &now_fp,
                lift: &now_lift,
            },
            &map(),
            (0.0, 0.0),
        )
        .unwrap_or_else(|| panic!());
        assert!(p.seen < 0.5 && p.inside > 0.99, "{p:?}");
        assert_eq!(p.moved, Some(false), "{p:?}");
        assert_eq!(p.answer, Answer::CannotTell, "by day nothing is moved");
        // The same daylight, the projector knocked 7 px right: the door's light moved with it.
        let (now_lift, now_fp) = (day(7), rect([77, 30, 117, 95]));
        let p = compare(
            &then,
            &View {
                footprint: &now_fp,
                lift: &now_lift,
            },
            &map(),
            (0.0, 0.0),
        )
        .unwrap_or_else(|| panic!());
        assert_eq!(p.moved, Some(true), "{p:?}");
        assert!((p.dx - 7.0).abs() < 1.0, "{p:?}");
    }

    #[test]
    fn both_cameras_shifted_reports_projector_moved() {
        let obs = vec![
            CameraObservation {
                camera_id: "main".into(),
                dx: 6.0,
                dy: 1.0,
                sure: true,
                light_changed: false,
            },
            CameraObservation {
                camera_id: "side".into(),
                dx: 5.5,
                dy: 0.5,
                sure: true,
                light_changed: false,
            },
        ];
        assert_eq!(classify_two_camera_move(&obs), MoveCause::ProjectorMoved);
    }

    #[test]
    fn one_camera_shifted_reports_only_that_camera_moved() {
        let obs = vec![
            CameraObservation {
                camera_id: "main".into(),
                dx: 0.3,
                dy: 0.2,
                sure: true,
                light_changed: false,
            },
            CameraObservation {
                camera_id: "side".into(),
                dx: 8.0,
                dy: -2.0,
                sure: true,
                light_changed: false,
            },
        ];
        assert_eq!(
            classify_two_camera_move(&obs),
            MoveCause::CameraMoved {
                camera_id: "side".into()
            }
        );
    }

    #[test]
    fn no_shift_with_brightness_change_reports_daylight() {
        let obs = vec![
            CameraObservation {
                camera_id: "main".into(),
                dx: 0.1,
                dy: 0.0,
                sure: true,
                light_changed: true,
            },
            CameraObservation {
                camera_id: "side".into(),
                dx: -0.2,
                dy: 0.1,
                sure: true,
                light_changed: true,
            },
        ];
        assert_eq!(classify_two_camera_move(&obs), MoveCause::DaylightChanged);
    }
}
