//! Single authoritative policy table for what every feature does when a camera does not see the
//! wall (`every-feature-asks-the-camera-first`).
//!
//! Covers all 13 rows of the table in `todo/every-feature-asks-the-camera-first.md`:
//! - Nothing except a scan is ever blocked.
//! - Uses one shared phrase: `"the camera does not see the wall"` (never `"the projector moved"`
//!   when the camera cannot see it).
//! - Guarded helpers prevent the two named bugs:
//!   - [`crop_box_camera_allowed`] prevents cropping a recording to another camera's scan box.
//!   - [`pick_brightness_camera`] prevents a desk camera from setting the room's brightness.

/// Button opening the camera aiming view.
pub const AIM_IT_LABEL: &str = "Aim it";

/// Button skipping an extra camera that does not see the wall.
pub const SCAN_WITHOUT_LABEL: &str = "Scan without it";

/// Button scanning only the visible portion when a camera sees part of the wall.
pub const SCAN_PART_LABEL: &str = "Scan what it sees";

/// Button allowing recording the room even when the camera does not see the projection.
pub const FILM_ANYWAY_LABEL: &str = "Film anyway";

/// Shared card line when a wall-dependent effect rests safely.
pub const PAUSED_NO_WALL_LINE: &str = "Paused: the camera does not see the wall";

/// Refusal line for the projector position check when the camera cannot see the wall.
pub const CANNOT_CHECK_LINE: &str = "Cannot check: the camera does not see the wall.";

/// What is currently known about whether a camera sees the projector wall.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum WallSight {
    /// Sees all of the projector's wall area.
    All,
    /// Sees only part of it.
    Part,
    /// Does not see the wall.
    No,
    /// Check could not tell.
    Unsure,
    /// Never checked, or something changed since.
    NotChecked,
}

impl WallSight {
    /// True only when the camera has a fresh full view of the wall.
    #[must_use]
    pub const fn sees_all(self) -> bool {
        matches!(self, Self::All)
    }
}

/// Every feature listed in the camera-check table.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum CameraFeature {
    /// Scan, quick check, re-align, and close-ups.
    Scan,
    /// Extra cameras joining a scan.
    ExtraCameras,
    /// Place by light.
    PlaceByLight,
    /// Projector position check.
    PositionCheck,
    /// Shadows, light painting, and touch on the wall.
    WallShadowsAndPaint,
    /// Finding a controller on the wall.
    FindController,
    /// Game pointer driven by hand or light.
    GamePointer,
    /// Room presence detection.
    Presence,
    /// Camera zones.
    Zones,
    /// Hand drawing at a desk.
    DeskHands,
    /// Recording a film.
    Recording,
    /// Automatic room brightness measurement.
    RoomBrightness,
    /// Companion following on the wall.
    Companion,
}

impl CameraFeature {
    /// All 13 features from the policy table.
    pub const ALL: [Self; 13] = [
        Self::Scan,
        Self::ExtraCameras,
        Self::PlaceByLight,
        Self::PositionCheck,
        Self::WallShadowsAndPaint,
        Self::FindController,
        Self::GamePointer,
        Self::Presence,
        Self::Zones,
        Self::DeskHands,
        Self::Recording,
        Self::RoomBrightness,
        Self::Companion,
    ];

    /// True when the feature must see the whole wall (or handle missing sight explicitly).
    #[must_use]
    pub const fn needs_wall_sight(self) -> bool {
        matches!(
            self,
            Self::Scan
                | Self::ExtraCameras
                | Self::PlaceByLight
                | Self::PositionCheck
                | Self::WallShadowsAndPaint
                | Self::RoomBrightness
        )
    }
}

/// What a feature should do for the current camera sight state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum FeatureAction {
    /// Proceed normally.
    RunNormally,
    /// Pause calmly until the camera sees the wall again (auto-resumes with no click).
    RestPaused {
        /// Plain line shown on the feature's card (never on the projector).
        line: &'static str,
        /// Recovery button label.
        action: &'static str,
    },
    /// Open aiming view before continuing (used by scan / place by light / extra cameras).
    OpenAimFirst {
        /// Plain explanation.
        line: String,
        /// Primary button label.
        primary: &'static str,
        /// Optional bypass/partial button label.
        secondary: Option<&'static str>,
    },
    /// Cannot run a position check right now (never claims the projector moved).
    CannotCheck {
        /// Plain explanation.
        line: &'static str,
        /// Recovery button label.
        action: &'static str,
    },
    /// Continue working using a safe fallback (never blocked).
    RunWithFallback {
        /// Optional note for the editor card.
        note: Option<&'static str>,
        /// Optional recovery/continue buttons.
        primary: Option<&'static str>,
        /// Optional secondary button label.
        secondary: Option<&'static str>,
        /// For recording: whether cropping to the projection is disabled.
        disable_crop: bool,
    },
}

/// Evaluates the table rule for `feature` given `sight`, whether the scan belongs to **this**
/// camera, and an optional camera display name.
#[must_use]
pub fn camera_feature_action(
    feature: CameraFeature,
    sight: WallSight,
    has_own_scan: bool,
    camera_name: &str,
) -> FeatureAction {
    let name = if camera_name.trim().is_empty() {
        "This camera"
    } else {
        camera_name.trim()
    };
    match feature {
        CameraFeature::DeskHands | CameraFeature::Presence => FeatureAction::RunNormally,
        CameraFeature::Scan | CameraFeature::ExtraCameras | CameraFeature::PlaceByLight => {
            scan_action(feature, sight, name)
        }
        CameraFeature::PositionCheck => match sight {
            WallSight::All => FeatureAction::RunNormally,
            _ => FeatureAction::CannotCheck {
                line: CANNOT_CHECK_LINE,
                action: AIM_IT_LABEL,
            },
        },
        CameraFeature::WallShadowsAndPaint => {
            if sight.sees_all() && has_own_scan {
                FeatureAction::RunNormally
            } else {
                FeatureAction::RestPaused {
                    line: PAUSED_NO_WALL_LINE,
                    action: AIM_IT_LABEL,
                }
            }
        }
        other => fallback_action(other, sight),
    }
}

fn scan_action(feature: CameraFeature, sight: WallSight, name: &str) -> FeatureAction {
    if sight.sees_all() {
        return FeatureAction::RunNormally;
    }
    match feature {
        CameraFeature::Scan if sight == WallSight::Part => FeatureAction::OpenAimFirst {
            line: format!("{name} sees only part of the wall."),
            primary: AIM_IT_LABEL,
            secondary: Some(SCAN_PART_LABEL),
        },
        CameraFeature::Scan => FeatureAction::OpenAimFirst {
            line: format!("{name}: the camera does not see the wall."),
            primary: AIM_IT_LABEL,
            secondary: None,
        },
        CameraFeature::ExtraCameras => FeatureAction::OpenAimFirst {
            line: format!("{name} does not see the wall."),
            primary: AIM_IT_LABEL,
            secondary: Some(SCAN_WITHOUT_LABEL),
        },
        _ => FeatureAction::OpenAimFirst {
            line: "Aim the camera at the squares the main camera misses.".to_owned(),
            primary: AIM_IT_LABEL,
            secondary: None,
        },
    }
}

fn fallback_action(feature: CameraFeature, sight: WallSight) -> FeatureAction {
    if sight.sees_all() && feature != CameraFeature::GamePointer {
        return FeatureAction::RunNormally;
    }
    match feature {
        CameraFeature::Zones => FeatureAction::RunWithFallback {
            note: Some("Not checked"),
            primary: None,
            secondary: None,
            disable_crop: false,
        },
        CameraFeature::FindController => FeatureAction::RunWithFallback {
            note: Some("seen by the camera, not on the wall"),
            primary: Some(AIM_IT_LABEL),
            secondary: None,
            disable_crop: false,
        },
        CameraFeature::GamePointer => FeatureAction::RunWithFallback {
            note: if sight.sees_all() {
                None
            } else {
                Some("Using camera width share")
            },
            primary: None,
            secondary: None,
            disable_crop: false,
        },
        CameraFeature::Recording => FeatureAction::RunWithFallback {
            note: Some("This camera does not see the projection: the film will show the room"),
            primary: Some(AIM_IT_LABEL),
            secondary: Some(FILM_ANYWAY_LABEL),
            disable_crop: true,
        },
        CameraFeature::RoomBrightness => FeatureAction::RunWithFallback {
            note: Some("Using last good room brightness"),
            primary: None,
            secondary: None,
            disable_crop: false,
        },
        _ => FeatureAction::RunWithFallback {
            note: Some("Wanders by itself"),
            primary: None,
            secondary: None,
            disable_crop: false,
        },
    }
}

/// Ensures a recording is cropped to a scan box **only** when that scan belongs to the same
/// camera being recorded (`record/app.rs` fix).
#[must_use]
pub fn crop_box_camera_allowed(recording_camera: &str, scan_camera: &str) -> bool {
    !recording_camera.trim().is_empty() && recording_camera == scan_camera
}

/// Candidate camera considered for measuring room brightness.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BrightnessCameraCandidate {
    /// Camera identifier.
    pub id: String,
    /// True when the user configured this camera to watch a desk, not the room/wall.
    pub is_desk_camera: bool,
    /// Fresh wall-sight check result for this camera.
    pub sight: WallSight,
}

/// Picks the first non-desk camera that actually sees the wall for room-brightness readings.
///
/// Never allows a desk camera to drive room brightness (`live.rs` fix).
#[must_use]
pub fn pick_brightness_camera(candidates: &[BrightnessCameraCandidate]) -> Option<&str> {
    candidates
        .iter()
        .find(|c| !c.is_desk_camera && c.sight.sees_all())
        .map(|c| c.id.as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_row_handles_not_seeing_the_wall_and_resumes_on_all() {
        for feature in CameraFeature::ALL {
            let miss = camera_feature_action(feature, WallSight::No, false, "Side camera");
            match feature {
                CameraFeature::DeskHands | CameraFeature::Presence => {
                    assert_eq!(miss, FeatureAction::RunNormally);
                }
                CameraFeature::WallShadowsAndPaint => {
                    assert_eq!(
                        miss,
                        FeatureAction::RestPaused {
                            line: PAUSED_NO_WALL_LINE,
                            action: AIM_IT_LABEL
                        }
                    );
                }
                CameraFeature::PositionCheck => {
                    assert_eq!(
                        miss,
                        FeatureAction::CannotCheck {
                            line: CANNOT_CHECK_LINE,
                            action: AIM_IT_LABEL
                        }
                    );
                }
                CameraFeature::Recording => {
                    assert!(matches!(
                        miss,
                        FeatureAction::RunWithFallback {
                            disable_crop: true,
                            secondary: Some("Film anyway"),
                            ..
                        }
                    ));
                }
                CameraFeature::ExtraCameras => {
                    assert!(matches!(
                        miss,
                        FeatureAction::OpenAimFirst {
                            secondary: Some("Scan without it"),
                            ..
                        }
                    ));
                }
                _ => {
                    assert!(!matches!(miss, FeatureAction::CannotCheck { .. }));
                }
            }
            if feature != CameraFeature::GamePointer {
                assert_eq!(
                    camera_feature_action(feature, WallSight::All, true, "Main"),
                    FeatureAction::RunNormally,
                    "{feature:?} did not resume on WallSight::All"
                );
            }
        }
        // Part sight on Scan offers "Scan what it sees".
        assert!(matches!(
            camera_feature_action(CameraFeature::Scan, WallSight::Part, true, "Main"),
            FeatureAction::OpenAimFirst {
                secondary: Some("Scan what it sees"),
                ..
            }
        ));
    }

    #[test]
    fn crop_and_brightness_guards_block_wrong_and_desk_cameras() {
        assert!(crop_box_camera_allowed("cam-main", "cam-main"));
        assert!(!crop_box_camera_allowed("cam-main", "cam-side"));
        assert!(!crop_box_camera_allowed("", ""));

        let cams = [
            BrightnessCameraCandidate {
                id: "desk".to_owned(),
                is_desk_camera: true,
                sight: WallSight::All,
            },
            BrightnessCameraCandidate {
                id: "blind".to_owned(),
                is_desk_camera: false,
                sight: WallSight::No,
            },
            BrightnessCameraCandidate {
                id: "wall".to_owned(),
                is_desk_camera: false,
                sight: WallSight::All,
            },
        ];
        assert_eq!(pick_brightness_camera(&cams), Some("wall"));
        assert_eq!(pick_brightness_camera(&cams[..2]), None);
    }
}
