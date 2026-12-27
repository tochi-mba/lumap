//! Main-camera and audience-camera beam-dimming watch policy (`beam-main-camera-may-watch-too`).
//!
//! Extends beam dimming beyond **Second view** cameras so any camera that scanned the projector
//! (main, second view, or audience view) may participate under owner decision D1:
//! - Unsure counts as somebody there (dims gently to [`WHOLE_DIM_LEVEL`], never lights in full).
//! - When two cameras watch the same projector, the darker answer wins via [`combine_darker`].
//! - When the main camera is held by a scan or check, the wall dims safely and the card says so.
//! - A main camera sitting beside the projector shows the plain `"to the side is better"` note.
//! - No cell may step sharply upward between dark and light more than
//!   [`MAX_SHARP_STEPS_PER_SEC`] times in any 1.0 s window (downward dimming is always allowed).
//! - Blackout always wins over every camera reading.

use crate::in_the_light::{combine_darker, WHOLE_DIM_LEVEL};

/// Card note explaining that holding the main camera for a scan or check dims the wall.
pub const MAIN_CAMERA_HELD_NOTE: &str =
    "While the main camera is busy with a scan or check, the wall dims.";
/// Card note advising side placement because a camera beside the projector misses frontal bodies.
pub const BESIDE_PROJECTOR_NOTE: &str =
    "To the side is better: beside the projector, a body hides its own shadow.";
/// Card note stating the D1 blackout precedence rule.
pub const BLACKOUT_WINS_NOTE: &str = "Blackout always wins over beam dimming.";
/// Card note stating the D1 uncertainty rule.
pub const UNSURE_DIM_NOTE: &str = "Unsure counts as somebody there.";
/// Maximum sharp dark/light transitions allowed at any single cell within 1.0 s (D1).
pub const MAX_SHARP_STEPS_PER_SEC: usize = 3;
/// Minimum attenuation change treated as a sharp step for the 3-Hz D1 guard.
pub const SHARP_STEP_THRESHOLD: f32 = 0.25;

/// Camera role allowed to watch a projector once it has scanned that projector.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WatchCameraRole {
    /// Main setup camera (may sit beside the projector and be held by scans or checks).
    Main,
    /// Side camera dedicated to watching the beam from an angle.
    SecondView,
    /// Audience-view camera calibrated against the projector.
    AudienceView,
}

impl WatchCameraRole {
    /// Plain-English label for the beam-dimming card.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Main => "Main camera",
            Self::SecondView => "Second view",
            Self::AudienceView => "Audience view",
        }
    }

    /// True for a main camera, which shares the projector side and may be held by scans/checks.
    #[must_use]
    pub const fn is_main(self) -> bool {
        matches!(self, Self::Main)
    }
}

/// One camera's beam-watch input for a single projector frame.
#[derive(Debug, Clone, PartialEq)]
pub struct CameraWatchReading {
    /// Stable camera identifier.
    pub camera_id: String,
    /// Role of this camera.
    pub role: WatchCameraRole,
    /// True only when this camera holds a valid scan of the projector.
    pub scanned_projector: bool,
    /// True when this camera is currently occupied by a scan or check.
    pub held_by_scan_or_check: bool,
    /// Optional per-camera measured lag in seconds (supplied by the lag table for main cameras).
    pub lag_secs: Option<f64>,
    /// Per-cell attenuation mask in `[0.0, 1.0]`, or empty when unavailable.
    pub mask: Vec<f32>,
}

/// Combined D1-safe beam-dimming outcome across all eligible cameras.
#[derive(Debug, Clone, PartialEq)]
pub struct BeamWatchDecision {
    /// Final per-cell attenuation multiplier in `[0.0, 1.0]` (`0.0` everywhere during blackout).
    pub grid: Vec<f32>,
    /// Cameras that contributed to this decision.
    pub active_cameras: Vec<String>,
    /// True when a participating camera was held by a scan or check and dimmed the wall safely.
    pub dimmed_because_held: bool,
    /// Plain-English notes to show on the beam-dimming card.
    pub card_notes: Vec<&'static str>,
    /// Worst finite measured lag across active cameras, when available.
    pub worst_lag_secs: Option<f64>,
}

/// Per-cell 3-Hz sharp-step guard ensuring no place flickers faster than D1 allows.
///
/// Downward dimming steps are **always** allowed immediately so safety never lags; upward
/// brightening steps beyond [`MAX_SHARP_STEPS_PER_SEC`] in any 1.0 s window are held at the
/// previous darker value.
#[derive(Debug, Clone, PartialEq)]
pub struct FlashRateGuard {
    last_levels: Vec<f32>,
    step_times: Vec<Vec<f64>>,
}

impl FlashRateGuard {
    /// Creates a guard covering `cell_count` cells starting at safe dim level [`WHOLE_DIM_LEVEL`].
    #[must_use]
    pub fn new(cell_count: usize) -> Self {
        Self {
            last_levels: vec![WHOLE_DIM_LEVEL; cell_count],
            step_times: vec![Vec::new(); cell_count],
        }
    }

    /// Filters `desired` at timestamp `now_secs`, capping sharp brightening at 3 steps/second.
    pub fn apply(&mut self, desired: &[f32], now_secs: f64) -> Vec<f32> {
        let len = desired.len().min(self.last_levels.len());
        let mut out = vec![WHOLE_DIM_LEVEL; desired.len()];
        for i in 0..len {
            let prev = self.last_levels[i];
            let target = if desired[i].is_finite() {
                desired[i].clamp(0.0, 1.0)
            } else {
                WHOLE_DIM_LEVEL
            };
            let times = &mut self.step_times[i];
            if now_secs.is_finite() {
                times.retain(|&t| now_secs >= t && now_secs - t < 1.0);
            }
            let diff = target - prev;
            if diff <= 0.0 {
                if -diff >= SHARP_STEP_THRESHOLD && now_secs.is_finite() {
                    times.push(now_secs);
                }
                self.last_levels[i] = target;
                out[i] = target;
            } else if diff >= SHARP_STEP_THRESHOLD && times.len() >= MAX_SHARP_STEPS_PER_SEC {
                out[i] = prev;
            } else {
                if diff >= SHARP_STEP_THRESHOLD && now_secs.is_finite() {
                    times.push(now_secs);
                }
                self.last_levels[i] = target;
                out[i] = target;
            }
        }
        out
    }
}

/// Returns the worst (largest) finite measured lag among eligible active cameras.
#[must_use]
pub fn worst_measured_lag(readings: &[CameraWatchReading]) -> Option<f64> {
    readings
        .iter()
        .filter(|r| r.scanned_projector)
        .filter_map(|r| r.lag_secs)
        .filter(|&lag| lag.is_finite() && lag >= 0.0)
        .max_by(f64::total_cmp)
}

/// Evaluates all cameras watching one projector, enforcing D1 safety and blackout precedence.
#[must_use]
pub fn evaluate_beam_watchers(
    readings: &[CameraWatchReading],
    cell_count: usize,
    blackout: bool,
) -> BeamWatchDecision {
    if blackout {
        return BeamWatchDecision {
            grid: vec![0.0; cell_count],
            active_cameras: Vec::new(),
            dimmed_because_held: false,
            card_notes: vec![BLACKOUT_WINS_NOTE],
            worst_lag_secs: None,
        };
    }

    let eligible: Vec<&CameraWatchReading> =
        readings.iter().filter(|r| r.scanned_projector).collect();
    if eligible.is_empty() {
        return BeamWatchDecision {
            grid: vec![WHOLE_DIM_LEVEL; cell_count],
            active_cameras: Vec::new(),
            dimmed_because_held: false,
            card_notes: vec![UNSURE_DIM_NOTE],
            worst_lag_secs: None,
        };
    }

    let held_mask = vec![WHOLE_DIM_LEVEL; cell_count];
    let mut owned_slices: Vec<&[f32]> = Vec::with_capacity(eligible.len());
    let mut active_cameras = Vec::with_capacity(eligible.len());
    let mut dimmed_because_held = false;
    let mut has_main = false;

    for cam in &eligible {
        active_cameras.push(cam.camera_id.clone());
        if cam.role.is_main() {
            has_main = true;
        }
        if cam.held_by_scan_or_check || cam.mask.len() < cell_count {
            dimmed_because_held = dimmed_because_held || cam.held_by_scan_or_check;
            owned_slices.push(&held_mask);
        } else {
            owned_slices.push(&cam.mask[..cell_count]);
        }
    }

    let grid = combine_darker(&owned_slices, cell_count);
    let mut card_notes = Vec::new();
    if has_main {
        card_notes.push(BESIDE_PROJECTOR_NOTE);
        card_notes.push(MAIN_CAMERA_HELD_NOTE);
    }
    if dimmed_because_held && !card_notes.contains(&MAIN_CAMERA_HELD_NOTE) {
        card_notes.push(MAIN_CAMERA_HELD_NOTE);
    }

    BeamWatchDecision {
        grid,
        active_cameras,
        dimmed_because_held,
        card_notes,
        worst_lag_secs: worst_measured_lag(readings),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn reading(
        id: &str,
        role: WatchCameraRole,
        scanned: bool,
        held: bool,
        lag: Option<f64>,
        mask: Vec<f32>,
    ) -> CameraWatchReading {
        CameraWatchReading {
            camera_id: id.to_string(),
            role,
            scanned_projector: scanned,
            held_by_scan_or_check: held,
            lag_secs: lag,
            mask,
        }
    }

    #[test]
    fn main_camera_alone_scanned_dims_somebody() {
        let main = reading(
            "cam-main",
            WatchCameraRole::Main,
            true,
            false,
            Some(0.18),
            vec![1.0, 0.08, 1.0, 0.2],
        );
        let res = evaluate_beam_watchers(&[main], 4, false);
        assert_eq!(res.grid, vec![1.0, 0.08, 1.0, 0.2]);
        assert_eq!(res.active_cameras, ["cam-main"]);
        assert!(!res.dimmed_because_held);
        assert_eq!(res.worst_lag_secs, Some(0.18));
        assert!(res.card_notes.contains(&BESIDE_PROJECTOR_NOTE));
        assert!(res.card_notes.contains(&MAIN_CAMERA_HELD_NOTE));
    }

    #[test]
    fn two_cameras_main_plus_second_view_darker_answer_wins() {
        let main = reading(
            "cam-main",
            WatchCameraRole::Main,
            true,
            false,
            Some(0.20),
            vec![1.0, 0.25, 0.9, 1.0],
        );
        let side = reading(
            "cam-side",
            WatchCameraRole::SecondView,
            true,
            false,
            Some(0.45),
            vec![0.10, 1.0, 0.30, 0.8],
        );
        let res = evaluate_beam_watchers(&[main, side], 4, false);
        assert_eq!(res.grid, vec![0.10, 0.25, 0.30, 0.8]);
        assert_eq!(res.worst_lag_secs, Some(0.45));
        assert_eq!(res.active_cameras, ["cam-main", "cam-side"]);
    }

    #[test]
    fn main_camera_held_by_scan_or_check_dims_wall_to_thirty_percent() {
        let main = reading(
            "cam-main",
            WatchCameraRole::Main,
            true,
            true,
            Some(0.2),
            vec![1.0, 1.0, 1.0],
        );
        let res = evaluate_beam_watchers(&[main], 3, false);
        assert_eq!(res.grid, vec![WHOLE_DIM_LEVEL; 3]);
        assert!(res.dimmed_because_held);
        assert!(res.card_notes.contains(&MAIN_CAMERA_HELD_NOTE));
    }

    #[test]
    fn blackout_always_wins_over_all_cameras() {
        let audience = reading(
            "cam-aud",
            WatchCameraRole::AudienceView,
            true,
            false,
            Some(0.1),
            vec![1.0, 0.8, 1.0],
        );
        let res = evaluate_beam_watchers(&[audience], 3, true);
        assert_eq!(res.grid, vec![0.0, 0.0, 0.0]);
        assert_eq!(res.card_notes, [BLACKOUT_WINS_NOTE]);
    }

    #[test]
    fn unscanned_or_missing_camera_fails_safe_to_unsure_dim() {
        let unscanned = reading(
            "cam-raw",
            WatchCameraRole::AudienceView,
            false,
            false,
            Some(0.1),
            vec![1.0, 1.0],
        );
        let res = evaluate_beam_watchers(&[unscanned], 2, false);
        assert_eq!(res.grid, vec![WHOLE_DIM_LEVEL, WHOLE_DIM_LEVEL]);
        assert!(res.active_cameras.is_empty());
        assert_eq!(res.card_notes, [UNSURE_DIM_NOTE]);
    }

    #[test]
    fn flash_rate_guard_caps_sharp_brightening_at_three_steps_per_sec() {
        let mut guard = FlashRateGuard::new(1);
        assert!((guard.apply(&[0.0], 0.0)[0] - 0.0).abs() < 1e-6); // step 1 (down)
        assert!((guard.apply(&[1.0], 0.1)[0] - 1.0).abs() < 1e-6); // step 2 (up)
        assert!((guard.apply(&[0.0], 0.2)[0] - 0.0).abs() < 1e-6); // step 3 (down)
                                                                   // 4th sharp step is upward inside 1.0 s -> blocked at safe dark level 0.0.
        assert!((guard.apply(&[1.0], 0.3)[0] - 0.0).abs() < 1e-6);
        // After the 1.0 s window clears, brightening is allowed again.
        assert!((guard.apply(&[1.0], 1.3)[0] - 1.0).abs() < 1e-6);
    }

    #[test]
    fn all_card_notes_have_no_em_dashes() {
        for note in [
            MAIN_CAMERA_HELD_NOTE,
            BESIDE_PROJECTOR_NOTE,
            BLACKOUT_WINS_NOTE,
            UNSURE_DIM_NOTE,
        ] {
            assert!(!note.contains('\u{2014}'));
        }
    }
}
