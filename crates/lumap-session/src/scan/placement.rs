//! Place by light: aiming a new extra camera at what the main camera cannot see.
//!
//! The projector lights, in the signal colour, every one of its pixels the main camera's scan
//! did not reach ([`lumap_vision::merge::unreached_signal_pattern`]). Whoever holds the new
//! camera watches its live picture fill with those patches ([`signal_share`]). When it is
//! placed, a quick check (a drift check, whose coarse stripes every extra camera reads too)
//! gives the new camera's real view, and [`judge`] says what it adds.

use super::store::Coarse;
use lumap_sources::Frame;
use lumap_vision::correspondence::Correspondence;
use lumap_vision::merge::{evaluate_second_camera_addition, PlacementReport};

/// The projector picture for Place by light: the signal colour wherever the main camera's scan
/// `corr` reached nothing, black elsewhere.
#[must_use]
pub fn signal_frame(corr: &Correspondence) -> Frame {
    let pattern = lumap_vision::merge::unreached_signal_pattern(corr);
    Frame {
        width: pattern.width,
        height: pattern.height,
        rgba: pattern.data,
    }
}

/// The share of a camera picture that shows the signal colour (`[215, 255, 63]`): clearly green,
/// leading both blue and red so warm lamps (`[255, 190, 110]`), white walls, grey rooms and black
/// show none of it.
#[must_use]
pub fn signal_share(frame: &Frame) -> f32 {
    let mut lit = 0usize;
    let mut all = 0usize;
    for px in frame.rgba.chunks_exact(4) {
        all += 1;
        let (r, g, b) = (i32::from(px[0]), i32::from(px[1]), i32::from(px[2]));
        if g >= 110 && g - b >= 60 && g >= r && r >= b {
            lit += 1;
        }
    }
    if all == 0 {
        0.0
    } else {
        lit as f32 / all as f32
    }
}

/// What a quick check that landed after the camera was placed says of camera `slot`: what it
/// sees that the main camera's scan `main` does not, and how well the two agree. `None` while
/// no check has landed since `asked`.
#[must_use]
pub fn judge(
    main: &Correspondence,
    check: Option<&Coarse>,
    slot: &str,
    name: &str,
    asked: std::time::Instant,
) -> Option<PlacementReport> {
    let check = check.filter(|c| c.at >= asked)?;
    Some(match check.views.get(slot) {
        Some(view) => evaluate_second_camera_addition(main, &view.corr),
        None => PlacementReport {
            added_coverage_fraction: 0.0,
            median_agreement_px: None,
            agreement: None,
            summary: format!(
                "{name} did not see the projector's stripes in the check. Point it at the lit \
                 patches and try again."
            ),
        },
    })
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::scan::multicam::AuxScanView;
    use lumap_core::project::CameraRole;
    use std::collections::HashMap;
    use std::sync::Arc;
    use std::time::{Duration, Instant};

    /// A map of a 16 by 8 projector that reached only its left half.
    fn left_half() -> Correspondence {
        let (w, h) = (16u32, 8u32);
        let mut proj = vec![[f32::NAN, f32::NAN]; (w * h) as usize];
        for y in 0..h {
            for x in 0..8 {
                proj[(y * w + x) as usize] = [x as f32, y as f32];
            }
        }
        Correspondence {
            cam_w: w,
            cam_h: h,
            proj_w: w,
            proj_h: h,
            proj,
            confidence: vec![200; (w * h) as usize],
            band: Vec::new(),
        }
    }

    #[test]
    fn the_unseen_half_is_lit_in_signal_and_a_camera_that_sees_it_says_so() {
        let frame = signal_frame(&left_half());
        assert_eq!((frame.width, frame.height), (16, 8));
        let at = |x: usize, y: usize| &frame.rgba[(y * 16 + x) * 4..(y * 16 + x) * 4 + 4];
        assert_eq!(at(2, 3), [0, 0, 0, 255]);
        assert_eq!(at(12, 3), [215, 255, 63, 255]);
        // What the projector shows, seen straight on: half of it is signal.
        assert!((signal_share(&frame) - 0.5).abs() < 0.01);
        // A white wall, a grey room and black are no signal.
        for v in [[250, 250, 250, 255], [90, 95, 92, 255], [0, 0, 0, 255]] {
            assert!(signal_share(&Frame::solid(8, 8, v)).abs() < f32::EPSILON);
        }
        assert!(signal_share(&Frame::solid(0, 0, [0; 4])).abs() < f32::EPSILON);
    }

    #[test]
    fn a_check_after_placing_judges_the_new_cameras_real_view() {
        let main = left_half();
        let asked = Instant::now();
        // The new camera's coarse view reaches the whole projector.
        let mut whole = left_half();
        for (i, p) in whole.proj.iter_mut().enumerate() {
            *p = [(i % 16) as f32, (i / 16) as f32];
        }
        let view = AuxScanView {
            camera_id: "side".into(),
            camera_name: "Side".into(),
            role: CameraRole::SecondView,
            map: whole.invert(),
            corr: whole,
            white: lumap_vision::Gray::new(16, 8),
            black: lumap_vision::Gray::new(16, 8),
            stats: crate::scan::leaning_scan("p").stats,
            lag_ms: 300,
        };
        let check = Coarse {
            at: asked + Duration::from_secs(20),
            views: Arc::new(HashMap::from([("side".to_string(), view)])),
        };
        // No check yet, or one from before the camera was placed: nothing to say.
        assert!(judge(&main, None, "side", "Side", asked).is_none());
        let old = Coarse {
            at: asked,
            views: Arc::clone(&check.views),
        };
        assert!(judge(
            &main,
            Some(&old),
            "side",
            "Side",
            asked + Duration::from_secs(1)
        )
        .is_none());
        let report = judge(&main, Some(&check), "side", "Side", asked).unwrap();
        assert!(report.added_coverage_fraction > 0.3, "{report:?}");
        assert!(report.median_agreement_px.is_some(), "{report:?}");
        assert!(
            report.summary.contains("These two looks fit together ("),
            "{report:?}"
        );
        assert!(!report.summary.contains("agrees within"), "{report:?}");
        // A camera the check did not hear from is told to aim again.
        let missed = judge(&main, Some(&check), "sofa", "Sofa cam", asked).unwrap();
        assert!(missed.summary.starts_with("Sofa cam did not see"));
        assert!(missed.added_coverage_fraction.abs() < f64::EPSILON);
        assert_eq!(missed.median_agreement_px, None);
        assert!(missed.agreement.is_none());
    }

    #[test]
    fn too_few_shared_points_reports_no_agreement_number() {
        let main = left_half(); // 16x8, cols 0..8
        let asked = Instant::now();
        // Overlap only cols 6..8 -> 2 * 8 = 16 shared points (< 60).
        let (w, h) = (16u32, 8u32);
        let mut proj = vec![[f32::NAN, f32::NAN]; (w * h) as usize];
        for y in 0..h {
            for x in 6..16 {
                proj[(y * w + x) as usize] = [x as f32, y as f32];
            }
        }
        let sparse = Correspondence {
            cam_w: w,
            cam_h: h,
            proj_w: w,
            proj_h: h,
            proj,
            confidence: vec![200; (w * h) as usize],
            band: Vec::new(),
        };
        let view = AuxScanView {
            camera_id: "side".into(),
            camera_name: "Side".into(),
            role: CameraRole::SecondView,
            map: sparse.invert(),
            corr: sparse,
            white: lumap_vision::Gray::new(w, h),
            black: lumap_vision::Gray::new(w, h),
            stats: crate::scan::leaning_scan("p").stats,
            lag_ms: 300,
        };
        let check = Coarse {
            at: asked + Duration::from_secs(5),
            views: Arc::new(HashMap::from([("side".to_string(), view)])),
        };
        let report = judge(&main, Some(&check), "side", "Side", asked).unwrap();
        assert_eq!(report.median_agreement_px, None);
        assert!(
            report
                .summary
                .contains("The two looks share too little of the wall to compare."),
            "{report:?}"
        );
        assert!(!report.summary.contains("0.0 px"), "{report:?}");
    }

    #[test]
    fn moved_room_refuses_join_and_says_to_scan_again() {
        let (w, h) = (32u32, 32u32);
        let mut main_proj = vec![[f32::NAN, f32::NAN]; (w * h) as usize];
        let mut side_proj = vec![[f32::NAN, f32::NAN]; (w * h) as usize];
        // Bijective nonlinear pixel scramble over 32x32 so neither a homography nor any
        // fundamental matrix fits >= 60% of correspondences.
        for y in 0..h {
            for x in 0..w {
                let i = (y * w + x) as usize;
                main_proj[i] = [x as f32, y as f32];
                let mut k = (i as u32).wrapping_mul(373) & 1023;
                k ^= k >> 5;
                k = k.wrapping_mul(619) & 1023;
                k ^= k >> 4;
                let dx = k % w;
                let dy = k / w;
                side_proj[i] = [dx as f32, dy as f32];
            }
        }
        let main = Correspondence {
            cam_w: w,
            cam_h: h,
            proj_w: w,
            proj_h: h,
            proj: main_proj,
            confidence: vec![200; (w * h) as usize],
            band: Vec::new(),
        };
        let side = Correspondence {
            cam_w: w,
            cam_h: h,
            proj_w: w,
            proj_h: h,
            proj: side_proj,
            confidence: vec![200; (w * h) as usize],
            band: Vec::new(),
        };
        let asked = Instant::now();
        let view = AuxScanView {
            camera_id: "side".into(),
            camera_name: "Side".into(),
            role: CameraRole::SecondView,
            map: side.invert(),
            corr: side,
            white: lumap_vision::Gray::new(w, h),
            black: lumap_vision::Gray::new(w, h),
            stats: crate::scan::leaning_scan("p").stats,
            lag_ms: 300,
        };
        let check = Coarse {
            at: asked + Duration::from_secs(5),
            views: Arc::new(HashMap::from([("side".to_string(), view)])),
        };
        let report = judge(&main, Some(&check), "side", "Side", asked).unwrap();
        assert!(report.added_coverage_fraction.abs() < f64::EPSILON);
        assert_eq!(report.summary, lumap_vision::agreement_check::MOVED_MESSAGE);
        assert_eq!(
            report.agreement.as_ref().and_then(|a| a.action_label),
            Some(lumap_vision::agreement_check::SCAN_AGAIN_LABEL)
        );
    }

    #[test]
    fn signal_share_accepts_signal_lime_and_rejects_warm_lamp() {
        let solid = |rgba: [u8; 4]| Frame::solid(8, 8, rgba);
        assert!((signal_share(&solid([215, 255, 63, 255])) - 1.0).abs() < f32::EPSILON);
        for non_signal in [
            [255, 190, 110, 255], // warm lamp
            [255, 210, 130, 255], // tungsten bulb
            [240, 240, 240, 255], // white wall
            [120, 120, 120, 255], // grey room
            [0, 0, 0, 255],       // black
        ] {
            assert!(
                signal_share(&solid(non_signal)).abs() < f32::EPSILON,
                "false positive for {non_signal:?}"
            );
        }
    }
}
