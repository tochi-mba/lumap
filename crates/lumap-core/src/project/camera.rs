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

    /// Stream key passed to `lumap_sources::camera::backend` and `lumap_sources::camera::shared`.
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

/// A layer of a projector's scan a room effect draws from. The library shows them as badges, so
/// it is plain what an effect will find to work with in a given room.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ScanLayer {
    /// Every edge the scan's photo shows.
    Edges,
    /// The ledges, lips and corners the scan named.
    Features,
    /// How far things stand off the wall.
    Relief,
    /// Where the room steps back: the edge of anything standing in front of something else.
    Steps,
    /// Where the projector's light does not reach.
    Unreached,
    /// The clutter the scan marked to keep dark.
    Clutter,
    /// How light or dark the room's surfaces are.
    Albedo,
    /// How sharp the projector's picture is where it lands.
    Focus,
}

impl ScanLayer {
    /// Every layer, in badge order.
    pub const ALL: [Self; 8] = [
        Self::Edges,
        Self::Features,
        Self::Relief,
        Self::Steps,
        Self::Unreached,
        Self::Clutter,
        Self::Albedo,
        Self::Focus,
    ];

    /// What a badge calls it.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Edges => "Edges",
            Self::Features => "Ledges and corners",
            Self::Relief => "Depth",
            Self::Steps => "Depth steps",
            Self::Unreached => "Blind spots",
            Self::Clutter => "Keep-dark clutter",
            Self::Albedo => "Light and dark",
            Self::Focus => "Focus",
        }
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
    /// Contour lines run over what stands off the wall, lit by a lamp that moves.
    Topography,
    /// Lightning jumps between the room's corners, ledges and peaks.
    RoomArcs,
    /// The room's seams and depth steps melt into veins of gold.
    Kintsugi,
    /// The rims of the projector's cast shadows burn and leak embers.
    ShadowPortals,

    // Physics and nature
    /// Water pools on the room's ledges and spills off them.
    Waterfall,
    /// Glowing vines grow out of the room's shadows along its edges.
    ShadowVines,
    /// The wall is a tank of water: waves bounce off the room's edges.
    AcousticRipples,
    /// Fireflies perch on the ledges and come to flash together.
    Fireflies,
}

impl RoomEffect {
    /// Every effect, in library order.
    pub const ALL: [Self; 15] = [
        Self::Trace,
        Self::Letters,
        Self::ShadowFill,
        Self::ShadowMonsters,
        Self::Snow,
        Self::Bounce,
        Self::MarbleRun,
        Self::Topography,
        Self::RoomArcs,
        Self::Kintsugi,
        Self::ShadowPortals,
        // Physics and nature
        Self::Waterfall,
        Self::ShadowVines,
        Self::AcousticRipples,
        Self::Fireflies,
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
            Self::Topography => "Relief contours",
            Self::RoomArcs => "Tesla arcs",
            Self::Kintsugi => "Kintsugi",
            Self::ShadowPortals => "Shadow portals",
            // Physics and nature
            Self::Waterfall => "Cascade and pool",
            Self::ShadowVines => "Bioluminescent overgrowth",
            Self::AcousticRipples => "Room wave tank",
            Self::Fireflies => "Perching fireflies",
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
            Self::Topography => "Contour lines map the depth of the room under a moving lamp.",
            Self::RoomArcs => "Lightning jumps between the room's corners, ledges and peaks.",
            Self::Kintsugi => "Waves of molten gold run along the room's seams.",
            Self::ShadowPortals => "Cast shadows burn at the rim and leak rising embers.",
            // Physics and nature
            Self::Waterfall => "Water pools on real ledges and spills off their ends.",
            Self::ShadowVines => "Glowing vines creep out of the room's shadows and bloom.",
            Self::AcousticRipples => "Waves ripple across the wall and bounce off its edges.",
            Self::Fireflies => "Fireflies settle on ledges and learn to flash together.",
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

    /// Whether the live camera adds to it without being needed: it runs from the scan alone,
    /// with no camera plugged in, and answers to people in the room once a show turns its
    /// camera reaction on. None of the first seven: each either needs the camera or never
    /// looks through it. An effect added here must say which it is.
    #[must_use]
    pub const fn uses_live_camera_bonus(self) -> bool {
        match self {
            Self::Trace
            | Self::Letters
            | Self::ShadowFill
            | Self::ShadowMonsters
            | Self::Snow
            | Self::Bounce
            | Self::MarbleRun => false,
            // Light and relief, physics and nature: they work without the camera.
            Self::Topography
            | Self::RoomArcs
            | Self::Kintsugi
            | Self::ShadowPortals
            | Self::Waterfall
            | Self::ShadowVines
            | Self::AcousticRipples
            | Self::Fireflies => true,
        }
    }

    /// Whether it watches the live camera as a show has set it up: it needs the camera, or the
    /// camera adds to it and the show asked for that (`camera_react`).
    #[must_use]
    pub fn watches_camera(self, camera_react: bool) -> bool {
        self.needs_camera() || (camera_react && self.uses_live_camera_bonus())
    }

    /// Whether it moves with the room's sound (its peaks, beats and bars), by as much as a
    /// show's `audio_react` says.
    #[must_use]
    pub const fn uses_audio(self) -> bool {
        match self {
            Self::Trace
            | Self::Letters
            | Self::ShadowFill
            | Self::ShadowMonsters
            | Self::Snow
            | Self::Bounce
            | Self::MarbleRun => false,
            // Light and relief, physics and nature.
            Self::Topography
            | Self::RoomArcs
            | Self::Kintsugi
            | Self::ShadowPortals
            | Self::Waterfall
            | Self::ShadowVines
            | Self::AcousticRipples
            | Self::Fireflies => true,
        }
    }

    /// Whether it answers to the game controller: where it sits in the room, the colour of
    /// its light bar and its triggers.
    #[must_use]
    pub const fn uses_controller(self) -> bool {
        match self {
            Self::Trace
            | Self::Letters
            | Self::ShadowFill
            | Self::ShadowMonsters
            | Self::Snow
            | Self::Bounce
            | Self::MarbleRun
            | Self::ShadowPortals => false,
            // A lamp, a beacon, a wave's origin; a fountain, a sun, a subwoofer, a lantern.
            Self::Topography
            | Self::RoomArcs
            | Self::Kintsugi
            | Self::Waterfall
            | Self::ShadowVines
            | Self::AcousticRipples
            | Self::Fireflies => true,
        }
    }

    /// The layers of the scan it draws from, in badge order; empty for an effect that draws
    /// from the live camera alone. Trace runs along every edge; letters, snow, balls and
    /// marbles land on the edges the scan vouches for (a named ledge, lip or corner, or a
    /// depth step) and never on its clutter.
    #[must_use]
    pub const fn scan_tags(self) -> &'static [ScanLayer] {
        match self {
            Self::Trace => &[ScanLayer::Edges],
            Self::ShadowFill | Self::ShadowMonsters => &[],
            Self::Letters | Self::Snow | Self::Bounce | Self::MarbleRun => &[
                ScanLayer::Edges,
                ScanLayer::Features,
                ScanLayer::Steps,
                ScanLayer::Clutter,
            ],
            Self::Topography => &[
                ScanLayer::Edges,
                ScanLayer::Relief,
                ScanLayer::Clutter,
                ScanLayer::Focus,
            ],
            Self::RoomArcs => &[
                ScanLayer::Edges,
                ScanLayer::Features,
                ScanLayer::Relief,
                ScanLayer::Clutter,
            ],
            Self::Kintsugi => &[ScanLayer::Edges, ScanLayer::Steps, ScanLayer::Clutter],
            Self::ShadowPortals => &[
                ScanLayer::Edges,
                ScanLayer::Steps,
                ScanLayer::Unreached,
                ScanLayer::Clutter,
            ],
            // Physics and nature
            Self::Waterfall => &[ScanLayer::Features, ScanLayer::Clutter],
            Self::ShadowVines => &[
                ScanLayer::Edges,
                ScanLayer::Features,
                ScanLayer::Unreached,
                ScanLayer::Clutter,
            ],
            Self::AcousticRipples => &[
                ScanLayer::Edges,
                ScanLayer::Features,
                ScanLayer::Relief,
                ScanLayer::Unreached,
                ScanLayer::Clutter,
            ],
            Self::Fireflies => &[
                ScanLayer::Edges,
                ScanLayer::Features,
                ScanLayer::Clutter,
                ScanLayer::Albedo,
            ],
        }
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
        let watching = FIRST_SEVEN.iter().filter(|e| e.needs_camera()).count();
        assert_eq!(watching, FIRST_SEVEN.len() - 1);
        for layer in ScanLayer::ALL {
            assert!(!layer.label().is_empty());
        }
        for i in PaintInput::ALL {
            assert!(!i.label().is_empty());
        }
        for b in Brush::ALL {
            assert!(!b.label().is_empty());
        }
    }

    /// The effects lumap had before room effects were tuned.
    const FIRST_SEVEN: [RoomEffect; 7] = [
        RoomEffect::Trace,
        RoomEffect::Letters,
        RoomEffect::ShadowFill,
        RoomEffect::ShadowMonsters,
        RoomEffect::Snow,
        RoomEffect::Bounce,
        RoomEffect::MarbleRun,
    ];

    #[test]
    fn every_effect_says_what_it_draws_from_and_answers_to() {
        for e in FIRST_SEVEN {
            // The first seven take nothing from sound or the controller, and none of them
            // treats the camera as an extra: they need it, or never look.
            assert!(!e.uses_audio() && !e.uses_controller());
            assert!(!e.uses_live_camera_bonus());
            // So a show's camera reaction changes nothing about who watches the camera.
            assert_eq!(e.watches_camera(true), e.needs_camera());
            assert_eq!(e.watches_camera(false), e.needs_camera());
        }
        for e in RoomEffect::ALL {
            // No layer of the scan is named twice, and they come in badge order.
            let tags = e.scan_tags();
            for (i, tag) in tags.iter().enumerate() {
                assert!(!tags[..i].contains(tag), "{e:?} names {tag:?} twice");
            }
            let order: Vec<usize> = tags
                .iter()
                .map(|t| ScanLayer::ALL.iter().position(|l| l == t).unwrap())
                .collect();
            assert!(order.windows(2).all(|w| w[0] < w[1]), "{e:?}");
        }
        assert_eq!(RoomEffect::Trace.scan_tags(), [ScanLayer::Edges]);
        assert!(RoomEffect::ShadowFill.scan_tags().is_empty());
        assert!(RoomEffect::ShadowMonsters.scan_tags().is_empty());
        // What lands on the room's solids reads the layers the solids are made from.
        for e in [
            RoomEffect::Letters,
            RoomEffect::Snow,
            RoomEffect::Bounce,
            RoomEffect::MarbleRun,
        ] {
            assert!(e.scan_tags().contains(&ScanLayer::Features), "{e:?}");
            assert!(e.scan_tags().contains(&ScanLayer::Clutter), "{e:?}");
            assert!(!e.scan_tags().contains(&ScanLayer::Relief), "{e:?}");
        }
    }

    #[test]
    fn the_light_and_relief_effects_run_from_the_scan_and_take_the_camera_as_an_extra() {
        let four = [
            RoomEffect::Topography,
            RoomEffect::RoomArcs,
            RoomEffect::Kintsugi,
            RoomEffect::ShadowPortals,
        ];
        for e in four {
            assert!(RoomEffect::ALL.contains(&e));
            assert!(!e.needs_camera(), "{e:?} draws with no camera at all");
            assert!(e.uses_live_camera_bonus() && e.uses_audio(), "{e:?}");
            // The camera is opened for it only when the show asks for its reaction.
            assert!(e.watches_camera(true) && !e.watches_camera(false), "{e:?}");
            // Every one keeps its light off the scan's clutter and reads its edges.
            assert!(e.scan_tags().contains(&ScanLayer::Clutter), "{e:?}");
            assert!(e.scan_tags().contains(&ScanLayer::Edges), "{e:?}");
            let name = serde_json::to_string(&e).unwrap();
            let back: RoomEffect = serde_json::from_str(&name).unwrap();
            assert_eq!(back, e);
        }
        assert!(RoomEffect::Topography
            .scan_tags()
            .contains(&ScanLayer::Relief));
        assert!(RoomEffect::RoomArcs
            .scan_tags()
            .contains(&ScanLayer::Features));
        assert!(RoomEffect::Kintsugi.scan_tags().contains(&ScanLayer::Steps));
        assert!(RoomEffect::ShadowPortals
            .scan_tags()
            .contains(&ScanLayer::Unreached));
        // The lamp, the beacon and the wave's origin follow the controller; the portals do not.
        assert!(RoomEffect::Topography.uses_controller());
        assert!(RoomEffect::RoomArcs.uses_controller());
        assert!(RoomEffect::Kintsugi.uses_controller());
        assert!(!RoomEffect::ShadowPortals.uses_controller());
        assert_eq!(
            serde_json::to_string(&RoomEffect::ShadowPortals).unwrap(),
            "\"shadow_portals\""
        );
        assert_eq!(
            serde_json::to_string(&RoomEffect::RoomArcs).unwrap(),
            "\"room_arcs\""
        );
    }

    #[test]
    fn the_physics_and_nature_effects_run_from_the_scan_and_answer_to_the_room() {
        let nature = [
            RoomEffect::Waterfall,
            RoomEffect::ShadowVines,
            RoomEffect::AcousticRipples,
            RoomEffect::Fireflies,
        ];
        assert_eq!(&RoomEffect::ALL[11..], &nature);
        for e in nature {
            // They work with no camera at all; the camera only joins in when asked.
            assert!(!e.needs_camera() && e.uses_live_camera_bonus(), "{e:?}");
            assert!(e.watches_camera(true) && !e.watches_camera(false), "{e:?}");
            assert!(e.uses_audio() && e.uses_controller(), "{e:?}");
            assert!(e.scan_tags().contains(&ScanLayer::Features), "{e:?}");
            assert!(e.scan_tags().contains(&ScanLayer::Clutter), "{e:?}");
        }
        assert!(RoomEffect::ShadowVines
            .scan_tags()
            .contains(&ScanLayer::Unreached));
        assert!(RoomEffect::AcousticRipples
            .scan_tags()
            .contains(&ScanLayer::Relief));
        assert!(RoomEffect::Fireflies
            .scan_tags()
            .contains(&ScanLayer::Albedo));
        // Their names in a project file.
        for (e, name) in
            nature
                .into_iter()
                .zip(["waterfall", "shadow_vines", "acoustic_ripples", "fireflies"])
        {
            let text = toml::to_string(&Named { effect: e }).unwrap();
            assert_eq!(text.trim(), format!("effect = \"{name}\""));
            assert_eq!(toml::from_str::<Named>(&text).unwrap().effect, e);
        }
    }

    /// A room effect as a project file names it.
    #[derive(Debug, Serialize, Deserialize)]
    struct Named {
        effect: RoomEffect,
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
