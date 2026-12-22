//! One trust table saying what each camera may be used for right now, per projector.

pub mod handover;
pub mod trust;

pub use trust::{
    evaluate_nudge, select_patches, trust, AnchorPatch, CameraLiveStatus, NudgeEval, NudgeTracker,
    Trust, TrustKind, WallTrust,
};
