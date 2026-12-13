//! What one walkaround photo is worth: the camera's picture from where it stands now, laid
//! against the room's scan.
//!
//! A scan maps camera pixels to projector pixels from where the camera stood when it scanned,
//! and from nowhere else. A walkaround spot used to be handed a copy of that map wherever the
//! camera had been carried, or a made-up one when there was no scan, so every spot "saw" the
//! same wall and a seat's viewpoint was the scan's. Here the picture the camera gives now is
//! matched against the scan's own photo ([`shift::estimate`]). Where it matches, the camera is
//! where it scanned or a nudge away, and the spot gets the scan's map slid by that nudge. Where
//! it does not, the spot gets its photo and no map at all, and [`Unplaced`] says why.

use crate::correspondence::Correspondence;
use crate::{shift, Gray};

/// How far, in camera pixels, the camera may have slid from where it scanned and still be
/// matched.
pub const REACH: u32 = 40;

/// Why a spot has no map of the wall.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Unplaced {
    /// The camera has given no picture.
    NoPicture,
    /// The room has not been scanned.
    NoScan,
    /// The camera's picture does not match the scan's photo: it stands somewhere else.
    Moved,
}

impl Unplaced {
    /// One plain sentence for whoever is carrying the camera.
    #[must_use]
    pub const fn says(self) -> &'static str {
        match self {
            Self::NoPicture => {
                "No camera picture yet: choose a camera in Setup and wait for its picture."
            }
            Self::NoScan => {
                "Saved the photo, but the room has no scan yet, so this spot has no map of the \
                 wall. Scan the room with the camera here."
            }
            Self::Moved => {
                "Saved the photo, but the camera is not where it scanned from, so this spot has \
                 no map of the wall. Scan again with the camera here to give it one."
            }
        }
    }
}

/// The scan's pictures a spot is laid against.
#[derive(Debug, Clone, Copy)]
pub struct ScanView<'a> {
    /// The camera's view with the projector white.
    pub white: &'a Gray,
    /// The camera's view with the projector black.
    pub black: &'a Gray,
    /// Camera pixel to projector pixel.
    pub corr: &'a Correspondence,
}

/// One walkaround photo and what is known of the wall from where it was taken.
#[derive(Debug, Clone)]
pub struct SpotSample {
    /// The camera's picture from the spot (empty with no camera picture).
    pub white: Gray,
    /// The room without the projector's light, as seen from the spot: the scan's black photo
    /// slid to match, or with no match a flat picture at the photo's own dark level.
    pub black: Gray,
    /// Camera pixel to projector pixel from the spot. No pixel is valid while `unplaced` is
    /// set.
    pub corr: Correspondence,
    /// Share of the camera's pixels that know their projector pixel.
    pub coverage: f64,
    /// Why the spot has no map, when it has none.
    pub unplaced: Option<Unplaced>,
}

/// A map the size of a `cam_w` by `cam_h` picture that knows nothing.
fn blank(cam_w: u32, cam_h: u32, proj_w: u32, proj_h: u32) -> Correspondence {
    let n = cam_w as usize * cam_h as usize;
    Correspondence {
        cam_w,
        cam_h,
        proj_w,
        proj_h,
        proj: vec![[f32::NAN, f32::NAN]; n],
        confidence: vec![0; n],
        band: Vec::new(),
    }
}

/// The level a tenth of the picture's pixels are no brighter than: the room's own dark.
fn dark_level(picture: &Gray) -> u8 {
    let mut seen = [0usize; 256];
    for &v in &picture.data {
        seen[usize::from(v)] += 1;
    }
    let tenth = picture.data.len().div_ceil(10);
    let mut below = 0;
    for (level, &count) in seen.iter().enumerate() {
        below += count;
        if below >= tenth {
            return level as u8;
        }
    }
    0
}

/// The scan's map and black photo as the camera sees them after sliding `(dx, dy)` pixels:
/// what was at `(x, y)` is now at `(x + dx, y + dy)`.
fn slid(scan: ScanView<'_>, dx: i64, dy: i64) -> (Correspondence, Gray, f64) {
    let (w, h) = (scan.corr.cam_w, scan.corr.cam_h);
    let mut corr = blank(w, h, scan.corr.proj_w, scan.corr.proj_h);
    let mut known = 0usize;
    for y in 0..h {
        for x in 0..w {
            let (from_x, from_y) = (i64::from(x) - dx, i64::from(y) - dy);
            if from_x < 0 || from_y < 0 || from_x >= i64::from(w) || from_y >= i64::from(h) {
                continue;
            }
            let from = from_y as usize * w as usize + from_x as usize;
            let to = y as usize * w as usize + x as usize;
            let p = scan.corr.proj[from];
            if p[0].is_finite() && p[1].is_finite() {
                corr.proj[to] = p;
                corr.confidence[to] = scan.corr.confidence.get(from).copied().unwrap_or(0);
                known += 1;
            }
        }
    }
    let black = Gray::from_fn(scan.black.width, scan.black.height, |x, y| {
        scan.black.at(i64::from(x) - dx, i64::from(y) - dy)
    });
    let coverage = known as f64 / (w as usize * h as usize).max(1) as f64;
    (corr, black, coverage)
}

/// The spot the camera stands on now: its picture `live`, and the wall's map from there if the
/// picture matches the `scan`'s photo to within [`REACH`] pixels.
#[must_use]
pub fn sample(live: Option<&Gray>, scan: Option<ScanView<'_>>) -> SpotSample {
    let (proj_w, proj_h) = scan.map_or((0, 0), |s| (s.corr.proj_w, s.corr.proj_h));
    let Some(live) = live.filter(|g| g.width > 0 && g.height > 0) else {
        return SpotSample {
            white: Gray::new(0, 0),
            black: Gray::new(0, 0),
            corr: blank(0, 0, proj_w, proj_h),
            coverage: 0.0,
            unplaced: Some(Unplaced::NoPicture),
        };
    };
    let matched = scan.and_then(|s| {
        let fits = s.corr.cam_w == live.width && s.corr.cam_h == live.height;
        let found = shift::estimate(s.white, live, REACH).filter(|found| fits && found.sure())?;
        Some((s, found))
    });
    if let Some((scan, found)) = matched {
        let (corr, black, coverage) = slid(scan, found.dx.round() as i64, found.dy.round() as i64);
        return SpotSample {
            white: live.clone(),
            black,
            corr,
            coverage,
            unplaced: None,
        };
    }
    let dark = dark_level(live);
    SpotSample {
        white: live.clone(),
        black: Gray::from_fn(live.width, live.height, |_, _| dark),
        corr: blank(live.width, live.height, proj_w, proj_h),
        coverage: 0.0,
        unplaced: Some(if scan.is_some() {
            Unplaced::Moved
        } else {
            Unplaced::NoScan
        }),
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
mod tests {
    use super::*;
    use lumap_core::geom::Vec2;

    /// A room-like picture: blocks of furniture and some grain, slid by `shift`.
    fn room(w: u32, h: u32, shift: (i64, i64)) -> Gray {
        Gray::from_fn(w, h, |x, y| {
            let (x, y) = (i64::from(x) - shift.0, i64::from(y) - shift.1);
            let block = ((x.div_euclid(37) * 7 + y.div_euclid(29) * 13) % 5) as f64 * 30.0;
            let mut s = (x.wrapping_mul(73_856_093) ^ y.wrapping_mul(19_349_663)) as u64;
            s ^= s >> 13;
            (40.0 + block + (s % 23) as f64).clamp(0.0, 255.0) as u8
        })
    }

    /// A map that sends camera pixel `(x, y)` to projector pixel `(4x, 4y)`, blind in its
    /// first eight columns.
    fn map(w: u32, h: u32) -> Correspondence {
        let mut corr = blank(w, h, w * 4, h * 4);
        for y in 0..h {
            for x in 8..w {
                let i = (y * w + x) as usize;
                corr.proj[i] = [x as f32 * 4.0, y as f32 * 4.0];
                corr.confidence[i] = 200;
            }
        }
        corr
    }

    #[test]
    fn a_camera_where_it_scanned_gets_the_scans_own_map() {
        let (white, black, corr) = (
            room(120, 80, (0, 0)),
            Gray::from_fn(120, 80, |x, _| x as u8),
            map(120, 80),
        );
        let scan = ScanView {
            white: &white,
            black: &black,
            corr: &corr,
        };
        let spot = sample(Some(&white), Some(scan));
        assert_eq!(spot.unplaced, None);
        assert_eq!(spot.white, white);
        assert_eq!(spot.black, black);
        assert_eq!(spot.corr.get(60, 40), Some(Vec2::new(240.0, 160.0)));
        assert_eq!(spot.corr.get(3, 40), None);
        assert!(
            (spot.coverage - 112.0 / 120.0).abs() < 1e-9,
            "{}",
            spot.coverage
        );
        assert_eq!((spot.corr.proj_w, spot.corr.proj_h), (480, 320));
    }

    #[test]
    fn a_nudged_camera_gets_the_map_slid_by_the_nudge() {
        let white = room(120, 80, (0, 0));
        let black = Gray::from_fn(120, 80, |x, _| x as u8);
        let corr = map(120, 80);
        let scan = ScanView {
            white: &white,
            black: &black,
            corr: &corr,
        };
        // Everything the camera saw is now 3 pixels right and 2 down.
        let now = room(120, 80, (3, 2));
        let spot = sample(Some(&now), Some(scan));
        assert_eq!(spot.unplaced, None);
        assert_eq!(spot.white, now);
        // Camera pixel (60, 40) shows what (57, 38) showed: projector (228, 152), give or take
        // the one camera pixel the match is good to.
        let p = spot.corr.get(60, 40).unwrap();
        assert!(
            (p.x - 228.0).abs() <= 4.0 && (p.y - 152.0).abs() <= 4.0,
            "{p:?}"
        );
        let dark = i32::from(spot.black.get(60, 40));
        assert!((dark - 57).abs() <= 1, "{dark}");
        // The pixels slid in from outside the scan's picture know nothing.
        assert_eq!(spot.corr.get(0, 0), None);
        assert!(
            spot.coverage > 0.8 && spot.coverage < 112.0 / 120.0,
            "{}",
            spot.coverage
        );
    }

    #[test]
    fn a_camera_somewhere_else_gets_its_photo_and_no_map() {
        let (white, black, corr) = (room(120, 80, (0, 0)), Gray::new(120, 80), map(120, 80));
        let scan = ScanView {
            white: &white,
            black: &black,
            corr: &corr,
        };
        // A blank wall has nothing to match on; a picture of another size is another camera.
        let blank_wall = Gray::from_fn(120, 80, |_, _| 90);
        let other_size = room(64, 36, (0, 0));
        for now in [&blank_wall, &other_size] {
            let spot = sample(Some(now), Some(scan));
            assert_eq!(spot.unplaced, Some(Unplaced::Moved));
            assert_eq!(&spot.white, now);
            assert_eq!((spot.corr.cam_w, spot.corr.cam_h), (now.width, now.height));
            assert_eq!((spot.corr.proj_w, spot.corr.proj_h), (480, 320));
            assert!(spot.corr.proj.iter().all(|p| p[0].is_nan()));
            assert_eq!(spot.corr.sample(Vec2::new(30.0, 20.0)), None);
            assert_eq!(spot.coverage, 0.0);
        }
    }

    #[test]
    fn with_no_scan_the_dark_of_the_photo_stands_for_the_room_without_light() {
        // A tenth of the picture at 12, the rest at 200.
        let now = Gray::from_fn(100, 10, |x, _| if x < 10 { 12 } else { 200 });
        let spot = sample(Some(&now), None);
        assert_eq!(spot.unplaced, Some(Unplaced::NoScan));
        assert_eq!(spot.white, now);
        assert!(spot.black.data.iter().all(|&v| v == 12));
        assert_eq!((spot.black.width, spot.black.height), (100, 10));
        assert_eq!(spot.corr.get(50, 5), None);
        assert_eq!((spot.corr.proj_w, spot.corr.proj_h), (0, 0));
    }

    #[test]
    fn with_no_picture_there_is_nothing_but_the_reason() {
        for live in [None, Some(&Gray::new(0, 0))] {
            let spot = sample(live, None);
            assert_eq!(spot.unplaced, Some(Unplaced::NoPicture));
            assert_eq!((spot.white.width, spot.white.height), (0, 0));
            assert_eq!(spot.corr.sample(Vec2::new(0.0, 0.0)), None);
            assert_eq!(spot.coverage, 0.0);
        }
        assert_eq!(dark_level(&Gray::new(0, 0)), 0);
        for why in [Unplaced::NoPicture, Unplaced::NoScan, Unplaced::Moved] {
            assert!(why.says().is_ascii() && why.says().ends_with('.'));
        }
        assert_ne!(Unplaced::NoScan.says(), Unplaced::Moved.says());
    }
}
