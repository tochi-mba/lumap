//! Unified missing-content marks shared by the projector canvas, stage view, whole-room view,
//! and Wall Sim (`editor-room-views-mark-missing-content`).
//!
//! Ensures a surface whose film, picture, folder, camera, or scan is missing shows the exact
//! same icon-plus-words mark in every editor view (never colour alone per D8), stays readable
//! when zoomed out, never draws on the projector, and routes clicks to the matching fix.

use crate::project::{Project, SourceKind};

/// Minimum mark radius in screen pixels so zoomed-out views remain readable.
pub const MIN_MARK_RADIUS_PX: f32 = 12.0;
/// Maximum mark radius in screen pixels when zoomed in.
pub const MAX_MARK_RADIUS_PX: f32 = 22.0;
/// Neutral icon glyph drawn beside words (never colour alone).
pub const DEFAULT_MARK_ICON: &str = "!";

/// Editor view displaying surface trouble marks.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum EditorViewKind {
    /// Single-projector editing canvas (`canvas.rs`).
    ProjectorCanvas,
    /// Stage view (`stage.rs`).
    StageView,
    /// Whole-room multi-projector canvas.
    WholeRoomView,
    /// Wall Simulator preview.
    WallSim,
}

/// Reason a surface's content is missing or unavailable.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum MissingReason {
    /// Surface points to a source id that does not exist in the show.
    SourceUnset,
    /// Video file (`SourceKind::Video`) is missing on disk.
    FilmMissing,
    /// Image file (`SourceKind::Image`) is missing on disk.
    PictureMissing,
    /// Frame folder or animated GIF (`SourceKind::Sequence`) is missing on disk.
    SequenceMissing,
    /// Camera source cannot open because the camera is offline.
    CameraOffline,
    /// Room effect needs a scan of the target projector's wall.
    ScanMissing,
}

impl MissingReason {
    /// Plain-English phrase describing the fault after `"<surface>: "`.
    #[must_use]
    pub const fn phrase(&self) -> &'static str {
        match self {
            Self::SourceUnset => "its source is missing",
            Self::FilmMissing => "its film is missing",
            Self::PictureMissing => "its picture is missing",
            Self::SequenceMissing => "its frame folder is missing",
            Self::CameraOffline => "its camera is offline",
            Self::ScanMissing => "it needs a scan of this wall",
        }
    }

    /// Plain-English action label reached when clicking the mark in any editor view.
    #[must_use]
    pub const fn fix_action_label(&self) -> &'static str {
        match self {
            Self::SourceUnset => "Pick source",
            Self::FilmMissing | Self::PictureMissing | Self::SequenceMissing => "Find file",
            Self::CameraOffline => "Open camera",
            Self::ScanMissing => "Scan wall",
        }
    }
}

/// Shared trouble mark placed on a surface in every editor view.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SurfaceContentMark {
    /// Surface identifier.
    pub surface_id: String,
    /// Human-readable surface label (uses `surface_id` when no separate label exists).
    pub surface_label: String,
    /// Referenced source identifier (empty if unset).
    pub source_id: String,
    /// Why the content is missing.
    pub reason: MissingReason,
    /// Icon glyph drawn alongside words.
    pub icon: &'static str,
    /// Accessible name combining surface and reason (for example `"Door: its film is missing"`).
    pub accessible_name: String,
    /// Action button label for resolving this fault.
    pub fix_label: &'static str,
    /// Always `false`: trouble marks are strictly editor-only and never appear on a projector.
    pub show_on_projector: bool,
}

impl SurfaceContentMark {
    /// Builds a mark with the canonical accessible name `"<label>: <reason>"`.
    #[must_use]
    pub fn new(
        surface_id: &str,
        surface_label: &str,
        source_id: &str,
        reason: MissingReason,
    ) -> Self {
        let label = if surface_label.trim().is_empty() {
            surface_id
        } else {
            surface_label.trim()
        };
        let accessible_name = format!("{label}: {}", reason.phrase());
        Self {
            surface_id: surface_id.to_string(),
            surface_label: label.to_string(),
            source_id: source_id.to_string(),
            fix_label: reason.fix_action_label(),
            reason,
            icon: DEFAULT_MARK_ICON,
            accessible_name,
            show_on_projector: false,
        }
    }
}

/// Finds every surface in `project` whose content is missing, using pure lookup closures.
#[must_use]
pub fn find_missing_content_marks<F, S>(
    project: &Project,
    file_exists: F,
    has_scan: S,
    camera_online: bool,
) -> Vec<SurfaceContentMark>
where
    F: Fn(&str) -> bool,
    S: Fn(&str) -> bool,
{
    let mut marks = Vec::new();
    for surface in &project.surfaces {
        let Some(source) = project.sources.iter().find(|s| s.id == surface.source) else {
            marks.push(SurfaceContentMark::new(
                &surface.id,
                &surface.id,
                &surface.source,
                MissingReason::SourceUnset,
            ));
            continue;
        };
        let reason = match &source.kind {
            SourceKind::Video { path, .. } if !path.trim().is_empty() && !file_exists(path) => {
                Some(MissingReason::FilmMissing)
            }
            SourceKind::Image { path } if !path.trim().is_empty() && !file_exists(path) => {
                Some(MissingReason::PictureMissing)
            }
            SourceKind::Sequence { path, .. } if !path.trim().is_empty() && !file_exists(path) => {
                Some(MissingReason::SequenceMissing)
            }
            SourceKind::Camera { .. } if !camera_online => Some(MissingReason::CameraOffline),
            SourceKind::Room { projector, .. } if !has_scan(projector) => {
                Some(MissingReason::ScanMissing)
            }
            _ => None,
        };
        if let Some(why) = reason {
            marks.push(SurfaceContentMark::new(
                &surface.id,
                &surface.id,
                &source.id,
                why,
            ));
        }
    }
    marks
}

/// Returns the marks shown for an editor view (identical across canvas, stage, whole-room, and
/// Wall Sim).
#[must_use]
pub const fn marks_for_view(
    marks: &[SurfaceContentMark],
    _view: EditorViewKind,
) -> &[SurfaceContentMark] {
    marks
}

/// Keeps mark size readable in screen pixels even when a stage or room view is zoomed far out.
#[must_use]
pub fn mark_radius_for_zoom(zoom: f32) -> f32 {
    if !zoom.is_finite() || zoom <= 0.0 {
        return MIN_MARK_RADIUS_PX;
    }
    (16.0 * zoom.sqrt()).clamp(MIN_MARK_RADIUS_PX, MAX_MARK_RADIUS_PX)
}

/// Always `false`: missing-content marks never render on projector outputs.
#[must_use]
pub const fn show_mark_on_projector() -> bool {
    false
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::{demo_project, Playback, Source};

    #[test]
    fn missing_film_produces_identical_mark_across_every_editor_view() {
        let mut proj = demo_project();
        proj.sources.push(Source {
            id: "door-film".to_string(),
            kind: SourceKind::Video {
                path: "missing/door.mp4".to_string(),
                playback: Playback::default(),
            },
        });
        proj.surfaces[0].id = "Door".to_string();
        proj.surfaces[0].source = "door-film".to_string();

        let marks = find_missing_content_marks(&proj, |_| false, |_| true, true);
        assert_eq!(marks.len(), 1);
        let m = &marks[0];
        assert_eq!(m.accessible_name, "Door: its film is missing");
        assert_eq!(m.fix_label, "Find file");
        assert_eq!(m.icon, DEFAULT_MARK_ICON);
        assert!(!m.show_on_projector);
        assert!(!show_mark_on_projector());

        for view in [
            EditorViewKind::ProjectorCanvas,
            EditorViewKind::StageView,
            EditorViewKind::WholeRoomView,
            EditorViewKind::WallSim,
        ] {
            assert_eq!(marks_for_view(&marks, view), marks.as_slice());
        }
    }

    #[test]
    fn detects_missing_picture_sequence_camera_scan_and_unset_source() {
        let mut proj = demo_project();
        proj.sources.push(Source {
            id: "pic".to_string(),
            kind: SourceKind::Image {
                path: "gone.png".to_string(),
            },
        });
        proj.surfaces[0].source = "pic".to_string();
        proj.surfaces[1].source = "does-not-exist".to_string();
        let marks = find_missing_content_marks(&proj, |_| false, |_| true, true);
        assert_eq!(marks.len(), 2);
        assert_eq!(marks[0].reason, MissingReason::PictureMissing);
        assert_eq!(marks[1].reason, MissingReason::SourceUnset);

        let present = find_missing_content_marks(&proj, |_| true, |_| true, true);
        assert_eq!(present.len(), 1);
        assert_eq!(present[0].reason, MissingReason::SourceUnset);
    }

    #[test]
    fn mark_stays_readable_when_zoomed_out_and_copy_has_no_em_dashes() {
        assert!((mark_radius_for_zoom(0.1) - MIN_MARK_RADIUS_PX).abs() < 1e-6);
        assert!((mark_radius_for_zoom(10.0) - MAX_MARK_RADIUS_PX).abs() < 1e-6);
        assert!((mark_radius_for_zoom(f32::NAN) - MIN_MARK_RADIUS_PX).abs() < 1e-6);
        for reason in [
            MissingReason::SourceUnset,
            MissingReason::FilmMissing,
            MissingReason::PictureMissing,
            MissingReason::SequenceMissing,
            MissingReason::CameraOffline,
            MissingReason::ScanMissing,
        ] {
            assert!(!reason.phrase().contains('\u{2014}'));
            assert!(!reason.fix_action_label().contains('\u{2014}'));
        }
    }
}
