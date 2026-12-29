//! Pure planner and job snapshot for "Make my room a show" (`POST /lab/make_room_show`).
//!
//! Decides which found surfaces are kept automatically (only [`SurfaceTrust::Sure`], not grazing,
//! and within [`MAX_SURE_ERROR_PX`] of the alignment check, never using the finder's raw size/flat
//! score), in what order they are mapped, what plain-English decision sentences to report, and
//! when to fall back to one straight screen.

use crate::geom::Vec2;
use serde::{Deserialize, Serialize};

/// Maximum alignment-check error (camera pixels) allowed for a surface to stay *Sure*.
pub const MAX_SURE_ERROR_PX: f64 = 1.0;

/// Primary button label on the scan done page and welcome screen.
pub const UI_BUTTON: &str = "Make my room a show";
/// End-page action that starts playing the generated show.
pub const UI_PLAY_IT: &str = "Play it";
/// End-page action that rolls back the whole job in one undo step.
pub const UI_UNDO_ALL: &str = "Undo all of it";
/// Refusal shown when triggered while a show is live.
pub const ERR_LIVE_SHOW: &str = "Stop the show first";
/// Failure message when no projector window is open.
pub const ERR_NO_PROJECTOR: &str = "Open the projector first";
/// Failure message when the camera is asleep or unavailable.
pub const ERR_CAMERA_ASLEEP: &str = "Wake the camera";
/// Failure message when the room is too bright for a reliable scan.
pub const ERR_TOO_BRIGHT: &str =
    "Too bright to scan. Draw the curtains, or scan in the evening.";
/// Fallback decision recorded when no found surface passes the *Sure* gate.
pub const FALLBACK_STRAIGHT_SCREEN: &str =
    "lumap could not fit anything in this room. It made one straight screen instead.";

/// Trust grade from the room-mapping stage (never the finder's raw `score`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum SurfaceTrust {
    /// Verified closely enough to map automatically.
    Sure,
    /// Worth showing as a suggestion, but not mapped unattended.
    CheckThis,
    /// Weak or unstable guess; left out.
    Guess,
}

/// Ordered stages of a `make_room_show` job.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RoomShowStage {
    /// Confirm the projector window is open, camera awake, and room dark enough.
    Preflight,
    /// Capture and decode the room scan.
    Scan,
    /// Keep *Sure* surfaces and map each with `outline_surface`.
    Map,
    /// Run alignment verification and drop any surface past [`MAX_SURE_ERROR_PX`].
    Check,
    /// Balance brightness levels and build scenes from the mood words or songs.
    Design,
    /// Capture a photo per scene and build the proof sheet.
    Proof,
}

impl RoomShowStage {
    /// All six stages in execution order.
    pub const ALL: [Self; 6] = [
        Self::Preflight,
        Self::Scan,
        Self::Map,
        Self::Check,
        Self::Design,
        Self::Proof,
    ];

    /// Plain-English progress line shown while this stage runs.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Preflight => "Checking the projector and camera",
            Self::Scan => "Looking at the room",
            Self::Map => "Finding your furniture",
            Self::Check => "Checking the fit",
            Self::Design => "Choosing the pictures",
            Self::Proof => "Taking photos",
        }
    }

    /// Parses a stage name such as `"map"` or `"design"` for `{"from": "..."}`.
    #[must_use]
    pub fn from_name(name: &str) -> Option<Self> {
        match name.trim().to_ascii_lowercase().as_str() {
            "preflight" => Some(Self::Preflight),
            "scan" => Some(Self::Scan),
            "map" => Some(Self::Map),
            "check" => Some(Self::Check),
            "design" => Some(Self::Design),
            "proof" => Some(Self::Proof),
            _ => None,
        }
    }

    /// Returns the slice of stages starting at `from` (or all stages when `None`).
    #[must_use]
    pub fn stages_from(from: Option<Self>) -> &'static [Self] {
        let start = from.map_or(0, |s| s as usize);
        &Self::ALL[start..]
    }

    /// Approximate completion share (`1/6 ..= 6/6`) once this stage finishes.
    #[must_use]
    pub fn share_done(self) -> f64 {
        f64::from(self as u8 + 1) / 6.0
    }
}

/// Candidate surface supplied by the room-mapping stage to [`plan_room_show`].
#[derive(Debug, Clone, PartialEq)]
pub struct FoundCandidate {
    /// Stable surface identifier.
    pub id: String,
    /// Plain display name used in decision sentences (e.g. `"mirror"`).
    pub name: String,
    /// Trust grade (*Sure* / *Check this* / *Guess*).
    pub trust: SurfaceTrust,
    /// Optional alignment-check residual in camera pixels.
    pub check_error_px: Option<f64>,
    /// True when projector light grazes this surface obliquely.
    pub grazes: bool,
    /// Surface area in pixels (used only to order kept surfaces deterministically).
    pub area_px: f64,
    /// Closed polygon outline (must have at least 3 finite points).
    pub outline: Vec<Vec2>,
}

/// Why a candidate was left out of the planned show.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DropReason {
    /// Projector light grazes the surface obliquely.
    Grazes,
    /// Alignment check exceeded [`MAX_SURE_ERROR_PX`] or returned non-finite error.
    CheckTooFar,
    /// Trust grade was *Check this* or *Guess*, not *Sure*.
    NotSure,
    /// Fewer than three finite outline vertices.
    BadOutline,
}

/// A surface accepted into the show plan, ready for `outline_surface`.
#[derive(Debug, Clone, PartialEq)]
pub struct PlannedSurface {
    /// Surface identifier.
    pub id: String,
    /// Plain display name.
    pub name: String,
    /// Outline to pass to `outline_surface`.
    pub outline: Vec<Vec2>,
    /// Area in pixels.
    pub area_px: f64,
}

/// A surface left out of the show plan with a plain-English reason.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DroppedSurface {
    /// Surface identifier.
    pub id: String,
    /// Plain display name.
    pub name: String,
    /// Structured reason.
    pub reason: DropReason,
    /// Plain-English decision line reported by the job.
    pub sentence: String,
}

/// Deterministic output of [`plan_room_show`].
#[derive(Debug, Clone, PartialEq)]
pub struct RoomShowPlan {
    /// Kept *Sure* surfaces in descending area order (id breaks ties).
    pub kept: Vec<PlannedSurface>,
    /// Dropped surfaces with plain-English explanations.
    pub dropped: Vec<DroppedSurface>,
    /// True when no candidate passed and the job should make one straight screen.
    pub use_straight_screen_fallback: bool,
    /// Combined decision sentences for `GET /lab/job/<n>`.
    pub decisions: Vec<String>,
}

/// Chooses which found surfaces to map unattended and in what order.
///
/// Only [`SurfaceTrust::Sure`] surfaces with valid outlines, non-grazing light, and alignment
/// error within [`MAX_SURE_ERROR_PX`] (when measured) are kept. When none remain, sets
/// [`RoomShowPlan::use_straight_screen_fallback`] and records [`FALLBACK_STRAIGHT_SCREEN`].
#[must_use]
pub fn plan_room_show(candidates: &[FoundCandidate]) -> RoomShowPlan {
    let mut kept = Vec::new();
    let mut dropped = Vec::new();
    let mut decisions = Vec::new();

    for c in candidates {
        let label = if c.name.trim().is_empty() {
            c.id.as_str()
        } else {
            c.name.trim()
        };
        let reason = if c.outline.len() < 3 || c.outline.iter().any(|p| !p.is_finite()) {
            Some(DropReason::BadOutline)
        } else if c.grazes {
            Some(DropReason::Grazes)
        } else if c.trust != SurfaceTrust::Sure {
            Some(DropReason::NotSure)
        } else if c
            .check_error_px
            .is_some_and(|e| !e.is_finite() || e > MAX_SURE_ERROR_PX)
        {
            Some(DropReason::CheckTooFar)
        } else {
            None
        };
        if let Some(reason) = reason {
            let sentence = drop_sentence(label, reason);
            decisions.push(sentence.clone());
            dropped.push(DroppedSurface {
                id: c.id.clone(),
                name: label.to_string(),
                reason,
                sentence,
            });
        } else {
            let area = if c.area_px.is_finite() {
                c.area_px.max(0.0)
            } else {
                0.0
            };
            kept.push(PlannedSurface {
                id: c.id.clone(),
                name: label.to_string(),
                outline: c.outline.clone(),
                area_px: area,
            });
        }
    }

    kept.sort_by(|a, b| b.area_px.total_cmp(&a.area_px).then_with(|| a.id.cmp(&b.id)));
    let use_straight_screen_fallback = kept.is_empty();
    if use_straight_screen_fallback {
        decisions.push(FALLBACK_STRAIGHT_SCREEN.to_string());
    }
    RoomShowPlan {
        kept,
        dropped,
        use_straight_screen_fallback,
        decisions,
    }
}

fn drop_sentence(label: &str, reason: DropReason) -> String {
    match reason {
        DropReason::Grazes => format!("Left out the {label}: the light grazes it."),
        DropReason::CheckTooFar => {
            format!("Left out the {label}: the fit was over 1 camera pixel off.")
        }
        DropReason::NotSure => {
            format!("Left out the {label}: not sure enough to map automatically.")
        }
        DropReason::BadOutline => {
            format!("Left out the {label}: its outline could not be read.")
        }
    }
}

/// Serializable job status returned by `GET /lab/job/<n>`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct RoomShowJob {
    /// Numeric job identifier.
    pub job: u64,
    /// Target projector output id.
    pub projector: String,
    /// Requested mood words (e.g. `"calm"`).
    pub mood: String,
    /// Target duration in minutes.
    pub minutes: u32,
    /// Current or last-reached stage.
    pub stage: RoomShowStage,
    /// Plain-English status sentence for the current stage.
    pub sentence: String,
    /// Completion share in `0.0..=1.0`.
    pub share_done: f64,
    /// Decision lines accumulated so far.
    pub decisions: Vec<String>,
    /// True once the job finished, stopped, or failed.
    pub done: bool,
    /// True if stopped early by the user (earlier stages stay saved).
    pub stopped: bool,
    /// Plain-English failure message when a stage failed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub error: Option<String>,
}

impl RoomShowJob {
    /// Starts a new job snapshot at `from` (or [`RoomShowStage::Preflight`] when `None`).
    #[must_use]
    pub fn start(
        job: u64,
        projector: String,
        mood: String,
        minutes: u32,
        from: Option<RoomShowStage>,
    ) -> Self {
        let stage = from.unwrap_or(RoomShowStage::Preflight);
        Self {
            job,
            projector,
            mood,
            minutes: minutes.max(1),
            stage,
            sentence: stage.label().to_string(),
            share_done: 0.0,
            decisions: Vec::new(),
            done: false,
            stopped: false,
            error: None,
        }
    }

    /// Moves the job forward to `stage`.
    pub fn enter_stage(&mut self, stage: RoomShowStage) {
        self.stage = stage;
        self.sentence = stage.label().to_string();
        self.share_done = f64::from(stage as u8) / 6.0;
    }

    /// Marks the job finished with its final decision lines.
    pub fn finish(&mut self, decisions: Vec<String>) {
        self.stage = RoomShowStage::Proof;
        self.sentence = "Your room show is ready.".to_string();
        self.share_done = 1.0;
        self.decisions = decisions;
        self.done = true;
    }

    /// Marks the job stopped early, keeping work from completed stages.
    pub fn stop(&mut self) {
        self.sentence = "Stopped. What finished is kept.".to_string();
        self.stopped = true;
        self.done = true;
    }

    /// Marks the job failed at the current stage with a plain recovery sentence.
    pub fn fail(&mut self, message: impl Into<String>) {
        let msg = message.into();
        self.sentence.clone_from(&msg);
        self.error = Some(msg);
        self.done = true;
    }
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;

    fn square(x: f64, y: f64, size: f64) -> Vec<Vec2> {
        vec![
            Vec2::new(x, y),
            Vec2::new(x + size, y),
            Vec2::new(x + size, y + size),
            Vec2::new(x, y + size),
        ]
    }

    fn cand(id: &str, name: &str, trust: SurfaceTrust, area: f64) -> FoundCandidate {
        FoundCandidate {
            id: id.into(),
            name: name.into(),
            trust,
            check_error_px: Some(0.4),
            grazes: false,
            area_px: area,
            outline: square(0.0, 0.0, 100.0),
        }
    }

    #[test]
    fn keeps_only_sure_non_grazing_surfaces_within_one_pixel_sorted_by_area() {
        let mut mirror = cand("m", "mirror", SurfaceTrust::Sure, 5_000.0);
        mirror.grazes = true;
        let mut shifted = cand("s", "shelf", SurfaceTrust::Sure, 6_000.0);
        shifted.check_error_px = Some(1.2);
        let mut bad = cand("b", "broken", SurfaceTrust::Sure, 9_000.0);
        bad.outline = vec![Vec2::new(0.0, 0.0), Vec2::new(1.0, 0.0)];

        let list = [
            cand("small", "frame", SurfaceTrust::Sure, 4_000.0),
            cand("big", "door", SurfaceTrust::Sure, 20_000.0),
            cand("mid", "box", SurfaceTrust::Sure, 8_000.0),
            cand("check", "poster", SurfaceTrust::CheckThis, 15_000.0),
            cand("guess", "clutter", SurfaceTrust::Guess, 30_000.0),
            mirror,
            shifted,
            bad,
        ];
        let plan = plan_room_show(&list);
        assert!(!plan.use_straight_screen_fallback);
        let kept_ids: Vec<&str> = plan.kept.iter().map(|k| k.id.as_str()).collect();
        assert_eq!(kept_ids, vec!["big", "mid", "small"]);
        assert_eq!(plan.dropped.len(), 5);
        assert!(plan
            .decisions
            .iter()
            .any(|d| d == "Left out the mirror: the light grazes it."));
        assert!(plan
            .decisions
            .iter()
            .any(|d| d == "Left out the shelf: the fit was over 1 camera pixel off."));
        assert!(plan
            .decisions
            .iter()
            .any(|d| d == "Left out the poster: not sure enough to map automatically."));
    }

    #[test]
    fn falls_back_to_straight_screen_when_nothing_passes() {
        let list = [cand("x", "lamp", SurfaceTrust::Guess, 2_000.0)];
        let plan = plan_room_show(&list);
        assert!(plan.kept.is_empty());
        assert!(plan.use_straight_screen_fallback);
        assert!(plan
            .decisions
            .iter()
            .any(|d| d == FALLBACK_STRAIGHT_SCREEN));
    }

    #[test]
    fn stage_slice_and_job_lifecycle_work_cleanly() {
        assert_eq!(RoomShowStage::from_name("MAP"), Some(RoomShowStage::Map));
        assert_eq!(RoomShowStage::from_name("unknown"), None);
        assert_eq!(
            RoomShowStage::stages_from(Some(RoomShowStage::Check)),
            &[
                RoomShowStage::Check,
                RoomShowStage::Design,
                RoomShowStage::Proof,
            ]
        );
        let mut job = RoomShowJob::start(7, "wall".into(), "calm".into(), 5, None);
        assert_eq!(job.share_done, 0.0);
        assert_eq!(job.sentence, "Checking the projector and camera");
        job.enter_stage(RoomShowStage::Design);
        assert_eq!(job.sentence, "Choosing the pictures");
        assert!((job.share_done - 4.0 / 6.0).abs() < 1e-9);
        job.finish(vec!["Left out the mirror: the light grazes it.".into()]);
        assert!(job.done && !job.stopped && job.error.is_none());
        assert_eq!(job.share_done, 1.0);
        assert_eq!(job.decisions.len(), 1);
        let json = serde_json::to_string(&job).unwrap_or_default();
        assert!(json.contains("\"job\":7"));

        let mut stopped = RoomShowJob::start(8, "wall".into(), "cosy".into(), 0, None);
        assert_eq!(stopped.minutes, 1);
        stopped.stop();
        assert!(stopped.done && stopped.stopped);

        let mut failed = RoomShowJob::start(9, "wall".into(), "party".into(), 5, None);
        failed.fail(ERR_TOO_BRIGHT);
        assert!(failed.done && failed.error.as_deref() == Some(ERR_TOO_BRIGHT));
    }
}
