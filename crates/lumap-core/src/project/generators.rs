//! How generators are grouped and named in menus.

use super::GeneratorKind;

/// How generators are grouped in menus.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum GeneratorCategory {
    /// Photorealistic architectural portals, moons, caustics, and moldings.
    Scenes,
    /// View-independent optical illusions that hold from anywhere in the room.
    Illusions,
    /// For mapped boxes, frames and windows.
    Edges,
    /// For walls and buildings: facade tricks, architectural graphics and kinetic patterns.
    Facade,
    /// Water, fire, sky, the hearth.
    Nature,
    /// For a dance floor.
    Party,
    /// For an anniversary, a proposal, a first dance.
    Romance,
    /// For the time of year: blossom, autumn lanterns, frost.
    Seasonal,
    /// The original six: plasma, noise, colour cycle, strobe, radar, grid pulse.
    Classic,
}

impl GeneratorCategory {
    /// Every category, in menu order.
    pub const ALL: [Self; 9] = [
        Self::Scenes,
        Self::Illusions,
        Self::Edges,
        Self::Facade,
        Self::Nature,
        Self::Party,
        Self::Romance,
        Self::Seasonal,
        Self::Classic,
    ];

    /// The menu label.
    pub fn label(self) -> &'static str {
        match self {
            Self::Scenes => "Scenes",
            Self::Illusions => "Illusions",
            Self::Classic => "Classic",
            Self::Edges => "Edges",
            Self::Facade => "Facade",
            Self::Nature => "Nature",
            Self::Party => "Party",
            Self::Romance => "Romance",
            Self::Seasonal => "Seasonal",
        }
    }
}

/// What a look's one dial means to a person ([`GeneratorKind::dial`]). It is kept as a number
/// from 0 to 1 (`/source/<id>/dial`), and shown under its own name, over its own range.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Dial {
    /// What it is called where it is set ("How many stars"); never the word "dial".
    pub label: &'static str,
    /// What 0 and 1 stand for, in the label's own measure (stars, seconds).
    pub range: (f64, f64),
    /// Where it is set until someone moves it, 0 to 1: the picture the look always drew.
    pub default: f32,
    /// Whether the measure counts whole things (stars), shown without decimals.
    pub whole: bool,
}

impl Dial {
    /// The dial set at `dial` (0 to 1; `None` is the default), in the label's own measure.
    #[must_use]
    pub fn value(self, dial: Option<f32>) -> f64 {
        let at = f64::from(dial.unwrap_or(self.default).clamp(0.0, 1.0));
        let (low, high) = self.range;
        let v = low + (high - low) * at;
        if self.whole {
            v.round()
        } else {
            v
        }
    }

    /// Where the dial sits (0 to 1) for `value` in the label's own measure.
    #[must_use]
    pub fn at(self, value: f64) -> f32 {
        let (low, high) = self.range;
        if (high - low).abs() < f64::EPSILON {
            return self.default;
        }
        ((value - low) / (high - low)).clamp(0.0, 1.0) as f32
    }
}

impl GeneratorKind {
    /// For a look with a pulse: how many seconds one cycle lasts at speed 1, and how many beats
    /// of a song one cycle suits. `None` for a look that does not repeat in time.
    #[must_use]
    pub fn cycle(self) -> Option<(f64, f64)> {
        const BREATH: f64 = std::f64::consts::TAU / 1.5;
        match self {
            Self::EdgeChase => Some((4.0 / 1.2, 4.0)),
            Self::Outline => Some((BREATH, 4.0)),
            Self::Radar => Some((BREATH, 8.0)),
            Self::Scan => Some((4.0, 8.0)),
            Self::Blocks | Self::Disco => Some((0.5, 1.0)),
            _ => None,
        }
    }

    /// The one dial of a look that has one (`/source/<id>/dial`): what it is called where a
    /// person sets it, what it runs over and where it starts. `None` for a look without a dial,
    /// which shows nothing for it. The default draws exactly the picture the look drew before
    /// it had a dial.
    #[must_use]
    pub fn dial(self) -> Option<Dial> {
        match self {
            Self::ColoursYouMadeUp => Some(Dial {
                label: "Staring time (12 to 30 s)",
                range: (12.0, 30.0),
                default: 8.0 / 18.0,
                whole: true,
            }),
            Self::Stars => Some(Dial {
                label: "How many stars",
                range: (0.0, 240.0),
                default: 0.5,
                whole: true,
            }),
            Self::SomebodysInThere => Some(Dial {
                label: "How far the light spills, in % of the door's width",
                range: (2.0, 25.0),
                default: 8.0 / 23.0,
                whole: true,
            }),
            Self::WindowLight => Some(Dial {
                label: "Time of day, 0 follows the clock",
                range: (0.0, 24.0),
                default: 0.0,
                whole: false,
            }),
            Self::LoudspeakerDoor => Some(Dial {
                label: "How far the cones move",
                range: (0.0, 1.0),
                default: 0.6,
                whole: false,
            }),
            Self::WebInTheCorner => Some(Dial {
                label: "Who spins: 0 a spider, 1 a bead of light",
                range: (0.0, 1.0),
                default: 0.0,
                whole: true,
            }),
            Self::WrittenInTheSteam => Some(Dial {
                label: "Mist comes back after, in minutes",
                range: (1.0, 15.0),
                default: 3.0 / 14.0,
                whole: true,
            }),
            Self::TwoBirds => Some(Dial {
                label: "How long it takes (2 to 120 minutes)",
                range: (2.0, 120.0),
                default: 28.0 / 118.0,
                whole: true,
            }),
            _ => None,
        }
    }

    /// Whether the look's dial sets how long its round lasts (seconds to burn, minutes between
    /// corners). Moving such a dial while the look runs would cut the picture to an unrelated
    /// moment of another round at every step, which on a wall is a flash; the look starts again
    /// from its beginning instead. A look named here must begin calmly.
    #[must_use]
    pub fn dial_sets_its_length(self) -> bool {
        matches!(
            self,
            Self::WrittenInTheSteam | Self::TwoBirds | Self::ColoursYouMadeUp
        )
    }

    /// Whether the look has a beginning worth seeing again: Start again
    /// (`/source/<id>/restart`) runs it from there. Every other look is the same wherever it
    /// starts, and shows no Start again.
    #[must_use]
    pub fn has_beginning(self) -> bool {
        matches!(
            self,
            Self::Blocks | Self::WebInTheCorner | Self::TwoBirds | Self::ColoursYouMadeUp
        )
    }

    /// Whether the look draws for the hour of the show (seconds since midnight, the date,
    /// sunrise and sunset) when it is told one. Without it, it draws as it always did.
    #[must_use]
    pub fn knows_the_hour(self) -> bool {
        matches!(
            self,
            Self::SunShafts | Self::WindowLight | Self::WebInTheCorner
        )
    }

    /// Every kind, for menus.
    pub const ALL: [Self; 71] = [
        Self::AstrolabeVault,
        Self::KyotoWindow,
        Self::CathedralCorridor,
        Self::KintsugiMoon,
        Self::MoldingGlow,
        Self::Caustics,
        Self::CompassRose,
        Self::AbyssalHallway,
        Self::OrbitalAirlock,
        Self::EscherStairwell,
        Self::BiolumJellyfish,
        Self::MonolithRift,
        Self::FloatingSaturn,
        Self::NocturnalAlley,
        Self::TesseractPrism,
        Self::GhibliWorkshop,
        Self::NeonSubway,
        Self::PaperForest,
        Self::UkiyoeStorm,
        Self::StainedGlassWaltz,
        Self::StopmotionVillage,
        Self::CafeWall,
        Self::BarberPole,
        Self::InfiniteTunnel,
        Self::KineticColumn,
        Self::SteppingFeet,
        Self::LilacChaser,
        Self::Waterfall,
        Self::WheelsThatTurn,
        Self::ColoursYouMadeUp,
        Self::Plasma,
        Self::Noise,
        Self::ColorCycle,
        Self::Strobe,
        Self::Radar,
        Self::GridPulse,
        Self::EdgeChase,
        Self::Outline,
        Self::Scan,
        Self::SomebodysInThere,
        Self::Bricks,
        Self::Windows,
        Self::Blocks,
        Self::Wireframe,
        Self::Water,
        Self::Fire,
        Self::Aurora,
        Self::Stars,
        Self::Disco,
        Self::Kaleidoscope,
        Self::Hearts,
        Self::Candle,
        Self::WrittenInTheSteam,
        Self::TopoContour,
        Self::BauhausGrid,
        Self::SunShafts,
        Self::WindowLight,
        Self::CrtPhosphor,
        Self::KineticMoire,
        Self::TheLift,
        Self::HearthEmbers,
        Self::SolarNebula,
        Self::InkFlow,
        Self::WebInTheCorner,
        Self::TwoBirds,
        Self::LissajousLaser,
        Self::LoudspeakerDoor,
        Self::CherryDrift,
        Self::AutumnLanterns,
        Self::FrostCrystal,
        Self::MirrorBallSpots,
    ];

    /// Which menu group the kind belongs to.
    pub fn category(self) -> GeneratorCategory {
        match self {
            Self::AstrolabeVault
            | Self::KyotoWindow
            | Self::CathedralCorridor
            | Self::KintsugiMoon
            | Self::MoldingGlow
            | Self::Caustics
            | Self::CompassRose
            | Self::AbyssalHallway
            | Self::OrbitalAirlock
            | Self::EscherStairwell
            | Self::BiolumJellyfish
            | Self::MonolithRift
            | Self::FloatingSaturn
            | Self::NocturnalAlley
            | Self::TesseractPrism
            | Self::GhibliWorkshop
            | Self::NeonSubway
            | Self::PaperForest
            | Self::UkiyoeStorm
            | Self::StainedGlassWaltz
            | Self::StopmotionVillage => GeneratorCategory::Scenes,
            Self::CafeWall
            | Self::BarberPole
            | Self::InfiniteTunnel
            | Self::KineticColumn
            | Self::SteppingFeet
            | Self::LilacChaser
            | Self::Waterfall
            | Self::WheelsThatTurn
            | Self::ColoursYouMadeUp => GeneratorCategory::Illusions,
            Self::Plasma
            | Self::Noise
            | Self::ColorCycle
            | Self::Strobe
            | Self::Radar
            | Self::GridPulse => GeneratorCategory::Classic,
            Self::EdgeChase | Self::Outline | Self::Scan | Self::SomebodysInThere => {
                GeneratorCategory::Edges
            }
            Self::Bricks
            | Self::Windows
            | Self::Blocks
            | Self::Wireframe
            | Self::TopoContour
            | Self::BauhausGrid
            | Self::SunShafts
            | Self::WindowLight
            | Self::CrtPhosphor
            | Self::KineticMoire
            | Self::TheLift => GeneratorCategory::Facade,
            Self::Water
            | Self::Fire
            | Self::Aurora
            | Self::Stars
            | Self::HearthEmbers
            | Self::SolarNebula
            | Self::InkFlow
            | Self::WebInTheCorner
            | Self::TwoBirds => GeneratorCategory::Nature,
            Self::Disco
            | Self::Kaleidoscope
            | Self::LissajousLaser
            | Self::MirrorBallSpots
            | Self::LoudspeakerDoor => GeneratorCategory::Party,
            Self::Hearts | Self::Candle | Self::WrittenInTheSteam => GeneratorCategory::Romance,
            Self::CherryDrift | Self::AutumnLanterns | Self::FrostCrystal => {
                GeneratorCategory::Seasonal
            }
        }
    }

    /// Its name wherever a person reads one: the name of its look ([`crate::looks`]) for every
    /// kind that has one, so one thing has one name.
    pub fn label(self) -> &'static str {
        match self {
            Self::AstrolabeVault => "Astrolabe vault",
            Self::KyotoWindow => "Kyoto rain window",
            Self::CathedralCorridor => "Cathedral corridor",
            Self::KintsugiMoon => "Kintsugi moon",
            Self::MoldingGlow => "Cove molding",
            Self::Caustics => "Water caustics",
            Self::CompassRose => "Cartographer compass",
            Self::AbyssalHallway => "Abyssal hallway",
            Self::OrbitalAirlock => "Orbital airlock",
            Self::EscherStairwell => "Escher stairwell",
            Self::BiolumJellyfish => "Bioluminescent jelly",
            Self::MonolithRift => "Monolith rift",
            Self::FloatingSaturn => "Floating Saturn",
            Self::NocturnalAlley => "Nocturnal alley",
            Self::TesseractPrism => "Tesseract prism",
            Self::GhibliWorkshop => "Clockmaker workshop",
            Self::NeonSubway => "Neon subway portal",
            Self::PaperForest => "Paper-cut forest",
            Self::UkiyoeStorm => "Ukiyo-e torii storm",
            Self::StainedGlassWaltz => "Cathedral stained glass",
            Self::StopmotionVillage => "Lantern attic village",
            Self::CafeWall => "Cafe wall",
            Self::BarberPole => "Barber pole",
            Self::InfiniteTunnel => "Infinite shaft",
            Self::KineticColumn => "Spinning column",
            Self::SteppingFeet => "Stepping feet",
            Self::LilacChaser => "Lilac chaser",
            Self::Waterfall => "Waterfall drift",
            Self::WheelsThatTurn => "Wheels that turn",
            Self::ColoursYouMadeUp => "Colours you made up",
            Self::Plasma => "Plasma",
            Self::Noise => "Noise",
            Self::ColorCycle => "Colour cycle",
            Self::Strobe => "Strobe",
            Self::Radar => "Radar",
            Self::GridPulse => "Grid pulse",
            Self::EdgeChase => "Edge chase",
            Self::Outline => "Neon outline",
            Self::Scan => "Scanner",
            Self::Bricks => "Breathing bricks",
            Self::Windows => "Night windows",
            Self::Blocks => "Tetris",
            Self::Wireframe => "Wire cube",
            Self::Water => "Rain on glass",
            Self::Fire => "Campfire",
            Self::Aurora => "Northern lights",
            Self::Stars => "Starfield",
            Self::Disco => "Disco floor",
            Self::Kaleidoscope => "Kaleido",
            Self::Hearts => "Anniversary",
            Self::Candle => "Candlelight",
            Self::WrittenInTheSteam => "Written in the steam",
            Self::TopoContour => "Topo contours",
            Self::BauhausGrid => "Bauhaus grid",
            Self::SunShafts => "Sun shafts",
            Self::WindowLight => "Window light",
            Self::SomebodysInThere => "Somebody's in there",
            Self::CrtPhosphor => "CRT phosphor",
            Self::KineticMoire => "Kinetic moire",
            Self::TheLift => "The lift",
            Self::HearthEmbers => "Hearth embers",
            Self::SolarNebula => "Solar nebula",
            Self::InkFlow => "Ink flow",
            Self::WebInTheCorner => "Web in the corner",
            Self::TwoBirds => "Two birds on a wire",
            Self::LissajousLaser => "Laser lissajous",
            Self::LoudspeakerDoor => "The door is a loudspeaker",
            Self::CherryDrift => "Cherry blossoms",
            Self::AutumnLanterns => "Sky lanterns",
            Self::FrostCrystal => "Frost crystal",
            Self::MirrorBallSpots => "Mirror ball spots",
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used, clippy::float_cmp)]
#[path = "dial_tests.rs"]
mod dial_tests;
