//! What the camera features keep in a show: the camera, its zones and what they drive, and the
//! choices of the content kinds that draw from the room (room effects and paint).

use crate::cammap::CamMap;
use crate::geom::Vec2;
use serde::{Deserialize, Serialize};

pub use super::camera_slot::{
    redact_url, strip_url_credentials, CameraKind, CameraRole, CameraSlot, WifiCamProtocol,
    ACTIONCAM_ADDRESS, EXPOSURE_LIMIT,
};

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
    /// What the main camera looks at, when it is not the wall.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub looks_at: Option<super::LooksAt>,
    /// Configured multi-camera slots (`Main`, `SecondView`, `AudienceView`, `Drawing`, `FilmOnly`).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub views: Vec<CameraSlot>,
    /// Regions of the camera view that report motion or presence.
    pub zones: Vec<Zone>,
    /// The ring that follows a hand on the wall shows during a live show too. Off, it is only
    /// there while the show is made, and no audience sees it.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hand_ring_live: bool,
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
            && self.looks_at.is_none()
            && self.views.is_empty()
            && self.zones.is_empty()
            && !self.hand_ring_live
            && self.map.mappings.is_empty()
    }

    /// The key the camera hub opens `role`'s camera by ([`CameraSlot::hub_key`]), checking
    /// `views` before the older fields.
    #[must_use]
    pub fn camera_for(&self, role: CameraRole) -> Option<String> {
        if let Some(slot) = self.views.iter().find(|v| v.role == role) {
            let key = slot.hub_key();
            if !key.is_empty() {
                return Some(key);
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
                    beam_dimming: false,
                    looks_at: self.looks_at,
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
                beam_dimming: false,
                looks_at: None,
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
    /// People's shadows stay behind on the wall for a second.
    SecondAgo,
    /// People's shadows stay on the wall after they step away.
    KeepShadow,
    /// The room grows moss and flowers where things stay still.
    Stillness,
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
    /// The room, drawn in points of light on top of itself, comes apart and lands again.
    RoomApart,

    // Physics and nature
    /// Water pools on the room's ledges and spills off them.
    Waterfall,
    /// Glowing vines grow out of the room's shadows along its edges.
    ShadowVines,
    /// The wall is a tank of water: waves bounce off the room's edges.
    AcousticRipples,
    /// Fireflies perch on the ledges and come to flash together.
    Fireflies,

    // The room wonders
    /// The room floods from the floor up; the surface climbs every edge it meets.
    Tide,
    /// The room draws itself as a blueprint, line by line.
    Blueprint,
    /// A laser sheet sweeps the room and bends over what stands off the wall.
    LaserSweep,
    /// Frost grows out of the corners and shadows, then thaws.
    Frost,
    /// Sun through an unseen window; real things cast its shadows.
    WindowLight,
    /// Lanterns sway under the shelves and light the wall round them.
    Lanterns,
    /// Eyes peek out from behind the real edges of things.
    Peekaboo,
    /// Webs spun in the room's real corners.
    Cobwebs,
    /// A black hole draws the room's outlines into it.
    BlackHole,
    /// Lightning flashes through the room from front to back.
    Thunderstorm,
}

impl RoomEffect {
    /// Every effect, in library order.
    pub const ALL: [Self; 26] = [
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
        // The room wonders
        Self::Tide,
        Self::Blueprint,
        Self::LaserSweep,
        Self::Frost,
        Self::WindowLight,
        Self::Lanterns,
        Self::Peekaboo,
        Self::Cobwebs,
        Self::BlackHole,
        Self::Thunderstorm,
        // The room itself
        Self::RoomApart,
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
            // The room wonders
            Self::Tide => "Rising tide",
            Self::Blueprint => "Blueprint",
            Self::LaserSweep => "Laser sweep",
            Self::Frost => "Creeping frost",
            Self::WindowLight => "Window light",
            Self::Lanterns => "Hanging lanterns",
            Self::Peekaboo => "Peekaboo",
            Self::Cobwebs => "Corner cobwebs",
            Self::BlackHole => "Black hole",
            Self::Thunderstorm => "Thunderstorm",
            Self::RoomApart => "The room comes apart",
            Self::SecondAgo => "A second ago",
            Self::KeepShadow => "Keep a shadow",
            Self::Stillness => "Stillness grows",
        }
    }

    /// The tint it starts with when a person, the show maker or a command adds it, straight
    /// RGBA: the one place a new room effect's colour comes from. A show keeps the colour it
    /// was saved with, and one saved with none stays white, as it always was.
    #[must_use]
    pub const fn default_color(self) -> [f32; 4] {
        match self {
            Self::Trace => [0.3, 0.8, 1.0, 1.0],
            Self::Letters => [1.0, 0.86, 0.62, 1.0],
            Self::ShadowFill => [0.85, 0.3, 1.0, 1.0],
            Self::ShadowMonsters => [0.75, 1.0, 0.3, 1.0],
            Self::Snow => [0.82, 0.92, 1.0, 1.0],
            Self::Bounce => [1.0, 0.45, 0.6, 1.0],
            Self::MarbleRun => [0.3, 1.0, 0.8, 1.0],
            Self::Topography => [0.2, 0.9, 0.8, 1.0],
            Self::RoomArcs => [0.6, 0.7, 1.0, 1.0],
            Self::Kintsugi => [1.0, 0.8, 0.35, 1.0],
            Self::ShadowPortals => [0.8, 0.6, 1.0, 1.0],
            // Physics and nature
            Self::Waterfall | Self::AcousticRipples => [0.2, 0.65, 1.0, 1.0],
            Self::ShadowVines => [0.1, 1.0, 0.65, 1.0],
            Self::Fireflies => [1.0, 0.78, 0.25, 1.0],
            // The room wonders
            Self::Tide => [0.45, 0.8, 1.0, 1.0],
            Self::Blueprint => [0.6, 0.85, 1.0, 1.0],
            Self::LaserSweep => [0.4, 1.0, 0.5, 1.0],
            Self::Frost => [0.75, 0.9, 1.0, 1.0],
            Self::WindowLight => [1.0, 0.85, 0.6, 1.0],
            Self::Lanterns => [1.0, 0.75, 0.45, 1.0],
            Self::Peekaboo => [1.0, 1.0, 0.85, 1.0],
            Self::Cobwebs => [0.85, 0.92, 1.0, 1.0],
            Self::BlackHole => [1.0, 0.8, 0.6, 1.0],
            Self::Thunderstorm => [0.8, 0.85, 1.0, 1.0],
            Self::RoomApart => [0.25, 0.65, 1.0, 1.0],
            Self::SecondAgo => [0.75, 0.6, 1.0, 1.0],
            Self::KeepShadow => [0.55, 0.75, 1.0, 1.0],
            Self::Stillness => [0.45, 0.85, 0.5, 1.0],
        }
    }

    /// One line for the library tile.
    pub fn blurb(self) -> &'static str {
        match self {
            Self::Trace => "Light runs along every real edge the scan found.",
            Self::Letters => "Letters rain down and land on anyone standing in the light.",
            Self::ShadowFill => "Your shadow opens onto a sky of moving colour and stars.",
            Self::ShadowMonsters => "Your shadow grows fur, horns and a face that watches you.",
            Self::Snow => "Snow drifts down and piles up on shelves and frames.",
            Self::SecondAgo => "People's shadows stay behind on the wall for a second.",
            Self::KeepShadow => "People's shadows stay on the wall after they step away.",
            Self::Stillness => "The room grows moss and flowers where things stay still.",
            Self::Bounce => "Balls of light bounce off the room and light up what they strike.",
            Self::MarbleRun => "Glass marbles roll along the room's edges and light them up.",
            Self::Topography => "Contour lines map the depth of the room under a moving lamp.",
            Self::RoomArcs => "Lightning jumps between the room's corners, ledges and peaks.",
            Self::Kintsugi => "Waves of molten gold run along the room's seams.",
            Self::ShadowPortals => "Shadows burn at the rim, and gates tear open in the wall.",
            // Physics and nature
            Self::Waterfall => "Water pools on real ledges and spills off their ends.",
            Self::ShadowVines => "Glowing vines creep out of the room's shadows and bloom.",
            Self::AcousticRipples => "Waves ripple across the wall and bounce off its edges.",
            Self::Fireflies => "Fireflies settle on ledges and learn to flash together.",
            // The room wonders
            Self::Tide => "The room floods, and the water foams up every real edge.",
            Self::Blueprint => "Your room draws itself as an architect's plan, line by line.",
            Self::LaserSweep => "A laser line scans the room and bends over everything in it.",
            Self::Frost => "Ice ferns grow out of the corners and along every edge.",
            Self::WindowLight => "Sun from a window that is not there; real things cast shadows.",
            Self::Lanterns => "Paper lanterns hang from your real shelves and sway.",
            Self::Peekaboo => "Something is hiding behind your shelves, and it peeks out.",
            Self::Cobwebs => "Webs grow in the real corners, and a spider comes down.",
            Self::BlackHole => "A black hole opens in the wall and pulls the room into it.",
            Self::Thunderstorm => "Lightning throws hard shadows off everything in the room.",
            Self::RoomApart => {
                "Your room, drawn in points of light on top of itself, flies apart and lands again."
            }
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
    #[allow(clippy::match_same_arms)] // In families, as the library lists them.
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
            | Self::Fireflies
            | Self::RoomApart => true,
            // The room wonders: a hand melts frost, someone near sends the eyes down.
            Self::Frost | Self::Peekaboo => true,
            Self::Tide
            | Self::Blueprint
            | Self::LaserSweep
            | Self::WindowLight
            | Self::Lanterns
            | Self::Cobwebs
            | Self::BlackHole
            | Self::Thunderstorm => false,
            Self::SecondAgo => false,
            Self::KeepShadow => false,
            Self::Stillness => true,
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
    #[allow(clippy::match_same_arms)] // In families, as the library lists them.
    pub const fn uses_audio(self) -> bool {
        match self {
            Self::Snow => false,
            // Those to play with, the room's lines, light and relief, physics and nature.
            Self::ShadowFill
            | Self::ShadowMonsters
            | Self::Bounce
            | Self::MarbleRun
            | Self::Trace
            | Self::Letters
            | Self::Topography
            | Self::RoomArcs
            | Self::Kintsugi
            | Self::ShadowPortals
            | Self::Waterfall
            | Self::ShadowVines
            | Self::AcousticRipples
            | Self::Fireflies
            | Self::RoomApart => true,
            // The room wonders: a beat or a bar starts each one's moment.
            Self::Tide
            | Self::Blueprint
            | Self::LaserSweep
            | Self::Frost
            | Self::WindowLight
            | Self::Lanterns
            | Self::Peekaboo
            | Self::Cobwebs
            | Self::BlackHole
            | Self::Thunderstorm => true,
            Self::SecondAgo => false,
            Self::KeepShadow => false,
            Self::Stillness => true,
        }
    }

    /// Whether it answers to the game controller: where it sits in the room, the colour of
    /// its light bar and its triggers.
    #[must_use]
    #[allow(clippy::match_same_arms)] // In families, as the library lists them.
    pub const fn uses_controller(self) -> bool {
        match self {
            Self::Snow => false,
            // A dancer, a monster, a bumper, a marble cannon, a gate; a comet's start, a wind, a hill, a beacon, a spring of gold; a fountain, a sun, a subwoofer, a lantern.
            Self::ShadowFill
            | Self::ShadowMonsters
            | Self::Bounce
            | Self::MarbleRun
            | Self::ShadowPortals
            | Self::Trace
            | Self::Letters
            | Self::Topography
            | Self::RoomArcs
            | Self::Kintsugi
            | Self::Waterfall
            | Self::ShadowVines
            | Self::AcousticRipples
            | Self::Fireflies
            | Self::RoomApart => true,
            // Warmth to the frost, what the eyes watch, a hole each; a moon over the tide, a
            // measured point, a laser each, what the lanterns lean to, a light behind the
            // cobwebs, what lightning strikes, a hand in the sunlit dust.
            Self::Frost | Self::Peekaboo | Self::BlackHole => true,
            Self::Tide
            | Self::Blueprint
            | Self::LaserSweep
            | Self::Lanterns
            | Self::Cobwebs
            | Self::WindowLight
            | Self::Thunderstorm => true,
            Self::SecondAgo => false,
            Self::KeepShadow => false,
            Self::Stillness => true,
        }
    }

    /// The layers of the scan it draws from, in badge order; empty for an effect that draws
    /// from the live camera alone. Trace runs along every edge
    /// outside the clutter; letters, snow, balls and
    /// marbles land on the edges the scan vouches for (a named ledge, lip or corner, or a
    /// depth step) and never on its clutter.
    #[must_use]
    #[allow(clippy::match_same_arms)] // In families, as the library lists them.
    pub const fn scan_tags(self) -> &'static [ScanLayer] {
        match self {
            Self::Trace => &[ScanLayer::Edges, ScanLayer::Clutter],
            Self::ShadowFill | Self::ShadowMonsters | Self::SecondAgo | Self::KeepShadow | Self::Stillness => &[],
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
            // The room wonders
            Self::Tide | Self::Cobwebs => {
                &[ScanLayer::Edges, ScanLayer::Features, ScanLayer::Clutter]
            }
            Self::Blueprint | Self::LaserSweep | Self::Thunderstorm => &[
                ScanLayer::Edges,
                ScanLayer::Features,
                ScanLayer::Relief,
                ScanLayer::Steps,
                ScanLayer::Clutter,
            ],
            Self::Frost => &[
                ScanLayer::Edges,
                ScanLayer::Features,
                ScanLayer::Steps,
                ScanLayer::Unreached,
                ScanLayer::Clutter,
            ],
            Self::WindowLight => &[ScanLayer::Features, ScanLayer::Relief, ScanLayer::Clutter],
            Self::Lanterns => &[
                ScanLayer::Edges,
                ScanLayer::Features,
                ScanLayer::Relief,
                ScanLayer::Clutter,
            ],
            Self::Peekaboo => &[
                ScanLayer::Edges,
                ScanLayer::Features,
                ScanLayer::Relief,
                ScanLayer::Unreached,
                ScanLayer::Clutter,
            ],
            Self::BlackHole => &[ScanLayer::Edges, ScanLayer::Clutter],
            Self::RoomApart => &[
                ScanLayer::Edges,
                ScanLayer::Features,
                ScanLayer::Relief,
                ScanLayer::Steps,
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
    /// A gyro-capable game controller, aiming while a trigger is held.
    Controller,
}

impl PaintInput {
    /// Every input, in menu order.
    pub const ALL: [Self; 3] = [Self::Light, Self::Hand, Self::Controller];

    /// What the interface calls it.
    pub fn label(self) -> &'static str {
        match self {
            Self::Light => "Torch or laser",
            Self::Hand => "Webcam hand (pinch to draw)",
            Self::Controller => "Controller (hold trigger to draw)",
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
            // Of the first seven, all except Snow answer to sound and the controllers. None
            // of them treats the camera as an extra: they need it, or never look.
            let answers = !matches!(e, RoomEffect::Snow);
            assert_eq!(e.uses_audio(), answers, "{e:?}");
            assert_eq!(e.uses_controller(), answers, "{e:?}");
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
        assert_eq!(
            RoomEffect::Trace.scan_tags(),
            [ScanLayer::Edges, ScanLayer::Clutter]
        );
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
        // The lamp, the beacon, the wave's origin and a gate follow the controller.
        assert!(RoomEffect::Topography.uses_controller());
        assert!(RoomEffect::RoomArcs.uses_controller());
        assert!(RoomEffect::Kintsugi.uses_controller());
        assert!(RoomEffect::ShadowPortals.uses_controller());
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
        assert_eq!(&RoomEffect::ALL[11..15], &nature);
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

    #[test]
    fn every_effect_starts_in_a_colour_of_its_own_that_shows_on_a_wall() {
        for e in RoomEffect::ALL {
            let c = e.default_color();
            assert!(c.iter().all(|v| (0.0..=1.0).contains(v)), "{e:?}: {c:?}");
            assert!((c[3] - 1.0).abs() < 1e-6, "{e:?} is opaque");
            let most = c[..3].iter().copied().fold(0.0, f32::max);
            let least = c[..3].iter().copied().fold(1.0, f32::min);
            assert!(most >= 0.9, "{e:?} is bright: {c:?}");
            assert!(least < 0.9, "{e:?} is a colour, not white: {c:?}");
        }
    }

    #[test]
    #[allow(clippy::float_cmp)]
    fn a_saved_effect_keeps_its_colour_and_one_saved_without_stays_white() {
        use crate::project::{Source, SourceKind};
        let colour = |line: &str| {
            let text = format!(
                "id = \"fx\"\nkind = \"room\"\nprojector = \"left\"\neffect = \"fireflies\"\n{line}"
            );
            match toml::from_str::<Source>(&text).unwrap().kind {
                SourceKind::Room { color, .. } => color,
                other => panic!("not a room source: {other:?}"),
            }
        };
        let saved = [0.25, 0.5, 0.75, 1.0];
        assert_eq!(colour("color = [0.25, 0.5, 0.75, 1.0]"), saved);
        assert_eq!(colour("color = [1.0, 1.0, 1.0, 1.0]"), [1.0; 4]);
        assert_eq!(colour(""), [1.0; 4], "as it always opened");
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
            hand_ring_live: true,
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
        assert!(!old.hand_ring_live, "no audience sees it unasked");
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
                exposure: None,
            },
            role: CameraRole::AudienceView,
            view: crate::camview::CameraView::default(),
            beam_dimming: false,
            looks_at: None,
        });
        assert_eq!(multi.view_cameras().len(), 1);
        assert_eq!(
            multi.camera_for(CameraRole::AudienceView).as_deref(),
            Some("actioncam://192.168.100.1:8080?adapter=Wi-Fi 2")
        );
        assert_eq!(
            multi.views[0].kind.stream_key(),
            "actioncam://192.168.100.1:8080?adapter=Wi-Fi 2"
        );
        let bound = CameraKind::ActionCam {
            address: "192.168.100.1".into(),
            adapter: Some("192.168.100.20".into()),
            exposure: None,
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

#[cfg(test)]
#[path = "camera_wonder_tests.rs"]
mod wonder_tests;
