//! Pure-Rust face-following geometry, prediction, always-on eye patches, and D1 safety caps
//! (`face-follow-a-face-with-light`).
//!
//! Privacy invariant: **zero persistence**. None of the types here implement `Serialize` or
//! `Deserialize`; face poses exist strictly in memory on this computer and are never written to
//! show files, logs, or flight recorders.
//!
//! D1 safety invariants:
//! - Eye patches are **always on** and cover both eyes on every frame (no switch to disable).
//! - Guard-camera loss stops face following immediately and requests a 30 % dimmed wall + card.
//! - Blackout (`B`) kills output immediately.
//! - Skin brightness defaults to `1/3` (stepped raise capped below full white).
//! - Sharp brightening steps never exceed `3` in any `1.0 s` window.
//! - Lost faces fade out smoothly over [`LOST_FADE_SECS`] (0.5 s) and auto-stop after
//!   [`AUTO_STOP_NO_FACE_SECS`] (10 s).

use std::f32::consts::PI;

/// Average adult inter-cheek face width (metres) for single-camera distance estimation.
pub const AVG_FACE_WIDTH_M: f32 = 0.15;
/// Minimum clamped face distance from the camera (metres).
pub const MIN_FACE_DIST_M: f32 = 0.35;
/// Maximum clamped face distance from the camera (metres).
pub const MAX_FACE_DIST_M: f32 = 6.0;
/// Prediction lead time (seconds) compensating webcam + projector lag.
pub const PREDICT_AHEAD_SECS: f32 = 0.10;
/// Smooth fade-out duration (seconds) after losing sight of the face.
pub const LOST_FADE_SECS: f32 = 0.50;
/// Auto-stop duration (seconds) when no face is seen.
pub const AUTO_STOP_NO_FACE_SECS: f32 = 10.0;
/// Default skin brightness cap (`1/3`, never full white).
pub const DEFAULT_SKIN_CAP: f32 = 1.0 / 3.0;
/// Step increment when the person explicitly chooses a brighter face look.
pub const SKIN_CAP_STEP: f32 = 0.08;
/// Hard ceiling even after repeated brighter steps.
pub const MAX_SKIN_CAP: f32 = 0.60;
/// Wall brightness level (30 %) requested immediately when the guard camera is lost.
pub const GUARD_LOST_WALL_LEVEL: f32 = 0.30;
/// Maximum sharp brightening transitions allowed in any 1.0 s window.
pub const MAX_FLASH_STEPS_PER_SEC: usize = 3;
/// Minimum brightness jump treated as a sharp transition by the 3-Hz guard.
pub const SHARP_STEP_THRESHOLD: f32 = 0.20;
/// Minimum soft feather margin (pixels) around each eye-patch core.
pub const MIN_EYE_SOFT_MARGIN_PX: f32 = 6.0;

/// Camera-pill wording while face following is active.
pub const PILL_FOLLOWING_LABEL: &str = "Following a face";
/// Failure sentence when no face is detected.
pub const NO_FACE_MSG: &str = "I cannot see a face. Step into the light and look at the camera.";
/// Failure sentence when two faces are in view.
pub const TWO_FACES_MSG: &str = "I see two faces. Raise a hand to be the one.";
/// Failure sentence when the frame is too dark.
pub const TOO_DARK_MSG: &str = "It is too dark to see you. Turn on a lamp behind the projector.";
/// Failure sentence when the person stands too far away.
pub const TOO_FAR_MSG: &str = "You are too far. Come two steps closer.";
/// Card notice shown when the guard camera is lost and face following stops immediately.
pub const GUARD_LOST_CARD_MSG: &str =
    "Guard camera lost. Face following stopped and the wall dimmed to 30 %.";
/// First setup step wording.
pub const STEP_1_PROMPT: &str = "Stand about two steps from the wall and look at the camera.";
/// Second setup step wording.
pub const STEP_2_PROMPT: &str = "Is the dot on your nose?";
/// Third setup step wording.
pub const STEP_3_PROMPT: &str = "Turn your head slowly. Does it stay?";
/// Privacy statement shown at the top of the docs/page.
pub const PRIVACY_SENTENCE: &str =
    "Faces are read on this computer only and are never saved or sent.";

/// Head orientation angles in radians (strictly in-memory).
#[derive(Debug, Clone, Copy, PartialEq, Default)]
pub struct HeadTurn {
    /// Left/right turn in radians.
    pub yaw_rad: f32,
    /// Up/down tilt in radians.
    pub pitch_rad: f32,
    /// Sideways tilt in radians.
    pub roll_rad: f32,
}

/// Runtime-only face geometry model (never serialized or logged).
#[derive(Debug, Clone, PartialEq)]
pub struct FacePose {
    /// Face contour outline points `[x, y]` in camera/room pixels.
    pub outline: Vec<[f32; 2]>,
    /// Left eye centre `[x, y]`.
    pub left_eye: [f32; 2],
    /// Right eye centre `[x, y]`.
    pub right_eye: [f32; 2],
    /// Left brow endpoints `[inner, outer]`.
    pub left_brow: [[f32; 2]; 2],
    /// Right brow endpoints `[inner, outer]`.
    pub right_brow: [[f32; 2]; 2],
    /// Nose tip `[x, y]`.
    pub nose_tip: [f32; 2],
    /// Left mouth corner `[x, y]`.
    pub mouth_left: [f32; 2],
    /// Right mouth corner `[x, y]`.
    pub mouth_right: [f32; 2],
    /// Head orientation.
    pub turn: HeadTurn,
    /// Apparent face width in pixels.
    pub face_width_px: f32,
    /// Tracker confidence (`0.0..=1.0`).
    pub confidence: f32,
}

impl FacePose {
    /// Distance in pixels between the two eye centres.
    #[must_use]
    pub fn inter_ocular_px(&self) -> f32 {
        let dx = self.right_eye[0] - self.left_eye[0];
        let dy = self.right_eye[1] - self.left_eye[1];
        dx.hypot(dy).max(1.0)
    }

    /// Shifts every point of this pose by `(dx, dy)`.
    #[must_use]
    pub fn shifted(&self, dx: f32, dy: f32) -> Self {
        let sh = |p: [f32; 2]| [p[0] + dx, p[1] + dy];
        Self {
            outline: self.outline.iter().map(|&p| sh(p)).collect(),
            left_eye: sh(self.left_eye),
            right_eye: sh(self.right_eye),
            left_brow: [sh(self.left_brow[0]), sh(self.left_brow[1])],
            right_brow: [sh(self.right_brow[0]), sh(self.right_brow[1])],
            nose_tip: sh(self.nose_tip),
            mouth_left: sh(self.mouth_left),
            mouth_right: sh(self.mouth_right),
            turn: self.turn,
            face_width_px: self.face_width_px,
            confidence: self.confidence,
        }
    }
}

/// Estimates face distance in metres using stereo parallax when available, else face width,
/// plus the user's manual nearer/further nudge.
#[must_use]
pub fn estimate_distance_m(
    face_width_px: f32,
    focal_px: f32,
    stereo_distance_m: Option<f32>,
    nudge_m: f32,
) -> Option<f32> {
    let base = if let Some(d) = stereo_distance_m.filter(|v| v.is_finite() && *v > 0.1) {
        d
    } else if face_width_px.is_finite()
        && face_width_px > 2.0
        && focal_px.is_finite()
        && focal_px > 1.0
    {
        AVG_FACE_WIDTH_M * focal_px / face_width_px
    } else {
        return None;
    };
    let clean_nudge = if nudge_m.is_finite() { nudge_m } else { 0.0 };
    Some((base + clean_nudge).clamp(MIN_FACE_DIST_M, MAX_FACE_DIST_M))
}

/// Soft dark ellipse covering one eye (always on; cannot be disabled).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EyePatch {
    /// Eye centre `[x, y]`.
    pub center: [f32; 2],
    /// Core dark horizontal radius (pixels, light multiplier = `0.0`).
    pub radius_x: f32,
    /// Core dark vertical radius (pixels, light multiplier = `0.0`).
    pub radius_y: f32,
    /// Smooth feather width outside the core (pixels).
    pub soft_margin_px: f32,
}

impl EyePatch {
    /// Light multiplier at pixel `p` (`0.0` everywhere inside the eye core, smooth cosine to `1.0`).
    #[must_use]
    pub fn light_multiplier(&self, p: [f32; 2]) -> f32 {
        let dx = p[0] - self.center[0];
        let dy = p[1] - self.center[1];
        let norm_core = (dx / self.radius_x.max(1.0)).hypot(dy / self.radius_y.max(1.0));
        if norm_core <= 1.0 {
            return 0.0;
        }
        let norm_outer = (dx / (self.radius_x + self.soft_margin_px).max(1.0))
            .hypot(dy / (self.radius_y + self.soft_margin_px).max(1.0));
        if norm_outer >= 1.0 {
            return 1.0;
        }
        let t = ((norm_core - 1.0) / ((norm_core / norm_outer.max(1e-6)) - 1.0).max(1e-6))
            .clamp(0.0, 1.0);
        0.5 - 0.5 * (PI * t).cos()
    }
}

/// Mandatory eye-patch pair covering both eyes on every single frame.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct EyePatchPair {
    /// Soft dark patch covering the left eye.
    pub left: EyePatch,
    /// Soft dark patch covering the right eye.
    pub right: EyePatch,
}

impl EyePatchPair {
    /// Builds generous always-on eye patches sized from `face`'s inter-ocular distance and speed.
    #[must_use]
    pub fn for_face(face: &FacePose, speed_px_per_sec: f32) -> Self {
        let iod = face.inter_ocular_px();
        let speed_pad = if speed_px_per_sec.is_finite() {
            (speed_px_per_sec * 0.015).clamp(0.0, 18.0)
        } else {
            0.0
        };
        let rx = (iod * 0.24).max(8.0) + speed_pad;
        let ry = (iod * 0.16).max(6.0) + speed_pad * 0.7;
        let margin = (iod * 0.14).max(MIN_EYE_SOFT_MARGIN_PX);
        Self {
            left: EyePatch {
                center: face.left_eye,
                radius_x: rx,
                radius_y: ry,
                soft_margin_px: margin,
            },
            right: EyePatch {
                center: face.right_eye,
                radius_x: rx,
                radius_y: ry,
                soft_margin_px: margin,
            },
        }
    }

    /// Combined light multiplier (`0.0` if inside either eye core).
    #[must_use]
    pub fn light_multiplier(&self, p: [f32; 2]) -> f32 {
        self.left
            .light_multiplier(p)
            .min(self.right.light_multiplier(p))
    }
}

/// Reasons face following cannot track right now.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FaceIssue {
    /// No face found in view.
    NoFace,
    /// More than one face in view without a hand raised to choose.
    TwoFaces,
    /// Camera image too dark.
    TooDark,
    /// Person stands too far away.
    TooFar,
    /// Guard camera stream was lost (stops face following at once!).
    GuardCameraLost,
}

impl FaceIssue {
    /// Exact plain-English sentence naming the problem and next step.
    #[must_use]
    pub const fn message(self) -> &'static str {
        match self {
            Self::NoFace => NO_FACE_MSG,
            Self::TwoFaces => TWO_FACES_MSG,
            Self::TooDark => TOO_DARK_MSG,
            Self::TooFar => TOO_FAR_MSG,
            Self::GuardCameraLost => GUARD_LOST_CARD_MSG,
        }
    }
}

/// Per-frame output returned by [`FaceFollowTracker::step`].
#[derive(Debug, Clone, PartialEq)]
pub struct FaceFollowOutput {
    /// Whether face following remains active.
    pub active: bool,
    /// Predicted, smoothed face pose with mandatory eye patches (if visible/fading).
    pub pose: Option<FacePose>,
    /// Mandatory always-on eye patches whenever `pose` is `Some` (no disable switch exists).
    pub eye_patches: Option<EyePatchPair>,
    /// Output brightness multiplier (`0.0..=skin_cap`, filtered by the 3-Hz guard).
    pub brightness: f32,
    /// Wall fallback level (`Some(0.30)`) when guard camera loss stopped face following.
    pub wall_fallback_level: Option<f32>,
    /// Camera-pill label (`Some("Following a face")` while active).
    pub pill_label: Option<&'static str>,
    /// Failure/status notice if stopped or waiting.
    pub issue: Option<FaceIssue>,
}

/// Runtime inputs for one face-follow step.
#[derive(Debug, Clone)]
pub struct FaceStepInput {
    /// Latest detected pose, if one face was chosen cleanly.
    pub detected: Option<FacePose>,
    /// True when the guard camera stream is healthy (false stops immediately!).
    pub guard_camera_ok: bool,
    /// True when blackout (`B`) is active (kills output immediately!).
    pub blackout: bool,
    /// Optional non-tracking issue reported by the detector.
    pub detector_issue: Option<FaceIssue>,
    /// Timestamp in seconds.
    pub now_secs: f64,
    /// Elapsed seconds since previous step.
    pub dt_secs: f32,
}

/// Stateful face-follow predictor, smoother, fade-out, auto-stop, and D1 safety controller.
#[derive(Debug, Clone)]
pub struct FaceFollowTracker {
    active: bool,
    skin_cap: f32,
    last_pose: Option<FacePose>,
    velocity_px: [f32; 2],
    last_seen_secs: Option<f64>,
    lost_elapsed_secs: f32,
    fade: f32,
    last_brightness: f32,
    bright_step_times: Vec<f64>,
}

impl Default for FaceFollowTracker {
    fn default() -> Self {
        Self::new()
    }
}

impl FaceFollowTracker {
    /// Creates an inactive tracker with safe defaults (`skin_cap = 1/3`).
    #[must_use]
    pub fn new() -> Self {
        Self {
            active: false,
            skin_cap: DEFAULT_SKIN_CAP,
            last_pose: None,
            velocity_px: [0.0, 0.0],
            last_seen_secs: None,
            lost_elapsed_secs: 0.0,
            fade: 0.0,
            last_brightness: 0.0,
            bright_step_times: Vec::new(),
        }
    }

    /// Starts face following (only called explicitly by a person).
    pub fn start(&mut self) {
        self.active = true;
        self.lost_elapsed_secs = 0.0;
    }

    /// Stops face following immediately (Esc / pill Stop).
    pub fn stop(&mut self) {
        self.active = false;
        self.fade = 0.0;
        self.last_brightness = 0.0;
        self.last_pose = None;
        self.velocity_px = [0.0, 0.0];
        self.last_seen_secs = None;
    }

    /// Raises skin brightness cap by one safe step, never exceeding [`MAX_SKIN_CAP`].
    pub fn raise_skin_cap_step(&mut self) -> f32 {
        self.skin_cap = (self.skin_cap + SKIN_CAP_STEP).min(MAX_SKIN_CAP);
        self.skin_cap
    }

    /// Current skin brightness cap.
    #[must_use]
    pub const fn skin_cap(&self) -> f32 {
        self.skin_cap
    }

    fn apply_flash_guard(&mut self, target: f32, now_secs: f64) -> f32 {
        if now_secs.is_finite() {
            self.bright_step_times
                .retain(|&t| now_secs >= t && now_secs - t < 1.0);
        }
        let clean = target.clamp(0.0, self.skin_cap);
        let diff = clean - self.last_brightness;
        if diff <= 0.0 {
            if -diff >= SHARP_STEP_THRESHOLD && now_secs.is_finite() {
                self.bright_step_times.push(now_secs);
            }
            self.last_brightness = clean;
            return clean;
        }
        if diff >= SHARP_STEP_THRESHOLD && self.bright_step_times.len() >= MAX_FLASH_STEPS_PER_SEC {
            return self.last_brightness;
        }
        if diff >= SHARP_STEP_THRESHOLD && now_secs.is_finite() {
            self.bright_step_times.push(now_secs);
        }
        self.last_brightness = clean;
        clean
    }

    fn step_detected(&mut self, det: &FacePose, now_secs: f64) -> FaceFollowOutput {
        self.lost_elapsed_secs = 0.0;
        self.fade = 1.0;
        if let (Some(prev), Some(prev_t)) = (&self.last_pose, self.last_seen_secs) {
            let elapsed = (now_secs - prev_t).max(0.005);
            if elapsed < 0.5 {
                let el_f = secs_to_f32(elapsed);
                let vx = (det.nose_tip[0] - prev.nose_tip[0]) / el_f;
                let vy = (det.nose_tip[1] - prev.nose_tip[1]) / el_f;
                self.velocity_px = [
                    self.velocity_px[0] * 0.35 + vx * 0.65,
                    self.velocity_px[1] * 0.35 + vy * 0.65,
                ];
            }
        }
        let predicted = det.shifted(
            self.velocity_px[0] * PREDICT_AHEAD_SECS,
            self.velocity_px[1] * PREDICT_AHEAD_SECS,
        );
        let speed = self.velocity_px[0].hypot(self.velocity_px[1]);
        let patches = EyePatchPair::for_face(&predicted, speed);
        let brightness = self.apply_flash_guard(self.skin_cap * self.fade, now_secs);
        self.last_pose = Some(det.clone());
        self.last_seen_secs = Some(now_secs);
        FaceFollowOutput {
            active: true,
            pose: Some(predicted),
            eye_patches: Some(patches),
            brightness,
            wall_fallback_level: None,
            pill_label: Some(PILL_FOLLOWING_LABEL),
            issue: None,
        }
    }

    fn step_lost(
        &mut self,
        dt: f32,
        now_secs: f64,
        detector_issue: Option<FaceIssue>,
    ) -> FaceFollowOutput {
        self.lost_elapsed_secs += dt;
        if self.lost_elapsed_secs >= AUTO_STOP_NO_FACE_SECS {
            self.stop();
            return FaceFollowOutput {
                active: false,
                pose: None,
                eye_patches: None,
                brightness: 0.0,
                wall_fallback_level: None,
                pill_label: None,
                issue: detector_issue.or(Some(FaceIssue::NoFace)),
            };
        }
        self.fade = (1.0 - self.lost_elapsed_secs / LOST_FADE_SECS).clamp(0.0, 1.0);
        let speed = self.velocity_px[0].hypot(self.velocity_px[1]);
        let held_pose = self.last_pose.clone();
        let patches = held_pose.as_ref().map(|p| EyePatchPair::for_face(p, speed));
        let brightness = self.apply_flash_guard(self.skin_cap * self.fade, now_secs);
        FaceFollowOutput {
            active: true,
            pose: held_pose,
            eye_patches: patches,
            brightness,
            wall_fallback_level: None,
            pill_label: Some(PILL_FOLLOWING_LABEL),
            issue: detector_issue.or(Some(FaceIssue::NoFace)),
        }
    }

    /// Steps prediction, smoothing, eye-patch generation, and all D1 safety checks.
    pub fn step(&mut self, input: &FaceStepInput) -> FaceFollowOutput {
        if input.blackout {
            self.last_brightness = 0.0;
            return FaceFollowOutput {
                active: self.active,
                pose: None,
                eye_patches: None,
                brightness: 0.0,
                wall_fallback_level: None,
                pill_label: self.active.then_some(PILL_FOLLOWING_LABEL),
                issue: None,
            };
        }
        if !input.guard_camera_ok {
            self.stop();
            return FaceFollowOutput {
                active: false,
                pose: None,
                eye_patches: None,
                brightness: 0.0,
                wall_fallback_level: Some(GUARD_LOST_WALL_LEVEL),
                pill_label: None,
                issue: Some(FaceIssue::GuardCameraLost),
            };
        }
        if !self.active {
            return FaceFollowOutput {
                active: false,
                pose: None,
                eye_patches: None,
                brightness: 0.0,
                wall_fallback_level: None,
                pill_label: None,
                issue: None,
            };
        }
        if let Some(det) = &input.detected {
            return self.step_detected(det, input.now_secs);
        }
        let dt = if input.dt_secs.is_finite() {
            input.dt_secs.clamp(0.0, 0.5)
        } else {
            0.0
        };
        self.step_lost(dt, input.now_secs, input.detector_issue)
    }
}

#[allow(clippy::cast_possible_truncation)]
fn secs_to_f32(elapsed: f64) -> f32 {
    elapsed.clamp(0.005, 1.0) as f32
}

#[cfg(test)]
mod tests {
    use super::*;

    fn synthetic_face(cx: f32, cy: f32) -> FacePose {
        FacePose {
            outline: vec![
                [cx - 30.0, cy - 40.0],
                [cx + 30.0, cy - 40.0],
                [cx + 30.0, cy + 40.0],
                [cx - 30.0, cy + 40.0],
            ],
            left_eye: [cx - 14.0, cy - 10.0],
            right_eye: [cx + 14.0, cy - 10.0],
            left_brow: [[cx - 22.0, cy - 18.0], [cx - 6.0, cy - 18.0]],
            right_brow: [[cx + 6.0, cy - 18.0], [cx + 22.0, cy - 18.0]],
            nose_tip: [cx, cy + 4.0],
            mouth_left: [cx - 12.0, cy + 20.0],
            mouth_right: [cx + 12.0, cy + 20.0],
            turn: HeadTurn::default(),
            face_width_px: 60.0,
            confidence: 0.95,
        }
    }

    #[test]
    fn predicts_within_two_cm_and_covers_both_eyes_every_frame() {
        let mut tracker = FaceFollowTracker::new();
        tracker.start();
        // Walking-pace head move: 15 cm/s -> 60 px/s at 4 px/cm.
        let px_per_cm = 4.0_f32;
        let speed_px = 60.0_f32;
        let dt = 0.033_f32;
        for step_idx in 0..12 {
            let t = f64::from(step_idx) * f64::from(dt);
            let cam_cx = 100.0 + speed_px * t as f32;
            let face = synthetic_face(cam_cx, 100.0);
            let out = tracker.step(&FaceStepInput {
                detected: Some(face),
                guard_camera_ok: true,
                blackout: false,
                detector_issue: None,
                now_secs: t,
                dt_secs: dt,
            });
            let Some(pose) = out.pose else {
                panic!("expected predicted pose");
            };
            let Some(patches) = out.eye_patches else {
                panic!("eye patches must always exist");
            };
            assert!(patches.light_multiplier(pose.left_eye).abs() < 1e-6);
            assert!(patches.light_multiplier(pose.right_eye).abs() < 1e-6);
            assert!(out.brightness <= DEFAULT_SKIN_CAP + 1e-6);
            assert_eq!(out.pill_label, Some(PILL_FOLLOWING_LABEL));

            if step_idx >= 6 {
                let true_projected_x = cam_cx + speed_px * PREDICT_AHEAD_SECS;
                let err_cm = (pose.nose_tip[0] - true_projected_x).abs() / px_per_cm;
                assert!(err_cm <= 2.0, "step {step_idx} error {err_cm:.2} cm");
            }
        }
    }

    #[test]
    fn lost_face_fades_over_half_second_and_auto_stops_after_ten_seconds() {
        let mut tracker = FaceFollowTracker::new();
        tracker.start();
        let _ = tracker.step(&FaceStepInput {
            detected: Some(synthetic_face(100.0, 100.0)),
            guard_camera_ok: true,
            blackout: false,
            detector_issue: None,
            now_secs: 0.0,
            dt_secs: 0.05,
        });
        let mid = tracker.step(&FaceStepInput {
            detected: None,
            guard_camera_ok: true,
            blackout: false,
            detector_issue: None,
            now_secs: 0.25,
            dt_secs: 0.25,
        });
        assert!(mid.active && mid.brightness > 0.0 && mid.brightness < DEFAULT_SKIN_CAP);
        assert!(mid.eye_patches.is_some());

        let faded = tracker.step(&FaceStepInput {
            detected: None,
            guard_camera_ok: true,
            blackout: false,
            detector_issue: None,
            now_secs: 0.55,
            dt_secs: 0.30,
        });
        assert!(faded.brightness.abs() < 1e-6);

        for k in 0..22 {
            let _ = tracker.step(&FaceStepInput {
                detected: None,
                guard_camera_ok: true,
                blackout: false,
                detector_issue: None,
                now_secs: 1.0 + f64::from(k) * 0.5,
                dt_secs: 0.5,
            });
        }
        let stopped = tracker.step(&FaceStepInput {
            detected: None,
            guard_camera_ok: true,
            blackout: false,
            detector_issue: None,
            now_secs: 12.0,
            dt_secs: 0.5,
        });
        assert!(!stopped.active);
    }

    #[test]
    fn guard_camera_loss_stops_at_once_and_blackout_kills_output() {
        let mut tracker = FaceFollowTracker::new();
        tracker.start();
        let blk = tracker.step(&FaceStepInput {
            detected: Some(synthetic_face(100.0, 100.0)),
            guard_camera_ok: true,
            blackout: true,
            detector_issue: None,
            now_secs: 0.1,
            dt_secs: 0.05,
        });
        assert!(blk.brightness.abs() < 1e-6);
        assert!(blk.pose.is_none());

        let lost = tracker.step(&FaceStepInput {
            detected: Some(synthetic_face(100.0, 100.0)),
            guard_camera_ok: false,
            blackout: false,
            detector_issue: None,
            now_secs: 0.2,
            dt_secs: 0.05,
        });
        assert!(!lost.active);
        assert!(lost.brightness.abs() < 1e-6);
        assert_eq!(lost.wall_fallback_level, Some(GUARD_LOST_WALL_LEVEL));
        assert_eq!(lost.issue, Some(FaceIssue::GuardCameraLost));
    }

    #[test]
    fn skin_cap_steps_safely_and_flash_guard_limits_three_hz() {
        let mut tracker = FaceFollowTracker::new();
        for _ in 0..10 {
            let _ = tracker.raise_skin_cap_step();
        }
        assert!((tracker.skin_cap() - MAX_SKIN_CAP).abs() < 1e-6);
        assert!((tracker.apply_flash_guard(0.0, 0.0) - 0.0).abs() < 1e-6);
        assert!((tracker.apply_flash_guard(0.6, 0.1) - 0.6).abs() < 1e-6); // step 1 (up)
        assert!((tracker.apply_flash_guard(0.0, 0.2) - 0.0).abs() < 1e-6); // step 2 (down)
        assert!((tracker.apply_flash_guard(0.6, 0.3) - 0.6).abs() < 1e-6); // step 3 (up)
        assert!((tracker.apply_flash_guard(0.0, 0.4) - 0.0).abs() < 1e-6); // down always allowed
        assert!((tracker.apply_flash_guard(0.6, 0.5) - 0.0).abs() < 1e-6); // 4th up blocked!
    }

    #[test]
    fn distance_estimator_and_copy_invariants() {
        assert!(estimate_distance_m(60.0, 400.0, None, 0.0).is_some_and(|d| (d - 1.0).abs() < 1e-4));
        assert_eq!(estimate_distance_m(60.0, 400.0, Some(1.8), 0.2), Some(2.0));
        assert!(estimate_distance_m(0.0, 400.0, None, 0.0).is_none());
        for s in [
            PILL_FOLLOWING_LABEL,
            NO_FACE_MSG,
            TWO_FACES_MSG,
            TOO_DARK_MSG,
            TOO_FAR_MSG,
            GUARD_LOST_CARD_MSG,
            STEP_1_PROMPT,
            STEP_2_PROMPT,
            STEP_3_PROMPT,
            PRIVACY_SENTENCE,
        ] {
            assert!(!s.contains('\u{2014}'));
        }
    }
}
