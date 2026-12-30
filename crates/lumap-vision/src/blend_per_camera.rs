//! Per-camera validation, stale-edge clearing, and neighbour-off easing for measured edge blends.
//!
//! Structured-light overlap measurements only agree when every scan's camera coordinates live in
//! the same camera frame (same camera device and matching image size). This module:
//! - Refuses mixed-camera or mismatched-size scans with plain-English wording and a next step.
//! - Rescales coordinates safely only when the same camera changed resolution with the same aspect
//!   ratio.
//! - Reuses [`crate::overlap::blend_widths`] to compute current overlaps and clears blends on
//!   edges that no longer overlap, keeping a one-step undo snapshot.
//! - Eases a lifted ramp over [`NEIGHBOUR_RAMP_EASE_SECS`] when a neighbour output turns off or
//!   returns, so a live show never jumps or flashes.
//! - Generates the automatic overlap offer shown after scanning two overlapping projectors.

use crate::correspondence::{Edge, ProjectorMap};
use crate::overlap::blend_widths;
use std::fmt;

/// Plain-English refusal shown when scans come from different cameras.
pub const DIFFERENT_CAMERA_MSG: &str = "These scans were taken with different cameras, so lumap cannot compare them. Scan both projectors with the same camera, from one place.";
/// Plain-English note explaining that desktop-side-by-side blend suggestions are a guess.
pub const SUGGEST_GUESS_MSG: &str = "A guess of 12 %. Scan both projectors for a measured one.";
/// Automatic offer prompt shown after scanning two overlapping projectors.
pub const OFFER_BLEND_PROMPT: &str = "These two projectors overlap. Blend the seam?";
/// Primary button label accepting the automatic overlap offer.
pub const OFFER_BLEND_YES: &str = "Blend it";
/// Dismiss button label declining the automatic overlap offer.
pub const OFFER_BLEND_NO: &str = "Not now";
/// Duration (seconds) used to ease a ramp out or back in when a neighbour output toggles.
pub const NEIGHBOUR_RAMP_EASE_SECS: f64 = 0.5;
/// Maximum normalised blend width allowed on any single projector edge.
pub const MAX_BLEND_WIDTH: f64 = 0.5;
/// Minimum normalised overlap width treated as a real seam rather than noise.
pub const MIN_OVERLAP_WIDTH: f64 = 0.005;
/// Relative aspect-ratio tolerance allowed when rescaling same-camera resolutions.
const ASPECT_TOLERANCE: f64 = 0.01;

/// Camera identity and image dimensions associated with a structured-light scan.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CameraFrame {
    /// Stable camera identifier (empty means unknown camera).
    pub camera_id: String,
    /// Captured image width in pixels.
    pub cam_w: u32,
    /// Captured image height in pixels.
    pub cam_h: u32,
}

impl CameraFrame {
    /// True when both frames identify the same non-empty camera and exact pixel size.
    #[must_use]
    pub fn matches_exact(&self, other: &Self) -> bool {
        !self.camera_id.is_empty()
            && self.camera_id == other.camera_id
            && self.cam_w == other.cam_w
            && self.cam_h == other.cam_h
    }
}

/// One projector's structured-light map tagged with the camera frame that captured it.
#[derive(Debug, Clone)]
pub struct MeasuredScan {
    /// Projector identifier.
    pub projector_id: String,
    /// Camera and image dimensions used for this scan.
    pub frame: CameraFrame,
    /// Projector-to-camera correspondence map.
    pub map: ProjectorMap,
}

/// Single normalised blend width on one edge of one projector.
#[derive(Debug, Clone, PartialEq)]
pub struct BlendEdgeSetting {
    /// Projector identifier.
    pub projector_id: String,
    /// Blended edge on that projector.
    pub edge: Edge,
    /// Normalised width in `[0.0, 0.5]` (`0.0` means no blend).
    pub width: f64,
}

/// Reason why measured blends could not be compared across scans.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MeasuredBlendError {
    /// A scan did not record which camera took it.
    MissingCameraId {
        /// Projector whose scan lacked camera metadata.
        projector_id: String,
        /// Plain-English explanation.
        message: String,
    },
    /// Two scans came from different physical cameras.
    DifferentCameras {
        /// Frame of the reference scan.
        first: CameraFrame,
        /// Frame of the conflicting scan.
        second: CameraFrame,
        /// Plain-English refusal and next step.
        message: String,
    },
    /// Two scans came from the same camera at incompatible dimensions.
    DifferentSizes {
        /// Shared camera identifier.
        camera_id: String,
        /// Pixel dimensions of the reference scan.
        first_size: (u32, u32),
        /// Pixel dimensions of the conflicting scan.
        second_size: (u32, u32),
        /// Plain-English refusal and next step.
        message: String,
    },
}

impl MeasuredBlendError {
    /// Plain-English explanation suitable for showing directly in the UI.
    #[must_use]
    pub fn message(&self) -> &str {
        match self {
            Self::MissingCameraId { message, .. }
            | Self::DifferentCameras { message, .. }
            | Self::DifferentSizes { message, .. } => message,
        }
    }
}

impl fmt::Display for MeasuredBlendError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.message())
    }
}

impl std::error::Error for MeasuredBlendError {}

/// Result of measuring blends and clearing stale edges, with a one-step undo snapshot.
#[derive(Debug, Clone, PartialEq)]
pub struct MeasuredBlendChange {
    /// Previous edge widths before this operation (restore with [`undo_blend_change`]).
    pub previous: Vec<BlendEdgeSetting>,
    /// Updated edge widths after applying current overlaps and clearing stale ones.
    pub next: Vec<BlendEdgeSetting>,
    /// Number of edges given a measured overlap width above [`MIN_OVERLAP_WIDTH`].
    pub blended_seams: usize,
    /// Number of previously blended edges reset to `0.0` because they no longer overlap.
    pub cleared_edges: usize,
    /// Plain-English summary counting blended seams and cleared stale edges.
    pub status_line: String,
}

/// Automatic post-scan prompt offering to blend two overlapping projectors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OverlapOffer {
    /// First overlapping projector identifier.
    pub projector_a: String,
    /// Second overlapping projector identifier.
    pub projector_b: String,
    /// Plain-English prompt string.
    pub prompt: String,
    /// Accept button label.
    pub accept_label: String,
    /// Dismiss button label.
    pub dismiss_label: String,
}

/// Smooth ramp multiplier that hides an edge blend while its neighbour output is off.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct NeighbourRampState {
    active_factor: f64,
    target_factor: f64,
}

impl NeighbourRampState {
    /// Creates a ramp state matching whether the neighbour output is currently lit.
    #[must_use]
    pub fn new(neighbour_on: bool) -> Self {
        let initial = if neighbour_on { 1.0 } else { 0.0 };
        Self {
            active_factor: initial,
            target_factor: initial,
        }
    }

    /// Updates whether the neighbour output is currently lit.
    pub fn set_neighbour_on(&mut self, neighbour_on: bool) {
        self.target_factor = if neighbour_on { 1.0 } else { 0.0 };
    }

    /// Current blend multiplier in `[0.0, 1.0]`.
    #[must_use]
    pub fn factor(&self) -> f64 {
        self.active_factor
    }

    /// Advances the ease by `dt_secs` seconds and returns the updated multiplier.
    pub fn step(&mut self, dt_secs: f64) -> f64 {
        if !dt_secs.is_finite() || dt_secs <= 0.0 {
            return self.active_factor;
        }
        let max_step = dt_secs / NEIGHBOUR_RAMP_EASE_SECS;
        let diff = self.target_factor - self.active_factor;
        if diff.abs() <= max_step {
            self.active_factor = self.target_factor;
        } else {
            self.active_factor += diff.signum() * max_step;
        }
        self.active_factor = self.active_factor.clamp(0.0, 1.0);
        self.active_factor
    }

    /// Effective blend width after lifting the ramp while the neighbour is off.
    #[must_use]
    pub fn effective_width(&self, measured_width: f64) -> f64 {
        if !measured_width.is_finite() || measured_width <= 0.0 {
            return 0.0;
        }
        measured_width.clamp(0.0, MAX_BLEND_WIDTH) * self.active_factor
    }
}

/// Verifies that every scan in `scans` shares the same non-empty camera and exact pixel size.
///
/// # Errors
///
/// Returns [`MeasuredBlendError`] if any scan is missing its camera id or differs in camera id
/// or dimensions from the first scan.
pub fn validate_camera_frames(scans: &[MeasuredScan]) -> Result<CameraFrame, MeasuredBlendError> {
    let Some(first) = scans.first() else {
        return Ok(CameraFrame {
            camera_id: String::new(),
            cam_w: 0,
            cam_h: 0,
        });
    };
    if first.frame.camera_id.trim().is_empty() {
        return Err(MeasuredBlendError::MissingCameraId {
            projector_id: first.projector_id.clone(),
            message: DIFFERENT_CAMERA_MSG.to_string(),
        });
    }
    for scan in &scans[1..] {
        if scan.frame.camera_id.trim().is_empty() {
            return Err(MeasuredBlendError::MissingCameraId {
                projector_id: scan.projector_id.clone(),
                message: DIFFERENT_CAMERA_MSG.to_string(),
            });
        }
        if scan.frame.camera_id != first.frame.camera_id {
            return Err(MeasuredBlendError::DifferentCameras {
                first: first.frame.clone(),
                second: scan.frame.clone(),
                message: DIFFERENT_CAMERA_MSG.to_string(),
            });
        }
        if scan.frame.cam_w != first.frame.cam_w || scan.frame.cam_h != first.frame.cam_h {
            return Err(MeasuredBlendError::DifferentSizes {
                camera_id: first.frame.camera_id.clone(),
                first_size: (first.frame.cam_w, first.frame.cam_h),
                second_size: (scan.frame.cam_w, scan.frame.cam_h),
                message: format!(
                    "These scans were taken at different sizes ({}x{} and {}x{}). Rescan both projectors at the same camera size.",
                    first.frame.cam_w, first.frame.cam_h, scan.frame.cam_w, scan.frame.cam_h
                ),
            });
        }
    }
    Ok(first.frame.clone())
}

/// Rescales a camera-coordinate map between resolutions of the same camera when aspect ratios match.
///
/// Returns `None` if any dimension is zero or the aspect ratio differs beyond `ASPECT_TOLERANCE`.
#[must_use]
pub fn rescale_map_if_same_aspect(
    map: &ProjectorMap,
    from_w: u32,
    from_h: u32,
    to_w: u32,
    to_h: u32,
) -> Option<ProjectorMap> {
    if from_w == 0 || from_h == 0 || to_w == 0 || to_h == 0 {
        return None;
    }
    let aspect_from = f64::from(from_w) / f64::from(from_h);
    let aspect_to = f64::from(to_w) / f64::from(to_h);
    if ((aspect_from - aspect_to) / aspect_from).abs() > ASPECT_TOLERANCE {
        return None;
    }
    let sx = f32::from(u16::try_from(to_w).ok()?) / f32::from(u16::try_from(from_w).ok()?);
    let sy = f32::from(u16::try_from(to_h).ok()?) / f32::from(u16::try_from(from_h).ok()?);
    let cam = map
        .cam
        .iter()
        .map(|p| {
            if p[0].is_finite() && p[1].is_finite() {
                [p[0] * sx, p[1] * sy]
            } else {
                *p
            }
        })
        .collect();
    Some(ProjectorMap {
        proj_w: map.proj_w,
        proj_h: map.proj_h,
        cam,
        filled: map.filled.clone(),
        guessed: map.guessed.clone(),
    })
}

fn find_edge_width(settings: &[BlendEdgeSetting], projector_id: &str, edge: Edge) -> f64 {
    settings
        .iter()
        .find(|s| s.projector_id == projector_id && s.edge == edge)
        .map_or(0.0, |s| s.width)
}

fn format_blend_status(blended_seams: usize, cleared_edges: usize) -> String {
    let seam_word = if blended_seams == 1 { "seam" } else { "seams" };
    let edge_word = if cleared_edges == 1 { "edge" } else { "edges" };
    match (blended_seams, cleared_edges) {
        (0, 0) => "No overlapping edges found. No blends changed.".to_string(),
        (b, 0) => format!("Blended {b} {seam_word}."),
        (0, c) => format!("Took the blend off {c} {edge_word} that no longer overlaps."),
        (b, c) => format!(
            "Blended {b} {seam_word}. Took the blend off {c} {edge_word} that no longer overlaps."
        ),
    }
}

fn upsert_edge(out: &mut Vec<BlendEdgeSetting>, projector_id: &str, edge: Edge, width: f64) {
    if let Some(slot) = out
        .iter_mut()
        .find(|s| s.projector_id == projector_id && s.edge == edge)
    {
        slot.width = width;
    } else {
        out.push(BlendEdgeSetting {
            projector_id: projector_id.to_string(),
            edge,
            width,
        });
    }
}

/// Measures overlaps across compatible scans and clears stale blends on non-overlapping edges.
///
/// # Errors
///
/// Returns [`MeasuredBlendError`] if scans come from different cameras, mismatched sizes, or
/// lack camera metadata.
pub fn measure_per_camera_blends(
    scans: &[MeasuredScan],
    existing: &[BlendEdgeSetting],
) -> Result<MeasuredBlendChange, MeasuredBlendError> {
    let frame = validate_camera_frames(scans)?;
    let maps: Vec<ProjectorMap> = scans.iter().map(|s| s.map.clone()).collect();
    let overlaps = blend_widths(&maps, frame.cam_w, frame.cam_h);

    let mut next = existing.to_vec();
    let mut blended_seams = 0usize;
    let mut cleared_edges = 0usize;

    for (idx, scan) in scans.iter().enumerate() {
        for edge in [Edge::Left, Edge::Right, Edge::Top, Edge::Bottom] {
            let measured = overlaps
                .iter()
                .find(|o| o.projector == idx && o.edge == edge)
                .map_or(0.0, |o| o.width.clamp(0.0, MAX_BLEND_WIDTH));
            let prev_w = find_edge_width(existing, &scan.projector_id, edge);
            if measured >= MIN_OVERLAP_WIDTH {
                upsert_edge(&mut next, &scan.projector_id, edge, measured);
                blended_seams += 1;
            } else if prev_w > 0.0 {
                upsert_edge(&mut next, &scan.projector_id, edge, 0.0);
                cleared_edges += 1;
            }
        }
    }

    Ok(MeasuredBlendChange {
        previous: existing.to_vec(),
        next,
        blended_seams,
        cleared_edges,
        status_line: format_blend_status(blended_seams, cleared_edges),
    })
}

/// Restores every edge blend to the state captured before `change`.
#[must_use]
pub fn undo_blend_change(change: &MeasuredBlendChange) -> Vec<BlendEdgeSetting> {
    change.previous.clone()
}

/// Builds the automatic overlap offer when at least two compatible scans overlap.
#[must_use]
pub fn overlap_offer_after_scan(scans: &[MeasuredScan]) -> Option<OverlapOffer> {
    if scans.len() < 2 {
        return None;
    }
    let frame = validate_camera_frames(scans).ok()?;
    let maps: Vec<ProjectorMap> = scans.iter().map(|s| s.map.clone()).collect();
    let overlaps = blend_widths(&maps, frame.cam_w, frame.cam_h);
    let mut overlapping_projectors = Vec::new();
    for ov in overlaps {
        if ov.width >= MIN_OVERLAP_WIDTH {
            let pid = &scans[ov.projector].projector_id;
            if !overlapping_projectors.contains(pid) {
                overlapping_projectors.push(pid.clone());
            }
        }
    }
    if overlapping_projectors.len() < 2 {
        return None;
    }
    Some(OverlapOffer {
        projector_a: overlapping_projectors[0].clone(),
        projector_b: overlapping_projectors[1].clone(),
        prompt: OFFER_BLEND_PROMPT.to_string(),
        accept_label: OFFER_BLEND_YES.to_string(),
        dismiss_label: OFFER_BLEND_NO.to_string(),
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rect_map(x0: f32, y0: f32, x1: f32, y1: f32) -> ProjectorMap {
        let (pw, ph) = (10u32, 10u32);
        let mut cam = Vec::with_capacity((pw * ph) as usize);
        for y in 0..ph {
            let fy = f32::from(u16::try_from(y).unwrap_or(0))
                / f32::from(u16::try_from(ph - 1).unwrap_or(1));
            for x in 0..pw {
                let fx = f32::from(u16::try_from(x).unwrap_or(0))
                    / f32::from(u16::try_from(pw - 1).unwrap_or(1));
                cam.push([x0 + (x1 - x0) * fx, y0 + (y1 - y0) * fy]);
            }
        }
        ProjectorMap {
            proj_w: pw,
            proj_h: ph,
            cam,
            filled: Vec::new(),
            guessed: Vec::new(),
        }
    }

    fn scan(id: &str, cam_id: &str, cam_w: u32, cam_h: u32, map: ProjectorMap) -> MeasuredScan {
        MeasuredScan {
            projector_id: id.to_string(),
            frame: CameraFrame {
                camera_id: cam_id.to_string(),
                cam_w,
                cam_h,
            },
            map,
        }
    }

    #[test]
    fn refuses_different_cameras_and_different_sizes_with_plain_words() {
        let a = scan("p1", "cam-a", 1280, 720, rect_map(0.0, 0.0, 600.0, 500.0));
        let b_cam = scan(
            "p2",
            "cam-b",
            1280,
            720,
            rect_map(400.0, 0.0, 1000.0, 500.0),
        );
        let err = measure_per_camera_blends(&[a.clone(), b_cam], &[]);
        assert!(matches!(
            err,
            Err(MeasuredBlendError::DifferentCameras { .. })
        ));
        if let Err(e) = err {
            assert_eq!(e.message(), DIFFERENT_CAMERA_MSG);
        }

        let b_size = scan(
            "p2",
            "cam-a",
            1920,
            1080,
            rect_map(400.0, 0.0, 1000.0, 500.0),
        );
        let err2 = measure_per_camera_blends(&[a, b_size], &[]);
        assert!(matches!(
            err2,
            Err(MeasuredBlendError::DifferentSizes { .. })
        ));
    }

    #[test]
    fn clears_stale_blend_when_overlap_is_gone_and_undo_restores_all() {
        let a = scan("p1", "cam-a", 1280, 720, rect_map(0.0, 0.0, 400.0, 400.0));
        let b = scan(
            "p2",
            "cam-a",
            1280,
            720,
            rect_map(600.0, 0.0, 1000.0, 400.0),
        );
        let existing = vec![BlendEdgeSetting {
            projector_id: "p1".to_string(),
            edge: Edge::Right,
            width: 0.15,
        }];
        let change = measure_per_camera_blends(&[a, b], &existing);
        assert!(change.is_ok());
        let Ok(c) = change else { return };
        assert_eq!(c.blended_seams, 0);
        assert_eq!(c.cleared_edges, 1);
        assert!(find_edge_width(&c.next, "p1", Edge::Right).abs() < 1e-12);
        assert_eq!(
            c.status_line,
            "Took the blend off 1 edge that no longer overlaps."
        );
        let restored = undo_blend_change(&c);
        assert_eq!(restored, existing);
    }

    #[test]
    fn overlapping_same_camera_scans_blend_seam_and_trigger_offer() {
        let a = scan("p1", "cam-a", 1280, 720, rect_map(0.0, 0.0, 600.0, 400.0));
        let b = scan(
            "p2",
            "cam-a",
            1280,
            720,
            rect_map(450.0, 0.0, 1050.0, 400.0),
        );
        let offer = overlap_offer_after_scan(&[a.clone(), b.clone()]);
        assert!(offer.is_some());
        if let Some(o) = offer {
            assert_eq!(o.prompt, OFFER_BLEND_PROMPT);
            assert_eq!(o.accept_label, OFFER_BLEND_YES);
            assert_eq!(o.dismiss_label, OFFER_BLEND_NO);
        }
        let change = measure_per_camera_blends(&[a, b], &[]);
        assert!(change.is_ok());
        let Ok(c) = change else { return };
        assert!(c.blended_seams >= 2);
        assert!(find_edge_width(&c.next, "p1", Edge::Right) > 0.1);
        assert!(find_edge_width(&c.next, "p2", Edge::Left) > 0.1);
    }

    #[test]
    fn neighbour_ramp_eases_out_over_half_second_and_returns_smoothly() {
        let mut ramp = NeighbourRampState::new(true);
        assert!((ramp.effective_width(0.2) - 0.2).abs() < 1e-12);
        ramp.set_neighbour_on(false);
        let mid = ramp.step(0.25);
        assert!((mid - 0.5).abs() < 1e-12);
        assert!((ramp.effective_width(0.2) - 0.1).abs() < 1e-12);
        assert!((ramp.step(0.25) - 0.0).abs() < 1e-12);
        assert!((ramp.effective_width(0.2) - 0.0).abs() < 1e-12);

        ramp.set_neighbour_on(true);
        assert!((ramp.step(0.5) - 1.0).abs() < 1e-12);
        assert!((ramp.effective_width(0.2) - 0.2).abs() < 1e-12);
    }

    #[test]
    fn rescale_map_keeps_matching_aspect_and_refuses_mismatch() {
        let map = rect_map(0.0, 0.0, 640.0, 360.0);
        let scaled = rescale_map_if_same_aspect(&map, 1280, 720, 1920, 1080);
        assert!(scaled.is_some());
        if let Some(m) = scaled {
            let Some(&last) = m.cam.last() else {
                panic!("expected scaled map to contain camera pixels");
            };
            assert!((last[0] - 960.0).abs() < 1e-3);
            assert!((last[1] - 540.0).abs() < 1e-3);
        }
        assert!(rescale_map_if_same_aspect(&map, 1280, 720, 1280, 960).is_none());
    }

    #[test]
    fn status_line_uses_exact_counts_and_copy_has_no_em_dashes() {
        assert_eq!(
            format_blend_status(1, 1),
            "Blended 1 seam. Took the blend off 1 edge that no longer overlaps."
        );
        assert_eq!(
            format_blend_status(2, 3),
            "Blended 2 seams. Took the blend off 3 edges that no longer overlaps."
        );
        for s in [
            DIFFERENT_CAMERA_MSG,
            SUGGEST_GUESS_MSG,
            OFFER_BLEND_PROMPT,
            OFFER_BLEND_YES,
            OFFER_BLEND_NO,
        ] {
            assert!(!s.contains('\u{2014}'));
        }
    }
}
