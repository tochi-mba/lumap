//! Soft multi-camera failover wired to [`lumap_vision::second_camera_handover`] and the
//! fail-closed pose guard in [`super::trust::NudgeTracker`].
//!
//! Enforces every rule from `todo/camera-a-second-camera-takes-over-softly.md` and
//! `todo/camera-second-one-moved-far-is-not-believed.md`:
//! - A secondary camera is eligible (`proved: true`) only after positive
//!   [`PoseState::Still`](lumap_vision::second_cam_moved::PoseState::Still) confirmation.
//! - A camera that moved far (for example 40 px while off) or sits in a dim room cannot be
//!   chosen for handover.
//! - A camera that guards the beam is never stolen if doing so stops it guarding (D1).
//! - Pointer fades smoothly over [`HANDOVER_FADE_SECS`] (1 s).
//! - Rescan is never offered during a live show (`in_live_show == true`).

use super::trust::NudgeTracker;
use lumap_core::geom::Vec2;
pub use lumap_vision::second_camera_handover::{
    is_eligible_backup, loss_reason, pick_backup, status_message, CameraHealth, CameraLossReason,
    HandoverConfig, HandoverOutput, HandoverPhase, HandoverState, FROZEN_AFTER_SECS,
    HANDOVER_FADE_SECS, MIN_HANDOVER_TRUST, RESTORE_STABLE_SECS, UNPLUGGED_AFTER_SECS,
};

/// Live signals supplied per camera for one handover evaluation tick.
#[derive(Debug, Clone)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "Independent per-camera health flags matching CameraHealth."
)]
pub struct HandoverInput {
    /// Stable numeric camera identifier handed to [`HandoverState`].
    pub camera_id: u32,
    /// Hub device key matched against [`NudgeTracker`].
    pub key: String,
    /// Plain display name shown in the camera pill and phone remote.
    pub name: String,
    /// True when this camera owns a room scan compatible with the active show.
    pub scanned: bool,
    /// True when this camera actively guards the projector beam (D1).
    pub guards_beam: bool,
    /// True when borrowing this camera for hands would stop it guarding the beam (D1).
    pub sharing_stops_guard: bool,
    /// Seconds elapsed since the last frame arrived.
    pub seconds_since_frame: f64,
    /// Seconds elapsed since the frame content last changed meaningfully.
    pub seconds_since_change: f64,
    /// Overall trust score in `0.0..=1.0`.
    pub trust: f64,
    /// Latest wall-space pointer position from this camera, if a hand is visible.
    pub pointer: Option<Vec2>,
}

/// Compact display hook consumed by `panels/camera_pill.rs` and the phone remote.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HandoverPillInfo {
    /// Accessible pill / status copy (`"Hands now through <name>: the main one moved."`).
    pub text: String,
    /// Whether the *Put it back* action should be shown.
    pub offer_put_back: bool,
    /// Whether the *Scan again* action may be shown (`false` during live shows).
    pub offer_rescan: bool,
    /// True when no trustworthy camera is available and the wall stays dim (D1).
    pub stay_dim: bool,
}

impl HandoverPillInfo {
    /// Builds pill copy from a [`HandoverOutput`], or `None` while tracking normally on primary.
    #[must_use]
    pub fn from_output(out: &HandoverOutput) -> Option<Self> {
        if out.reason.is_none() {
            return None;
        }
        Some(Self {
            text: out.status_line.clone(),
            offer_put_back: out.offer_put_back,
            offer_rescan: out.offer_rescan,
            stay_dim: out.active_camera.is_none(),
        })
    }
}

/// Builds [`CameraHealth`] snapshots combining `inputs` with [`NudgeTracker`]'s fail-closed pose
/// verification (`may_take_over` and `untrusted`).
#[must_use]
pub fn build_health_snapshots(
    inputs: &[HandoverInput],
    tracker: &NudgeTracker,
) -> Vec<CameraHealth> {
    inputs
        .iter()
        .map(|input| CameraHealth {
            camera_id: input.camera_id,
            name: input.name.clone(),
            scanned: input.scanned,
            proved: tracker.may_take_over(&input.key),
            nudged: tracker.lost_proof(&input.key) && !tracker.being_carried(&input.key),
            guards_beam: input.guards_beam,
            sharing_stops_guard: input.sharing_stops_guard,
            seconds_since_frame: input.seconds_since_frame,
            seconds_since_change: input.seconds_since_change,
            trust: input.trust,
            pointer: input.pointer,
        })
        .collect()
}

/// Session-level handover controller pairing [`HandoverState`] with [`NudgeTracker`].
#[derive(Debug, Clone)]
pub struct SessionHandover {
    inner: HandoverState,
    last_pill: Option<HandoverPillInfo>,
}

impl SessionHandover {
    /// Creates a new controller tracking `primary_id` with default thresholds.
    #[must_use]
    pub fn new(primary_id: u32) -> Self {
        Self {
            inner: HandoverState::new(primary_id),
            last_pill: None,
        }
    }

    /// Creates a new controller with custom [`HandoverConfig`] thresholds.
    #[must_use]
    pub fn with_config(primary_id: u32, config: HandoverConfig) -> Self {
        Self {
            inner: HandoverState::with_config(primary_id, config),
            last_pill: None,
        }
    }

    /// Current handover phase.
    #[must_use]
    pub fn phase(&self) -> &HandoverPhase {
        self.inner.phase()
    }

    /// Latest pill banner info, or `None` while the primary camera is healthy on hands.
    #[must_use]
    pub fn pill(&self) -> Option<&HandoverPillInfo> {
        self.last_pill.as_ref()
    }

    /// Advances handover state by `dt_secs` using `tracker` for fail-closed proof checks.
    pub fn step(
        &mut self,
        inputs: &[HandoverInput],
        tracker: &NudgeTracker,
        dt_secs: f64,
        in_live_show: bool,
    ) -> HandoverOutput {
        let snapshots = build_health_snapshots(inputs, tracker);
        let out = self.inner.step(&snapshots, dt_secs, in_live_show);
        self.last_pill = HandoverPillInfo::from_output(&out);
        out
    }

    /// Attempts to return hands to the primary camera with a smooth 1 s pointer fade.
    pub fn put_back(&mut self, inputs: &[HandoverInput], tracker: &NudgeTracker) -> bool {
        let snapshots = build_health_snapshots(inputs, tracker);
        let restored = self.inner.put_back(&snapshots);
        if restored {
            self.last_pill = None;
        }
        restored
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use lumap_vision::Gray;
    use std::time::{Duration, Instant};

    fn textured_room(shift_x: i64, shift_y: i64) -> Gray {
        Gray::from_fn(240, 160, |x, y| {
            let sx = i64::from(x) - shift_x;
            let sy = i64::from(y) - shift_y;
            let wave = ((sx as f64 * 0.21).sin() * (sy as f64 * 0.17).cos() * 0.5 + 0.5) * 160.0;
            let stripe = if ((sx / 18) + (sy / 14)) % 2 == 0 {
                45.0
            } else {
                0.0
            };
            (wave + stripe + 30.0).round().clamp(0.0, 255.0) as u8
        })
    }

    fn blank_corr(w: u32, h: u32) -> lumap_vision::correspondence::Correspondence {
        lumap_vision::correspondence::Correspondence {
            cam_w: w,
            cam_h: h,
            proj_w: w,
            proj_h: h,
            proj: vec![[f32::NAN; 2]; (w * h) as usize],
            confidence: vec![255; (w * h) as usize],
            band: Vec::new(),
        }
    }

    fn confirm_still(tracker: &mut NudgeTracker, key: &str, reference: &Gray, t0: Instant) {
        let corr = blank_corr(reference.width, reference.height);
        for step in 0..3 {
            tracker.update(
                key,
                1,
                reference,
                reference,
                &corr,
                reference.clone(),
                t0 + Duration::from_millis(step * 250),
            );
        }
    }

    fn input(id: u32, key: &str, name: &str, ptr: Vec2) -> HandoverInput {
        HandoverInput {
            camera_id: id,
            key: key.to_string(),
            name: name.to_string(),
            scanned: true,
            guards_beam: false,
            sharing_stops_guard: false,
            seconds_since_frame: 0.03,
            seconds_since_change: 0.05,
            trust: 0.9,
            pointer: Some(ptr),
        }
    }

    #[test]
    fn nudged_main_hands_over_to_confirmed_still_secondary_with_pill_copy_and_fade() {
        let reference = textured_room(0, 0);
        let nudged = textured_room(6, 0);
        let corr = blank_corr(reference.width, reference.height);
        let mut tracker = NudgeTracker::default();
        let t0 = Instant::now();
        confirm_still(&mut tracker, "main", &reference, t0);
        confirm_still(&mut tracker, "side", &reference, t0);

        let mut handover = SessionHandover::new(1);
        let inputs = [
            input(1, "main", "Main cam", Vec2::new(0.0, 0.0)),
            input(2, "side", "Side cam", Vec2::new(100.0, 0.0)),
        ];
        let ok = handover.step(&inputs, &tracker, 0.033, true);
        assert_eq!(ok.active_camera, Some(1));
        assert!(handover.pill().is_none());

        // Main is nudged -> soft handover to Side cam with exact pill copy and 1 s fade.
        tracker.update(
            "main",
            1,
            &reference,
            &reference,
            &corr,
            nudged,
            t0 + Duration::from_secs(1),
        );
        let start = handover.step(&inputs, &tracker, 0.0, true);
        assert_eq!(start.active_camera, Some(2));
        let pill = handover.pill().unwrap_or_else(|| panic!("expected pill"));
        assert_eq!(pill.text, "Hands now through Side cam: the main one moved.");
        assert!(!pill.offer_rescan);
        assert!(!pill.stay_dim);

        let mid = handover.step(&inputs, &tracker, 0.5, true);
        assert!(mid.pointer.is_some_and(|p| p.x > 40.0 && p.x < 60.0));
        let end = handover.step(&inputs, &tracker, 0.5, false);
        assert!(end.pointer.is_some_and(|p| (p.x - 100.0).abs() < 1e-6));
        assert!(end.offer_rescan);
    }

    #[test]
    fn secondary_moved_40_px_or_unconfirmed_cannot_take_over_and_stays_dim() {
        let reference = textured_room(0, 0);
        let moved_far = textured_room(40, 0);
        let corr = blank_corr(reference.width, reference.height);
        let mut tracker = NudgeTracker::default();
        let t0 = Instant::now();
        confirm_still(&mut tracker, "main", &reference, t0);
        // Secondary moved 40 px while off.
        tracker.update("side", 1, &reference, &reference, &corr, moved_far, t0);
        // Unconfirmed backup only saw 1 frame.
        tracker.update(
            "fresh",
            1,
            &reference,
            &reference,
            &corr,
            reference.clone(),
            t0,
        );

        let mut handover = SessionHandover::new(1);
        let mut inputs = [
            input(1, "main", "Main cam", Vec2::new(10.0, 10.0)),
            input(2, "side", "Side cam", Vec2::new(50.0, 10.0)),
            input(3, "fresh", "Fresh cam", Vec2::new(80.0, 10.0)),
        ];
        let _ = handover.step(&inputs, &tracker, 0.03, true);

        // Main unplugged -> neither moved-far nor unconfirmed backup is taken; D1 stays dim.
        inputs[0].seconds_since_frame = 3.0;
        let out = handover.step(&inputs, &tracker, 0.1, true);
        assert_eq!(out.active_camera, None);
        assert!((out.brightness_scale - 0.0).abs() < 1e-9);
        assert!(handover.pill().is_some_and(|p| p.stay_dim));
    }

    #[test]
    fn beam_guard_camera_is_not_stolen_and_put_back_restores_primary() {
        let reference = textured_room(0, 0);
        let mut tracker = NudgeTracker::default();
        let t0 = Instant::now();
        confirm_still(&mut tracker, "main", &reference, t0);
        confirm_still(&mut tracker, "guard", &reference, t0);
        confirm_still(&mut tracker, "side", &reference, t0);

        let mut handover = SessionHandover::new(1);
        let mut guard_cam = input(2, "guard", "Guard cam", Vec2::new(40.0, 0.0));
        guard_cam.guards_beam = true;
        guard_cam.sharing_stops_guard = true;
        guard_cam.trust = 0.99;
        let mut side_cam = input(3, "side", "Side cam", Vec2::new(80.0, 0.0));
        side_cam.trust = 0.7;
        let mut inputs = [
            input(1, "main", "Main cam", Vec2::new(0.0, 0.0)),
            guard_cam,
            side_cam,
        ];
        let _ = handover.step(&inputs, &tracker, 0.03, true);

        // Main freezes -> Guard cam skipped (D1), Side cam takes over.
        inputs[0].seconds_since_change = 2.0;
        let out = handover.step(&inputs, &tracker, 0.03, true);
        assert_eq!(out.active_camera, Some(3));
        assert_eq!(out.reason, Some(CameraLossReason::Frozen));

        // Primary recovers past RESTORE_STABLE_SECS -> Put it back offered and works.
        inputs[0].seconds_since_change = 0.02;
        let _ = handover.step(&inputs, &tracker, 1.0, true);
        let ready = handover.step(&inputs, &tracker, 1.2, true);
        assert!(ready.offer_put_back);
        assert!(handover.put_back(&inputs, &tracker));
        assert!(handover.pill().is_none());
    }
}
