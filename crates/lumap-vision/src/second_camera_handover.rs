//! Soft failover and handover rules when the main camera is lost or untrusted.
//!
//! Keeps multi-camera handover pure, deterministic, and clock-free: callers supply each
//! camera's current health snapshot, `dt_secs`, and whether a live show is running. Design
//! rules carried directly from `todo/camera-a-second-camera-takes-over-softly.md`:
//!
//! - **D1 safety:** when the main camera is lost and no healthy, proved, trusted backup exists,
//!   output stays dim (`brightness_scale = 0.0`, `active_camera = None`) instead of guessing.
//! - **D1 beam guard:** a camera that guards the beam is never taken for hands if doing so
//!   would interrupt guarding (`guards_beam && sharing_stops_guard`).
//! - **Soft pointer fade:** handover blends from the last primary pointer to the backup's
//!   pointer over [`HANDOVER_FADE_SECS`] (1 s) with smoothstep easing so the pointer never jumps.
//! - **Live-show discipline:** rescanning lights the wall, so `offer_rescan` is only true when
//!   `in_live_show` is false.
//! - **Plain status words:** matches the camera-pill copy (`"Hands now through <name>: ..."`).

use lumap_core::geom::Vec2;

/// Seconds over which the wall pointer eases between the old and new cameras.
pub const HANDOVER_FADE_SECS: f64 = 1.0;

/// Seconds without image change before a camera counts as frozen.
pub const FROZEN_AFTER_SECS: f64 = 1.5;

/// Seconds without any incoming frame before a camera counts as unplugged.
pub const UNPLUGGED_AFTER_SECS: f64 = 2.0;

/// Seconds the main camera must remain healthy before offering to put it back.
pub const RESTORE_STABLE_SECS: f64 = 2.0;

/// Minimum trust score (`0.0..=1.0`) required to steer hands on a camera.
pub const MIN_HANDOVER_TRUST: f64 = 0.25;

/// Why the main camera was dropped for hand tracking.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CameraLossReason {
    /// Physical knock or frame shift moved the camera off its scan.
    Nudged,
    /// Frames stopped changing past [`FROZEN_AFTER_SECS`].
    Frozen,
    /// Frames stopped arriving past [`UNPLUGGED_AFTER_SECS`].
    Unplugged,
    /// Camera has no valid proof against the room scan.
    Unproved,
    /// Trust score fell below [`MIN_HANDOVER_TRUST`].
    LowTrust,
}

impl CameraLossReason {
    /// Short plain-English clause used in the camera pill and phone view.
    #[must_use]
    pub const fn phrase(self) -> &'static str {
        match self {
            Self::Nudged => "the main one moved",
            Self::Frozen => "the main one froze",
            Self::Unplugged => "the main one is unplugged",
            Self::Unproved => "the main one is not proved",
            Self::LowTrust => "the main one cannot be trusted",
        }
    }
}

/// Instantaneous health and trust snapshot for one camera.
#[derive(Debug, Clone, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "The flags describe independent conditions."
)]
pub struct CameraHealth {
    /// Stable camera identifier.
    pub camera_id: u32,
    /// Display name shown in the camera pill and phone view.
    pub name: String,
    /// True when the camera has a room scan compatible with the active show.
    pub scanned: bool,
    /// True when the camera passed its proof check against the room scan.
    pub proved: bool,
    /// True when motion/drift detection flagged a physical knock.
    pub nudged: bool,
    /// True when this camera actively guards the projector beam (D1).
    pub guards_beam: bool,
    /// True when borrowing this camera for hands would stop it guarding the beam (D1).
    pub sharing_stops_guard: bool,
    /// Seconds elapsed since the last frame arrived.
    pub seconds_since_frame: f64,
    /// Seconds elapsed since the frame content last changed meaningfully.
    pub seconds_since_change: f64,
    /// Overall trust score in `0.0..=1.0` (e.g. from `many_eyes::trust_score`).
    pub trust: f64,
    /// Latest wall-space pointer position from this camera, if a hand is visible.
    pub pointer: Option<Vec2>,
}

/// Thresholds controlling handover, dimming, and restore readiness.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HandoverConfig {
    /// Duration in seconds of the soft pointer transition between cameras.
    pub fade_secs: f64,
    /// Idle-content threshold before a camera is considered frozen.
    pub frozen_after_secs: f64,
    /// Missing-frame threshold before a camera is considered unplugged.
    pub unplugged_after_secs: f64,
    /// Stability duration required before offering to put the primary camera back.
    pub restore_stable_secs: f64,
    /// Minimum trust score required to accept a camera for hands.
    pub min_trust: f64,
}

impl Default for HandoverConfig {
    fn default() -> Self {
        Self {
            fade_secs: HANDOVER_FADE_SECS,
            frozen_after_secs: FROZEN_AFTER_SECS,
            unplugged_after_secs: UNPLUGGED_AFTER_SECS,
            restore_stable_secs: RESTORE_STABLE_SECS,
            min_trust: MIN_HANDOVER_TRUST,
        }
    }
}

/// Current handover state.
#[derive(Debug, Clone, PartialEq)]
pub enum HandoverPhase {
    /// Tracking normally on the primary camera.
    OnPrimary {
        /// Identifier of the primary camera.
        camera_id: u32,
    },
    /// Handed over to a healthy, proved, non-guard-breaking backup camera.
    OnSecondary {
        /// Identifier of the lost primary camera.
        primary_id: u32,
        /// Identifier of the active backup camera.
        secondary_id: u32,
        /// Display name of the active backup camera.
        secondary_name: String,
        /// Why the primary camera was dropped.
        reason: CameraLossReason,
        /// Transition progress in `0.0..=1.0`.
        fade_t: f64,
        /// Last known pointer position from the previous camera for smooth easing.
        from_pointer: Option<Vec2>,
        /// True when the primary camera has recovered and stayed healthy long enough.
        restore_ready: bool,
    },
    /// No trustworthy eligible camera is available: stay dim per D1.
    StayDim {
        /// Identifier of the lost primary camera.
        primary_id: u32,
        /// Why the primary camera could not be used.
        reason: CameraLossReason,
    },
}

/// Per-tick decision produced by [`HandoverState::step`].
#[derive(Debug, Clone, PartialEq)]
pub struct HandoverOutput {
    /// Camera currently driving hands, or `None` when staying dim.
    pub active_camera: Option<u32>,
    /// Pointer position after soft crossfade easing (if available).
    pub pointer: Option<Vec2>,
    /// Output brightness factor in `0.0..=1.0` (`0.0` when staying dim per D1).
    pub brightness_scale: f64,
    /// Plain-English line for the camera pill and phone remote.
    pub status_line: String,
    /// True when the primary camera is stable again and the person may choose *Put it back*.
    pub offer_put_back: bool,
    /// True when offering a room rescan is safe (never during a live show).
    pub offer_rescan: bool,
    /// Loss reason when not on the primary camera.
    pub reason: Option<CameraLossReason>,
}

/// Stateful controller coordinating soft failover and recovery between cameras.
#[derive(Debug, Clone)]
pub struct HandoverState {
    primary_id: u32,
    config: HandoverConfig,
    phase: HandoverPhase,
    last_pointer: Option<Vec2>,
    primary_stable_secs: f64,
    restore_from_pointer: Option<Vec2>,
    restore_fade_t: f64,
}

impl HandoverState {
    /// Creates a new handover controller tracking `primary_id` with default thresholds.
    #[must_use]
    pub fn new(primary_id: u32) -> Self {
        Self::with_config(primary_id, HandoverConfig::default())
    }

    /// Creates a new handover controller with custom thresholds.
    #[must_use]
    pub fn with_config(primary_id: u32, config: HandoverConfig) -> Self {
        Self {
            primary_id,
            config,
            phase: HandoverPhase::OnPrimary {
                camera_id: primary_id,
            },
            last_pointer: None,
            primary_stable_secs: 0.0,
            restore_from_pointer: None,
            restore_fade_t: 1.0,
        }
    }

    /// Current handover phase.
    #[must_use]
    pub fn phase(&self) -> &HandoverPhase {
        &self.phase
    }

    /// Explicitly restores control to the primary camera if it is healthy and trusted.
    ///
    /// Starts a smooth [`HandoverConfig::fade_secs`] pointer fade back from the secondary
    /// camera's last pointer. Returns `true` when control moved back to the primary.
    pub fn put_back(&mut self, cameras: &[CameraHealth]) -> bool {
        let Some(primary) = find_camera(cameras, self.primary_id) else {
            return false;
        };
        if loss_reason(primary, &self.config).is_some() {
            return false;
        }
        if matches!(self.phase, HandoverPhase::OnPrimary { .. }) {
            return true;
        }
        self.restore_from_pointer = self.last_pointer;
        self.restore_fade_t = 0.0;
        self.primary_stable_secs = 0.0;
        self.phase = HandoverPhase::OnPrimary {
            camera_id: self.primary_id,
        };
        true
    }

    /// Advances handover state by `dt_secs` and computes the safe camera, pointer, and copy.
    pub fn step(
        &mut self,
        cameras: &[CameraHealth],
        dt_secs: f64,
        in_live_show: bool,
    ) -> HandoverOutput {
        let dt = if dt_secs.is_finite() {
            dt_secs.max(0.0)
        } else {
            0.0
        };
        let primary = find_camera(cameras, self.primary_id);
        let primary_loss = match primary {
            Some(cam) => loss_reason(cam, &self.config),
            None => Some(CameraLossReason::Unplugged),
        };

        if primary_loss.is_none() {
            self.primary_stable_secs += dt;
        } else {
            self.primary_stable_secs = 0.0;
        }

        let fade_step = if self.config.fade_secs > 0.0 && self.config.fade_secs.is_finite() {
            dt / self.config.fade_secs
        } else {
            1.0
        };

        match &mut self.phase {
            HandoverPhase::OnPrimary { .. } => {
                if let Some(reason) = primary_loss {
                    self.transition_away_from_primary(cameras, reason);
                } else {
                    self.restore_fade_t = (self.restore_fade_t + fade_step).min(1.0);
                }
            }
            HandoverPhase::OnSecondary {
                secondary_id,
                fade_t,
                restore_ready,
                reason,
                ..
            } => {
                *restore_ready = self.primary_stable_secs >= self.config.restore_stable_secs;
                let secondary_ok = find_camera(cameras, *secondary_id)
                    .is_some_and(|cam| is_eligible_backup(cam, &self.config));
                if secondary_ok {
                    *fade_t = (*fade_t + fade_step).min(1.0);
                } else {
                    let keep_reason = primary_loss.unwrap_or(*reason);
                    self.transition_away_from_primary(cameras, keep_reason);
                }
            }
            HandoverPhase::StayDim { reason, .. } => {
                if let Some(backup) = pick_backup(self.primary_id, cameras, &self.config) {
                    self.phase = HandoverPhase::OnSecondary {
                        primary_id: self.primary_id,
                        secondary_id: backup.camera_id,
                        secondary_name: backup.name.clone(),
                        reason: *reason,
                        fade_t: 0.0,
                        from_pointer: self.last_pointer,
                        restore_ready: self.primary_stable_secs >= self.config.restore_stable_secs,
                    };
                } else if primary_loss.is_none()
                    && self.primary_stable_secs >= self.config.restore_stable_secs
                {
                    self.phase = HandoverPhase::OnPrimary {
                        camera_id: self.primary_id,
                    };
                } else if let Some(new_reason) = primary_loss {
                    *reason = new_reason;
                }
            }
        }

        self.build_output(cameras, in_live_show)
    }

    fn transition_away_from_primary(&mut self, cameras: &[CameraHealth], reason: CameraLossReason) {
        if let Some(backup) = pick_backup(self.primary_id, cameras, &self.config) {
            self.phase = HandoverPhase::OnSecondary {
                primary_id: self.primary_id,
                secondary_id: backup.camera_id,
                secondary_name: backup.name.clone(),
                reason,
                fade_t: 0.0,
                from_pointer: self.last_pointer,
                restore_ready: self.primary_stable_secs >= self.config.restore_stable_secs,
            };
        } else {
            self.phase = HandoverPhase::StayDim {
                primary_id: self.primary_id,
                reason,
            };
        }
    }

    fn build_output(&mut self, cameras: &[CameraHealth], in_live_show: bool) -> HandoverOutput {
        let status_line = status_message(&self.phase);
        match &self.phase {
            HandoverPhase::OnPrimary { camera_id } => {
                let raw_ptr = find_camera(cameras, *camera_id).and_then(|c| c.pointer);
                let pointer =
                    blend_pointer(self.restore_from_pointer, raw_ptr, self.restore_fade_t);
                if pointer.is_some() {
                    self.last_pointer = pointer;
                }
                HandoverOutput {
                    active_camera: Some(*camera_id),
                    pointer,
                    brightness_scale: 1.0,
                    status_line,
                    offer_put_back: false,
                    offer_rescan: false,
                    reason: None,
                }
            }
            HandoverPhase::OnSecondary {
                secondary_id,
                reason,
                fade_t,
                from_pointer,
                restore_ready,
                ..
            } => {
                let raw_ptr = find_camera(cameras, *secondary_id).and_then(|c| c.pointer);
                let pointer = blend_pointer(*from_pointer, raw_ptr, *fade_t);
                if pointer.is_some() {
                    self.last_pointer = pointer;
                }
                HandoverOutput {
                    active_camera: Some(*secondary_id),
                    pointer,
                    brightness_scale: 1.0,
                    status_line,
                    offer_put_back: *restore_ready,
                    offer_rescan: !in_live_show,
                    reason: Some(*reason),
                }
            }
            HandoverPhase::StayDim { reason, .. } => HandoverOutput {
                active_camera: None,
                pointer: None,
                brightness_scale: 0.0,
                status_line,
                offer_put_back: false,
                offer_rescan: !in_live_show,
                reason: Some(*reason),
            },
        }
    }
}

/// Evaluates whether a camera has been lost or fallen below trust thresholds.
#[must_use]
pub fn loss_reason(cam: &CameraHealth, config: &HandoverConfig) -> Option<CameraLossReason> {
    if cam.nudged {
        return Some(CameraLossReason::Nudged);
    }
    if !cam.seconds_since_frame.is_finite()
        || cam.seconds_since_frame >= config.unplugged_after_secs
    {
        return Some(CameraLossReason::Unplugged);
    }
    if !cam.seconds_since_change.is_finite() || cam.seconds_since_change >= config.frozen_after_secs
    {
        return Some(CameraLossReason::Frozen);
    }
    if !cam.proved {
        return Some(CameraLossReason::Unproved);
    }
    if !cam.trust.is_finite() || cam.trust < config.min_trust {
        return Some(CameraLossReason::LowTrust);
    }
    None
}

/// Returns true when a backup camera is healthy, scanned, proved, trusted, and safe under D1.
#[must_use]
pub fn is_eligible_backup(cam: &CameraHealth, config: &HandoverConfig) -> bool {
    if !cam.scanned {
        return false;
    }
    if cam.guards_beam && cam.sharing_stops_guard {
        return false;
    }
    loss_reason(cam, config).is_none()
}

/// Selects the highest-trust eligible backup camera distinct from `primary_id`.
#[must_use]
pub fn pick_backup<'a>(
    primary_id: u32,
    cameras: &'a [CameraHealth],
    config: &HandoverConfig,
) -> Option<&'a CameraHealth> {
    cameras
        .iter()
        .filter(|cam| cam.camera_id != primary_id && is_eligible_backup(cam, config))
        .max_by(|a, b| {
            a.trust
                .total_cmp(&b.trust)
                .then_with(|| b.camera_id.cmp(&a.camera_id))
        })
}

/// Formats plain status copy matching the camera pill and phone remote requirements.
#[must_use]
pub fn status_message(phase: &HandoverPhase) -> String {
    match phase {
        HandoverPhase::OnPrimary { .. } => "Main camera on hands.".to_owned(),
        HandoverPhase::OnSecondary {
            secondary_name,
            reason,
            ..
        } => format!("Hands now through {secondary_name}: {}.", reason.phrase()),
        HandoverPhase::StayDim { reason, .. } => {
            format!(
                "Hands paused and dim: {}, and no safe backup camera.",
                reason.phrase()
            )
        }
    }
}

fn find_camera(cameras: &[CameraHealth], id: u32) -> Option<&CameraHealth> {
    cameras.iter().find(|c| c.camera_id == id)
}

fn smoothstep(t: f64) -> f64 {
    let u = t.clamp(0.0, 1.0);
    u * u * (3.0 - 2.0 * u)
}

fn blend_pointer(from: Option<Vec2>, to: Option<Vec2>, t: f64) -> Option<Vec2> {
    match (from, to) {
        (Some(a), Some(b)) if a.is_finite() && b.is_finite() => Some(a.lerp(b, smoothstep(t))),
        (_, Some(b)) if b.is_finite() => Some(b),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn healthy_cam(id: u32, name: &str, trust: f64, ptr: Vec2) -> CameraHealth {
        CameraHealth {
            camera_id: id,
            name: name.to_owned(),
            scanned: true,
            proved: true,
            nudged: false,
            guards_beam: false,
            sharing_stops_guard: false,
            seconds_since_frame: 0.03,
            seconds_since_change: 0.05,
            trust,
            pointer: Some(ptr),
        }
    }

    #[test]
    fn healthy_primary_stays_active_with_full_brightness() {
        let mut state = HandoverState::new(1);
        let cams = [healthy_cam(1, "Main cam", 0.9, Vec2::new(10.0, 20.0))];
        let out = state.step(&cams, 0.033, true);
        assert_eq!(out.active_camera, Some(1));
        assert!((out.brightness_scale - 1.0).abs() < 1e-9);
        assert_eq!(out.pointer, Some(Vec2::new(10.0, 20.0)));
        assert!(!out.offer_put_back);
        assert!(!out.offer_rescan);
    }

    #[test]
    fn nudged_primary_hands_over_softly_with_one_second_fade() {
        let mut state = HandoverState::new(1);
        let initial = [
            healthy_cam(1, "Main cam", 0.9, Vec2::new(0.0, 0.0)),
            healthy_cam(2, "Side cam", 0.8, Vec2::new(100.0, 0.0)),
        ];
        let _ = state.step(&initial, 0.033, true);

        let mut lost = initial;
        lost[0].nudged = true;

        let start = state.step(&lost, 0.0, true);
        assert_eq!(start.active_camera, Some(2));
        assert_eq!(
            start.status_line,
            "Hands now through Side cam: the main one moved."
        );
        assert!(!start.offer_rescan, "never offer rescan during a live show");
        assert!(start.pointer.is_some_and(|p| p.x < 1.0));

        let mid = state.step(&lost, 0.5, true);
        assert!(mid.pointer.is_some_and(|p| p.x > 40.0 && p.x < 60.0));

        let end = state.step(&lost, 0.5, false);
        assert!(end.pointer.is_some_and(|p| (p.x - 100.0).abs() < 1e-6));
        assert!(end.offer_rescan, "safe to offer rescan outside live show");
    }

    #[test]
    fn beam_guard_camera_is_never_stolen_and_d1_stays_dim() {
        let mut state = HandoverState::new(1);
        let mut main = healthy_cam(1, "Main cam", 0.9, Vec2::new(5.0, 5.0));
        main.seconds_since_frame = 3.0;
        let mut guard = healthy_cam(2, "Guard cam", 0.95, Vec2::new(50.0, 50.0));
        guard.guards_beam = true;
        guard.sharing_stops_guard = true;

        let out = state.step(&[main, guard], 0.1, true);
        assert_eq!(out.active_camera, None);
        assert!((out.brightness_scale - 0.0).abs() < 1e-9);
        assert!(out.pointer.is_none());
        assert_eq!(out.reason, Some(CameraLossReason::Unplugged));
        assert!(out.status_line.contains("dim"));
    }

    #[test]
    fn frozen_and_unproved_backups_are_rejected() {
        let cfg = HandoverConfig::default();
        let mut frozen = healthy_cam(2, "Frozen", 0.9, Vec2::new(1.0, 1.0));
        frozen.seconds_since_change = 2.0;
        let mut unproved = healthy_cam(3, "Unproved", 0.9, Vec2::new(2.0, 2.0));
        unproved.proved = false;
        let mut good_but_sharing_guard = healthy_cam(4, "Shared guard", 0.7, Vec2::new(3.0, 3.0));
        good_but_sharing_guard.guards_beam = true;
        good_but_sharing_guard.sharing_stops_guard = false;

        let candidates = [frozen, unproved, good_but_sharing_guard];
        let picked = pick_backup(1, &candidates, &cfg);
        assert_eq!(picked.map(|c| c.camera_id), Some(4));
    }

    #[test]
    fn highest_trust_eligible_backup_wins_and_primary_put_back_works() {
        let mut state = HandoverState::new(1);
        let mut cams = [
            healthy_cam(1, "Main cam", 0.9, Vec2::new(10.0, 0.0)),
            healthy_cam(2, "Low cam", 0.4, Vec2::new(40.0, 0.0)),
            healthy_cam(3, "High cam", 0.85, Vec2::new(80.0, 0.0)),
        ];
        let _ = state.step(&cams, 0.03, true);

        cams[0].seconds_since_change = 2.5;
        let handed = state.step(&cams, 0.03, true);
        assert_eq!(handed.active_camera, Some(3));
        assert_eq!(handed.reason, Some(CameraLossReason::Frozen));
        assert!(!handed.offer_put_back);

        // Recover primary and wait past RESTORE_STABLE_SECS.
        cams[0].seconds_since_change = 0.02;
        let _ = state.step(&cams, 1.0, true);
        let ready = state.step(&cams, 1.2, true);
        assert!(ready.offer_put_back);

        assert!(state.put_back(&cams));
        let restored = state.step(&cams, 0.0, true);
        assert_eq!(restored.active_camera, Some(1));
        assert!(restored.pointer.is_some_and(|p| p.x > 10.0));
    }

    #[test]
    fn secondary_loss_falls_back_to_next_backup_or_dim() {
        let mut state = HandoverState::new(1);
        let mut cams = [
            healthy_cam(1, "Main", 0.9, Vec2::new(0.0, 0.0)),
            healthy_cam(2, "Side A", 0.8, Vec2::new(50.0, 0.0)),
            healthy_cam(3, "Side B", 0.6, Vec2::new(90.0, 0.0)),
        ];
        let _ = state.step(&cams, 0.03, true);

        cams[0].nudged = true;
        let _ = state.step(&cams, 0.03, true);
        assert!(matches!(
            state.phase(),
            HandoverPhase::OnSecondary {
                primary_id: 1,
                secondary_id: 2,
                reason: CameraLossReason::Nudged,
                restore_ready: false,
                ..
            }
        ));
        if let HandoverPhase::OnSecondary {
            secondary_name,
            fade_t,
            from_pointer,
            ..
        } = state.phase()
        {
            assert_eq!(secondary_name, "Side A");
            assert!(fade_t.abs() < 1e-9);
            assert_eq!(*from_pointer, Some(Vec2::new(0.0, 0.0)));
        }

        cams[1].seconds_since_frame = 5.0;
        let next = state.step(&cams, 0.1, true);
        assert_eq!(next.active_camera, Some(3));

        cams[2].trust = 0.1;
        let dim = state.step(&cams, 0.1, true);
        assert_eq!(dim.active_camera, None);
        assert!((dim.brightness_scale - 0.0).abs() < 1e-9);
    }
}
