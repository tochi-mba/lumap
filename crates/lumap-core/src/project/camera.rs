//! What the camera features keep in a show: the camera, its zones and what they drive, and the
//! choices of the content kinds that draw from the room (room effects and paint).

use crate::cammap::CamMap;
use crate::geom::Vec2;
use serde::{Deserialize, Serialize};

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
        /// Optional local Wi-Fi adapter IP/interface name to bind to.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        adapter: Option<String>,
    },
}

impl CameraKind {
    /// Displayable device identifier or network address.
    #[must_use]
    pub fn device_name(&self) -> &str {
        match self {
            Self::Device { device } => device,
            Self::ActionCam { address, .. } => address,
        }
    }

    /// Stream key passed to [`lumap_sources::camera::backend`] and [`lumap_sources::camera::shared`].
    ///
    /// USB/virtual devices pass their device string unchanged; [`Self::ActionCam`] normalises
    /// to `actioncam://host:port` and includes `?bind=<ipv4>` when `adapter` holds an IPv4
    /// bind address so RTSP/UDP traffic binds to the action-camera Wi-Fi interface.
    #[must_use]
    pub fn stream_key(&self) -> String {
        match self {
            Self::Device { device } => device.clone(),
            Self::ActionCam { address, adapter } => {
                let raw = address.trim().trim_start_matches("actioncam://");
                let base = if raw.is_empty() {
                    "192.168.100.1:8080".to_string()
                } else if raw.contains(':') {
                    raw.to_string()
                } else {
                    format!("{raw}:8080")
                };
                match adapter
                    .as_deref()
                    .map(str::trim)
                    .filter(|s| !s.is_empty() && s.parse::<std::net::Ipv4Addr>().is_ok())
                {
                    Some(ip) => format!("actioncam://{base}?bind={ip}"),
                    None => format!("actioncam://{base}"),
                }
            }
        }
    }
}

/// Configured camera slot in [`CameraSetup::views`].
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
}

/// The camera a show uses and what it watches for.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
pub struct CameraSetup {
    /// The device as the camera list names it; empty means none chosen yet.
    pub device: String,
    /// Optional desk-facing camera used for hand painting; empty reuses `device`.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub draw_device: String,
    /// How the camera's picture is set upright: turned, flipped and its black bars cut off.
    #[serde(default, skip_serializing_if = "crate::camview::CameraView::is_plain")]
    pub view: crate::camview::CameraView,
    /// Configured multi-camera slots (`Main`, `SecondView`, `AudienceView`, `Drawing`, `FilmOnly`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub views: Vec<CameraSlot>,
    /// Regions of the camera view that report motion or presence.
    pub zones: Vec<Zone>,
    /// What zones and gestures drive.
    #[serde(flatten)]
    pub map: CamMap,
}

impl CameraSetup {
    /// Nothing chosen or drawn: left out of saved project files.
    pub fn is_empty(&self) -> bool {
        self.device.is_empty()
            && self.draw_device.is_empty()
            && self.view.is_plain()
            && self.views.is_empty()
            && self.zones.is_empty()
            && self.map.mappings.is_empty()
    }

    /// Resolves the active device/address for `role`, checking `views` before legacy fields.
    #[must_use]
    pub fn camera_for(&self, role: CameraRole) -> Option<String> {
        if let Some(slot) = self.views.iter().find(|v| v.role == role) {
            let name = slot.kind.device_name();
            if !name.is_empty() {
                return Some(name.to_string());
            }
        }
        match role {
            CameraRole::Main if !self.device.is_empty() => Some(self.device.clone()),
            CameraRole::Drawing if !self.draw_device.is_empty() => Some(self.draw_device.clone()),
            _ => None,
        }
    }

    /// Returns every auxiliary view camera (`SecondView` and `AudienceView`) configured on the show.
    #[must_use]
    pub fn view_cameras(&self) -> Vec<&CameraSlot> {
        self.views
            .iter()
            .filter(|v| matches!(v.role, CameraRole::SecondView | CameraRole::AudienceView))
            .collect()
    }

    /// Lists all active camera slots, synthesizing `Main` (`device`) and `Drawing` (`draw_device`)
    /// entries when they are not already listed in `views`.
    #[must_use]
    pub fn all_slots(&self) -> Vec<CameraSlot> {
        let mut out = self.views.clone();
        if !self.device.is_empty() && !out.iter().any(|v| v.role == CameraRole::Main) {
            out.insert(
                0,
                CameraSlot {
                    id: "main".into(),
                    name: self.device.clone(),
                    kind: CameraKind::Device {
                        device: self.device.clone(),
                    },
                    role: CameraRole::Main,
                    view: self.view,
                },
            );
        }
        if !self.draw_device.is_empty() && !out.iter().any(|v| v.role == CameraRole::Drawing) {
            out.push(CameraSlot {
                id: "drawing".into(),
                name: self.draw_device.clone(),
                kind: CameraKind::Device {
                    device: self.draw_device.clone(),
                },
                role: CameraRole::Drawing,
                view: crate::camview::CameraView::default(),
            });
        }
        out
    }
}

/// A region of the camera view, as a polygon in normalised camera coordinates (`0..=1` on
/// both axes, origin top left).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Zone {
    /// Unique id, used by Camera learn.
    pub id: String,
    /// Corners, at least three.
    pub points: Vec<Vec2>,
    /// How easily it triggers: `1` is normal, higher fires on smaller movements.
    #[serde(default = "one")]
    pub sensitivity: f64,
}

fn one() -> f64 {
    1.0
}

impl Zone {
    /// A rectangle zone.
    pub fn rect(id: &str, min: Vec2, max: Vec2) -> Self {
        Self {
            id: id.to_string(),
            points: vec![min, Vec2::new(max.x, min.y), max, Vec2::new(min.x, max.y)],
            sensitivity: 1.0,
        }
    }

    /// At least three finite corners inside the view.
    pub fn is_valid(&self) -> bool {
        self.points.len() >= 3
            && self
                .points
                .iter()
                .all(|p| p.is_finite() && (0.0..=1.0).contains(&p.x) && (0.0..=1.0).contains(&p.y))
            && self.sensitivity.is_finite()
            && self.sensitivity > 0.0
    }
}

/// An effect drawn from a projector's scan of the room and, for some, the live camera.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize, schemars::JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum RoomEffect {
    /// The room's real edges light up and trace themselves.
    Trace,
    /// Letters fall and land on people's shadows.
    Letters,
    /// People's shadows fill with colour.
    ShadowFill,
    /// Shadows grow eyes and teeth.
    ShadowMonsters,
    /// Snow falls and settles on the room's real ledges.
    Snow,
    /// Balls of light bounce off edges and shadows.
    Bounce,
    /// Marbles roll down the room's edges.
    MarbleRun,
}

impl RoomEffect {
    /// Every effect, in library order.
    pub const ALL: [Self; 7] = [
        Self::Trace,
        Self::Letters,
        Self::ShadowFill,
        Self::ShadowMonsters,
        Self::Snow,
        Self::Bounce,
        Self::MarbleRun,
    ];

    /// What the library calls it.
    pub fn label(self) -> &'static str {
        match self {
            Self::Trace => "Trace the room",
            Self::Letters => "Letters",
            Self::ShadowFill => "Shadow fill",
            Self::ShadowMonsters => "Shadow monsters",
            Self::Snow => "Snow that settles",
            Self::Bounce => "Bouncing light",
            Self::MarbleRun => "Marble run",
        }
    }

    /// One line for the library tile.
    pub fn blurb(self) -> &'static str {
        match self {
            Self::Trace => "Light runs along every real edge the scan found.",
            Self::Letters => "Letters rain down and land on anyone standing in the light.",
            Self::ShadowFill => "Your shadow fills with moving colour.",
            Self::ShadowMonsters => "Shadows grow eyes and teeth.",
            Self::Snow => "Snow drifts down and piles up on shelves and frames.",
            Self::Bounce => "Balls of light bounce off the room and off people.",
            Self::MarbleRun => "Marbles roll along the room's edges.",
        }
    }

    /// Whether it watches the live camera (shadows), not only the scan: letters and snow land
    /// on people, shadows fill and grow faces, and balls and marbles are shoved by them. Only
    /// Trace draws from the scan alone.
    pub fn needs_camera(self) -> bool {
        matches!(
            self,
            Self::Letters
                | Self::ShadowFill
                | Self::ShadowMonsters
                | Self::Snow
                | Self::Bounce
                | Self::MarbleRun
        )
    }
}

/// What draws a paint source's strokes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PaintInput {
    /// The brightest moving spot: a phone torch, a laser pointer, a glow stick.
    #[default]
    Light,
    /// An index finger, drawing while the hand pinches.
    Hand,
}

impl PaintInput {
    /// Every input, in menu order.
    pub const ALL: [Self; 2] = [Self::Light, Self::Hand];

    /// What the interface calls it.
    pub fn label(self) -> &'static str {
        match self {
            Self::Light => "Torch or laser",
            Self::Hand => "Webcam hand (pinch to draw)",
        }
    }
}

/// How painted strokes look.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Brush {
    /// A glowing tube.
    #[default]
    Neon,
    /// A solid line with soft edges.
    Ink,
    /// Twinkling dots along the stroke.
    Sparkle,
    /// A line whose colour runs through the rainbow.
    Rainbow,
}

impl Brush {
    /// Every brush, in menu order.
    pub const ALL: [Self; 4] = [Self::Neon, Self::Ink, Self::Sparkle, Self::Rainbow];

    /// What the interface calls it.
    pub fn label(self) -> &'static str {
        match self {
            Self::Neon => "Neon",
            Self::Ink => "Ink",
            Self::Sparkle => "Sparkle",
            Self::Rainbow => "Rainbow",
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;

    #[test]
    fn zones_check_their_corners_and_setups_know_when_they_are_empty() {
        let z = Zone::rect("door", Vec2::new(0.1, 0.2), Vec2::new(0.4, 0.9));
        assert!(z.is_valid());
        assert_eq!(z.points.len(), 4);
        let mut bad = z.clone();
        bad.points.truncate(2);
        assert!(!bad.is_valid());
        let mut outside = z.clone();
        outside.points[0] = Vec2::new(1.5, 0.0);
        assert!(!outside.is_valid());
        let mut numb = z.clone();
        numb.sensitivity = 0.0;
        assert!(!numb.is_valid());
        let mut setup = CameraSetup::default();
        assert!(setup.is_empty());
        setup.draw_device = "Desk webcam".into();
        assert!(!setup.is_empty());
        setup.draw_device.clear();
        setup.zones.push(z);
        assert!(!setup.is_empty());
    }

    #[test]
    fn every_effect_input_and_brush_has_words() {
        for e in RoomEffect::ALL {
            assert!(!e.label().is_empty() && !e.blurb().is_empty());
        }
        assert!(RoomEffect::Letters.needs_camera());
        assert!(!RoomEffect::Trace.needs_camera());
        // Snow settles on shoulders and marbles are shoved by shadows: both watch the camera.
        assert!(RoomEffect::Snow.needs_camera() && RoomEffect::MarbleRun.needs_camera());
        let watching = RoomEffect::ALL.iter().filter(|e| e.needs_camera()).count();
        assert_eq!(watching, RoomEffect::ALL.len() - 1);
        for i in PaintInput::ALL {
            assert!(!i.label().is_empty());
        }
        for b in Brush::ALL {
            assert!(!b.label().is_empty());
        }
    }

    #[test]
    fn a_setup_round_trips_through_toml() {
        let mut setup = CameraSetup {
            device: "Integrated Camera".into(),
            draw_device: "Desk webcam".into(),
            view: crate::camview::CameraView {
                turn: 90,
                mirror: false,
                crop: Some([388, 0, 893, 720]),
            },
            ..CameraSetup::default()
        };
        setup
            .zones
            .push(Zone::rect("path", Vec2::new(0.0, 0.5), Vec2::new(0.3, 1.0)));
        setup.map.learn(
            crate::cammap::CamKey::Zone {
                zone: "path".into(),
            },
            "/cue/go",
            crate::midimap::MidiMode::Button,
        );
        let text = toml::to_string(&setup).unwrap();
        let back: CameraSetup = toml::from_str(&text).unwrap();
        assert_eq!(back, setup);
    }

    #[test]
    fn old_shows_load_and_roles_resolve_cleanly() {
        let old: CameraSetup = toml::from_str("device = \"Phone\"\n").unwrap();
        assert!(old.views.is_empty());
        assert_eq!(old.camera_for(CameraRole::Main).as_deref(), Some("Phone"));
        assert_eq!(old.camera_for(CameraRole::SecondView), None);
        assert_eq!(old.all_slots().len(), 1);

        let mut multi = CameraSetup::default();
        multi.views.push(CameraSlot {
            id: "sofa".into(),
            name: "Sofa ActionCam".into(),
            kind: CameraKind::ActionCam {
                address: "192.168.100.1".into(),
                adapter: Some("Wi-Fi 2".into()),
            },
            role: CameraRole::AudienceView,
            view: crate::camview::CameraView::default(),
        });
        assert_eq!(multi.view_cameras().len(), 1);
        assert_eq!(
            multi.camera_for(CameraRole::AudienceView).as_deref(),
            Some("192.168.100.1")
        );
        assert_eq!(
            multi.views[0].kind.stream_key(),
            "actioncam://192.168.100.1:8080"
        );
        let bound = CameraKind::ActionCam {
            address: "192.168.100.1".into(),
            adapter: Some("192.168.100.20".into()),
        };
        assert_eq!(
            bound.stream_key(),
            "actioncam://192.168.100.1:8080?bind=192.168.100.20"
        );
        let serialized = toml::to_string(&multi).unwrap();
        let back: CameraSetup = toml::from_str(&serialized).unwrap();
        assert_eq!(back, multi);
    }
}
