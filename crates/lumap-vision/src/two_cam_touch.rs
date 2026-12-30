//! Lag-matched two-camera fingertip touch sessions and baseline validation
//! (`fingertip-touch-from-two-cameras`).
//!
//! Reuses [`crate::touch::classify_two_view_hand_touch`], [`SurfacePlane3d`], [`TouchCueTrigger`],
//! and [`TouchState`] without duplicating triangulation:
//! - Refuses empty, zero, negative, or `> 10 m` hand-measured camera distances in plain English.
//! - Matches fingertip sightings from two independent camera streams using each camera's measured
//!   lag (`true_time = received_at - lag_secs`).
//! - Reports the plain-English delay line (`"A touch is seen about 0.5 s later with this camera."`).
//! - Fires a bound cue strictly once on touch-down; holding or hovering never fires again.
//! - Never draws anything on the projector wall.

use crate::depth::CameraPose;
use crate::touch::{
    classify_two_view_hand_touch, SurfacePlane3d, TouchCueTrigger, TouchState,
    DEFAULT_TOUCH_THRESHOLD_M,
};
use lumap_core::geom::Vec2;

/// Minimum allowed hand-measured camera spacing (cm, strictly above zero).
pub const MIN_BASELINE_CM: f64 = 1.0;
/// Maximum allowed hand-measured camera spacing (10 m = 1000 cm).
pub const MAX_BASELINE_CM: f64 = 1000.0;
/// Default maximum true-time difference (seconds) when pairing two cameras' fingertip sightings.
pub const DEFAULT_MAX_SKEW_SECS: f64 = 0.10;
/// Default hover distance threshold (15 cm).
pub const DEFAULT_HOVER_THRESHOLD_M: f64 = 0.15;

/// Shown on a surface card when only one camera sees the wall.
pub const NEEDS_SECOND_CAMERA_MSG: &str = "Needs a second camera";
/// Hover hint under the lens-to-lens distance field.
pub const DISTANCE_HOVER_MSG: &str =
    "Measure with a tape from lens to lens. lumap cannot work this out.";
/// Refusal shown when distance is zero or negative.
pub const DISTANCE_TOO_SMALL_MSG: &str = "Enter a distance greater than 0 cm.";
/// Refusal shown when distance exceeds 10 m.
pub const DISTANCE_TOO_LARGE_MSG: &str = "Enter a distance of 10 m (1000 cm) or less.";
/// Word lit on the card's Try it line when lumap sees a touch.
pub const TOUCHED_TRY_LABEL: &str = "Touched";

/// Validates the owner's tape-measured lens-to-lens distance (cm).
///
/// # Errors
///
/// Returns a plain-English explanation when the field is empty, non-finite, `<= 0`, or `> 1000 cm`.
pub fn validate_camera_distance_cm(raw_cm: Option<f64>) -> Result<f64, &'static str> {
    let Some(cm) = raw_cm else {
        return Err(DISTANCE_HOVER_MSG);
    };
    if !cm.is_finite() || cm <= 0.0 {
        return Err(DISTANCE_TOO_SMALL_MSG);
    }
    if cm > MAX_BASELINE_CM {
        return Err(DISTANCE_TOO_LARGE_MSG);
    }
    if cm < MIN_BASELINE_CM {
        return Err(DISTANCE_TOO_SMALL_MSG);
    }
    Ok(cm)
}

/// Plain-English accessible label for a surface's **When touched** picker.
#[must_use]
pub fn when_touched_label(surface_name: &str) -> String {
    format!("When touched, for {surface_name}")
}

/// Plain-English note stating how late a touch is seen due to camera lag.
#[must_use]
pub fn touch_delay_note(lag_a_secs: f64, lag_b_secs: f64) -> String {
    let a = if lag_a_secs.is_finite() {
        lag_a_secs.max(0.0)
    } else {
        0.0
    };
    let b = if lag_b_secs.is_finite() {
        lag_b_secs.max(0.0)
    } else {
        0.0
    };
    let worst = a.max(b);
    format!("A touch is seen about {worst:.1} s later with this camera.")
}

/// One fingertip detection tagged with the host timestamp when the frame arrived.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct TimedTipSample {
    /// Host time (seconds) when the frame was received.
    pub received_at_secs: f64,
    /// Detected fingertip position in camera pixels.
    pub tip_px: Vec2,
}

impl TimedTipSample {
    /// Estimated real-world capture time after subtracting this camera's measured lag.
    #[must_use]
    pub fn true_time_secs(self, lag_secs: f64) -> f64 {
        let lag = if lag_secs.is_finite() {
            lag_secs.max(0.0)
        } else {
            0.0
        };
        self.received_at_secs - lag
    }
}

/// Matched pair of fingertip detections from cameras A and B sharing one true moment.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct MatchedTipPair {
    /// Fingertip in camera A pixels.
    pub tip_a: Vec2,
    /// Fingertip in camera B pixels.
    pub tip_b: Vec2,
    /// Absolute true-time difference (seconds).
    pub skew_secs: f64,
}

/// Picks the closest lag-adjusted fingertip pair within `max_skew_secs`.
#[must_use]
pub fn match_tip_pair(
    samples_a: &[TimedTipSample],
    lag_a_secs: f64,
    samples_b: &[TimedTipSample],
    lag_b_secs: f64,
    max_skew_secs: f64,
) -> Option<MatchedTipPair> {
    if !max_skew_secs.is_finite() || max_skew_secs < 0.0 {
        return None;
    }
    let mut best: Option<MatchedTipPair> = None;
    for a in samples_a {
        if !a.received_at_secs.is_finite() || !a.tip_px.is_finite() {
            continue;
        }
        let ta = a.true_time_secs(lag_a_secs);
        for b in samples_b {
            if !b.received_at_secs.is_finite() || !b.tip_px.is_finite() {
                continue;
            }
            let skew = (ta - b.true_time_secs(lag_b_secs)).abs();
            if skew > max_skew_secs {
                continue;
            }
            let replace = best.is_none_or(|prev| skew < prev.skew_secs);
            if replace {
                best = Some(MatchedTipPair {
                    tip_a: a.tip_px,
                    tip_b: b.tip_px,
                    skew_secs: skew,
                });
            }
        }
    }
    best
}

/// Outcome returned after evaluating one pair of camera streams against a surface.
#[derive(Debug, Clone, PartialEq)]
pub struct TwoCamTouchOutcome {
    /// Classified touch/hover/away state.
    pub state: TouchState,
    /// Cue id fired strictly on the rising edge of contact (`None` while held or hovering).
    pub fired_cue: Option<String>,
    /// Label lit on the card's Try it line during contact.
    pub try_it_label: Option<&'static str>,
    /// Plain-English delay notice based on the slower camera's measured lag.
    pub delay_note: String,
    /// Always `false`: touch diagnostics never draw on the projector wall.
    pub show_on_wall: bool,
}

/// Stateful edge-triggered touch detector tying two lag-matched cameras to one surface cue.
#[derive(Debug, Clone, PartialEq)]
pub struct TwoCamTouchSession {
    surface: SurfacePlane3d,
    trigger: TouchCueTrigger,
    touch_threshold_m: f64,
    hover_threshold_m: f64,
    max_skew_secs: f64,
}

impl TwoCamTouchSession {
    /// Creates a new touch session bound to `surface_id` and `cue_id`.
    #[must_use]
    pub fn new(surface_id: &str, cue_id: &str, surface: SurfacePlane3d) -> Self {
        Self {
            surface,
            trigger: TouchCueTrigger {
                surface_id: surface_id.to_string(),
                cue_id: cue_id.to_string(),
                engaged: false,
            },
            touch_threshold_m: DEFAULT_TOUCH_THRESHOLD_M,
            hover_threshold_m: DEFAULT_HOVER_THRESHOLD_M,
            max_skew_secs: DEFAULT_MAX_SKEW_SECS,
        }
    }

    /// Evaluates lag-matched samples from both cameras and returns any rising-edge cue fire.
    pub fn evaluate_streams(
        &mut self,
        cam_a: &CameraPose,
        lag_a_secs: f64,
        samples_a: &[TimedTipSample],
        cam_b: &CameraPose,
        lag_b_secs: f64,
        samples_b: &[TimedTipSample],
    ) -> Option<TwoCamTouchOutcome> {
        let pair = match_tip_pair(
            samples_a,
            lag_a_secs,
            samples_b,
            lag_b_secs,
            self.max_skew_secs,
        )?;
        let state = classify_two_view_hand_touch(
            cam_a,
            pair.tip_a,
            cam_b,
            pair.tip_b,
            &self.surface,
            self.touch_threshold_m,
            self.hover_threshold_m,
        )?;
        let fired_cue = self.trigger.update(state).map(str::to_string);
        let try_it_label = matches!(state, TouchState::Touch { .. }).then_some(TOUCHED_TRY_LABEL);
        Some(TwoCamTouchOutcome {
            state,
            fired_cue,
            try_it_label,
            delay_note: touch_delay_note(lag_a_secs, lag_b_secs),
            show_on_wall: false,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn cam_at(origin: [f64; 3]) -> CameraPose {
        CameraPose {
            origin,
            right: [1.0, 0.0, 0.0],
            down: [0.0, 1.0, 0.0],
            forward: [0.0, 0.0, 1.0],
            fx: 100.0,
            fy: 100.0,
            cx: 50.0,
            cy: 50.0,
            lens: None,
        }
    }

    /// Projects a world point `[x, y, z]` into our simple pinhole camera (looking along `+z`).
    fn project(cam: &CameraPose, pt: [f64; 3]) -> Vec2 {
        let dx = pt[0] - cam.origin[0];
        let dy = pt[1] - cam.origin[1];
        let dz = pt[2] - cam.origin[2];
        Vec2::new(cam.cx + cam.fx * dx / dz, cam.cy + cam.fy * dy / dz)
    }

    fn wall_at_z_one() -> SurfacePlane3d {
        SurfacePlane3d {
            origin: [-0.5, -0.5, 1.0],
            normal: [0.0, 0.0, -1.0],
            u_axis: [1.0, 0.0, 0.0],
            v_axis: [0.0, 1.0, 0.0],
            width_m: 1.0,
            height_m: 1.0,
        }
    }

    #[test]
    fn baseline_validation_rejects_empty_zero_negative_and_over_ten_meters() {
        assert_eq!(validate_camera_distance_cm(None), Err(DISTANCE_HOVER_MSG));
        assert_eq!(
            validate_camera_distance_cm(Some(0.0)),
            Err(DISTANCE_TOO_SMALL_MSG)
        );
        assert_eq!(
            validate_camera_distance_cm(Some(-20.0)),
            Err(DISTANCE_TOO_SMALL_MSG)
        );
        assert_eq!(
            validate_camera_distance_cm(Some(1001.0)),
            Err(DISTANCE_TOO_LARGE_MSG)
        );
        assert_eq!(validate_camera_distance_cm(Some(45.0)), Ok(45.0));
    }

    #[test]
    fn lag_matcher_pairs_same_true_moment_even_with_half_second_phone_lag() {
        let sa = [TimedTipSample {
            received_at_secs: 10.10,
            tip_px: Vec2::new(10.0, 20.0),
        }];
        let sb = [
            TimedTipSample {
                received_at_secs: 10.00,
                tip_px: Vec2::new(0.0, 0.0),
            },
            TimedTipSample {
                received_at_secs: 10.50,
                tip_px: Vec2::new(30.0, 40.0),
            },
        ];
        let matched = match_tip_pair(&sa, 0.10, &sb, 0.50, 0.05);
        let Some(pair) = matched else {
            panic!("expected lag-matched pair");
        };
        assert_eq!(pair.tip_b, Vec2::new(30.0, 40.0));
        assert!(pair.skew_secs < 1e-6);
        assert_eq!(
            touch_delay_note(0.10, 0.50),
            "A touch is seen about 0.5 s later with this camera."
        );
    }

    #[test]
    fn touch_fires_once_hold_does_not_repeat_and_hover_does_nothing() {
        let cam_a = cam_at([-0.2, 0.0, 0.0]);
        let cam_b = cam_at([0.2, 0.0, 0.0]);
        let mut session = TwoCamTouchSession::new("box", "cue-pop", wall_at_z_one());

        // Hover 10 cm in front of the wall -> does nothing.
        let hover_pt = [0.0, 0.0, 0.90];
        let hover_a = [TimedTipSample {
            received_at_secs: 1.1,
            tip_px: project(&cam_a, hover_pt),
        }];
        let hover_b = [TimedTipSample {
            received_at_secs: 1.5,
            tip_px: project(&cam_b, hover_pt),
        }];
        let Some(h) = session.evaluate_streams(&cam_a, 0.1, &hover_a, &cam_b, 0.5, &hover_b) else {
            panic!("expected hover classification");
        };
        assert!(matches!(h.state, TouchState::Hover { .. }));
        assert!(h.fired_cue.is_none());
        assert!(h.try_it_label.is_none());
        assert!(!h.show_on_wall);

        // Touch on the wall -> fires once.
        let touch_pt = [0.0, 0.0, 1.0];
        let touch_a = [TimedTipSample {
            received_at_secs: 2.1,
            tip_px: project(&cam_a, touch_pt),
        }];
        let touch_b = [TimedTipSample {
            received_at_secs: 2.5,
            tip_px: project(&cam_b, touch_pt),
        }];
        let Some(t1) = session.evaluate_streams(&cam_a, 0.1, &touch_a, &cam_b, 0.5, &touch_b)
        else {
            panic!("expected touch classification");
        };
        assert!(matches!(t1.state, TouchState::Touch { .. }));
        assert_eq!(t1.fired_cue.as_deref(), Some("cue-pop"));
        assert_eq!(t1.try_it_label, Some(TOUCHED_TRY_LABEL));

        // Holding finger on the wall -> does not repeat.
        let Some(t2) = session.evaluate_streams(&cam_a, 0.1, &touch_a, &cam_b, 0.5, &touch_b)
        else {
            panic!("expected held touch classification");
        };
        assert!(t2.fired_cue.is_none());
    }

    #[test]
    fn all_copy_has_no_em_dashes() {
        for s in [
            NEEDS_SECOND_CAMERA_MSG,
            DISTANCE_HOVER_MSG,
            DISTANCE_TOO_SMALL_MSG,
            DISTANCE_TOO_LARGE_MSG,
            TOUCHED_TRY_LABEL,
        ] {
            assert!(!s.contains('\u{2014}'));
        }
    }
}
