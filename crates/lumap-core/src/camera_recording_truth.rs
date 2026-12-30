//! Honest camera-pill wording, kept-photo tracking, and JSON-free camera errors.
//!
//! Guarantees that the camera pill never claims `"Nothing is recorded."` while a scan keeps a
//! room photo on disk, respects **Do not keep photos**, reports kept photos with a one-time
//! delete prompt, uses one canonical camera-switch name, announces scan start/end once to
//! screen readers, stays strictly laptop-only, and never leaks JSON braces into user errors.

/// Shown only when the camera is idle and neither scanning nor recording video.
pub const NOTHING_RECORDED_MSG: &str = "Nothing is recorded.";
/// Reassurance shown whenever camera imagery remains local.
pub const NOTHING_LEAVES_MSG: &str = "Nothing leaves this computer.";
/// Honest pill wording while a scan is keeping a room photo in the show folder.
pub const SCAN_KEEPS_PHOTO_MSG: &str =
    "The scan keeps one photo of your room, in this show's folder. Nothing leaves this computer.";
/// Honest pill wording while a scan runs with **Do not keep photos** switched on.
pub const SCAN_NO_PHOTO_MSG: &str =
    "Do not keep photos is on, so this scan keeps no room photo. Nothing leaves this computer.";
/// Pill wording while filming video.
pub const RECORDING_VIDEO_MSG: &str =
    "Recording video to this show's folder. Nothing leaves this computer.";
/// Switch label preventing scans from writing room photos to disk.
pub const DO_NOT_KEEP_PHOTOS_LABEL: &str = "Do not keep photos";
/// Cost shown directly under the **Do not keep photos** switch.
pub const DO_NOT_KEEP_PHOTOS_COST: &str =
    "Without the photo, lumap cannot show your room in Wall Sim or find edges again later.";
/// Button label opening the saved scan photo.
pub const SHOW_PHOTO_LABEL: &str = "Show the photo";
/// Message shown when a later feature asks for a photo that was intentionally not kept.
pub const MISSING_PHOTO_LATER_MSG: &str =
    "No room photo was kept for this scan, so Wall Sim and edge re-detection are unavailable.";
/// Plain-English busy message replacing raw JSON lab instructions.
pub const LAB_BUSY_USER_MSG: &str = "The camera is being used by the lab just now.";
/// Fallback message when an unexpected raw camera error contains braces or JSON keys.
pub const GENERIC_CAMERA_ERROR_MSG: &str =
    "The camera ran into a problem. Check that it is plugged in and try again.";
/// Canonical off-switch label used everywhere in the app.
pub const CAMERA_SWITCH_OFF_LABEL: &str = "Turn the camera off";
/// Canonical on-switch label used everywhere in the app.
pub const CAMERA_SWITCH_ON_LABEL: &str = "Turn the camera on";
/// Legacy switch names rejected by label checks.
pub const LEGACY_CAMERA_SWITCH_NAMES: &[&str] = &[
    "Turn the camera on again",
    "Disable camera",
    "Enable camera",
    "Mute camera",
];

/// Current activity driving the camera pill.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub enum CameraActivity {
    /// Camera is switched off.
    Off,
    /// Camera is open and idle (nothing written to disk).
    #[default]
    Idle,
    /// A structured-light scan is running.
    Scanning {
        /// Whether this scan is allowed to write a room photo to the show folder.
        keep_photos: bool,
    },
    /// Video recording is active.
    RecordingVideo,
    /// The lab harness currently owns the camera.
    LabBusy,
}

/// Laptop-only view model rendered by the camera pill.
#[derive(Debug, Clone, PartialEq, Eq)]
#[allow(
    clippy::struct_excessive_bools,
    reason = "These flags describe independent conditions."
)]
pub struct CameraPillView {
    /// Primary pill sentence (never `"Nothing is recorded."` while keeping photos or filming).
    pub headline: String,
    /// Secondary detail line (location, cost, or reassurance).
    pub detail: String,
    /// True when the **Show the photo** action should be offered.
    pub show_photo_button: bool,
    /// True when kept room photos exist and can be deleted.
    pub offer_delete_photos: bool,
    /// True exactly once when a scan starts and once when a scan ends.
    pub announce_for_screen_reader: bool,
    /// Always `false`: the camera pill stays on the laptop only and never renders on the wall.
    pub show_on_wall: bool,
}

/// Tracks room photos kept on disk for the current show.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct KeptPhotosState {
    /// Number of room photos currently kept with this show.
    pub count: usize,
    /// Human-readable location label (for example, `"this show's folder"`).
    pub folder_label: String,
}

impl Default for KeptPhotosState {
    fn default() -> Self {
        Self::new("this show's folder")
    }
}

impl KeptPhotosState {
    /// Creates an empty kept-photo tracker.
    #[must_use]
    pub fn new(folder_label: &str) -> Self {
        Self {
            count: 0,
            folder_label: folder_label.to_string(),
        }
    }

    /// Records that a scan saved one room photo to disk.
    pub fn record_photo(&mut self) {
        self.count = self.count.saturating_add(1);
    }

    /// Clears kept photos and returns how many were removed.
    pub fn delete_all(&mut self) -> usize {
        let removed = self.count;
        self.count = 0;
        removed
    }

    /// Confirmation prompt asking once before deleting kept photos, or `None` when none exist.
    #[must_use]
    pub fn delete_prompt(&self) -> Option<String> {
        if self.count == 0 {
            return None;
        }
        let noun = if self.count == 1 { "photo" } else { "photos" };
        Some(format!(
            "Delete the {} {noun} of your room kept with this show? This cannot be undone.",
            self.count
        ))
    }
}

/// State machine ensuring the camera pill, photo writes, and screen-reader announcements agree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CameraTruthTracker {
    activity: CameraActivity,
    keep_photos: bool,
    kept: KeptPhotosState,
    last_announced_scanning: bool,
    last_scan_skipped_photo: bool,
}

impl Default for CameraTruthTracker {
    fn default() -> Self {
        Self::new(true)
    }
}

impl CameraTruthTracker {
    /// Creates a new tracker; `keep_photos = true` matches the default scan behaviour.
    #[must_use]
    pub fn new(keep_photos: bool) -> Self {
        Self {
            activity: CameraActivity::Idle,
            keep_photos,
            kept: KeptPhotosState::default(),
            last_announced_scanning: false,
            last_scan_skipped_photo: false,
        }
    }

    /// Toggles the **Do not keep photos** preference (`keep_photos = false` disables saving).
    pub fn set_keep_photos(&mut self, keep_photos: bool) {
        self.keep_photos = keep_photos;
        if let CameraActivity::Scanning { .. } = self.activity {
            self.activity = CameraActivity::Scanning { keep_photos };
        }
    }

    /// True only when a running scan is permitted to write a room photo to disk.
    #[must_use]
    pub const fn may_write_scan_photo(&self) -> bool {
        matches!(
            self.activity,
            CameraActivity::Scanning { keep_photos: true }
        )
    }

    /// Current camera activity.
    #[must_use]
    pub const fn activity(&self) -> CameraActivity {
        self.activity
    }

    /// Read-only view of kept photos.
    #[must_use]
    pub const fn kept_photos(&self) -> &KeptPhotosState {
        &self.kept
    }

    /// Starts a scan using the current `keep_photos` setting.
    pub fn start_scan(&mut self) {
        self.activity = CameraActivity::Scanning {
            keep_photos: self.keep_photos,
        };
    }

    /// Finishes a scan, recording a kept photo only when `keep_photos` was enabled.
    pub fn finish_scan(&mut self) {
        if let CameraActivity::Scanning { keep_photos } = self.activity {
            if keep_photos {
                self.kept.record_photo();
                self.last_scan_skipped_photo = false;
            } else {
                self.last_scan_skipped_photo = true;
            }
            self.activity = CameraActivity::Idle;
        }
    }

    /// Enters or leaves video recording mode.
    pub fn set_recording_video(&mut self, recording: bool) {
        self.activity = if recording {
            CameraActivity::RecordingVideo
        } else {
            CameraActivity::Idle
        };
    }

    /// Marks the camera as busy with the lab harness or back to idle.
    pub fn set_lab_busy(&mut self, busy: bool) {
        self.activity = if busy {
            CameraActivity::LabBusy
        } else {
            CameraActivity::Idle
        };
    }

    /// Turns the camera off or back to idle.
    pub fn set_camera_off(&mut self, off: bool) {
        self.activity = if off {
            CameraActivity::Off
        } else {
            CameraActivity::Idle
        };
    }

    /// Deletes all kept photos tracked for this show and returns how many were removed.
    pub fn delete_kept_photos(&mut self) -> usize {
        self.kept.delete_all()
    }

    /// Explains why Wall Sim or edge re-detection cannot use the latest scan photo, if absent.
    #[must_use]
    pub const fn later_photo_unavailable_reason(&self) -> Option<&'static str> {
        if self.last_scan_skipped_photo && self.kept.count == 0 {
            Some(MISSING_PHOTO_LATER_MSG)
        } else {
            None
        }
    }

    /// Builds the honest laptop-only pill view and updates one-shot screen-reader state.
    pub fn pill_view(&mut self) -> CameraPillView {
        let is_scanning = matches!(self.activity, CameraActivity::Scanning { .. });
        let announce = is_scanning != self.last_announced_scanning;
        self.last_announced_scanning = is_scanning;

        let (headline, detail) = self.pill_copy();
        let has_kept = self.kept.count > 0;
        CameraPillView {
            headline,
            detail,
            show_photo_button: has_kept
                || matches!(
                    self.activity,
                    CameraActivity::Scanning { keep_photos: true }
                ),
            offer_delete_photos: has_kept,
            announce_for_screen_reader: announce,
            show_on_wall: false,
        }
    }

    fn pill_copy(&self) -> (String, String) {
        match self.activity {
            CameraActivity::Off => ("Camera is off.".to_string(), NOTHING_LEAVES_MSG.to_string()),
            CameraActivity::Idle => {
                if self.kept.count > 0 {
                    let noun = if self.kept.count == 1 {
                        "photo"
                    } else {
                        "photos"
                    };
                    (
                        format!(
                            "{} {noun} kept in {}.",
                            self.kept.count, self.kept.folder_label
                        ),
                        NOTHING_LEAVES_MSG.to_string(),
                    )
                } else {
                    (
                        NOTHING_RECORDED_MSG.to_string(),
                        NOTHING_LEAVES_MSG.to_string(),
                    )
                }
            }
            CameraActivity::Scanning { keep_photos: true } => (
                SCAN_KEEPS_PHOTO_MSG.to_string(),
                DO_NOT_KEEP_PHOTOS_COST.to_string(),
            ),
            CameraActivity::Scanning { keep_photos: false } => (
                SCAN_NO_PHOTO_MSG.to_string(),
                DO_NOT_KEEP_PHOTOS_COST.to_string(),
            ),
            CameraActivity::RecordingVideo => (
                RECORDING_VIDEO_MSG.to_string(),
                NOTHING_LEAVES_MSG.to_string(),
            ),
            CameraActivity::LabBusy => (
                LAB_BUSY_USER_MSG.to_string(),
                NOTHING_LEAVES_MSG.to_string(),
            ),
        }
    }
}

/// True when `text` appears to contain JSON braces or quoted protocol keys.
#[must_use]
pub fn contains_json_leak(text: &str) -> bool {
    text.contains('{') || text.contains('}') || text.contains("\":")
}

/// Converts any raw camera error string into plain English with zero braces or JSON keys.
#[must_use]
pub fn sanitize_camera_error_for_user(raw: &str) -> String {
    let trimmed = raw.trim();
    if trimmed.is_empty() {
        return GENERIC_CAMERA_ERROR_MSG.to_string();
    }
    let lower = trimmed.to_ascii_lowercase();
    if lower.contains("busy") && (lower.contains("lab") || contains_json_leak(trimmed)) {
        return LAB_BUSY_USER_MSG.to_string();
    }
    if contains_json_leak(trimmed) {
        return GENERIC_CAMERA_ERROR_MSG.to_string();
    }
    trimmed.to_string()
}

/// True when `label` matches a retired camera-switch name instead of the one canonical name.
#[must_use]
pub fn has_legacy_camera_switch_name(label: &str) -> bool {
    let trimmed = label.trim();
    LEGACY_CAMERA_SWITCH_NAMES
        .iter()
        .any(|legacy| legacy.eq_ignore_ascii_case(trimmed))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn pill_never_says_nothing_recorded_while_scan_keeps_photo() {
        let mut tracker = CameraTruthTracker::new(true);
        let idle = tracker.pill_view();
        assert_eq!(idle.headline, NOTHING_RECORDED_MSG);
        assert!(!idle.announce_for_screen_reader);
        assert!(!idle.show_on_wall);

        tracker.start_scan();
        assert!(tracker.may_write_scan_photo());
        let scanning = tracker.pill_view();
        assert_eq!(scanning.headline, SCAN_KEEPS_PHOTO_MSG);
        assert!(!scanning.headline.contains(NOTHING_RECORDED_MSG));
        assert!(scanning.show_photo_button);
        assert!(scanning.announce_for_screen_reader);
        assert!(!scanning.show_on_wall);

        // Repeated frame during the same scan does not re-announce.
        assert!(!tracker.pill_view().announce_for_screen_reader);

        tracker.finish_scan();
        let after = tracker.pill_view();
        assert!(after.announce_for_screen_reader);
        assert!(after.headline.contains("1 photo kept"));
        assert!(after.offer_delete_photos);
        assert!(!after.show_on_wall);
    }

    #[test]
    fn do_not_keep_photos_blocks_disk_write_and_explains_missing_photo_later() {
        let mut tracker = CameraTruthTracker::new(false);
        tracker.start_scan();
        assert!(!tracker.may_write_scan_photo());
        let scanning = tracker.pill_view();
        assert_eq!(scanning.headline, SCAN_NO_PHOTO_MSG);
        assert_eq!(scanning.detail, DO_NOT_KEEP_PHOTOS_COST);
        assert!(!scanning.show_photo_button);

        tracker.finish_scan();
        assert_eq!(tracker.kept_photos().count, 0);
        assert_eq!(
            tracker.later_photo_unavailable_reason(),
            Some(MISSING_PHOTO_LATER_MSG)
        );
    }

    #[test]
    fn delete_prompt_counts_photos_and_notes_irreversible() {
        let mut kept = KeptPhotosState::new("this show's folder");
        assert!(kept.delete_prompt().is_none());
        kept.record_photo();
        assert_eq!(
            kept.delete_prompt().as_deref(),
            Some("Delete the 1 photo of your room kept with this show? This cannot be undone.")
        );
        kept.record_photo();
        kept.record_photo();
        assert_eq!(
            kept.delete_prompt().as_deref(),
            Some("Delete the 3 photos of your room kept with this show? This cannot be undone.")
        );
        assert_eq!(kept.delete_all(), 3);
        assert!(kept.delete_prompt().is_none());
    }

    #[test]
    fn sanitizes_json_busy_and_raw_errors_to_plain_english() {
        let busy_raw =
            r#"The camera is busy until it is released with {"do": "camera", "busy": false}."#;
        let sanitized = sanitize_camera_error_for_user(busy_raw);
        assert_eq!(sanitized, LAB_BUSY_USER_MSG);
        assert!(!contains_json_leak(&sanitized));

        let other_json = r#"Camera failed: {"code": 5, "msg": "denied"}"#;
        let clean = sanitize_camera_error_for_user(other_json);
        assert_eq!(clean, GENERIC_CAMERA_ERROR_MSG);
        assert!(!contains_json_leak(&clean));

        assert_eq!(
            sanitize_camera_error_for_user("Camera cable was unplugged."),
            "Camera cable was unplugged."
        );
    }

    #[test]
    fn detects_legacy_camera_switch_names_and_allows_canonical_ones() {
        assert!(!has_legacy_camera_switch_name(CAMERA_SWITCH_OFF_LABEL));
        assert!(!has_legacy_camera_switch_name(CAMERA_SWITCH_ON_LABEL));
        for legacy in LEGACY_CAMERA_SWITCH_NAMES {
            assert!(has_legacy_camera_switch_name(legacy));
        }
    }

    #[test]
    fn all_user_copy_has_no_em_dashes_or_json_braces() {
        for s in [
            NOTHING_RECORDED_MSG,
            NOTHING_LEAVES_MSG,
            SCAN_KEEPS_PHOTO_MSG,
            SCAN_NO_PHOTO_MSG,
            RECORDING_VIDEO_MSG,
            DO_NOT_KEEP_PHOTOS_LABEL,
            DO_NOT_KEEP_PHOTOS_COST,
            SHOW_PHOTO_LABEL,
            MISSING_PHOTO_LATER_MSG,
            LAB_BUSY_USER_MSG,
            GENERIC_CAMERA_ERROR_MSG,
            CAMERA_SWITCH_OFF_LABEL,
            CAMERA_SWITCH_ON_LABEL,
        ] {
            assert!(!s.contains('\u{2014}'));
            assert!(!contains_json_leak(s));
        }
    }
}
