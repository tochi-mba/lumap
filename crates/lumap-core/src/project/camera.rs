//! What the camera features keep in a show: the camera, its zones and what they drive, and the
//! choices of the content kinds that draw from the room (room effects and paint).

use crate::cammap::CamMap;
use crate::geom::Vec2;
use serde::{Deserialize, Serialize};

pub use super::camera_slot::{
    extract_url_credentials, inject_url_credentials, looks_like_login_in_url, redact_url,
    strip_url_credentials, CameraKind, CameraRole, CameraSlot, UrlCredentials, WifiCamProtocol,
    ACTIONCAM_ADDRESS, EXPOSURE_LIMIT,
};

/// The camera a show uses and what it watches for.
#[derive(Debug, Clone, PartialEq, Default, Serialize, Deserialize)]
#[serde(default)]
#[allow(clippy::struct_excessive_bools)] // Independent settings persisted with the show.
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
    /// When true, hand signs are switched off (zones still work). Kept in the show file so
    /// switching hands off while live persists.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hands_off: bool,
    /// Opt-in allowing a hand sign (mapping or rule) to black the wall out. Off in a new show;
    /// automatically turned on when loading an older show that omits this field and already has
    /// a hand-sign blackout tie or rule.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub hand_signs_may_blackout: bool,
    /// Whether the main camera (`device`, when not listed as a `Main` slot in `views`) dims
    /// projector beams where somebody stands.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub beam_dimming: bool,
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
            && !self.hands_off
            && !self.hand_signs_may_blackout
            && !self.beam_dimming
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
                    beam_dimming: self.beam_dimming,
                    looks_at: self.looks_at,
                    night_vision: crate::project::NightVisionMode::default(),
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
                night_vision: crate::project::NightVisionMode::default(),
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
    // Festive
    /// The room dresses itself for Christmas in light.
    ChristmasRoom,
    /// Clear aqua water, rising glass bubbles and sky ribbons that meet your shelves.
    GlassLagoon,
    /// Draw banks to guide a stream around room features.
    River,
    /// Cancels the room's colours toward black and white, then blank mist.
    FadeTheRoom,
}

impl RoomEffect {
    /// Every effect, in library order.
    pub const ALL: [Self; 33] = [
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
        // Festive
        Self::ChristmasRoom,
        // Water and glass
        Self::GlassLagoon,
        // The room itself
        Self::RoomApart,
        Self::SecondAgo,
        Self::KeepShadow,
        Self::Stillness,
        Self::River,
        Self::FadeTheRoom,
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
            Self::WindowLight => "Sunlit window",
            Self::Lanterns => "Hanging lanterns",
            Self::Peekaboo => "Peekaboo",
            Self::Cobwebs => "Corner cobwebs",
            Self::BlackHole => "Black hole",
            Self::Thunderstorm => "Thunderstorm",
            // Festive
            Self::ChristmasRoom => "Christmas room",
            // Water and glass
            Self::GlassLagoon => "Glass Lagoon",
            // The room itself
            Self::RoomApart => "The room comes apart",
            Self::River => "Steer the river",
            Self::SecondAgo => "A second ago",
            Self::KeepShadow => "Keep a shadow",
            Self::Stillness => "Stillness grows",
            Self::FadeTheRoom => "Fade the Room",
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
            // Festive
            Self::ChristmasRoom => [1.0, 0.94, 0.86, 1.0],
            // Water and glass
            Self::GlassLagoon => [0.22, 0.78, 0.92, 1.0],
            // The room itself
            Self::RoomApart => [0.25, 0.65, 1.0, 1.0],
            Self::River => [0.12, 0.8, 1.0, 1.0],
            Self::SecondAgo => [0.75, 0.6, 1.0, 1.0],
            Self::KeepShadow => [0.55, 0.75, 1.0, 1.0],
            Self::Stillness => [0.45, 0.95, 0.5, 1.0],
            Self::FadeTheRoom => [0.78, 0.78, 0.78, 1.0],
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
            Self::River => "Draw banks of light to lead a stream to seeds that bloom.",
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
            // Festive
            Self::ChristmasRoom => "Lights, garlands, snow and a tree dress your own shelves.",
            // Water and glass
            Self::GlassLagoon => {
                "Clear aqua water, rising glossy bubbles and calm sky ribbons in a frutiger aero style."
            }
            // The room itself
            Self::RoomApart => {
                "Your room, drawn in points of light on top of itself, flies apart and lands again."
            }
            Self::FadeTheRoom => {
                "Your real room turns black and white, then fades away. Needs a dark room and a scan. Do not look into the projector."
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
                | Self::KeepShadow
                | Self::SecondAgo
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
            | Self::ChristmasRoom
            | Self::GlassLagoon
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
            Self::River => true,
            Self::SecondAgo => false,
            Self::KeepShadow => false,
            Self::Stillness => true,
            Self::FadeTheRoom => true,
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
            // The room's lines, those to play with, light and relief, physics and nature.
            Self::Trace
            | Self::Letters
            | Self::ShadowFill
            | Self::ShadowMonsters
            | Self::Bounce
            | Self::MarbleRun
            | Self::Topography
            | Self::RoomArcs
            | Self::Kintsugi
            | Self::ShadowPortals
            | Self::Waterfall
            | Self::ShadowVines
            | Self::AcousticRipples
            | Self::Fireflies
            | Self::Snow
            | Self::ChristmasRoom
            | Self::GlassLagoon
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
            Self::River => true,
            Self::SecondAgo => false,
            Self::KeepShadow => false,
            Self::Stillness => true,
            Self::FadeTheRoom => false,
        }
    }

    /// Whether it answers to the game controller: where it sits in the room, the colour of
    /// its light bar and its triggers.
    #[must_use]
    #[allow(clippy::match_same_arms)] // In families, as the library lists them.
    pub const fn uses_controller(self) -> bool {
        match self {
            // A comet's start, a wind, a dancer, a monster, a bumper, a marble cannon, a gate;
            // a hill, a beacon, a spring of gold; a fountain, a sun, a subwoofer, a lantern, a gust.
            Self::Trace
            | Self::Letters
            | Self::ShadowFill
            | Self::ShadowMonsters
            | Self::Bounce
            | Self::MarbleRun
            | Self::ShadowPortals
            | Self::Topography
            | Self::RoomArcs
            | Self::Kintsugi
            | Self::Waterfall
            | Self::ShadowVines
            | Self::AcousticRipples
            | Self::Fireflies
            | Self::Snow
            | Self::ChristmasRoom
            | Self::GlassLagoon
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
            Self::River => true,
            Self::SecondAgo => false,
            Self::KeepShadow => true,
            Self::Stillness => true,
            Self::FadeTheRoom => false,
        }
    }

    /// The layers of the scan it draws from, in badge order; empty for an effect that draws
    /// from the live camera alone. Trace runs along every edge
    /// outside the clutter; letters, snow, balls and
    /// marbles land on the edges the scan vouches for (a named ledge, lip or corner, or a
    /// depth step) and never on its clutter.
    #[must_use]
    #[allow(clippy::match_same_arms, clippy::too_many_lines)] // In families, as the library lists them.
    pub const fn scan_tags(self) -> &'static [ScanLayer] {
        match self {
            Self::River => &[ScanLayer::Edges],
            Self::Trace => &[ScanLayer::Edges, ScanLayer::Clutter],
            Self::ShadowFill
            | Self::ShadowMonsters
            | Self::SecondAgo
            | Self::KeepShadow
            | Self::Stillness => &[],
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
            // Festive
            Self::ChristmasRoom => &[
                ScanLayer::Edges,
                ScanLayer::Features,
                ScanLayer::Unreached,
                ScanLayer::Clutter,
            ],
            // Water and glass
            Self::GlassLagoon => &[
                ScanLayer::Edges,
                ScanLayer::Features,
                ScanLayer::Clutter,
                ScanLayer::Albedo,
            ],
            // The room itself
            Self::RoomApart => &[
                ScanLayer::Edges,
                ScanLayer::Features,
                ScanLayer::Relief,
                ScanLayer::Steps,
                ScanLayer::Clutter,
                ScanLayer::Albedo,
            ],
            Self::FadeTheRoom => &[ScanLayer::Clutter, ScanLayer::Albedo, ScanLayer::Focus],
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
#[path = "camera_tests.rs"]
mod tests;

#[cfg(test)]
#[path = "camera_wonder_tests.rs"]
mod wonder_tests;
