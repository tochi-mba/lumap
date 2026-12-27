//! Deterministic main-camera resolution shared by startup planning, the lab, and the camera card.
//!
//! Ensures `startup_plan`, the lab's rig answer, and the camera card all agree on which camera is
//! the **Main** camera (`camera-startup-and-lab-use-the-main-camera`):
//! - Always prefers a valid slot with [`CameraRole::Main`] in `CameraSetup::views`.
//! - Falls back to the legacy `CameraSetup::device` field only when no valid `Main` slot exists.
//! - Never mistakes a `SecondView`, `AudienceView`, `Drawing`, or `FilmOnly` camera for `Main`.
//! - Never opens any camera when the owner's camera-off switch is on.

use crate::camview::CameraView;
use crate::project::{CameraRole, CameraSetup, LooksAt};

/// Where the resolved main camera came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MainCameraSource {
    /// Configured explicitly via a slot with [`CameraRole::Main`] in `views`.
    MainRoleSlot {
        /// Slot identifier in `views`.
        slot_id: String,
        /// Human-readable slot name.
        name: String,
    },
    /// Legacy show field (`CameraSetup::device`) used when no valid `Main` slot exists.
    LegacyDevice,
}

/// Deterministic main camera selected for startup, lab diagnostics, and the camera card.
#[derive(Debug, Clone, PartialEq)]
pub struct ResolvedMainCamera {
    /// Key passed to the camera hub (matches [`CameraSetup::camera_for`]).
    pub hub_key: String,
    /// Human-readable name shared across the camera card, lab, and startup logs.
    pub display_name: String,
    /// Whether this came from a `Main` slot or legacy `device`.
    pub source: MainCameraSource,
    /// Camera orientation/crop view settings attached to this camera.
    pub view: CameraView,
    /// Optional subject the camera looks at when not aimed at the wall.
    pub looks_at: Option<LooksAt>,
}

impl ResolvedMainCamera {
    /// True when resolved from the legacy `CameraSetup::device` field.
    #[must_use]
    pub const fn is_legacy_fallback(&self) -> bool {
        matches!(self.source, MainCameraSource::LegacyDevice)
    }

    /// True when startup may open this camera given the persistent `camera_off` switch.
    #[must_use]
    pub const fn should_open_on_startup(&self, camera_off: bool) -> bool {
        !camera_off && !self.hub_key.is_empty()
    }
}

/// Startup decision for opening the main camera on launch or restart.
#[derive(Debug, Clone, PartialEq)]
pub enum StartupCameraPlan {
    /// Owner turned the camera off; keep closed on startup.
    DisabledByOwner,
    /// Show has no main camera configured.
    NoneConfigured,
    /// Open this exact resolved main camera.
    Open(ResolvedMainCamera),
}

/// Resolves the show's main camera, preferring [`CameraRole::Main`] in `views` over legacy `device`.
#[must_use]
pub fn resolve_main_camera(setup: &CameraSetup) -> Option<ResolvedMainCamera> {
    if let Some(slot) = setup
        .views
        .iter()
        .find(|s| s.role == CameraRole::Main && !s.hub_key().trim().is_empty())
    {
        let hub_key = slot.hub_key();
        let display_name = if slot.name.trim().is_empty() {
            hub_key.clone()
        } else {
            slot.name.clone()
        };
        return Some(ResolvedMainCamera {
            hub_key,
            display_name,
            source: MainCameraSource::MainRoleSlot {
                slot_id: slot.id.clone(),
                name: slot.name.clone(),
            },
            view: slot.view,
            looks_at: slot.looks_at,
        });
    }
    let legacy = setup.device.trim();
    if legacy.is_empty() {
        return None;
    }
    Some(ResolvedMainCamera {
        hub_key: setup.device.clone(),
        display_name: setup.device.clone(),
        source: MainCameraSource::LegacyDevice,
        view: setup.view,
        looks_at: setup.looks_at,
    })
}

/// Produces the startup camera plan honoring the persistent `camera_off` switch.
#[must_use]
pub fn plan_startup_camera(setup: &CameraSetup, camera_off: bool) -> StartupCameraPlan {
    if camera_off {
        return StartupCameraPlan::DisabledByOwner;
    }
    match resolve_main_camera(setup) {
        Some(cam) => StartupCameraPlan::Open(cam),
        None => StartupCameraPlan::NoneConfigured,
    }
}

/// Returns the hub key reported by the lab's rig answer (identical to startup and camera card).
#[must_use]
pub fn lab_rig_main_camera_key(setup: &CameraSetup) -> Option<String> {
    resolve_main_camera(setup).map(|cam| cam.hub_key)
}

/// Returns the display name shown across the camera card, lab, and startup summary.
#[must_use]
pub fn main_camera_display_name(setup: &CameraSetup) -> Option<String> {
    resolve_main_camera(setup).map(|cam| cam.display_name)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::project::{CameraKind, CameraSlot, NightVisionMode};

    fn device_slot(id: &str, name: &str, device: &str, role: CameraRole) -> CameraSlot {
        CameraSlot {
            id: id.to_string(),
            name: name.to_string(),
            kind: CameraKind::Device {
                device: device.to_string(),
            },
            role,
            view: CameraView::default(),
            beam_dimming: false,
            looks_at: None,
            night_vision: NightVisionMode::default(),
        }
    }

    #[test]
    fn main_role_in_views_wins_when_legacy_device_is_empty() {
        let setup = CameraSetup {
            device: String::new(),
            views: vec![
                device_slot("side", "Side Cam", "usb-side", CameraRole::SecondView),
                device_slot("main-1", "Room Webcam", "usb-main", CameraRole::Main),
            ],
            ..CameraSetup::default()
        };
        let resolved = resolve_main_camera(&setup);
        let Some(cam) = resolved else {
            panic!("expected main camera from views");
        };
        assert_eq!(cam.hub_key, "usb-main");
        assert_eq!(cam.display_name, "Room Webcam");
        assert!(!cam.is_legacy_fallback());
        assert_eq!(lab_rig_main_camera_key(&setup).as_deref(), Some("usb-main"));
        assert_eq!(
            setup.camera_for(CameraRole::Main).as_deref(),
            Some("usb-main")
        );
    }

    #[test]
    fn main_role_in_views_overrides_stale_legacy_device() {
        let setup = CameraSetup {
            device: "old-webcam".to_string(),
            views: vec![device_slot(
                "main-slot",
                "New Main",
                "new-webcam",
                CameraRole::Main,
            )],
            ..CameraSetup::default()
        };
        let Some(cam) = resolve_main_camera(&setup) else {
            panic!("expected main camera from role slot");
        };
        assert_eq!(cam.hub_key, "new-webcam");
        assert_eq!(cam.display_name, "New Main");
        assert!(!cam.is_legacy_fallback());
    }

    #[test]
    fn legacy_device_works_when_views_has_no_main_role() {
        let setup = CameraSetup {
            device: "legacy-cam".to_string(),
            views: vec![device_slot(
                "aud",
                "Audience",
                "usb-aud",
                CameraRole::AudienceView,
            )],
            ..CameraSetup::default()
        };
        let Some(cam) = resolve_main_camera(&setup) else {
            panic!("expected legacy main camera");
        };
        assert_eq!(cam.hub_key, "legacy-cam");
        assert!(cam.is_legacy_fallback());
        assert_eq!(
            main_camera_display_name(&setup).as_deref(),
            Some("legacy-cam")
        );
    }

    #[test]
    fn non_main_roles_are_never_picked_as_main_camera() {
        let setup = CameraSetup {
            device: String::new(),
            views: vec![
                device_slot("s", "Side", "usb-side", CameraRole::SecondView),
                device_slot("a", "Audience", "usb-aud", CameraRole::AudienceView),
                device_slot("d", "Draw", "usb-draw", CameraRole::Drawing),
                device_slot("f", "Film", "usb-film", CameraRole::FilmOnly),
            ],
            ..CameraSetup::default()
        };
        assert!(resolve_main_camera(&setup).is_none());
        assert_eq!(
            plan_startup_camera(&setup, false),
            StartupCameraPlan::NoneConfigured
        );
    }

    #[test]
    fn startup_plan_respects_camera_off_and_empty_slot_key_falls_back() {
        let setup = CameraSetup {
            device: "fallback-cam".to_string(),
            views: vec![device_slot("empty", "Broken", "", CameraRole::Main)],
            ..CameraSetup::default()
        };
        assert_eq!(
            plan_startup_camera(&setup, true),
            StartupCameraPlan::DisabledByOwner
        );
        let StartupCameraPlan::Open(cam) = plan_startup_camera(&setup, false) else {
            panic!("expected open plan falling back to legacy device");
        };
        assert_eq!(cam.hub_key, "fallback-cam");
        assert!(cam.is_legacy_fallback());
        assert!(cam.should_open_on_startup(false));
        assert!(!cam.should_open_on_startup(true));
    }

    #[test]
    fn unnamed_main_slot_uses_hub_key_as_display_name() {
        let setup = CameraSetup {
            views: vec![device_slot("m", "", "usb-unnamed", CameraRole::Main)],
            ..CameraSetup::default()
        };
        assert_eq!(
            main_camera_display_name(&setup).as_deref(),
            Some("usb-unnamed")
        );
    }
}
