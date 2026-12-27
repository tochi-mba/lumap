//! Fail-closed movement guard for secondary (and optionally main) cameras.
//!
//! A fine nudge check that only searches ~12 px can miss a camera that was moved far (for
//! example 40 px) while switched off: too few patches match, so it reports neither nudged nor
//! still and leaves `lost_proof` false. This module flips the default to **fail-closed**:
//!
//! - On start or reconnect, a camera begins in [`PoseState::Unconfirmed`] and may NOT place
//!   hands or trigger a takeover (not even during the first half-second).
//! - Hand placement is allowed only after positive [`PoseState::Still`] confirmation across
//!   consecutive frames matching the scan reference within [`STILL_MAX_SHIFT_PX`].
//! - Too few matched patches or a large shift (such as 40 px) locks out handover with a plain
//!   explanation.
//! - A dim room never silently blocks a stationary camera: it reports
//!   [`PoseState::TooDimToConfirm`] in plain words so the user knows why.

use crate::image::Gray;

/// Maximum median patch shift (pixels) still accepted as "standing still".
pub const STILL_MAX_SHIFT_PX: f64 = 2.5;
/// Consecutive confirmed-still frames required before allowing hand handover.
pub const REQUIRED_STILL_FRAMES: u32 = 3;
/// Minimum fraction of eligible reference patches that must match cleanly.
pub const MIN_MATCH_RATIO: f64 = 0.55;
/// Minimum per-patch intensity spread (0..255) for a patch to carry texture.
pub const MIN_PATCH_CONTRAST: f64 = 10.0;
/// Mean frame brightness (`0.0..=1.0`) below which the room counts as dim.
pub const DIM_ROOM_LUMA: f64 = 0.14;
/// Radius of each sampled square reference patch (`7 x 7` pixels).
const PATCH_RADIUS: i64 = 3;
/// Coarse search step inside `assess_frame_shift` before local refinement.
const COARSE_STEP: i64 = 4;
/// Maximum search displacement in pixels (catches 40+ px moves cleanly).
pub const MAX_SEARCH_PX: i64 = 48;

/// Whether the guarded camera is the primary or a secondary camera.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CameraRole {
    /// Primary scan camera.
    Main,
    /// Additional camera taking over hands or coverage.
    Secondary,
}

/// Trust state of a camera's physical pose relative to its scan reference frame.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PoseState {
    /// Just started or reconnected; not yet confirmed in place (no handover allowed).
    Unconfirmed,
    /// Positively confirmed standing still at its scan position.
    Still,
    /// Detected a small bump or large move since the scan.
    MovedFar,
    /// Too few patches matched in a lit room (likely moved beyond the search window).
    LostMatch,
    /// Room is too dim to confirm patches cleanly (not assumed moved).
    TooDimToConfirm,
    /// Frame dimensions did not match the scan reference.
    SizeMismatch,
}

impl PoseState {
    /// Plain-language status message explaining why hands are allowed or held back.
    #[must_use]
    pub const fn plain_reason(self) -> &'static str {
        match self {
            Self::Unconfirmed => "Checking that this camera has not moved yet.",
            Self::Still => "Confirmed in place since its scan.",
            Self::MovedFar => {
                "This camera moved far since its scan. Scan or re-aim it before it follows hands."
            }
            Self::LostMatch => {
                "Could not match this camera to its scan. Check that it has not moved."
            }
            Self::TooDimToConfirm => {
                "The room is too dim to confirm this camera has not moved. Turn a light up or run a quick check."
            }
            Self::SizeMismatch => {
                "This camera changed picture size since its scan. Scan again before it follows hands."
            }
        }
    }

    /// Suggested recovery button label, when action is needed.
    #[must_use]
    pub const fn action_label(self) -> Option<&'static str> {
        match self {
            Self::Still | Self::Unconfirmed => None,
            Self::MovedFar | Self::SizeMismatch => Some("Scan again"),
            Self::LostMatch | Self::TooDimToConfirm => Some("Check it"),
        }
    }
}

/// Summary of matching a live camera frame against its scan reference.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct FrameMatchReport {
    /// Number of textured patches that matched cleanly.
    pub matched_patches: usize,
    /// Total textured patches evaluated.
    pub eligible_patches: usize,
    /// Median shift (pixels) among matched patches (`None` if none matched).
    pub median_shift_px: Option<f64>,
    /// Mean frame brightness (`0.0..=1.0`).
    pub mean_luma: f64,
    /// True when frame dimensions matched the reference image.
    pub size_matches: bool,
}

impl FrameMatchReport {
    /// Fraction of eligible patches that matched (`0.0..=1.0`).
    #[must_use]
    pub fn match_ratio(&self) -> f64 {
        if self.eligible_patches == 0 {
            0.0
        } else {
            self.matched_patches as f64 / self.eligible_patches as f64
        }
    }
}

/// Decision returned by [`SecondCamGuard::observe_report`] / [`SecondCamGuard::observe_frame`].
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PoseVerdict {
    /// Current fail-closed pose state.
    pub state: PoseState,
    /// True ONLY when positively confirmed [`PoseState::Still`].
    pub may_place_hands: bool,
    /// Consecutive confirmed-still frames seen so far.
    pub still_streak: u32,
    /// Plain explanation for UI cards and diagnostics.
    pub reason: &'static str,
    /// Optional action button label.
    pub action: Option<&'static str>,
}

/// Fail-closed pose guard that prevents an unconfirmed or moved-far camera from taking over.
#[derive(Debug, Clone)]
pub struct SecondCamGuard {
    role: CameraRole,
    state: PoseState,
    still_streak: u32,
    required_still: u32,
}

impl SecondCamGuard {
    /// Creates a new guard starting in [`PoseState::Unconfirmed`] (fail-closed).
    #[must_use]
    pub const fn new(role: CameraRole) -> Self {
        Self {
            role,
            state: PoseState::Unconfirmed,
            still_streak: 0,
            required_still: REQUIRED_STILL_FRAMES,
        }
    }

    /// Role of the guarded camera.
    #[must_use]
    pub const fn role(&self) -> CameraRole {
        self.role
    }

    /// Current pose state.
    #[must_use]
    pub const fn state(&self) -> PoseState {
        self.state
    }

    /// Returns `true` only when the camera has been positively confirmed still.
    #[must_use]
    pub const fn may_place_hands(&self) -> bool {
        matches!(self.state, PoseState::Still)
    }

    /// Resets the guard on camera disconnect, restart, or new scan reference.
    pub fn reset(&mut self) {
        self.state = PoseState::Unconfirmed;
        self.still_streak = 0;
    }

    /// Evaluates a pre-computed [`FrameMatchReport`] (for example from an existing nudge check).
    pub fn observe_report(&mut self, report: &FrameMatchReport) -> PoseVerdict {
        if !report.size_matches {
            self.still_streak = 0;
            self.state = PoseState::SizeMismatch;
            return self.verdict();
        }
        let dim = !report.mean_luma.is_finite() || report.mean_luma < DIM_ROOM_LUMA;
        if report.eligible_patches == 0 {
            self.still_streak = 0;
            self.state = if dim {
                PoseState::TooDimToConfirm
            } else {
                PoseState::LostMatch
            };
            return self.verdict();
        }
        let ratio = report.match_ratio();
        let shift = report.median_shift_px.unwrap_or(f64::INFINITY);
        if ratio < MIN_MATCH_RATIO || !shift.is_finite() {
            self.still_streak = 0;
            self.state = if dim {
                PoseState::TooDimToConfirm
            } else {
                PoseState::LostMatch
            };
            return self.verdict();
        }
        if shift > STILL_MAX_SHIFT_PX {
            self.still_streak = 0;
            self.state = PoseState::MovedFar;
            return self.verdict();
        }
        self.still_streak = self.still_streak.saturating_add(1);
        self.state = if self.still_streak >= self.required_still {
            PoseState::Still
        } else {
            PoseState::Unconfirmed
        };
        self.verdict()
    }

    /// Compares `current` directly against the scan `reference` frame and updates trust state.
    pub fn observe_frame(&mut self, reference: &Gray, current: &Gray) -> PoseVerdict {
        let report = assess_frame_shift(reference, current, MAX_SEARCH_PX);
        self.observe_report(&report)
    }

    fn verdict(&self) -> PoseVerdict {
        PoseVerdict {
            state: self.state,
            may_place_hands: self.may_place_hands(),
            still_streak: self.still_streak,
            reason: self.state.plain_reason(),
            action: self.state.action_label(),
        }
    }
}

/// Samples a deterministic `4 x 3` grid of textured patches in `reference` and searches up to
/// `max_search_px` in `current` using coarse-to-fine mean-normalised absolute difference.
#[must_use]
pub fn assess_frame_shift(
    reference: &Gray,
    current: &Gray,
    max_search_px: i64,
) -> FrameMatchReport {
    let size_matches = reference.width == current.width
        && reference.height == current.height
        && reference.width > 0
        && reference.height > 0
        && reference.is_consistent()
        && current.is_consistent();
    if !size_matches {
        return FrameMatchReport {
            matched_patches: 0,
            eligible_patches: 0,
            median_shift_px: None,
            mean_luma: 0.0,
            size_matches: false,
        };
    }
    let mean_luma = if current.data.is_empty() {
        0.0
    } else {
        let sum: u64 = current.data.iter().map(|&b| u64::from(b)).sum();
        sum as f64 / (current.data.len() as f64 * 255.0)
    };
    let search = max_search_px.clamp(4, MAX_SEARCH_PX);
    let (w, h) = (i64::from(reference.width), i64::from(reference.height));
    let mut shifts = Vec::with_capacity(12);
    let mut eligible = 0usize;

    for gy in 0..3 {
        let cy = h * (gy + 1) / 4;
        for gx in 0..4 {
            let cx = w * (gx + 1) / 5;
            if cx - PATCH_RADIUS < 0
                || cx + PATCH_RADIUS >= w
                || cy - PATCH_RADIUS < 0
                || cy + PATCH_RADIUS >= h
            {
                continue;
            }
            let (ref_mean, ref_spread) = patch_stats(reference, cx, cy);
            if ref_spread < MIN_PATCH_CONTRAST {
                continue;
            }
            eligible += 1;
            if let Some((dx, dy, err)) =
                find_best_shift(reference, current, (cx, cy, ref_mean), search)
            {
                if err <= ref_spread * 0.45 {
                    shifts.push((dx as f64).hypot(dy as f64));
                }
            }
        }
    }
    shifts.sort_by(f64::total_cmp);
    let median_shift_px = if shifts.is_empty() {
        None
    } else {
        Some(shifts[shifts.len() / 2])
    };
    FrameMatchReport {
        matched_patches: shifts.len(),
        eligible_patches: eligible,
        median_shift_px,
        mean_luma,
        size_matches: true,
    }
}

fn patch_stats(img: &Gray, cx: i64, cy: i64) -> (f64, f64) {
    let mut sum = 0.0;
    let mut min_v = 255.0f64;
    let mut max_v = 0.0f64;
    let mut n = 0.0_f64;
    for dy in -PATCH_RADIUS..=PATCH_RADIUS {
        for dx in -PATCH_RADIUS..=PATCH_RADIUS {
            let v = f64::from(img.get((cx + dx) as u32, (cy + dy) as u32));
            sum += v;
            min_v = min_v.min(v);
            max_v = max_v.max(v);
            n += 1.0;
        }
    }
    (sum / n.max(1.0), max_v - min_v)
}

fn patch_error(
    reference: &Gray,
    current: &Gray,
    (cx, cy, ref_mean): (i64, i64, f64),
    (sx, sy): (i64, i64),
) -> f64 {
    let (w, h) = (i64::from(current.width), i64::from(current.height));
    if cx + sx - PATCH_RADIUS < 0
        || cx + sx + PATCH_RADIUS >= w
        || cy + sy - PATCH_RADIUS < 0
        || cy + sy + PATCH_RADIUS >= h
    {
        return f64::INFINITY;
    }
    let mut cur_sum = 0.0;
    let mut n = 0.0_f64;
    for dy in -PATCH_RADIUS..=PATCH_RADIUS {
        for dx in -PATCH_RADIUS..=PATCH_RADIUS {
            cur_sum += f64::from(current.get((cx + sx + dx) as u32, (cy + sy + dy) as u32));
            n += 1.0;
        }
    }
    let cur_mean = cur_sum / n.max(1.0);
    let mut diff = 0.0;
    for dy in -PATCH_RADIUS..=PATCH_RADIUS {
        for dx in -PATCH_RADIUS..=PATCH_RADIUS {
            let r = f64::from(reference.get((cx + dx) as u32, (cy + dy) as u32)) - ref_mean;
            let c = f64::from(current.get((cx + sx + dx) as u32, (cy + sy + dy) as u32)) - cur_mean;
            diff += (r - c).abs();
        }
    }
    diff / n.max(1.0)
}

fn find_best_shift(
    reference: &Gray,
    current: &Gray,
    patch: (i64, i64, f64),
    search: i64,
) -> Option<(i64, i64, f64)> {
    let mut best = (0i64, 0i64, f64::INFINITY);
    let mut sy = -search;
    while sy <= search {
        let mut sx = -search;
        while sx <= search {
            let err = patch_error(reference, current, patch, (sx, sy));
            if err < best.2 {
                best = (sx, sy, err);
            }
            sx += COARSE_STEP;
        }
        sy += COARSE_STEP;
    }
    // Refine locally in 1 px steps around the best coarse match.
    let (bcx, bcy) = (best.0, best.1);
    for dy in -COARSE_STEP..=COARSE_STEP {
        for dx in -COARSE_STEP..=COARSE_STEP {
            let sx = (bcx + dx).clamp(-search, search);
            let sy = (bcy + dy).clamp(-search, search);
            let err = patch_error(reference, current, patch, (sx, sy));
            if err < best.2 {
                best = (sx, sy, err);
            }
        }
    }
    best.2.is_finite().then_some(best)
}

#[cfg(test)]
#[allow(clippy::float_cmp)]
mod tests {
    use super::*;

    fn textured_room(shift_x: i64, shift_y: i64, brightness: f64) -> Gray {
        Gray::from_fn(240, 160, |x, y| {
            let sx = i64::from(x) - shift_x;
            let sy = i64::from(y) - shift_y;
            let wave = ((sx as f64 * 0.21).sin() * (sy as f64 * 0.17).cos() * 0.5 + 0.5) * 160.0;
            let stripe = if ((sx / 18) + (sy / 14)) % 2 == 0 {
                45.0
            } else {
                0.0
            };
            ((wave + stripe + 30.0) * brightness)
                .round()
                .clamp(0.0, 255.0) as u8
        })
    }

    #[test]
    fn starts_unconfirmed_and_needs_positive_still_frames() {
        let reference = textured_room(0, 0, 1.0);
        let mut guard = SecondCamGuard::new(CameraRole::Secondary);
        assert!(!guard.may_place_hands());
        assert_eq!(guard.state(), PoseState::Unconfirmed);

        for i in 1..REQUIRED_STILL_FRAMES {
            let v = guard.observe_frame(&reference, &reference);
            assert!(!v.may_place_hands, "frame {i} should not confirm yet");
        }
        let ok = guard.observe_frame(&reference, &reference);
        assert!(ok.may_place_hands);
        assert_eq!(ok.state, PoseState::Still);
    }

    #[test]
    fn camera_moved_40_px_while_off_blocks_handover() {
        let reference = textured_room(0, 0, 1.0);
        let moved = textured_room(40, 0, 1.0);
        let mut guard = SecondCamGuard::new(CameraRole::Secondary);
        let v = guard.observe_frame(&reference, &moved);
        assert!(!v.may_place_hands);
        assert!(
            matches!(v.state, PoseState::MovedFar | PoseState::LostMatch),
            "unexpected state: {:?}",
            v.state
        );
        assert!(v.action.is_some());
    }

    #[test]
    fn neither_nudged_nor_still_report_stays_locked_out() {
        let mut guard = SecondCamGuard::new(CameraRole::Secondary);
        let report = FrameMatchReport {
            matched_patches: 1,
            eligible_patches: 12,
            median_shift_px: Some(0.5),
            mean_luma: 0.45,
            size_matches: true,
        };
        let v = guard.observe_report(&report);
        assert!(!v.may_place_hands);
        assert_eq!(v.state, PoseState::LostMatch);
        assert_eq!(v.action, Some("Check it"));
    }

    #[test]
    fn dim_room_explains_why_without_calling_camera_moved() {
        let mut guard = SecondCamGuard::new(CameraRole::Secondary);
        let report = FrameMatchReport {
            matched_patches: 0,
            eligible_patches: 12,
            median_shift_px: None,
            mean_luma: 0.05,
            size_matches: true,
        };
        let v = guard.observe_report(&report);
        assert!(!v.may_place_hands);
        assert_eq!(v.state, PoseState::TooDimToConfirm);
        assert!(v.reason.contains("too dim"));
    }

    #[test]
    fn size_mismatch_and_reset_clear_still_streak() {
        let reference = textured_room(0, 0, 1.0);
        let mut guard = SecondCamGuard::new(CameraRole::Main);
        for _ in 0..REQUIRED_STILL_FRAMES {
            let _ = guard.observe_frame(&reference, &reference);
        }
        assert!(guard.may_place_hands());

        let wrong_size = Gray::new(160, 120);
        let bad = guard.observe_frame(&reference, &wrong_size);
        assert!(!bad.may_place_hands);
        assert_eq!(bad.state, PoseState::SizeMismatch);

        guard.reset();
        assert_eq!(guard.state(), PoseState::Unconfirmed);
        assert!(!guard.may_place_hands());
    }
}
