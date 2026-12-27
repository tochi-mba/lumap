//! Shot-list planning, lens-safety clamps, and readiness checks for a show made to be filmed.
//!
//! Captures the pure-Rust rules from `todo/a-show-made-to-be-filmed.md` without altering any
//! live-recording permission gate (`crate::recording_consent` remains the single D2 gate that
//! decides who may start or stop recording):
//!
//! - Total runtime between 3 and 5 minutes (`MIN_SHOW_SECS..=MAX_SHOW_SECS`).
//! - At least 10 single-cue shots (~10 s each), at least 4 upright (`9:16`), and at least 2
//!   seamless loops.
//! - Covers lumap's core visual strengths, opens from a dark room lighting one object first,
//!   and ends on a dedicated blackout shot.
//! - Lens and D7 safety: capped peak channel to avoid phone sensor blowout, `<= 3` flashes/s
//!   (`crate::project::PHOTOSAFE_FLASHES_PER_SECOND`), no light aimed at the person filming,
//!   no people/labels/screens in frame, and `<= 8.0 ms` worst frame time.
//! - Recording requires explicit owner opt-in (`owner_requested_recording`), never automatic.

use crate::project::PHOTOSAFE_FLASHES_PER_SECOND;
use std::collections::HashSet;
use std::fmt::Write as _;

/// Minimum target total duration for a filmed promo show (3 minutes).
pub const MIN_SHOW_SECS: f64 = 180.0;
/// Maximum target total duration for a filmed promo show (5 minutes).
pub const MAX_SHOW_SECS: f64 = 300.0;
/// Ideal length of one self-contained promo shot (seconds).
pub const TARGET_SHOT_SECS: f64 = 10.0;
/// Shortest acceptable single shot before it feels too rushed to cut cleanly (seconds).
pub const MIN_SHOT_SECS: f64 = 6.0;
/// Longest acceptable single shot before it should be split (seconds).
pub const MAX_SHOT_SECS: f64 = 16.0;
/// Minimum number of distinct single-cue shots required in the shot list.
pub const MIN_SHOTS: usize = 10;
/// Minimum number of upright (`9:16`) shots required for vertical video cuts.
pub const MIN_UPRIGHT_SHOTS: usize = 4;
/// Minimum number of seamless looping shots required.
pub const MIN_LOOPING_SHOTS: usize = 2;
/// Frame-time budget on the show laptop (milliseconds per frame).
pub const MAX_FRAME_TIME_MS: f64 = 8.0;
/// Camera-safe RGB peak ceiling to avoid burning out white on phone sensors.
pub const MAX_SAFE_CHANNEL: u8 = 242;
/// Minimum recommended stroke width (projector pixels) so shapes stay legible on camera.
pub const MIN_RECOMMENDED_LINE_PX: f64 = 4.0;
/// Photosafe flash cap mirrored from [`PHOTOSAFE_FLASHES_PER_SECOND`].
pub const MAX_FLASHES_PER_SEC: f32 = PHOTOSAFE_FLASHES_PER_SECOND;

/// Aspect ratio chosen for filming one shot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShotAspect {
    /// Horizontal landscape frame (`16:9`).
    Wide,
    /// Vertical portrait frame (`9:16`).
    Upright,
}

impl ShotAspect {
    /// Short plain label for checklists.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Wide => "wide",
            Self::Upright => "upright",
        }
    }
}

/// Camera framing choice for one shot.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ShotFraming {
    /// Whole wall or room context.
    WideRoom,
    /// Tight detail shot on one object or edge.
    CloseDetail,
    /// Complete single object filling the frame.
    WholeObject,
}

/// Core lumap strengths that a filmed show should showcase across its cues.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum LumapStrength {
    /// Perspective depth reading true from the camera position.
    PerspectiveDepth,
    /// Light kept cleanly inside real room edges.
    EdgeLockedLight,
    /// Moving light passing behind a real edge and emerging again.
    BehindRealEdge,
    /// Visual hit locked to the beat on lumap's own song clock.
    BeatHit,
    /// Room effect running on ledges or relief.
    RoomEffect,
    /// Interactive game look or controller lamp.
    GameOrLamp,
    /// Dedicated blackout shot ending the show.
    Blackout,
}

impl LumapStrength {
    /// Every strength expected to appear at least once in a full filmed show.
    pub const ALL: [Self; 7] = [
        Self::PerspectiveDepth,
        Self::EdgeLockedLight,
        Self::BehindRealEdge,
        Self::BeatHit,
        Self::RoomEffect,
        Self::GameOrLamp,
        Self::Blackout,
    ];

    /// Plain label for reports and checklists.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::PerspectiveDepth => "perspective depth",
            Self::EdgeLockedLight => "edge-locked light",
            Self::BehindRealEdge => "behind a real edge",
            Self::BeatHit => "beat hit",
            Self::RoomEffect => "room effect",
            Self::GameOrLamp => "game or lamp",
            Self::Blackout => "blackout",
        }
    }
}

/// Focus review verdict recorded after watching a filmed take.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SharpVerdict {
    /// Approved as sharp on camera.
    Sharp,
    /// Soft, blown out, or out of focus; needs a retake.
    NotSharp,
}

/// Plan and measured check metadata for a single-cue shot.
#[derive(Debug, Clone, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "These flags describe independent conditions."
)]
pub struct ShotSpec {
    /// Unique cue identifier so the shot can be run alone.
    pub cue_id: String,
    /// Plain shot title.
    pub title: String,
    /// Real room object playing the part (door, switch, cupboard, etc.).
    pub subject: String,
    /// Description of where the propped camera stands.
    pub camera_spot: String,
    /// Landscape or portrait framing.
    pub aspect: ShotAspect,
    /// Distance framing (`WideRoom`, `CloseDetail`, or `WholeObject`).
    pub framing: ShotFraming,
    /// Single sentence a viewer would tell a friend after watching this shot.
    pub takeaway: String,
    /// Planned shot duration (seconds).
    pub duration_secs: f64,
    /// True when the shot loops cleanly without a visible seam.
    pub loop_seamless: bool,
    /// Primary lumap strength demonstrated by this shot.
    pub strength: LumapStrength,
    /// Highest RGB channel value emitted during the shot (`0..=255`).
    pub peak_channel: u8,
    /// Thinnest important stroke width in projector pixels.
    pub min_line_px: f64,
    /// Worst flash rate measured or configured for the shot (flashes per second).
    pub flashes_per_sec: f32,
    /// True if any beam aims toward the camera/filmer position.
    pub aims_at_filmer: bool,
    /// True if people, reflections, readable labels, or screens appear in frame.
    pub contains_people_or_labels: bool,
    /// Measured worst frame time on the show laptop (ms), when recorded.
    pub worst_frame_ms: Option<f64>,
    /// Owner's sharpness check after filming, when recorded.
    pub sharp_verdict: Option<SharpVerdict>,
    /// True when the owner picked this shot for promo videos.
    pub picked_for_promo: bool,
}

/// Complete plan for a filmed promo show.
#[derive(Debug, Clone, PartialEq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "These flags describe independent conditions."
)]
pub struct FilmedShowPlan {
    /// Show name.
    pub title: String,
    /// Ordered list of single-cue shots.
    pub shots: Vec<ShotSpec>,
    /// True when music and sound come from lumap's own song clock with no third-party rights.
    pub uses_own_music: bool,
    /// True when the show opens from a dark room by lighting one object first.
    pub starts_from_dark_single_object: bool,
    /// True when the final shot is a dedicated blackout.
    pub ends_with_blackout_shot: bool,
    /// True only when the owner explicitly requested filming (D2 rule).
    pub owner_requested_recording: bool,
}

/// Severity of a filmed-show audit finding.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FilmSeverity {
    /// Blocks filming until fixed.
    Error,
    /// Advisory note that can be reviewed before or during filming.
    Warning,
}

/// Kind of problem found while checking a [`FilmedShowPlan`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum FilmIssueKind {
    /// Total duration is under [`MIN_SHOW_SECS`].
    TooShort,
    /// Total duration exceeds [`MAX_SHOW_SECS`].
    TooLong,
    /// Fewer than [`MIN_SHOTS`] shots listed.
    TooFewShots,
    /// Fewer than [`MIN_UPRIGHT_SHOTS`] portrait shots listed.
    TooFewUpright,
    /// Fewer than [`MIN_LOOPING_SHOTS`] seamless loop shots listed.
    TooFewLoops,
    /// Two shots share the same `cue_id`.
    DuplicateCue,
    /// A shot is missing its cue ID, subject, camera spot, or takeaway.
    IncompleteShotMetadata,
    /// A shot's duration is outside [`MIN_SHOT_SECS..=MAX_SHOT_SECS`].
    ShotDurationOutsideWindow,
    /// A shot emits above [`MAX_SAFE_CHANNEL`], risking phone blowout.
    PeakWhiteBurnout,
    /// A shot exceeds [`MAX_FLASHES_PER_SEC`].
    FlashRateExceeded,
    /// A shot aims light where the person filming stands.
    AimsAtFilmer,
    /// A shot includes people, reflections, readable labels, or screens.
    ContainsPeopleOrLabels,
    /// A shot uses lines thinner than [`MIN_RECOMMENDED_LINE_PX`].
    ThinLineWarning,
    /// A shot's worst measured frame time exceeds [`MAX_FRAME_TIME_MS`].
    FrameTimeOverBudget,
    /// Plan does not open from a dark room lighting one object first.
    MissingDarkOpening,
    /// Plan does not end on a dedicated blackout shot.
    MissingBlackoutEnding,
    /// Plan omits one or more [`LumapStrength`] entries.
    MissingStrengthCoverage,
    /// Plan does not use lumap's own music/clock.
    NeedsOwnMusic,
    /// Owner has not explicitly requested recording (D2).
    OwnerDidNotRequestRecording,
}

/// Single validation finding from [`audit_filmed_show`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FilmIssue {
    /// Error or warning severity.
    pub severity: FilmSeverity,
    /// Machine-readable issue category.
    pub kind: FilmIssueKind,
    /// Shot cue ID when scoped to one shot.
    pub cue_id: Option<String>,
    /// Plain explanation.
    pub message: String,
}

/// Summary report returned by [`audit_filmed_show`].
#[derive(Debug, Clone, PartialEq)]
pub struct FilmAuditReport {
    /// All errors and warnings detected.
    pub issues: Vec<FilmIssue>,
    /// Sum of shot durations in seconds.
    pub total_secs: f64,
    /// Number of upright (`9:16`) shots.
    pub upright_count: usize,
    /// Number of seamless looping shots.
    pub loop_count: usize,
    /// Number of shots marked sharp after review.
    pub sharp_count: usize,
    /// Number of shots picked for promo videos.
    pub picked_count: usize,
}

impl FilmAuditReport {
    /// True when no blocking [`FilmSeverity::Error`] issues exist.
    #[must_use]
    pub fn is_ready_to_film(&self) -> bool {
        !self
            .issues
            .iter()
            .any(|i| i.severity == FilmSeverity::Error)
    }

    /// Iterates over blocking errors only.
    pub fn errors(&self) -> impl Iterator<Item = &FilmIssue> {
        self.issues
            .iter()
            .filter(|i| i.severity == FilmSeverity::Error)
    }

    /// Iterates over non-blocking warnings only.
    pub fn warnings(&self) -> impl Iterator<Item = &FilmIssue> {
        self.issues
            .iter()
            .filter(|i| i.severity == FilmSeverity::Warning)
    }

    /// Formats a compact one-line summary for logs or tests.
    #[must_use]
    pub fn summary(&self) -> String {
        let errs = self.errors().count();
        let warns = self.warnings().count();
        format!(
            "{} ({:.0}s, {} upright, {} loops, {} errors, {} warnings)",
            if errs == 0 { "READY" } else { "BLOCKED" },
            self.total_secs,
            self.upright_count,
            self.loop_count,
            errs,
            warns
        )
    }
}

/// Clamps an RGB triple into camera-safe peak bounds so phone sensors do not clip to white.
#[must_use]
pub fn clamp_rgb_for_lens(rgb: [u8; 3], max_channel: u8) -> [u8; 3] {
    let cap = max_channel.min(MAX_SAFE_CHANNEL);
    let peak = rgb[0].max(rgb[1]).max(rgb[2]);
    if peak <= cap || peak == 0 {
        return rgb;
    }
    let scale = f32::from(cap) / f32::from(peak);
    [
        (f32::from(rgb[0]) * scale)
            .round()
            .clamp(0.0, f32::from(cap)) as u8,
        (f32::from(rgb[1]) * scale)
            .round()
            .clamp(0.0, f32::from(cap)) as u8,
        (f32::from(rgb[2]) * scale)
            .round()
            .clamp(0.0, f32::from(cap)) as u8,
    ]
}

/// Returns true when a flash rate is finite, non-negative, and within the 3 Hz safety cap.
#[must_use]
pub fn is_safe_flash_rate(flashes_per_sec: f32) -> bool {
    flashes_per_sec.is_finite() && (0.0..=MAX_FLASHES_PER_SEC).contains(&flashes_per_sec)
}

/// Resolves a show-clock timestamp (`t_secs >= 0`) to the active shot and local offset within
/// that shot, returning `None` outside the show's total duration.
#[must_use]
pub fn shot_at_time(plan: &FilmedShowPlan, t_secs: f64) -> Option<(&ShotSpec, f64)> {
    if !t_secs.is_finite() || t_secs < 0.0 {
        return None;
    }
    let mut cursor = 0.0;
    for shot in &plan.shots {
        let dur = if shot.duration_secs.is_finite() && shot.duration_secs > 0.0 {
            shot.duration_secs
        } else {
            continue;
        };
        let end = cursor + dur;
        if t_secs < end {
            return Some((shot, t_secs - cursor));
        }
        cursor = end;
    }
    None
}

fn push_issue(
    issues: &mut Vec<FilmIssue>,
    severity: FilmSeverity,
    kind: FilmIssueKind,
    cue_id: Option<&str>,
    message: impl Into<String>,
) {
    issues.push(FilmIssue {
        severity,
        kind,
        cue_id: cue_id.map(str::to_owned),
        message: message.into(),
    });
}

#[allow(
    clippy::too_many_lines,
    reason = "Keep the complete validation checklist together."
)]
fn audit_shot(shot: &ShotSpec, seen_cues: &mut HashSet<String>, issues: &mut Vec<FilmIssue>) {
    let cid = shot.cue_id.as_str();
    if cid.trim().is_empty()
        || shot.subject.trim().is_empty()
        || shot.camera_spot.trim().is_empty()
        || shot.takeaway.trim().is_empty()
    {
        push_issue(
            issues,
            FilmSeverity::Error,
            FilmIssueKind::IncompleteShotMetadata,
            Some(cid),
            "shot needs cue_id, subject, camera_spot, and takeaway",
        );
    }
    if !cid.trim().is_empty() && !seen_cues.insert(cid.to_owned()) {
        push_issue(
            issues,
            FilmSeverity::Error,
            FilmIssueKind::DuplicateCue,
            Some(cid),
            format!("duplicate cue_id '{cid}' prevents running this shot alone"),
        );
    }
    if !shot.duration_secs.is_finite()
        || shot.duration_secs < MIN_SHOT_SECS
        || shot.duration_secs > MAX_SHOT_SECS
    {
        push_issue(
            issues,
            FilmSeverity::Warning,
            FilmIssueKind::ShotDurationOutsideWindow,
            Some(cid),
            format!(
                "shot duration {:.1}s is outside {MIN_SHOT_SECS:.0}..={MAX_SHOT_SECS:.0}s",
                shot.duration_secs
            ),
        );
    }
    if shot.peak_channel > MAX_SAFE_CHANNEL {
        push_issue(
            issues,
            FilmSeverity::Error,
            FilmIssueKind::PeakWhiteBurnout,
            Some(cid),
            format!(
                "peak channel {} exceeds lens cap {MAX_SAFE_CHANNEL}",
                shot.peak_channel
            ),
        );
    }
    if !is_safe_flash_rate(shot.flashes_per_sec) {
        push_issue(
            issues,
            FilmSeverity::Error,
            FilmIssueKind::FlashRateExceeded,
            Some(cid),
            format!(
                "flash rate {:.2}/s exceeds safety cap {MAX_FLASHES_PER_SEC:.1}/s",
                shot.flashes_per_sec
            ),
        );
    }
    if shot.aims_at_filmer {
        push_issue(
            issues,
            FilmSeverity::Error,
            FilmIssueKind::AimsAtFilmer,
            Some(cid),
            "light must not aim toward where the person filming stands",
        );
    }
    if shot.contains_people_or_labels {
        push_issue(
            issues,
            FilmSeverity::Error,
            FilmIssueKind::ContainsPeopleOrLabels,
            Some(cid),
            "frame must not show people, reflections, readable labels, or screens",
        );
    }
    if shot.min_line_px.is_finite() && shot.min_line_px < MIN_RECOMMENDED_LINE_PX {
        push_issue(
            issues,
            FilmSeverity::Warning,
            FilmIssueKind::ThinLineWarning,
            Some(cid),
            format!(
                "thin line {:.1} px is under recommended {MIN_RECOMMENDED_LINE_PX:.1} px",
                shot.min_line_px
            ),
        );
    }
    if let Some(ms) = shot.worst_frame_ms {
        if !ms.is_finite() || ms > MAX_FRAME_TIME_MS {
            push_issue(
                issues,
                FilmSeverity::Error,
                FilmIssueKind::FrameTimeOverBudget,
                Some(cid),
                format!("worst frame time {ms:.2} ms exceeds {MAX_FRAME_TIME_MS:.1} ms budget"),
            );
        }
    }
}

/// Validates a complete [`FilmedShowPlan`] against timing, framing, safety, and D2 rules.
#[must_use]
pub fn audit_filmed_show(plan: &FilmedShowPlan) -> FilmAuditReport {
    let mut issues = Vec::new();
    let mut seen_cues = HashSet::new();
    let mut covered = HashSet::new();
    let mut total_secs = 0.0;
    let mut upright_count = 0_usize;
    let mut loop_count = 0_usize;
    let mut sharp_count = 0_usize;
    let mut picked_count = 0_usize;

    for shot in &plan.shots {
        audit_shot(shot, &mut seen_cues, &mut issues);
        if shot.duration_secs.is_finite() && shot.duration_secs > 0.0 {
            total_secs += shot.duration_secs;
        }
        if shot.aspect == ShotAspect::Upright {
            upright_count += 1;
        }
        if shot.loop_seamless {
            loop_count += 1;
        }
        if shot.sharp_verdict == Some(SharpVerdict::Sharp) {
            sharp_count += 1;
        }
        if shot.picked_for_promo {
            picked_count += 1;
        }
        let _ = covered.insert(shot.strength);
    }

    audit_plan_totals(
        plan,
        total_secs,
        upright_count,
        loop_count,
        &covered,
        &mut issues,
    );

    FilmAuditReport {
        issues,
        total_secs,
        upright_count,
        loop_count,
        sharp_count,
        picked_count,
    }
}

#[allow(
    clippy::too_many_lines,
    reason = "Keep the complete validation checklist together."
)]
fn audit_plan_totals(
    plan: &FilmedShowPlan,
    total_secs: f64,
    upright_count: usize,
    loop_count: usize,
    covered: &HashSet<LumapStrength>,
    issues: &mut Vec<FilmIssue>,
) {
    if !plan.owner_requested_recording {
        push_issue(
            issues,
            FilmSeverity::Error,
            FilmIssueKind::OwnerDidNotRequestRecording,
            None,
            "recording waits for the owner (R or the Recording card)",
        );
    }
    if !plan.uses_own_music {
        push_issue(
            issues,
            FilmSeverity::Error,
            FilmIssueKind::NeedsOwnMusic,
            None,
            "music and sound must come from lumap's own song clock",
        );
    }
    if !plan.starts_from_dark_single_object {
        push_issue(
            issues,
            FilmSeverity::Error,
            FilmIssueKind::MissingDarkOpening,
            None,
            "show must open from a dark room lighting one object first",
        );
    }
    let ends_blackout = plan.ends_with_blackout_shot
        && plan
            .shots
            .last()
            .is_some_and(|s| s.strength == LumapStrength::Blackout);
    if !ends_blackout {
        push_issue(
            issues,
            FilmSeverity::Error,
            FilmIssueKind::MissingBlackoutEnding,
            None,
            "final cue must be a dedicated blackout shot",
        );
    }
    if plan.shots.len() < MIN_SHOTS {
        push_issue(
            issues,
            FilmSeverity::Error,
            FilmIssueKind::TooFewShots,
            None,
            format!(
                "shot list has {} shots, needs at least {MIN_SHOTS}",
                plan.shots.len()
            ),
        );
    }
    if upright_count < MIN_UPRIGHT_SHOTS {
        push_issue(
            issues,
            FilmSeverity::Error,
            FilmIssueKind::TooFewUpright,
            None,
            format!(
                "shot list has {upright_count} upright shots, needs at least {MIN_UPRIGHT_SHOTS}"
            ),
        );
    }
    if loop_count < MIN_LOOPING_SHOTS {
        push_issue(
            issues,
            FilmSeverity::Error,
            FilmIssueKind::TooFewLoops,
            None,
            format!("shot list has {loop_count} looping shots, needs at least {MIN_LOOPING_SHOTS}"),
        );
    }
    if total_secs < MIN_SHOW_SECS {
        push_issue(
            issues,
            FilmSeverity::Error,
            FilmIssueKind::TooShort,
            None,
            format!("total duration {total_secs:.0}s is below {MIN_SHOW_SECS:.0}s (3 min)"),
        );
    } else if total_secs > MAX_SHOW_SECS {
        push_issue(
            issues,
            FilmSeverity::Error,
            FilmIssueKind::TooLong,
            None,
            format!("total duration {total_secs:.0}s exceeds {MAX_SHOW_SECS:.0}s (5 min)"),
        );
    }
    for strength in LumapStrength::ALL {
        if !covered.contains(&strength) {
            push_issue(
                issues,
                FilmSeverity::Warning,
                FilmIssueKind::MissingStrengthCoverage,
                None,
                format!("no shot showcases {}", strength.label()),
            );
        }
    }
}

/// Formats a plain-text checklist suitable for a `tryout/` card documenting every shot's focus,
/// worst frame time, and owner pick.
#[must_use]
pub fn format_tryout_checklist(plan: &FilmedShowPlan) -> String {
    let mut out = format!("# {}\n", plan.title);
    for (idx, shot) in plan.shots.iter().enumerate() {
        let sharp = match shot.sharp_verdict {
            Some(SharpVerdict::Sharp) => "sharp",
            Some(SharpVerdict::NotSharp) => "not sharp",
            None => "unreviewed",
        };
        let loop_tag = if shot.loop_seamless { ", loop" } else { "" };
        let pick_tag = if shot.picked_for_promo {
            ", picked"
        } else {
            ""
        };
        let frame_ms = match shot.worst_frame_ms {
            Some(ms) => format!("{ms:.1} ms"),
            None => "n/a".to_owned(),
        };
        let _ = writeln!(
            out,
            "{}. [{}] {} ({}{loop_tag}, {:.0}s, {frame_ms}, {sharp}{pick_tag}): {}",
            idx + 1,
            shot.cue_id,
            shot.title,
            shot.aspect.label(),
            shot.duration_secs,
            shot.takeaway
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample_shot(
        cue_id: &str,
        aspect: ShotAspect,
        loop_seamless: bool,
        strength: LumapStrength,
        duration_secs: f64,
    ) -> ShotSpec {
        ShotSpec {
            cue_id: cue_id.to_owned(),
            title: format!("Shot {cue_id}"),
            subject: "Cupboard door".to_owned(),
            camera_spot: "Tripod centered 2.5 m back".to_owned(),
            aspect,
            framing: ShotFraming::WholeObject,
            takeaway: "The painted light locks cleanly to the real door frame.".to_owned(),
            duration_secs,
            loop_seamless,
            strength,
            peak_channel: 225,
            min_line_px: 5.0,
            flashes_per_sec: 1.5,
            aims_at_filmer: false,
            contains_people_or_labels: false,
            worst_frame_ms: Some(5.4),
            sharp_verdict: Some(SharpVerdict::Sharp),
            picked_for_promo: false,
        }
    }

    fn valid_plan() -> FilmedShowPlan {
        let mut shots = vec![
            sample_shot(
                "s01",
                ShotAspect::Wide,
                false,
                LumapStrength::PerspectiveDepth,
                16.0,
            ),
            sample_shot(
                "s02",
                ShotAspect::Upright,
                true,
                LumapStrength::EdgeLockedLight,
                16.0,
            ),
            sample_shot(
                "s03",
                ShotAspect::Wide,
                false,
                LumapStrength::BehindRealEdge,
                16.0,
            ),
            sample_shot(
                "s04",
                ShotAspect::Upright,
                false,
                LumapStrength::BeatHit,
                16.0,
            ),
            sample_shot(
                "s05",
                ShotAspect::Wide,
                true,
                LumapStrength::RoomEffect,
                16.0,
            ),
            sample_shot(
                "s06",
                ShotAspect::Upright,
                false,
                LumapStrength::GameOrLamp,
                16.0,
            ),
            sample_shot(
                "s07",
                ShotAspect::Wide,
                false,
                LumapStrength::PerspectiveDepth,
                16.0,
            ),
            sample_shot(
                "s08",
                ShotAspect::Upright,
                false,
                LumapStrength::EdgeLockedLight,
                16.0,
            ),
            sample_shot(
                "s09",
                ShotAspect::Wide,
                false,
                LumapStrength::BehindRealEdge,
                16.0,
            ),
            sample_shot("s10", ShotAspect::Wide, false, LumapStrength::BeatHit, 16.0),
            sample_shot(
                "s11",
                ShotAspect::Wide,
                false,
                LumapStrength::RoomEffect,
                16.0,
            ),
            sample_shot(
                "s12",
                ShotAspect::Wide,
                false,
                LumapStrength::Blackout,
                16.0,
            ),
        ];
        shots[1].picked_for_promo = true;
        FilmedShowPlan {
            title: "Wall Promo Cut".to_owned(),
            shots,
            uses_own_music: true,
            starts_from_dark_single_object: true,
            ends_with_blackout_shot: true,
            owner_requested_recording: true,
        }
    }

    #[test]
    fn valid_plan_is_ready_with_zero_issues() {
        let plan = valid_plan();
        let report = audit_filmed_show(&plan);
        assert!(report.is_ready_to_film(), "{}", report.summary());
        assert!(report.issues.is_empty());
        assert_eq!(report.upright_count, 4);
        assert_eq!(report.loop_count, 2);
        assert_eq!(report.sharp_count, 12);
        assert_eq!(report.picked_count, 1);
        assert!(report.summary().starts_with("READY"));
    }

    #[test]
    fn safety_d2_and_budget_violations_block_filming() {
        let mut plan = valid_plan();
        plan.owner_requested_recording = false;
        plan.uses_own_music = false;
        plan.shots[0].peak_channel = 255;
        plan.shots[1].flashes_per_sec = 4.5;
        plan.shots[2].aims_at_filmer = true;
        plan.shots[3].contains_people_or_labels = true;
        plan.shots[4].worst_frame_ms = Some(11.2);
        plan.shots[5].cue_id = "s01".to_owned();

        let report = audit_filmed_show(&plan);
        assert!(!report.is_ready_to_film());
        let kinds: HashSet<FilmIssueKind> = report.errors().map(|i| i.kind).collect();
        assert!(kinds.contains(&FilmIssueKind::OwnerDidNotRequestRecording));
        assert!(kinds.contains(&FilmIssueKind::NeedsOwnMusic));
        assert!(kinds.contains(&FilmIssueKind::PeakWhiteBurnout));
        assert!(kinds.contains(&FilmIssueKind::FlashRateExceeded));
        assert!(kinds.contains(&FilmIssueKind::AimsAtFilmer));
        assert!(kinds.contains(&FilmIssueKind::ContainsPeopleOrLabels));
        assert!(kinds.contains(&FilmIssueKind::FrameTimeOverBudget));
        assert!(kinds.contains(&FilmIssueKind::DuplicateCue));
    }

    #[test]
    fn missing_upright_loops_duration_and_blackout_are_caught() {
        let plan = FilmedShowPlan {
            title: "Short".to_owned(),
            shots: vec![sample_shot(
                "only",
                ShotAspect::Wide,
                false,
                LumapStrength::EdgeLockedLight,
                10.0,
            )],
            uses_own_music: true,
            starts_from_dark_single_object: false,
            ends_with_blackout_shot: false,
            owner_requested_recording: true,
        };
        let report = audit_filmed_show(&plan);
        assert!(!report.is_ready_to_film());
        let err_kinds: HashSet<FilmIssueKind> = report.errors().map(|i| i.kind).collect();
        assert!(err_kinds.contains(&FilmIssueKind::TooShort));
        assert!(err_kinds.contains(&FilmIssueKind::TooFewShots));
        assert!(err_kinds.contains(&FilmIssueKind::TooFewUpright));
        assert!(err_kinds.contains(&FilmIssueKind::TooFewLoops));
        assert!(err_kinds.contains(&FilmIssueKind::MissingDarkOpening));
        assert!(err_kinds.contains(&FilmIssueKind::MissingBlackoutEnding));
        assert!(report
            .warnings()
            .any(|i| i.kind == FilmIssueKind::MissingStrengthCoverage));
    }

    #[test]
    fn clamp_rgb_preserves_hue_and_respects_lens_cap() {
        assert_eq!(
            clamp_rgb_for_lens([200, 100, 50], MAX_SAFE_CHANNEL),
            [200, 100, 50]
        );
        let clamped = clamp_rgb_for_lens([255, 128, 0], 242);
        assert_eq!(clamped[0], 242);
        assert!((f64::from(clamped[1]) - 121.0).abs() <= 1.0);
        assert_eq!(clamped[2], 0);
        assert_eq!(clamp_rgb_for_lens([255, 255, 255], 255), [242, 242, 242]);
    }

    #[test]
    fn shot_lookup_and_tryout_checklist_match_plan() {
        let plan = valid_plan();
        let hit = shot_at_time(&plan, 17.5);
        assert!(hit.is_some());
        if let Some((shot, local)) = hit {
            assert_eq!(shot.cue_id, "s02");
            assert!((local - 1.5).abs() < 1e-9);
        }
        assert!(shot_at_time(&plan, -1.0).is_none());
        assert!(shot_at_time(&plan, 500.0).is_none());

        let checklist = format_tryout_checklist(&plan);
        assert!(checklist.contains("[s02] Shot s02 (upright, loop, 16s, 5.4 ms, sharp, picked)"));
        assert!(checklist.contains("[s12] Shot s12 (wide, 16s, 5.4 ms, sharp)"));
    }
}
