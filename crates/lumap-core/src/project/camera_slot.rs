//! The cameras of a show one by one: what each is for (its role), how it is reached (a device
//! or a Wi-Fi action camera) and how its picture is set upright. Split from `camera.rs`.

use serde::{Deserialize, Serialize};

/// Where every Sightline / Generalplus action camera answers on its own Wi-Fi network.
pub const ACTIONCAM_ADDRESS: &str = "192.168.100.1";

/// Purpose/role of a camera in a multi-camera setup.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum CameraRole {
    /// Main room camera used for the whole-room canvas, Map step, crops, and checks.
    #[default]
    Main,
    /// Secondary room angle joining scans to fill blind spots and glare.
    SecondView,
    /// Camera placed at the audience seat to preview "looks right from here".
    AudienceView,
    /// Desk-facing camera reserved for hand gestures and paint strokes.
    Drawing,
    /// Extra camera recorded alongside main angles for multi-cut show films.
    FilmOnly,
}

impl CameraRole {
    /// Every camera role in menu order.
    pub const ALL: [Self; 5] = [
        Self::Main,
        Self::SecondView,
        Self::AudienceView,
        Self::Drawing,
        Self::FilmOnly,
    ];

    /// Short badge label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Main => "Main",
            Self::SecondView => "Second view",
            Self::AudienceView => "Audience view",
            Self::Drawing => "Drawing",
            Self::FilmOnly => "Film only",
        }
    }

    /// Plain-language purpose shown in Setup's Add camera chooser.
    #[must_use]
    pub const fn purpose(self) -> &'static str {
        match self {
            Self::Main => "Main room view (canvas, map, checks)",
            Self::SecondView => "Fill blind spots & glare during scans",
            Self::AudienceView => "Preview how the room looks from a seat",
            Self::Drawing => "Hand tracking & desk paint",
            Self::FilmOnly => "Record another angle of the show",
        }
    }
}

/// How a camera is connected.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum CameraKind {
    /// Standard OS/DirectShow/AVFoundation/V4L2 webcam or phone camera stream.
    Device {
        /// OS device name or identifier.
        device: String,
    },
    /// Sightline Wi-Fi RTSP/JPEG action camera (`192.168.100.1`).
    ActionCam {
        /// Camera IP address (typically `192.168.100.1`).
        address: String,
        /// The Wi-Fi adapter that is on the camera's network: its name, or its address.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        adapter: Option<String>,
        /// How much brighter (or, below zero, darker) than its own choice the camera is asked to
        /// expose, in thirds of a stop within [`EXPOSURE_LIMIT`]. `None` leaves it as it is.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        exposure: Option<i8>,
    },
}

/// The most an action camera's exposure can be moved either way, in thirds of a stop.
pub const EXPOSURE_LIMIT: i8 = 6;

impl CameraKind {
    /// Displayable device identifier or network address.
    #[must_use]
    pub fn device_name(&self) -> &str {
        match self {
            Self::Device { device } => device,
            Self::ActionCam { address, .. } => address,
        }
    }

    /// Stream key passed to `lumap_sources::camera::backend` and `lumap_sources::camera::shared`.
    ///
    /// USB/virtual devices pass their device string unchanged; [`Self::ActionCam`] normalises
    /// to `actioncam://host:port`, with `?bind=<ipv4>` when `adapter` holds an address and
    /// `?adapter=<name>` when it holds a name, so every connection leaves by that adapter and
    /// two cameras at the one address all of them have are two streams.
    #[must_use]
    pub fn stream_key(&self) -> String {
        match self {
            Self::Device { device } => device.clone(),
            Self::ActionCam {
                address, adapter, ..
            } => {
                let raw = address.trim().trim_start_matches("actioncam://");
                let base = if raw.is_empty() {
                    format!("{ACTIONCAM_ADDRESS}:8080")
                } else if raw.contains(':') {
                    raw.to_string()
                } else {
                    format!("{raw}:8080")
                };
                match adapter.as_deref().map(str::trim).filter(|s| !s.is_empty()) {
                    Some(ip) if ip.parse::<std::net::Ipv4Addr>().is_ok() => {
                        format!("actioncam://{base}?bind={ip}")
                    }
                    Some(name) => {
                        let name = name.replace('%', "%25").replace('&', "%26");
                        format!("actioncam://{base}?adapter={name}")
                    }
                    None => format!("actioncam://{base}"),
                }
            }
        }
    }
}

/// Configured camera slot in [`super::CameraSetup::views`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CameraSlot {
    /// Stable slot slug (`"main"`, `"side-1"`, etc.).
    pub id: String,
    /// Human-friendly display name.
    pub name: String,
    /// Hardware backend descriptor.
    #[serde(flatten)]
    pub kind: CameraKind,
    /// Role played by this camera.
    #[serde(default)]
    pub role: CameraRole,
    /// Rotation, mirror, and crop applied to this slot's frames.
    #[serde(default, skip_serializing_if = "crate::camview::CameraView::is_plain")]
    pub view: crate::camview::CameraView,
    /// Eye-safe beam dimming: a `SecondView` camera turns a projector's light off where it sees
    /// somebody in the beam, and all of it when it cannot see.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub beam_dimming: bool,
    /// What it looks at, when that is not what its role says.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub looks_at: Option<super::LooksAt>,
}

impl CameraSlot {
    /// The name the camera hub opens this camera by, so every feature shares its one stream:
    /// [`CameraKind::stream_key`], whatever the slot's role. A device is opened by its name;
    /// an action camera by its `actioncam://` address with the Wi-Fi adapter it binds to, so
    /// on a computer with two adapters its stream and keep-alive go out of the right one.
    #[must_use]
    pub fn hub_key(&self) -> String {
        self.kind.stream_key()
    }

    /// True for a Wi-Fi action camera.
    #[must_use]
    pub fn is_actioncam(&self) -> bool {
        matches!(self.kind, CameraKind::ActionCam { .. })
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    fn slot(kind: CameraKind, role: CameraRole) -> CameraSlot {
        CameraSlot {
            id: "side".into(),
            name: "Side".into(),
            kind,
            role,
            view: crate::camview::CameraView::default(),
            beam_dimming: false,
            looks_at: None,
        }
    }

    #[test]
    fn every_camera_has_one_key_the_hub_opens_it_by() {
        let usb = slot(
            CameraKind::Device {
                device: "USB Cam".into(),
            },
            CameraRole::SecondView,
        );
        assert_eq!(usb.hub_key(), "USB Cam");
        assert!(!usb.is_actioncam());
        let cam = |address: &str, adapter: Option<&str>| CameraKind::ActionCam {
            address: address.into(),
            adapter: adapter.map(str::to_string),
            exposure: None,
        };
        // No address is the camera's own; a port given is kept; an adapter keeps its name.
        assert_eq!(cam("", None).stream_key(), "actioncam://192.168.100.1:8080");
        assert_eq!(
            cam("actioncam://10.0.0.5:554", None).stream_key(),
            "actioncam://10.0.0.5:554"
        );
        assert_eq!(
            cam(" 192.168.100.1 ", Some("Wi-Fi 2")).stream_key(),
            "actioncam://192.168.100.1:8080?adapter=Wi-Fi 2"
        );
        let side = slot(
            cam(ACTIONCAM_ADDRESS, Some("192.168.100.30")),
            CameraRole::SecondView,
        );
        assert!(side.is_actioncam());
        assert_eq!(
            side.hub_key(),
            "actioncam://192.168.100.1:8080?bind=192.168.100.30"
        );
        // The main camera is opened the same way, keeping the adapter it binds to.
        let main = slot(
            cam(ACTIONCAM_ADDRESS, Some("192.168.100.30")),
            CameraRole::Main,
        );
        assert_eq!(
            main.hub_key(),
            "actioncam://192.168.100.1:8080?bind=192.168.100.30"
        );
        let unbound = slot(cam(ACTIONCAM_ADDRESS, None), CameraRole::Main);
        assert_eq!(unbound.hub_key(), "actioncam://192.168.100.1:8080");
        // A main device is still opened by its name.
        let webcam = slot(
            CameraKind::Device {
                device: "USB Cam".into(),
            },
            CameraRole::Main,
        );
        assert_eq!(webcam.hub_key(), "USB Cam");
    }

    #[test]
    fn a_show_saved_before_beam_dimming_opens_with_it_off_and_it_is_kept_when_on() {
        let old = "id = \"side\"\nname = \"Side\"\nkind = \"device\"\ndevice = \"Cam\"\nrole = \"second_view\"\n";
        let mut slot: CameraSlot = toml::from_str(old).unwrap();
        assert!(!slot.beam_dimming);
        assert!(!toml::to_string(&slot).unwrap().contains("beam_dimming"));
        slot.beam_dimming = true;
        let back: CameraSlot = toml::from_str(&toml::to_string(&slot).unwrap()).unwrap();
        assert!(back.beam_dimming);
    }

    #[test]
    fn an_exposure_is_kept_in_the_show_and_a_show_without_one_still_opens() {
        let mut side = slot(
            CameraKind::ActionCam {
                address: ACTIONCAM_ADDRESS.into(),
                adapter: None,
                exposure: Some(-4),
            },
            CameraRole::SecondView,
        );
        let kept = toml::to_string(&side).unwrap();
        assert!(kept.contains("exposure = -4"), "{kept}");
        assert_eq!(toml::from_str::<CameraSlot>(&kept).unwrap(), side);
        // It is no part of what the camera is opened by: changing it opens nothing afresh.
        assert_eq!(side.hub_key(), "actioncam://192.168.100.1:8080");
        let before = kept.replace("exposure = -4", "");
        if let CameraKind::ActionCam { exposure, .. } = &mut side.kind {
            *exposure = None;
        }
        assert_eq!(toml::from_str::<CameraSlot>(&before).unwrap(), side);
        assert!(!toml::to_string(&side).unwrap().contains("exposure"));
    }
}
