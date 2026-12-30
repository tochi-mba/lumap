//! One trust table saying what each camera may be used for right now, per projector,
//! and soft handover when the main camera is lost.

pub mod fusion;
pub mod handover;
pub mod trust;

pub use fusion::{
    assign_wall_hands, hand_handedness_for_wall, map_handedness, same_wall_hand,
    spot_coverage_quality, FusedHand, RoomFusion, WallFusion,
};
pub use handover::{
    build_health_snapshots, is_eligible_backup, loss_reason, pick_backup, status_message,
    CameraHealth, CameraLossReason, HandoverConfig, HandoverInput, HandoverOutput, HandoverPhase,
    HandoverPillInfo, HandoverState, SessionHandover, FROZEN_AFTER_SECS, HANDOVER_FADE_SECS,
    MIN_HANDOVER_TRUST, RESTORE_STABLE_SECS, UNPLUGGED_AFTER_SECS,
};
pub use trust::{
    evaluate_nudge, select_patches, trust, AnchorPatch, CameraLiveStatus, GuardCameraRole,
    NudgeEval, NudgeTracker, PoseState, PoseVerdict, SecondCamGuard, Trust, TrustKind, WallTrust,
};
