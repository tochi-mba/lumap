//! The looks a made show draws with and the scenes it is made of: what goes on the biggest
//! surface of a projector, what goes on the smaller ones, and which room effects run.

use super::PREFIX;
use crate::project::{BlendMode, GeneratorKind, RoomEffect, Source, SourceKind};

/// What draws a look.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Draw {
    Pattern(GeneratorKind),
    Flat,
}

/// One look a layer can carry.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) struct Ink {
    pub(super) slug: &'static str,
    pub(super) draw: Draw,
    pub(super) color: [f32; 4],
    pub(super) speed: f32,
    pub(super) blend: BlendMode,
    /// For a look with a pulse: how many seconds one cycle lasts at speed 1, and how many beats
    /// of the song it should last. `None` runs at its own speed whatever plays.
    pub(super) cycle: Option<(f64, f64)>,
}

impl Ink {
    /// The speed that makes the look keep time with a song while none is heard (the beats of
    /// the one that is heard hold it then).
    pub(super) fn speed_at(&self, bpm: f64) -> f32 {
        match self.cycle {
            Some((seconds, beats)) if bpm.is_finite() && bpm > 0.0 => {
                ((seconds / (beats * 60.0 / bpm)) as f32).clamp(0.2, 5.0)
            }
            _ => self.speed,
        }
    }

    /// The id of its content: one per look, whatever the songs' tempos. A look with a pulse
    /// takes its place from the song that is heard.
    pub(super) fn source_id(&self) -> String {
        format!("{PREFIX}{}", self.slug)
    }

    /// Answers the music in a way of its own (every other look only dims between beats).
    fn dances(&self) -> bool {
        matches!(
            self.draw,
            Draw::Pattern(
                GeneratorKind::TopoContour
                    | GeneratorKind::BauhausGrid
                    | GeneratorKind::CrtPhosphor
                    | GeneratorKind::LissajousLaser
            )
        )
    }

    /// Drawn with thin lines or small points that a soft (out of focus) surface blurs away.
    pub(super) fn thin(&self) -> bool {
        matches!(
            self.draw,
            Draw::Pattern(
                GeneratorKind::EdgeChase
                    | GeneratorKind::Outline
                    | GeneratorKind::Scan
                    | GeneratorKind::Wireframe
                    | GeneratorKind::Windows
                    | GeneratorKind::Bricks
                    | GeneratorKind::Stars
                    | GeneratorKind::Radar
                    | GeneratorKind::TopoContour
                    | GeneratorKind::CrtPhosphor
                    | GeneratorKind::LissajousLaser
            )
        )
    }

    pub(super) fn source(&self, bpm: f64) -> Source {
        let kind = match self.draw {
            Draw::Pattern(pattern) => SourceKind::Generator {
                pattern,
                speed: self.speed_at(bpm),
                color: self.color,
                audio_reactive: self.dances(),
                beats_per_cycle: self.cycle.map(|(_, beats)| beats),
                dial: None,
                restart_token: 0,
                own: crate::project::LookTuning::default(),
            },
            Draw::Flat => SourceKind::Solid { color: self.color },
        };
        Source {
            id: self.source_id(),
            kind,
        }
    }
}

const fn ink(
    slug: &'static str,
    kind: GeneratorKind,
    color: [f32; 4],
    speed: f32,
    blend: BlendMode,
    cycle: Option<(f64, f64)>,
) -> Ink {
    Ink {
        slug,
        draw: Draw::Pattern(kind),
        color,
        speed,
        blend,
        cycle,
    }
}

pub(super) const SIGNAL: [f32; 4] = [0.84, 1.0, 0.25, 1.0];
pub(super) const PINK: [f32; 4] = [1.0, 0.2, 0.75, 1.0];
pub(super) const CYAN: [f32; 4] = [0.3, 0.85, 1.0, 1.0];
pub(super) const WHITE: [f32; 4] = [1.0, 1.0, 1.0, 1.0];
/// One lap of the edge chase at speed 1, in seconds.
pub(super) const LAP: f64 = 4.0 / 1.2;
/// One breath of the outline (and one turn of the radar) at speed 1, in seconds.
pub(super) const BREATH: f64 = std::f64::consts::TAU / 1.5;

pub(super) static CHASE: Ink = ink(
    "chase",
    GeneratorKind::EdgeChase,
    SIGNAL,
    1.0,
    BlendMode::Add,
    Some((LAP, 4.0)),
);
pub(super) static CHASE_PINK: Ink = ink(
    "chase-pink",
    GeneratorKind::EdgeChase,
    PINK,
    1.0,
    BlendMode::Add,
    Some((LAP, 2.0)),
);
pub(super) static OUTLINE: Ink = ink(
    "outline",
    GeneratorKind::Outline,
    PINK,
    1.0,
    BlendMode::Add,
    Some((BREATH, 4.0)),
);
pub(super) static OUTLINE_SOFT: Ink = ink(
    "outline-soft",
    GeneratorKind::Outline,
    CYAN,
    0.5,
    BlendMode::Add,
    None,
);
pub(super) static SCANNER: Ink = ink(
    "scanner",
    GeneratorKind::Scan,
    CYAN,
    1.0,
    BlendMode::Screen,
    Some((4.0, 8.0)),
);
pub(super) static BRICKS: Ink = ink(
    "bricks",
    GeneratorKind::Bricks,
    [1.0, 0.85, 0.65, 1.0],
    0.6,
    BlendMode::Add,
    None,
);
pub(super) static WINDOWS: Ink = ink(
    "windows",
    GeneratorKind::Windows,
    [1.0, 0.78, 0.4, 1.0],
    1.0,
    BlendMode::Add,
    None,
);
pub(super) static TETRIS: Ink = ink(
    "tetris",
    GeneratorKind::Blocks,
    [0.45, 0.9, 1.0, 1.0],
    1.0,
    BlendMode::Add,
    Some((0.5, 1.0)),
);
pub(super) static CUBE: Ink = ink(
    "cube",
    GeneratorKind::Wireframe,
    WHITE,
    1.0,
    BlendMode::Add,
    None,
);
pub(super) static RAIN: Ink = ink(
    "rain",
    GeneratorKind::Water,
    [0.35, 0.7, 1.0, 1.0],
    1.0,
    BlendMode::Screen,
    None,
);
pub(super) static FIRE: Ink = ink(
    "fire",
    GeneratorKind::Fire,
    [1.0, 0.45, 0.1, 1.0],
    1.0,
    BlendMode::Add,
    None,
);
/// The library's Candlelight look, exactly: one tapered flame in a soft halo. It reads on a
/// small surface (a frame, a shelf), so the Candlelight scene puts it on the smaller ones.
pub(super) static CANDLE: Ink = ink(
    "candle",
    GeneratorKind::Candle,
    [1.0, 0.62, 0.28, 1.0],
    1.0,
    BlendMode::Add,
    None,
);
/// A low, slow bed of flame in the candle's colour. One candle is lost on a long wall, so the
/// biggest surface of the Candlelight scene glows like a hearth instead: the difference from
/// the look of the same name is deliberate.
pub(super) static HEARTH: Ink = ink(
    "hearth",
    GeneratorKind::Fire,
    [1.0, 0.62, 0.28, 1.0],
    0.45,
    BlendMode::Add,
    None,
);
pub(super) static AURORA: Ink = ink(
    "aurora",
    GeneratorKind::Aurora,
    [0.3, 1.0, 0.7, 1.0],
    0.5,
    BlendMode::Screen,
    None,
);
pub(super) static AURORA_VIOLET: Ink = ink(
    "aurora-violet",
    GeneratorKind::Aurora,
    [0.7, 0.45, 1.0, 1.0],
    0.4,
    BlendMode::Screen,
    None,
);
pub(super) static STARS: Ink = ink(
    "stars",
    GeneratorKind::Stars,
    WHITE,
    1.0,
    BlendMode::Add,
    None,
);
pub(super) static DISCO: Ink = ink(
    "disco",
    GeneratorKind::Disco,
    [1.0, 0.3, 0.8, 1.0],
    1.0,
    BlendMode::Add,
    Some((0.5, 1.0)),
);
pub(super) static KALEIDO: Ink = ink(
    "kaleido",
    GeneratorKind::Kaleidoscope,
    [0.7, 0.5, 1.0, 1.0],
    0.8,
    BlendMode::Screen,
    None,
);
pub(super) static KALEIDO_GOLD: Ink = ink(
    "kaleido-gold",
    GeneratorKind::Kaleidoscope,
    [1.0, 0.75, 0.3, 1.0],
    1.1,
    BlendMode::Screen,
    None,
);
pub(super) static PLASMA: Ink = ink(
    "plasma",
    GeneratorKind::Plasma,
    [0.5, 0.8, 1.0, 1.0],
    1.0,
    BlendMode::Add,
    None,
);
pub(super) static RADAR: Ink = ink(
    "radar",
    GeneratorKind::Radar,
    [0.3, 1.0, 0.4, 1.0],
    1.0,
    BlendMode::Add,
    Some((BREATH, 8.0)),
);
/// The library's Topo contours look: fine contour lines of a drifting relief.
pub(super) static TOPO: Ink = ink(
    "topo",
    GeneratorKind::TopoContour,
    [0.45, 0.95, 0.85, 1.0],
    1.0,
    BlendMode::Add,
    None,
);
/// The library's Bauhaus grid look: primary shapes turning in their cells.
pub(super) static BAUHAUS: Ink = ink(
    "bauhaus",
    GeneratorKind::BauhausGrid,
    WHITE,
    1.0,
    BlendMode::Add,
    None,
);
/// The library's CRT phosphor look, on the smaller surfaces of a scene: a screen reads at
/// the size of a box or a frame.
pub(super) static CRT: Ink = ink(
    "crt",
    GeneratorKind::CrtPhosphor,
    [0.55, 1.0, 0.6, 1.0],
    1.0,
    BlendMode::Add,
    None,
);
/// The library's Laser lissajous look.
pub(super) static LASER: Ink = ink(
    "laser",
    GeneratorKind::LissajousLaser,
    WHITE,
    1.0,
    BlendMode::Add,
    None,
);
/// The library's Solar nebula look, a little slower: a calm scene's main surface.
pub(super) static NEBULA: Ink = ink(
    "nebula",
    GeneratorKind::SolarNebula,
    WHITE,
    0.8,
    BlendMode::Screen,
    None,
);
/// The light a hit throws over a surface on the first beat of a bar.
pub(super) static FLASH: Ink = Ink {
    slug: "flash",
    draw: Draw::Flat,
    color: [1.0, 0.95, 0.85, 1.0],
    speed: 1.0,
    blend: BlendMode::Add,
    cycle: None,
};

/// How much of the flash a hit puts on the biggest surface, and on the smaller ones.
pub(super) const HIT_MAIN: f64 = 0.2;
pub(super) const HIT_ACCENT: f64 = 0.55;

pub(super) type Looks = &'static [(&'static Ink, f64)];

/// One scene: what the biggest surface of each projector shows, what the smaller ones show,
/// and which room effects run over a scanned projector.
#[derive(Debug, Clone, Copy)]
pub(super) struct Scene {
    pub(super) name: &'static str,
    pub(super) main: Looks,
    pub(super) accent: Looks,
    pub(super) room: &'static [(RoomEffect, f64)],
}

pub(super) static OPENING: Scene = Scene {
    name: "First light",
    main: &[(&OUTLINE_SOFT, 0.9)],
    accent: &[(&OUTLINE_SOFT, 1.0)],
    room: &[(RoomEffect::Trace, 1.0)],
};

pub(super) static CALM: [Scene; 6] = [
    Scene {
        name: "Night sky",
        main: &[(&STARS, 1.0)],
        accent: &[(&OUTLINE_SOFT, 0.5)],
        room: &[(RoomEffect::Trace, 0.5)],
    },
    Scene {
        name: "Northern lights",
        main: &[(&AURORA, 1.0), (&STARS, 0.5)],
        accent: &[(&AURORA, 0.8)],
        room: &[],
    },
    Scene {
        name: "Rain on glass",
        main: &[(&RAIN, 1.0)],
        accent: &[(&SCANNER, 0.6)],
        room: &[],
    },
    Scene {
        name: "Snowfall",
        main: &[(&STARS, 0.4), (&AURORA_VIOLET, 0.45)],
        accent: &[(&OUTLINE_SOFT, 0.5)],
        room: &[(RoomEffect::Snow, 1.0)],
    },
    Scene {
        name: "Candlelight",
        main: &[(&HEARTH, 1.0), (&STARS, 0.4)],
        accent: &[(&CANDLE, 0.9)],
        room: &[],
    },
    Scene {
        name: "Solar nebula",
        main: &[(&NEBULA, 1.0), (&STARS, 0.4)],
        accent: &[(&OUTLINE_SOFT, 0.5)],
        room: &[],
    },
];

pub(super) static MID: [Scene; 9] = [
    Scene {
        name: "Night windows",
        main: &[(&WINDOWS, 1.0)],
        accent: &[(&CHASE, 0.9)],
        room: &[],
    },
    Scene {
        name: "Deep water",
        main: &[(&RAIN, 0.9), (&AURORA, 0.5)],
        accent: &[(&OUTLINE, 0.8)],
        room: &[(RoomEffect::Trace, 0.5)],
    },
    Scene {
        name: "Breathing bricks",
        main: &[(&BRICKS, 1.0), (&CHASE, 0.6)],
        accent: &[(&OUTLINE, 1.0)],
        room: &[],
    },
    Scene {
        name: "Marble run",
        main: &[(&RADAR, 0.5)],
        accent: &[(&RADAR, 0.9)],
        room: &[(RoomEffect::MarbleRun, 1.0), (RoomEffect::Trace, 0.4)],
    },
    Scene {
        name: "Wire cube",
        main: &[(&CUBE, 1.0), (&SCANNER, 0.5)],
        accent: &[(&SCANNER, 1.0)],
        room: &[],
    },
    Scene {
        name: "Tetris",
        main: &[(&TETRIS, 1.0)],
        accent: &[(&CUBE, 1.0)],
        room: &[],
    },
    Scene {
        name: "Contour map",
        main: &[(&TOPO, 1.0)],
        accent: &[(&CRT, 0.9)],
        room: &[],
    },
    Scene {
        name: "Bauhaus",
        main: &[(&BAUHAUS, 1.0)],
        accent: &[(&CHASE, 0.8)],
        room: &[],
    },
    Scene {
        name: "Laser lines",
        main: &[(&LASER, 1.0), (&STARS, 0.4)],
        accent: &[(&LASER, 0.9)],
        room: &[(RoomEffect::Trace, 0.5)],
    },
];

pub(super) static HIGH: [Scene; 5] = [
    Scene {
        name: "Disco floor",
        main: &[(&DISCO, 1.0), (&CHASE, 0.8)],
        accent: &[(&DISCO, 1.0)],
        room: &[],
    },
    Scene {
        name: "Kaleidoscope",
        main: &[(&KALEIDO, 1.0), (&STARS, 0.5)],
        accent: &[(&CHASE, 1.0)],
        room: &[(RoomEffect::Trace, 0.6)],
    },
    Scene {
        name: "Plasma storm",
        main: &[(&PLASMA, 1.0), (&CHASE_PINK, 0.9)],
        accent: &[(&KALEIDO, 1.0)],
        room: &[],
    },
    Scene {
        name: "Wildfire",
        main: &[(&FIRE, 1.0), (&CHASE, 0.7)],
        accent: &[(&FIRE, 1.0)],
        room: &[(RoomEffect::Trace, 0.5)],
    },
    Scene {
        name: "Everything at once",
        main: &[(&KALEIDO_GOLD, 0.9), (&DISCO, 0.5), (&CHASE, 1.0)],
        accent: &[(&DISCO, 1.0)],
        room: &[(RoomEffect::Trace, 1.0)],
    },
];
