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

/// The most whole-picture flashes a second that is safe to show: faster flashing can trigger a
/// seizure in someone with photosensitive epilepsy.
pub const PHOTOSAFE_FLASHES_PER_SECOND: f32 = 3.0;

/// How many times a second the strobe flashes at speed 1: under
/// [`PHOTOSAFE_FLASHES_PER_SECOND`], so the strobe is safe as it comes.
pub const STROBE_FLASHES_PER_SECOND: f32 = 2.5;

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

    /// Every kind, for menus.
    pub const ALL: [Self; 61] = [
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
        Self::Plasma,
        Self::Noise,
        Self::ColorCycle,
        Self::Strobe,
        Self::Radar,
        Self::GridPulse,
        Self::EdgeChase,
        Self::Outline,
        Self::Scan,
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
        Self::TopoContour,
        Self::BauhausGrid,
        Self::SunShafts,
        Self::CrtPhosphor,
        Self::KineticMoire,
        Self::HearthEmbers,
        Self::SolarNebula,
        Self::InkFlow,
        Self::LissajousLaser,
        Self::CherryDrift,
        Self::AutumnLanterns,
        Self::FrostCrystal,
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
            | Self::Waterfall => GeneratorCategory::Illusions,
            Self::Plasma
            | Self::Noise
            | Self::ColorCycle
            | Self::Strobe
            | Self::Radar
            | Self::GridPulse => GeneratorCategory::Classic,
            Self::EdgeChase | Self::Outline | Self::Scan => GeneratorCategory::Edges,
            Self::Bricks
            | Self::Windows
            | Self::Blocks
            | Self::Wireframe
            | Self::TopoContour
            | Self::BauhausGrid
            | Self::SunShafts
            | Self::CrtPhosphor
            | Self::KineticMoire => GeneratorCategory::Facade,
            Self::Water
            | Self::Fire
            | Self::Aurora
            | Self::Stars
            | Self::HearthEmbers
            | Self::SolarNebula
            | Self::InkFlow => GeneratorCategory::Nature,
            Self::Disco | Self::Kaleidoscope | Self::LissajousLaser => GeneratorCategory::Party,
            Self::Hearts | Self::Candle => GeneratorCategory::Romance,
            Self::CherryDrift | Self::AutumnLanterns | Self::FrostCrystal => {
                GeneratorCategory::Seasonal
            }
        }
    }

    /// A readable name for menus.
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
            Self::Plasma => "Plasma",
            Self::Noise => "Noise",
            Self::ColorCycle => "Colour cycle",
            Self::Strobe => "Strobe",
            Self::Radar => "Radar",
            Self::GridPulse => "Grid pulse",
            Self::EdgeChase => "Edge chase",
            Self::Outline => "Outline",
            Self::Scan => "Scan",
            Self::Bricks => "Bricks",
            Self::Windows => "Windows",
            Self::Blocks => "Blocks",
            Self::Wireframe => "Wireframe",
            Self::Water => "Water",
            Self::Fire => "Fire",
            Self::Aurora => "Aurora",
            Self::Stars => "Stars",
            Self::Disco => "Disco",
            Self::Kaleidoscope => "Kaleidoscope",
            Self::Hearts => "Hearts",
            Self::Candle => "Candle",
            Self::TopoContour => "Topographic contours",
            Self::BauhausGrid => "Bauhaus grid",
            Self::SunShafts => "Sun shafts",
            Self::CrtPhosphor => "CRT phosphor",
            Self::KineticMoire => "Kinetic moire",
            Self::HearthEmbers => "Hearth embers",
            Self::SolarNebula => "Solar nebula",
            Self::InkFlow => "Ink flow",
            Self::LissajousLaser => "Lissajous laser",
            Self::CherryDrift => "Cherry blossom drift",
            Self::AutumnLanterns => "Autumn lanterns",
            Self::FrostCrystal => "Frost crystal",
        }
    }

    /// How many times a second the whole picture flashes from dark to light at `speed`, for a
    /// kind that flashes; `None` for every other kind.
    pub fn flashes_per_second(self, speed: f32) -> Option<f32> {
        match self {
            Self::Strobe => Some(STROBE_FLASHES_PER_SECOND * speed.abs()),
            _ => None,
        }
    }

    /// What to tell whoever sets `speed` when the kind then flashes faster than is safe to
    /// show: `None` while it is safe, and for a kind that does not flash.
    pub fn photosensitivity_warning(self, speed: f32) -> Option<String> {
        let rate = self.flashes_per_second(speed)?;
        (rate > PHOTOSAFE_FLASHES_PER_SECOND).then(|| {
            format!(
                "{} flashes {rate:.1} times a second at this speed. More than \
                 {PHOTOSAFE_FLASHES_PER_SECOND:.0} flashes a second can trigger seizures in \
                 people with photosensitive epilepsy: keep the speed at {:.1} or under.",
                self.label(),
                PHOTOSAFE_FLASHES_PER_SECOND / STROBE_FLASHES_PER_SECOND
            )
        })
    }
}
