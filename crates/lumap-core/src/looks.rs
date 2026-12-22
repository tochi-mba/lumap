//! Looks: ready-made animated content that needs no media. A look is a generator with a colour,
//! a speed and a blend mode chosen to work on a wall straight away, so a first-timer can put
//! something worth seeing on a building, a box or a dance floor in one click.

use crate::project::{BlendMode, GeneratorCategory, GeneratorKind, Project, Source, SourceKind};

pub mod occasions;

/// One ready-made look.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Look {
    /// What the menu says.
    pub name: &'static str,
    /// The generator that draws it.
    pub kind: GeneratorKind,
    /// Tint, straight RGBA in `0..=1`.
    pub color: [f32; 4],
    /// Animation speed.
    pub speed: f32,
    /// How it lands on what is underneath.
    pub blend: BlendMode,
    /// Its generator moves with the music (the inspector's "Move with the music" box, on).
    pub audio_reactive: bool,
    /// One line on where it works best.
    pub blurb: &'static str,
}

impl Look {
    /// The menu group, from the generator.
    pub fn category(&self) -> GeneratorCategory {
        self.kind.category()
    }

    /// The source id the look's generator gets in a project: its name in lower case, words
    /// joined by `-`, anything but letters, digits and `-` left out ("Somebody's in there" is
    /// `look-somebodys-in-there`).
    pub fn source_id(&self) -> String {
        let name: String = self
            .name
            .to_lowercase()
            .replace(' ', "-")
            .chars()
            .filter(|c| c.is_ascii_alphanumeric() || *c == '-')
            .collect();
        format!("look-{name}")
    }

    /// The source kind for this look as it comes: its own colour, speed and answer to the
    /// music. One that moves with the music and has a pulse keeps the beat too.
    pub fn source_kind(&self) -> SourceKind {
        SourceKind::Generator {
            pattern: self.kind,
            speed: self.speed,
            color: self.color,
            audio_reactive: self.audio_reactive,
            beats_per_cycle: self
                .kind
                .cycle()
                .filter(|_| self.audio_reactive)
                .map(|(_, beats)| beats),
            dial: None,
            restart_token: 0,
            own: crate::project::LookTuning::default(),
        }
    }

    /// What draws the look where `now` drew until now: `now` itself when it is this look
    /// already, so the colour, speed and music somebody gave it are kept when it is chosen
    /// again, and otherwise the look as it comes.
    #[must_use]
    pub fn in_place_of(&self, now: Option<&SourceKind>) -> SourceKind {
        now.filter(|k| pattern(k) == Some(self.kind))
            .cloned()
            .unwrap_or_else(|| self.source_kind())
    }

    /// Sees that `project` holds the look's generator, with the settings it has there already
    /// or as it comes ([`Look::in_place_of`]), and returns its id. Every surface that shows
    /// the look shows this one.
    pub fn put_source(&self, project: &mut Project) -> String {
        let id = self.source_id();
        let kind = self.in_place_of(project.source(&id).map(|s| &s.kind));
        match project.sources.iter_mut().find(|s| s.id == id) {
            Some(existing) => existing.kind = kind,
            None => project.sources.push(Source {
                id: id.clone(),
                kind,
            }),
        }
        id
    }

    /// Puts the look on a surface: adds its generator source or uses the one that is there
    /// ([`Look::put_source`]), points the surface at it and, on a surface that showed something
    /// else, sets the blend mode. Returns false when there is no such surface. Applying the
    /// same look twice leaves the project as it was after the first time. A look that lights
    /// round a door ([`crate::behind_door`]) grows a surface behind it and blacks the door.
    pub fn apply(&self, project: &mut Project, surface: &str) -> bool {
        if self.kind == GeneratorKind::SomebodysInThere {
            return crate::behind_door::place(self, project, surface);
        }
        let Some(shown) = project.surface(surface).map(|s| s.source.clone()) else {
            return false;
        };
        let id = self.put_source(project);
        project.put_on(surface, &id);
        if shown != id {
            if let Some(s) = project.surface_mut(surface) {
                s.blend_mode = self.blend;
            }
        }
        true
    }
}

/// The generator `kind` draws with, if it is one.
fn pattern(kind: &SourceKind) -> Option<GeneratorKind> {
    match kind {
        SourceKind::Generator { pattern, .. } => Some(*pattern),
        _ => None,
    }
}

/// The look a generator draws, if it has one: every kind has one but the plainest four.
#[must_use]
pub fn for_kind(kind: GeneratorKind) -> Option<&'static Look> {
    LOOKS.iter().find(|l| l.kind == kind)
}

/// A new generator of this kind as it is best shown: its look's own colour, speed and answer
/// to the music, or plain white at speed 1 for a kind with no look.
#[must_use]
pub fn defaults_for(kind: GeneratorKind) -> SourceKind {
    for_kind(kind).map_or(
        SourceKind::Generator {
            pattern: kind,
            speed: 1.0,
            color: WHITE,
            audio_reactive: false,
            beats_per_cycle: None,
            dial: None,
            restart_token: 0,
            own: crate::project::LookTuning::default(),
        },
        Look::source_kind,
    )
}

/// The generator `pattern` as it comes, having started again as often as `like` has: changing
/// what is drawn is not starting again.
fn as_it_comes(pattern: GeneratorKind, like: &SourceKind) -> SourceKind {
    let mut fresh = defaults_for(pattern);
    if let (
        SourceKind::Generator {
            restart_token, own, ..
        },
        SourceKind::Generator {
            restart_token: seen,
            own: had,
            ..
        },
    ) = (&mut fresh, like)
    {
        *restart_token = *seen;
        own.clone_from(had);
    }
    fresh
}

/// What `kind` becomes when its look is reset: the look's own colour, speed, answer to the
/// music and dial, without starting it again. `None` for a kind that draws no look.
#[must_use]
pub fn reset(kind: &SourceKind) -> Option<SourceKind> {
    let look = for_kind(pattern(kind)?)?;
    Some(as_it_comes(look.kind, kind))
}

/// `kind` drawing `chosen` instead of what it drew. One whose look was still as it comes gets
/// the new look as that comes; one that was given a colour, a speed or the music keeps them.
#[must_use]
pub fn with_pattern(kind: &SourceKind, chosen: GeneratorKind) -> SourceKind {
    let mut after = kind.clone();
    if pattern(kind).is_some_and(|was| as_it_comes(was, kind) == *kind) {
        return as_it_comes(chosen, kind);
    }
    if let SourceKind::Generator {
        pattern,
        beats_per_cycle,
        ..
    } = &mut after
    {
        *pattern = chosen;
        // It keeps the beat as before, by a cycle that suits what it draws now.
        if let (Some(beats), Some((_, suits))) = (beats_per_cycle, chosen.cycle()) {
            *beats = suits;
        }
    }
    after
}

const WHITE: [f32; 4] = [1.0, 1.0, 1.0, 1.0];
const SIGNAL: [f32; 4] = [0.84, 1.0, 0.25, 1.0];
/// The warm yellow of a lamp in the next room.
const LAMP: [f32; 4] = [1.0, 0.78, 0.46, 1.0];

/// Every built-in look, grouped by category in menu order.
pub const LOOKS: &[Look] = &[
    Look {
        name: "Astrolabe vault",
        kind: GeneratorKind::AstrolabeVault,
        color: WHITE,
        speed: 1.0,
        blend: BlendMode::Normal, audio_reactive: false,
        blurb: "Coffered obsidian-and-gold alcove with a floating kinetic astrolabe. Built for upper door panels and recesses.",
    },
    Look {
        name: "Kyoto rain window",
        kind: GeneratorKind::KyotoWindow,
        color: WHITE,
        speed: 1.0,
        blend: BlendMode::Normal, audio_reactive: false,
        blurb: "Misty blue hills and still water behind a dark window lattice, a soft light low in the sky. For a plain wall or a frame.",
    },
    Look {
        name: "Cathedral corridor",
        kind: GeneratorKind::CathedralCorridor,
        color: WHITE,
        speed: 1.0,
        blend: BlendMode::Normal, audio_reactive: false,
        blurb: "Glowing magenta arches one behind another, going back into the dark. For tall narrow doors and panels.",
    },
    Look {
        name: "Kintsugi moon",
        kind: GeneratorKind::KintsugiMoon,
        color: WHITE,
        speed: 1.0,
        blend: BlendMode::Normal, audio_reactive: false,
        blurb: "Rotating 3D volcanic moon sphere fractured with glowing champagne-gold seams. Great on bowls, globes, or domes.",
    },
    Look {
        name: "Cove molding",
        kind: GeneratorKind::MoldingGlow,
        color: [1.0, 0.85, 0.56, 1.0],
        speed: 1.0,
        blend: BlendMode::Add, audio_reactive: false,
        blurb: "Two warm gold lights running round a dark frame. For the edge of a panel, a cove or a ceiling.",
    },
    Look {
        name: "Water caustics",
        kind: GeneratorKind::Caustics,
        color: [0.65, 0.90, 1.0, 1.0],
        speed: 1.0,
        blend: BlendMode::Screen, audio_reactive: false,
        blurb: "Shimmering dual-phase underwater light caustics for under-counter coves, floors, and ceilings.",
    },
    Look {
        name: "Cartographer compass",
        kind: GeneratorKind::CompassRose,
        color: [1.0, 0.86, 0.54, 1.0],
        speed: 1.0,
        blend: BlendMode::Add, audio_reactive: false,
        blurb: "Gilded navigational star rose and slowly rotating degree rings.",
    },
    Look {
        name: "Abyssal hallway",
        kind: GeneratorKind::AbyssalHallway,
        color: WHITE,
        speed: 1.0,
        blend: BlendMode::Normal, audio_reactive: false,
        blurb: "Submerged titanium underwater corridor with sweeping turquoise god-rays. Built for hallways and deep doorways.",
    },
    Look {
        name: "Orbital airlock",
        kind: GeneratorKind::OrbitalAirlock,
        color: WHITE,
        speed: 1.0,
        blend: BlendMode::Normal, audio_reactive: false,
        blurb: "Spacecraft cupola bay overlooking Earth's blue atmospheric limb and drifting stars.",
    },
    Look {
        name: "Escher stairwell",
        kind: GeneratorKind::EscherStairwell,
        color: WHITE,
        speed: 1.0,
        blend: BlendMode::Normal, audio_reactive: false,
        blurb: "Impossible dark-basalt and brushed-brass stairwell bathed in wandering amber torchlight.",
    },
    Look {
        name: "Bioluminescent jelly",
        kind: GeneratorKind::BiolumJellyfish,
        color: WHITE,
        speed: 1.0,
        blend: BlendMode::Screen, audio_reactive: false,
        blurb: "Translucent sapphire-and-gold deep-sea jellyfish pulsing on pitch black for floating spatial depth.",
    },
    Look {
        name: "Monolith rift",
        kind: GeneratorKind::MonolithRift,
        color: WHITE,
        speed: 1.0,
        blend: BlendMode::Normal, audio_reactive: false,
        blurb: "Fractured obsidian wall splitting open with molten gold energy and levitating rock shards.",
    },
    Look {
        name: "Floating Saturn",
        kind: GeneratorKind::FloatingSaturn,
        color: WHITE,
        speed: 1.0,
        blend: BlendMode::Screen, audio_reactive: false,
        blurb: "Side-lit ringed gas giant isolated on pitch black. Great for lamps, domes, and suspended walls.",
    },
    Look {
        name: "Nocturnal alley",
        kind: GeneratorKind::NocturnalAlley,
        color: WHITE,
        speed: 1.0,
        blend: BlendMode::Normal, audio_reactive: false,
        blurb: "Rain-slicked stone alleyway with glowing lanterns and misty distant headlights.",
    },
    Look {
        name: "Tesseract prism",
        kind: GeneratorKind::TesseractPrism,
        color: WHITE,
        speed: 1.0,
        blend: BlendMode::Screen, audio_reactive: false,
        blurb: "Suspended crystal-and-brass 4D prism casting rotating spectral caustics.",
    },
    Look {
        name: "Clockmaker workshop",
        kind: GeneratorKind::GhibliWorkshop,
        color: WHITE,
        speed: 1.0,
        blend: BlendMode::Normal, audio_reactive: false,
        blurb: "Hand-painted arched wooden clockmaker window bathed in warm amber astrolabe lantern light.",
    },
    Look {
        name: "Neon subway portal",
        kind: GeneratorKind::NeonSubway,
        color: WHITE,
        speed: 1.0,
        blend: BlendMode::Normal, audio_reactive: false,
        blurb: "An astronaut bursting through a neon frame in ink and halftone, a band of light sweeping past. For a tall wall or a door.",
    },
    Look {
        name: "Paper-cut forest",
        kind: GeneratorKind::PaperForest,
        color: WHITE,
        speed: 1.0,
        blend: BlendMode::Normal, audio_reactive: false,
        blurb: "Backlit layered French paper-cut shadow theater forest with rising golden origami cranes.",
    },
    Look {
        name: "Ukiyo-e torii storm",
        kind: GeneratorKind::UkiyoeStorm,
        color: WHITE,
        speed: 1.0,
        blend: BlendMode::Normal, audio_reactive: false,
        blurb: "Woodblock-inspired surging Prussian ocean waves around a vermilion torii gate with gold-leaf lightning.",
    },
    Look {
        name: "Cathedral stained glass",
        kind: GeneratorKind::StainedGlassWaltz,
        color: WHITE,
        speed: 1.0,
        blend: BlendMode::Normal, audio_reactive: false,
        blurb: "Jewel-toned Baroque Gothic cathedral rose & lancet window swept by prismatic constellations.",
    },
    Look {
        name: "Lantern attic village",
        kind: GeneratorKind::StopmotionVillage,
        color: WHITE,
        speed: 1.0,
        blend: BlendMode::Normal, audio_reactive: false,
        blurb: "Cozy handcrafted miniature nocturnal cobblestone village glowing with warm attic lanterns and fireflies.",
    },
    Look {
        name: "Cafe wall",
        kind: GeneratorKind::CafeWall,
        color: WHITE,
        speed: 1.0,
        blend: BlendMode::Normal, audio_reactive: false,
        blurb: "Sliding high-contrast tiles whose straight grey mortar lines appear to tilt and sway from any angle.",
    },
    Look {
        name: "Barber pole",
        kind: GeneratorKind::BarberPole,
        color: WHITE,
        speed: 1.0,
        blend: BlendMode::Normal, audio_reactive: false,
        blurb: "Diagonal ribbons with amber seams that appear to climb endlessly up narrow panels.",
    },
    Look {
        name: "Infinite shaft",
        kind: GeneratorKind::InfiniteTunnel,
        color: WHITE,
        speed: 1.0,
        blend: BlendMode::Normal, audio_reactive: false,
        blurb: "Stepped amber and periwinkle frames falling continuously into deep perspective.",
    },
    Look {
        name: "Spinning column",
        kind: GeneratorKind::KineticColumn,
        color: WHITE,
        speed: 1.0,
        blend: BlendMode::Normal, audio_reactive: false,
        blurb: "Kinetic-depth rotating cylinder of dots that flips spin direction as you watch.",
    },
    Look {
        name: "Stepping feet",
        kind: GeneratorKind::SteppingFeet,
        color: WHITE,
        speed: 1.0,
        blend: BlendMode::Normal, audio_reactive: false,
        blurb: "Amber and periwinkle blocks gliding at the exact same speed while seeming to step in turns.",
    },
    Look {
        name: "Lilac chaser",
        kind: GeneratorKind::LilacChaser,
        color: WHITE,
        speed: 1.0,
        blend: BlendMode::Normal, audio_reactive: false,
        blurb: "Ten soft rose discs around a cross; stare at the centre to conjure a vivid green afterimage.",
    },
    Look {
        name: "Waterfall drift",
        kind: GeneratorKind::Waterfall,
        color: WHITE,
        speed: 1.0,
        blend: BlendMode::Normal, audio_reactive: false,
        blurb: "Flowing indigo ripples that pause beside an amber dot to trigger an upward motion aftereffect.",
    },
    Look {
        name: "Edge chase",
        kind: GeneratorKind::EdgeChase,
        color: SIGNAL,
        speed: 1.0,
        blend: BlendMode::Add, audio_reactive: true,
        blurb: "A light running round the edge of a box, a door or a screen.",
    },
    Look {
        name: "Neon outline",
        kind: GeneratorKind::Outline,
        color: [1.0, 0.2, 0.75, 1.0],
        speed: 1.0,
        blend: BlendMode::Add, audio_reactive: true,
        blurb: "A breathing neon border. Map one surface per object.",
    },
    Look {
        name: "Scanner",
        kind: GeneratorKind::Scan,
        color: [0.3, 0.85, 1.0, 1.0],
        speed: 1.0,
        blend: BlendMode::Screen, audio_reactive: true,
        blurb: "A light bar sweeping across, then down. Good on a façade.",
    },
    Look {
        name: "Somebody's in there",
        kind: GeneratorKind::SomebodysInThere,
        color: LAMP,
        speed: 1.0,
        blend: BlendMode::Screen, audio_reactive: true,
        blurb: "Warm light leaking out all round a closed door, and feet going past under it. With music, a party. Put it on a door's surface.",
    },
    Look {
        name: "Breathing bricks",
        kind: GeneratorKind::Bricks,
        color: [1.0, 0.85, 0.65, 1.0],
        speed: 0.6,
        blend: BlendMode::Normal, audio_reactive: false,
        blurb: "A brick wall that breathes in waves. Line the courses up with real ones.",
    },
    Look {
        name: "Night windows",
        kind: GeneratorKind::Windows,
        color: [1.0, 0.78, 0.4, 1.0],
        speed: 1.0,
        blend: BlendMode::Normal, audio_reactive: false,
        blurb: "Windows lighting up and going dark, like a building at night.",
    },
    Look {
        name: "Tetris",
        kind: GeneratorKind::Blocks,
        color: [0.45, 0.9, 1.0, 1.0],
        speed: 1.0,
        blend: BlendMode::Normal, audio_reactive: true,
        blurb: "Blocks falling and stacking up a wall.",
    },
    Look {
        name: "Wire cube",
        kind: GeneratorKind::Wireframe,
        color: WHITE,
        speed: 1.0,
        blend: BlendMode::Add, audio_reactive: true,
        blurb: "A rotating wireframe cube. Best on a flat, square surface.",
    },
    Look {
        name: "Topo contours",
        kind: GeneratorKind::TopoContour,
        color: [0.45, 0.95, 0.85, 1.0],
        speed: 1.0,
        blend: BlendMode::Add, audio_reactive: false,
        blurb: "Contour lines of a drifting relief map on black, a bright line every fourth. Calm on a wall or a floor.",
    },
    Look {
        name: "Bauhaus grid",
        kind: GeneratorKind::BauhausGrid,
        color: WHITE,
        speed: 1.0,
        blend: BlendMode::Normal, audio_reactive: true,
        blurb: "Primary-coloured circles, quarter discs and frames turning in a grid. Line the cells up with tiles or panels.",
    },
    Look {
        name: "Sun shafts",
        kind: GeneratorKind::SunShafts,
        color: [1.0, 0.86, 0.6, 1.0],
        speed: 1.0,
        blend: BlendMode::Screen, audio_reactive: false,
        blurb: "Warm shafts of light fanning down from above, dust drifting in them. For a tall wall or a stairwell.",
    },
    Look {
        name: "Window light",
        kind: GeneratorKind::WindowLight,
        color: WHITE,
        speed: 1.0,
        blend: BlendMode::Screen, audio_reactive: false,
        blurb: "Sun through a window that is not there, leaf shadows stirring in it, slanted and coloured for the hour. For a plain wall where no window is.",
    },
    Look {
        name: "CRT phosphor",
        kind: GeneratorKind::CrtPhosphor,
        color: [0.55, 1.0, 0.6, 1.0],
        speed: 1.0,
        blend: BlendMode::Normal, audio_reactive: true,
        blurb: "An old green screen with scanlines and a rolling band. Put it on a box, a frame or a monitor-sized panel.",
    },
    Look {
        name: "Kinetic moire",
        kind: GeneratorKind::KineticMoire,
        color: WHITE,
        speed: 1.0,
        blend: BlendMode::Add, audio_reactive: false,
        blurb: "Two sets of fine rings drifting past each other in a slow moire. Best on a flat, sharp surface.",
    },
    Look {
        name: "Rain on glass",
        kind: GeneratorKind::Water,
        color: [0.35, 0.7, 1.0, 1.0],
        speed: 1.0,
        blend: BlendMode::Screen, audio_reactive: false,
        blurb: "Faint blue rings spreading on the dark, as if rain fell on still water. Calm on a wall or a floor.",
    },
    Look {
        name: "Campfire",
        kind: GeneratorKind::Fire,
        color: [1.0, 0.45, 0.1, 1.0],
        speed: 1.0,
        blend: BlendMode::Add, audio_reactive: false,
        blurb: "Flames rising up a wall or a column.",
    },
    Look {
        name: "Northern lights",
        kind: GeneratorKind::Aurora,
        color: [0.3, 1.0, 0.7, 1.0],
        speed: 0.5,
        blend: BlendMode::Screen, audio_reactive: false,
        blurb: "Slow curtains of light. Calm, for a ceiling or a dome.",
    },
    Look {
        name: "Starfield",
        kind: GeneratorKind::Stars,
        color: WHITE,
        speed: 1.0,
        blend: BlendMode::Add, audio_reactive: false,
        blurb: "Twinkling stars drifting slowly. Works on any dark surface.",
    },
    Look {
        name: "Hearth embers",
        kind: GeneratorKind::HearthEmbers,
        color: WHITE,
        speed: 1.0,
        blend: BlendMode::Add, audio_reactive: false,
        blurb: "A low bed of smouldering coals with sparks curling up on black. For a fireplace, a hearth or a low wall.",
    },
    Look {
        name: "Solar nebula",
        kind: GeneratorKind::SolarNebula,
        color: WHITE,
        speed: 0.8,
        blend: BlendMode::Screen, audio_reactive: false,
        blurb: "A swirling magenta-and-gold gas cloud round a bright star. For a ceiling, a dome or a round surface.",
    },
    Look {
        name: "Ink flow",
        kind: GeneratorKind::InkFlow,
        color: [0.6, 0.75, 1.0, 1.0],
        speed: 1.0,
        blend: BlendMode::Screen, audio_reactive: false,
        blurb: "Luminous tendrils of ink unfurling and sinking slowly through black water.",
    },
    Look {
        name: "Disco floor",
        kind: GeneratorKind::Disco,
        color: [1.0, 0.3, 0.8, 1.0],
        speed: 1.0,
        blend: BlendMode::Normal, audio_reactive: true,
        blurb: "Coloured tiles that change twice a second, or on the beat of the song that plays.",
    },
    Look {
        name: "Kaleido",
        kind: GeneratorKind::Kaleidoscope,
        color: [0.7, 0.5, 1.0, 1.0],
        speed: 0.8,
        blend: BlendMode::Screen, audio_reactive: true,
        blurb: "A turning kaleidoscope. Centre it on a round surface.",
    },
    Look {
        name: "Laser lissajous",
        kind: GeneratorKind::LissajousLaser,
        color: WHITE,
        speed: 1.0,
        blend: BlendMode::Add, audio_reactive: true,
        blurb: "Laser ribbons tracing turning Lissajous figures over a fan of rays that flares on the beat when it moves with the music.",
    },
    Look { name: "Anniversary", kind: GeneratorKind::Hearts, color: [1.0, 0.35, 0.55, 1.0], speed: 1.0, blend: BlendMode::Screen, audio_reactive: false, blurb: "Soft hearts drifting up the wall, beating together. For an anniversary or a first dance." },
    Look { name: "Candlelight", kind: GeneratorKind::Candle, color: [1.0, 0.62, 0.28, 1.0], speed: 1.0, blend: BlendMode::Add, audio_reactive: false, blurb: "One tapered candle flame in a soft warm halo, flickering slowly. For a dinner table or an alcove." },
    Look {
        name: "Cherry blossoms",
        kind: GeneratorKind::CherryDrift,
        color: WHITE,
        speed: 1.0,
        blend: BlendMode::Add, audio_reactive: false,
        blurb: "Cherry blossom petals tumbling across the dark. For spring, a garden party or a wedding.",
    },
    Look {
        name: "Sky lanterns",
        kind: GeneratorKind::AutumnLanterns,
        color: WHITE,
        speed: 1.0,
        blend: BlendMode::Add, audio_reactive: false,
        blurb: "Sky lanterns rising at three depths, their flames flickering. For an autumn evening or a festival.",
    },
    Look {
        name: "Frost crystal",
        kind: GeneratorKind::FrostCrystal,
        color: [0.75, 0.9, 1.0, 1.0],
        speed: 1.0,
        blend: BlendMode::Add, audio_reactive: false,
        blurb: "A six-fold frost crystal growing its branches and melting back. For winter, on a window or a round surface.",
    },
    Look { name: "Winter window", kind: GeneratorKind::WinterWindow, color: WHITE, speed: 1.0, blend: BlendMode::Normal, audio_reactive: true, blurb: "A window onto a moonlit wood, with frost on its panes, flakes settling on its sill and a candle inside. A sleigh crosses the moon. For a door, a real window or a shelf." },
    Look { name: "Christmas tree", kind: GeneratorKind::ChristmasTree, color: WHITE, speed: 1.0, blend: BlendMode::Normal, audio_reactive: true, blurb: "A dressed fir whose lights chase each other and answer the music, under a shining star. One on a door, a row of them along a shelf." },
    Look { name: "Christmas fireside", kind: GeneratorKind::ChristmasFireside, color: WHITE, speed: 1.0, blend: BlendMode::Normal, audio_reactive: true, blurb: "Logs burning in a stone hearth under a garland, their light moving on the stones all round. For a wall, a chimney breast or a cupboard door." },
    Look {
        name: "Plasma",
        kind: GeneratorKind::Plasma,
        color: [0.5, 0.8, 1.0, 1.0],
        speed: 1.0,
        blend: BlendMode::Normal, audio_reactive: true,
        blurb: "Classic flowing plasma.",
    },
    Look {
        name: "Radar",
        kind: GeneratorKind::Radar,
        color: [0.3, 1.0, 0.4, 1.0],
        speed: 1.0,
        blend: BlendMode::Add, audio_reactive: false,
        blurb: "A radar sweep, green on black.",
    },
];

/// The look with this name, ignoring case.
pub fn find(name: &str) -> Option<&'static Look> {
    LOOKS
        .iter()
        .find(|l| l.name.eq_ignore_ascii_case(name.trim()))
}

/// Twelve of the best, a few of every sort, for whoever opens the library and has not chosen
/// yet: what a room can do, before the whole shelf.
pub const BEST: [&str; 12] = [
    "Kintsugi moon",
    "Neon outline",
    "Window light",
    "Infinite shaft",
    "Somebody's in there",
    "Northern lights",
    "Laser lissajous",
    "Lantern attic village",
    "Bauhaus grid",
    "Candlelight",
    "Paper-cut forest",
    "Sky lanterns",
];

/// The looks shown on the welcome screen: flagship scenes, illusions, and classics.
pub const FEATURED: [&str; 8] = [
    "Astrolabe vault",
    "Kyoto rain window",
    "Kintsugi moon",
    "Cafe wall",
    "Anniversary",
    "Edge chase",
    "Northern lights",
    "Campfire",
];

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::project::demo_project;

    #[test]
    fn looks_are_unique_named_and_cover_every_new_generator() {
        let mut names: Vec<_> = LOOKS.iter().map(|l| l.name.to_lowercase()).collect();
        names.sort();
        names.dedup();
        assert_eq!(names.len(), LOOKS.len(), "names are unique");
        for kind in GeneratorKind::ALL {
            if kind.category() != GeneratorCategory::Classic {
                assert!(LOOKS.iter().any(|l| l.kind == kind), "{kind:?} has a look");
            }
        }
        for l in LOOKS {
            assert!(
                l.speed > 0.0
                    && !l.blurb.is_empty()
                    && l.color.iter().all(|c| (0.0..=1.0).contains(c))
            );
        }
        for name in FEATURED {
            assert!(find(name).is_some(), "{name} is a look");
        }
        assert_eq!(find("  campFIRE ").unwrap().kind, GeneratorKind::Fire);
        assert!(find("nope").is_none());
        assert_eq!(
            find("Wire cube").unwrap().category(),
            GeneratorCategory::Facade
        );
    }

    #[test]
    fn the_party_looks_place_generators_that_move_with_the_music() {
        let dancing: Vec<&str> = LOOKS
            .iter()
            .filter(|l| l.audio_reactive)
            .map(|l| l.name)
            .collect();
        assert_eq!(
            dancing,
            vec![
                "Edge chase",
                "Neon outline",
                "Scanner",
                "Somebody's in there",
                "Tetris",
                "Wire cube",
                "Bauhaus grid",
                "CRT phosphor",
                "Disco floor",
                "Kaleido",
                "Laser lissajous",
                "Winter window",
                "Christmas tree",
                "Christmas fireside",
                "Plasma"
            ]
        );
        // One with a pulse keeps the beat as well, and only then.
        for l in LOOKS {
            let SourceKind::Generator {
                beats_per_cycle, ..
            } = l.source_kind()
            else {
                panic!("{} is a generator", l.name);
            };
            let pulse = l.kind.cycle().map(|(_, beats)| beats);
            assert_eq!(
                beats_per_cycle,
                pulse.filter(|_| l.audio_reactive),
                "{}",
                l.name
            );
        }
        let mut p = demo_project();
        assert!(find("Plasma").unwrap().apply(&mut p, "wall-left"));
        assert!(find("Campfire").unwrap().apply(&mut p, "wall-right"));
        let reactive = |id: &str| match &p.source(id).unwrap().kind {
            SourceKind::Generator { audio_reactive, .. } => *audio_reactive,
            other => panic!("{other:?}"),
        };
        assert!(reactive("look-plasma"));
        assert!(!reactive("look-campfire"), "a still look stays still");
    }

    #[test]
    fn applying_a_look_points_the_surface_at_it_and_is_idempotent() {
        let mut p = demo_project();
        let look = find("Campfire").unwrap();
        let before = p.sources.len();
        assert!(look.apply(&mut p, "wall-left"));
        let s = p.surface("wall-left").unwrap();
        assert_eq!(s.source, "look-campfire");
        assert_eq!(s.blend_mode, BlendMode::Add);
        assert_eq!(p.sources.len(), before + 1);
        let once = p.clone();
        assert!(look.apply(&mut p, "wall-left"));
        assert_eq!(p, once, "applying twice changes nothing");
        assert!(look.apply(&mut p, "wall-right"));
        assert_eq!(p.sources.len(), before + 1, "the source is shared");
        assert!(!look.apply(&mut p, "missing"));
        assert!(p
            .validate()
            .iter()
            .all(|i| !i.to_string().contains("look-campfire")));
    }

    /// Sets the look on `id` the way a person would: another colour and speed, music on.
    fn restyle(p: &mut Project, id: &str) -> SourceKind {
        let source = p.sources.iter_mut().find(|s| s.id == id).unwrap();
        let SourceKind::Generator {
            speed,
            color,
            audio_reactive,
            ..
        } = &mut source.kind
        else {
            panic!("a generator");
        };
        (*speed, *color, *audio_reactive) = (0.4, [0.1, 0.2, 0.9, 1.0], true);
        source.kind.clone()
    }

    #[test]
    fn choosing_a_look_again_or_on_a_second_surface_keeps_what_was_set() {
        let mut p = demo_project();
        let look = find("Campfire").unwrap();
        assert!(look.apply(&mut p, "wall-left"));
        assert_eq!(
            p.source("look-campfire").unwrap().kind,
            look.source_kind(),
            "a first choice is the look as it comes"
        );
        let mine = restyle(&mut p, "look-campfire");
        p.surface_mut("wall-left").unwrap().blend_mode = BlendMode::Screen;
        assert!(look.apply(&mut p, "wall-left"));
        assert_eq!(p.source("look-campfire").unwrap().kind, mine);
        assert_eq!(
            p.surface("wall-left").unwrap().blend_mode,
            BlendMode::Screen,
            "how it lies on the surface is a choice too"
        );
        assert!(look.apply(&mut p, "wall-right"));
        assert_eq!(p.source("look-campfire").unwrap().kind, mine);
        assert_eq!(p.surface("wall-right").unwrap().blend_mode, look.blend);
        // Another look in between forgets nothing.
        assert!(find("Plasma").unwrap().apply(&mut p, "wall-left"));
        assert!(look.apply(&mut p, "wall-left"));
        assert_eq!(p.source("look-campfire").unwrap().kind, mine);
        // A source of that id that draws something else is not the look.
        p.sources
            .iter_mut()
            .find(|s| s.id == "look-campfire")
            .unwrap()
            .kind = SourceKind::Solid { color: WHITE };
        assert!(look.apply(&mut p, "wall-left"));
        assert_eq!(p.source("look-campfire").unwrap().kind, look.source_kind());
    }

    #[test]
    fn reset_gives_a_look_its_own_settings_back_and_nothing_else_has_one() {
        let mut p = demo_project();
        let look = find("Disco floor").unwrap();
        assert!(look.apply(&mut p, "wall-left"));
        let mut mine = restyle(&mut p, "look-disco-floor");
        if let SourceKind::Generator {
            beats_per_cycle,
            restart_token,
            ..
        } = &mut mine
        {
            (*beats_per_cycle, *restart_token) = (None, 3);
        }
        let mut own = look.source_kind();
        if let SourceKind::Generator { restart_token, .. } = &mut own {
            *restart_token = 3;
        }
        assert_eq!(reset(&mine), Some(own.clone()), "it does not start again");
        assert_eq!(reset(&own), Some(own.clone()), "nothing left to reset");
        assert_eq!(reset(&SourceKind::Solid { color: WHITE }), None);
        assert_eq!(reset(&defaults_for(GeneratorKind::Noise)), None);
    }

    #[test]
    fn another_pattern_comes_in_its_own_colours_until_somebody_sets_some() {
        let fire = find("Campfire").unwrap().source_kind();
        let floor = find("Disco floor").unwrap().source_kind();
        assert_eq!(with_pattern(&fire, GeneratorKind::Disco), floor);
        let mut mine = floor.clone();
        if let SourceKind::Generator { color, .. } = &mut mine {
            *color = [0.0, 0.0, 1.0, 1.0];
        }
        let SourceKind::Generator {
            pattern,
            color,
            beats_per_cycle,
            ..
        } = with_pattern(&mine, GeneratorKind::Scan)
        else {
            panic!("a generator");
        };
        assert_eq!(pattern, GeneratorKind::Scan);
        assert!(
            color[2] > 0.9 && color[0] < 0.1 && color[1] < 0.1,
            "the colour somebody set"
        );
        assert_eq!(beats_per_cycle, Some(8.0), "a scan is slower than a beat");
        let solid = SourceKind::Solid { color: WHITE };
        assert_eq!(with_pattern(&solid, GeneratorKind::Scan), solid);
    }

    #[test]
    fn a_generator_goes_by_the_name_of_its_look_and_comes_in_its_colours() {
        let mut plain = Vec::new();
        for kind in GeneratorKind::ALL {
            if let Some(look) = for_kind(kind) {
                assert_eq!(kind.label(), look.name);
                assert_eq!(defaults_for(kind), look.source_kind());
            } else {
                plain.push(kind);
            }
        }
        assert_eq!(
            plain,
            [
                GeneratorKind::Noise,
                GeneratorKind::ColorCycle,
                GeneratorKind::Strobe,
                GeneratorKind::GridPulse
            ]
        );
    }

    #[test]
    fn the_best_twelve_are_a_mix() {
        let looks: Vec<&Look> = BEST.iter().map(|n| find(n).unwrap()).collect();
        for category in GeneratorCategory::ALL {
            let n = looks.iter().filter(|l| l.category() == category).count();
            assert!(n <= 3, "{n} of the best are {category:?}");
            assert!(
                n >= 1 || category == GeneratorCategory::Classic,
                "none of the best is {category:?}"
            );
        }
        let names: std::collections::HashSet<_> = BEST.iter().collect();
        assert_eq!(names.len(), BEST.len(), "each once");
    }

    #[test]
    fn a_source_id_is_letters_digits_and_dashes() {
        for l in LOOKS {
            let id = l.source_id();
            assert!(
                id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-'),
                "{id}"
            );
        }
        assert_eq!(
            find("Somebody's in there").unwrap().source_id(),
            "look-somebodys-in-there"
        );
        assert_eq!(find("Campfire").unwrap().source_id(), "look-campfire");
    }
}

#[cfg(test)]
#[test]
fn the_docs_count_the_looks_right() {
    // README, the manual and the website say "sixty-two"; change them together with this list.
    assert_eq!(LOOKS.len(), 62);
}
