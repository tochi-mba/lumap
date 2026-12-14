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

/// The share of a camera picture that shows the signal colour: clearly green, far more than
/// blue. A white wall, a grey room and black show none of it.
#[must_use]
pub fn signal_share(frame: &Frame) -> f32 {
    let mut lit = 0usize;
    let mut all = 0usize;
    for px in frame.rgba.chunks_exact(4) {
        all += 1;
        let (r, g, b) = (i32::from(px[0]), i32::from(px[1]), i32::from(px[2]));
        if g >= 110 && g - b >= 60 && r >= b {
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
            median_agreement_px: 0.0,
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
        // A camera the check did not hear from is told to aim again.
        let missed = judge(&main, Some(&check), "sofa", "Sofa cam", asked).unwrap();
        assert!(missed.summary.starts_with("Sofa cam did not see"));
        assert!(missed.added_coverage_fraction.abs() < f64::EPSILON);
    }
}
