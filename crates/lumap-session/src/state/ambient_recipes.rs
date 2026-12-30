//! What each atmosphere is made of: its look, its widgets, its lamp, its style and its sound.
//! [`super::ambient_atmosphere`] lays them out on the room.

use lumap_core::game::{AmbientLampMode, LampEffect};
use lumap_core::project::{
    ClockFace, DeviceStatus, Hours, NowPlaying, RoomEffect, SourceKind, WidgetConfig, WidgetKind,
};
use lumap_core::style_pack::StylePack;
use lumap_sources::soundscape::Soundscape;

/// A whole ambient scene in one click.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AmbientPreset {
    /// Candlelight behind a clock with hands and what is playing; a warm lamp and a fire.
    WarmRoom,
    /// A quiet aurora behind a clock with digits, what is playing and the devices; a focus hum.
    DeskFocus,
    /// Stars behind an orbit clock; a soft violet lamp and a night garden.
    CalmNight,
    /// Rain on the glass behind a clock with digits and the devices; rain on the window.
    RainyDay,
    /// Sun shafts by day and a nebula by night (on the sun's hours, each day) behind a sun
    /// horizon clock and the day's agenda; the lamp follows the day, and a morning breeze with
    /// birds.
    LivingLoft,
    /// Ink flow behind a turning vinyl platter, the lyrics and a clock with hands; the lamp
    /// glows with the music, and no sound of its own over the record.
    ListeningLounge,
    /// A slow nebula behind a word clock and a breath pacer; the lamp breathes with the pacer
    /// (5.5 s in, 5.5 s out) and the controller can feel each turn, over a tanpura drone.
    Sanctuary,
    /// Topographic contours behind a Bauhaus clock, the computer's gauges and the home's status
    /// tiles; a cool desk lamp that flashes when a tile needs eyes, and a focus hum.
    CommandStudio,
    /// Hearth embers with the season drifting over them (blossom, lanterns or frost) behind a
    /// split-flap clock, a habit grid and what is playing; a candle lamp and a fire.
    SeasonalHearth,
}

/// A widget an atmosphere puts up.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Widget {
    Clock(ClockFace),
    Music,
    Status,
    /// One of the widget gallery's panels, drawn in a look of its kind (empty for its first).
    Panel(WidgetKind, &'static str),
}

/// One widget, how tall it is on its surface (0 to 1), how wide for its height, and where its
/// middle would like to be on the surface.
pub(super) type Placed = (Widget, f64, f64, [f64; 2]);

/// The look behind everything.
#[derive(Debug, Clone, Copy, PartialEq)]
pub(super) enum Backdrop {
    /// One look all day.
    One(&'static str),
    /// One look from sunrise to sunset and another through the night.
    DayNight {
        day: &'static str,
        night: &'static str,
    },
    /// One look, with the season's look drifting over it as a layer.
    Seasonal(&'static str),
}

impl Backdrop {
    /// The looks it names, the first one first.
    pub(super) fn looks(self, season: Season) -> Vec<&'static str> {
        match self {
            Self::One(look) => vec![look],
            Self::DayNight { day, night } => vec![day, night],
            Self::Seasonal(look) => vec![look, season.look()],
        }
    }

    /// How many pieces it makes: one look a piece, the season being a layer of the one.
    pub(super) fn pieces(self) -> usize {
        match self {
            Self::DayNight { .. } => 2,
            Self::One(_) | Self::Seasonal(_) => 1,
        }
    }
}

/// What an atmosphere is made of.
pub(super) struct Recipe {
    pub(super) backdrop: Backdrop,
    /// The colour drawn when the look is not there.
    pub(super) fallback: [f32; 4],
    pub(super) look_opacity: f64,
    pub(super) widgets: &'static [Placed],
    pub(super) level: f64,
    pub(super) lamp: [u8; 3],
    pub(super) lamp_mode: AmbientLampMode,
    pub(super) effect: LampEffect,
    pub(super) breath_rumble: bool,
    pub(super) pack: StylePack,
    pub(super) sound: Option<Soundscape>,
    /// Optional scan-aware Room FX layer blended on top of the backdrop when a scan is ready.
    pub(super) room_fx: Option<RoomEffect>,
    /// Optional scan-aware Room FX layer for the night backdrop of a day/night suite.
    pub(super) night_room_fx: Option<RoomEffect>,
    /// The scene's hours follow the sun (its day and night looks keep to sunrise and sunset
    /// each day, not the day it was put up).
    pub(super) by_the_sun: bool,
}

/// What a recipe is unless it says otherwise: a fixed shade held steady, no sound.
const PLAIN: Recipe = Recipe {
    backdrop: Backdrop::One("Candlelight"),
    fallback: [1.0; 4],
    look_opacity: 1.0,
    widgets: &[],
    level: 1.0,
    lamp: [255; 3],
    lamp_mode: AmbientLampMode::Fixed,
    effect: LampEffect::Solid,
    breath_rumble: false,
    pack: StylePack::Minimal,
    sound: None,
    room_fx: None,
    night_room_fx: None,
    by_the_sun: false,
};

/// The ids an atmosphere's pieces have, the looks first.
pub const PIECE_IDS: [&str; 15] = [
    "atmo-look",
    "atmo-night",
    "atmo-clock",
    "atmo-music",
    "atmo-status",
    "atmo-sun",
    "atmo-words",
    "atmo-timer",
    "atmo-agenda",
    "atmo-scope",
    "atmo-lyrics",
    "atmo-breath",
    "atmo-hud",
    "atmo-tiles",
    "atmo-habit",
];

/// The id of the layer that carries the season over a look.
pub const SEASON_LAYER: &str = "season";

impl AmbientPreset {
    /// Every atmosphere, in card order.
    pub const ALL: [Self; 9] = [
        Self::WarmRoom,
        Self::DeskFocus,
        Self::CalmNight,
        Self::RainyDay,
        Self::LivingLoft,
        Self::ListeningLounge,
        Self::Sanctuary,
        Self::CommandStudio,
        Self::SeasonalHearth,
    ];

    /// Its name on its card.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::WarmRoom => "Warm room",
            Self::DeskFocus => "Desk focus",
            Self::CalmNight => "Calm night",
            Self::RainyDay => "Rainy day",
            Self::LivingLoft => "Sunlit loft",
            Self::ListeningLounge => "Vinyl listening room",
            Self::Sanctuary => "Breath and sanctuary",
            Self::CommandStudio => "Studio telemetry",
            Self::SeasonalHearth => "Fireside and seasons",
        }
    }

    /// What it brings, in a line.
    #[must_use]
    pub const fn blurb(self) -> &'static str {
        match self {
            Self::WarmRoom => "Candlelight, a clock with hands, what is playing, a fire.",
            Self::DeskFocus => "A quiet aurora, a clock with digits, music, devices, a hum.",
            Self::CalmNight => "Stars, an orbit clock, a violet lamp, a night garden.",
            Self::RainyDay => "Rain on the glass, a clock with digits, devices, the rain.",
            Self::LivingLoft => {
                "Sun shafts by day, a nebula by night, a sun clock, your day, a morning breeze."
            }
            Self::ListeningLounge => "Ink flow, a vinyl platter, lyrics, a lamp that glows along.",
            Self::Sanctuary => "A slow nebula, a word clock, a pacer the lamp breathes with.",
            Self::CommandStudio => "Contours, a Bauhaus clock, gauges, status tiles, a hum.",
            Self::SeasonalHearth => "Embers with the season over them, a split-flap clock, habits.",
        }
    }

    #[allow(clippy::too_many_lines)] // one recipe an atmosphere, side by side
    pub(super) fn recipe(self) -> Recipe {
        match self {
            Self::WarmRoom => Recipe {
                backdrop: Backdrop::One("Candlelight"),
                fallback: [1.0, 0.65, 0.25, 1.0],
                look_opacity: 0.9,
                widgets: &[
                    (Widget::Clock(ClockFace::Analog), 0.38, 1.0, [0.78, 0.32]),
                    (Widget::Music, 0.16, 3.2, [0.5, 0.84]),
                ],
                level: 0.85,
                lamp: [255, 150, 70],
                pack: StylePack::Organic,
                sound: Some(Soundscape::Hearth),
                room_fx: Some(RoomEffect::Lanterns),
                ..PLAIN
            },
            Self::DeskFocus => Recipe {
                backdrop: Backdrop::One("Northern lights"),
                fallback: [0.1, 0.25, 0.3, 1.0],
                look_opacity: 0.4,
                widgets: &[
                    (Widget::Clock(ClockFace::Digital), 0.3, 2.4, [0.5, 0.3]),
                    (Widget::Music, 0.14, 3.2, [0.5, 0.68]),
                    (Widget::Status, 0.1, 3.5, [0.5, 0.9]),
                ],
                level: 0.9,
                lamp: [235, 240, 255],
                pack: StylePack::Minimal,
                sound: Some(Soundscape::Focus),
                room_fx: Some(RoomEffect::Kintsugi),
                ..PLAIN
            },
            Self::CalmNight => Recipe {
                backdrop: Backdrop::One("Starfield"),
                fallback: [0.08, 0.06, 0.18, 1.0],
                look_opacity: 0.8,
                widgets: &[(Widget::Clock(ClockFace::Orbit), 0.34, 1.0, [0.78, 0.3])],
                level: 0.72,
                lamp: [168, 85, 247],
                pack: StylePack::Gallery,
                sound: Some(Soundscape::Night),
                room_fx: Some(RoomEffect::Fireflies),
                ..PLAIN
            },
            Self::RainyDay => Recipe {
                backdrop: Backdrop::One("Rain on glass"),
                fallback: [0.2, 0.3, 0.45, 1.0],
                look_opacity: 0.85,
                widgets: &[
                    (Widget::Clock(ClockFace::Digital), 0.24, 2.4, [0.24, 0.2]),
                    (Widget::Status, 0.1, 3.5, [0.5, 0.88]),
                ],
                level: 0.7,
                lamp: [120, 160, 220],
                pack: StylePack::RetroLcd,
                sound: Some(Soundscape::Rain),
                room_fx: Some(RoomEffect::Waterfall),
                ..PLAIN
            },
            suite => suite.suite(),
        }
    }

    /// The living-room suites: more than one look, a lamp that moves.
    #[allow(clippy::too_many_lines)] // one recipe a suite, side by side
    fn suite(self) -> Recipe {
        match self {
            Self::LivingLoft => Recipe {
                backdrop: Backdrop::DayNight {
                    day: "Sun shafts",
                    night: "Solar nebula",
                },
                fallback: [1.0, 0.85, 0.6, 1.0],
                look_opacity: 0.7,
                widgets: &[
                    (
                        Widget::Clock(ClockFace::SolarHorizon),
                        0.34,
                        1.0,
                        [0.78, 0.3],
                    ),
                    (
                        Widget::Panel(WidgetKind::DayAgenda, ""),
                        0.24,
                        1.56,
                        [0.26, 0.74],
                    ),
                ],
                level: 0.85,
                lamp: [255, 214, 160],
                lamp_mode: AmbientLampMode::DayCycle,
                effect: LampEffect::Solid,
                breath_rumble: false,
                pack: StylePack::Gallery,
                sound: Some(Soundscape::MorningWind),
                room_fx: Some(RoomEffect::WindowLight),
                night_room_fx: Some(RoomEffect::Fireflies),
                by_the_sun: true,
            },
            Self::ListeningLounge => Recipe {
                backdrop: Backdrop::One("Ink flow"),
                fallback: [0.15, 0.1, 0.25, 1.0],
                look_opacity: 0.6,
                widgets: &[
                    (
                        Widget::Panel(WidgetKind::AudioScope, "vinyl"),
                        0.3,
                        1.56,
                        [0.3, 0.68],
                    ),
                    (
                        Widget::Panel(WidgetKind::KineticType, ""),
                        0.2,
                        2.5,
                        [0.72, 0.74],
                    ),
                    (Widget::Clock(ClockFace::Analog), 0.26, 1.0, [0.82, 0.26]),
                ],
                level: 0.75,
                lamp: [255, 170, 90],
                lamp_mode: AmbientLampMode::Fixed,
                effect: LampEffect::AudioPulse,
                breath_rumble: false,
                pack: StylePack::Horology,
                sound: None,
                room_fx: Some(RoomEffect::AcousticRipples),
                night_room_fx: None,
                by_the_sun: false,
            },
            Self::Sanctuary => Recipe {
                backdrop: Backdrop::One("Solar nebula"),
                fallback: [0.1, 0.08, 0.2, 1.0],
                look_opacity: 0.5,
                widgets: &[
                    (Widget::Clock(ClockFace::Word), 0.28, 1.0, [0.26, 0.4]),
                    (
                        Widget::Panel(WidgetKind::BreathPacer, "coherent"),
                        0.34,
                        1.56,
                        [0.68, 0.6],
                    ),
                ],
                level: 0.75,
                lamp: [90, 200, 180],
                lamp_mode: AmbientLampMode::Fixed,
                effect: LampEffect::BreathSync,
                breath_rumble: true,
                pack: StylePack::Organic,
                sound: Some(Soundscape::Tanpura),
                room_fx: Some(RoomEffect::Stillness),
                night_room_fx: None,
                by_the_sun: false,
            },
            Self::CommandStudio => Recipe {
                backdrop: Backdrop::One("Topo contours"),
                fallback: [0.05, 0.15, 0.2, 1.0],
                look_opacity: 0.35,
                widgets: &[
                    (Widget::Clock(ClockFace::Bauhaus), 0.3, 1.0, [0.18, 0.3]),
                    (
                        Widget::Panel(WidgetKind::SystemHud, ""),
                        0.28,
                        1.56,
                        [0.72, 0.28],
                    ),
                    (
                        Widget::Panel(WidgetKind::StatusTiles, ""),
                        0.3,
                        1.56,
                        [0.5, 0.74],
                    ),
                ],
                level: 0.9,
                lamp: [220, 235, 255],
                lamp_mode: AmbientLampMode::Fixed,
                effect: LampEffect::Solid,
                breath_rumble: false,
                pack: StylePack::Synthwave,
                sound: Some(Soundscape::Focus),
                room_fx: Some(RoomEffect::Topography),
                night_room_fx: None,
                by_the_sun: false,
            },
            _ => Recipe {
                backdrop: Backdrop::Seasonal("Hearth embers"),
                fallback: [1.0, 0.45, 0.15, 1.0],
                look_opacity: 0.9,
                widgets: &[
                    (Widget::Clock(ClockFace::SplitFlip), 0.24, 2.4, [0.5, 0.22]),
                    (
                        Widget::Panel(WidgetKind::HabitGrid, ""),
                        0.22,
                        1.56,
                        [0.2, 0.56],
                    ),
                    (Widget::Music, 0.14, 3.2, [0.5, 0.86]),
                ],
                level: 0.8,
                lamp: [255, 132, 40],
                lamp_mode: AmbientLampMode::Fixed,
                effect: LampEffect::Candle,
                breath_rumble: false,
                pack: StylePack::Cinema,
                sound: Some(Soundscape::Hearth),
                room_fx: Some(RoomEffect::Lanterns),
                night_room_fx: None,
                by_the_sun: false,
            },
        }
    }

    /// The soundscape it brings, if any: the listening room leaves the music alone.
    #[must_use]
    pub fn soundscape(self) -> Option<Soundscape> {
        self.recipe().sound
    }

    /// The style pack it gives the scene.
    #[must_use]
    pub fn style_pack(self) -> StylePack {
        self.recipe().pack
    }

    /// The shade the room lamp holds while it shows (the shade it keeps for a fixed lamp when
    /// the lamp follows the day).
    #[must_use]
    pub fn lamp(self) -> [u8; 3] {
        self.recipe().lamp
    }

    /// How the room lamp behaves while it shows.
    #[must_use]
    pub fn lamp_mode(self) -> AmbientLampMode {
        self.recipe().lamp_mode
    }

    /// How the room lamp moves while it shows.
    #[must_use]
    pub fn lamp_effect(self) -> LampEffect {
        self.recipe().effect
    }
}

impl Widget {
    pub(super) fn id(self) -> &'static str {
        match self {
            Self::Clock(_) => PIECE_IDS[2],
            Self::Music => PIECE_IDS[3],
            Self::Status => PIECE_IDS[4],
            Self::Panel(kind, _) => match kind {
                WidgetKind::MoonSun => PIECE_IDS[5],
                WidgetKind::QuoteOfDay => PIECE_IDS[6],
                WidgetKind::DayAgenda => PIECE_IDS[8],
                WidgetKind::AudioScope => PIECE_IDS[9],
                WidgetKind::KineticType => PIECE_IDS[10],
                WidgetKind::BreathPacer => PIECE_IDS[11],
                WidgetKind::SystemHud => PIECE_IDS[12],
                WidgetKind::StatusTiles => PIECE_IDS[13],
                WidgetKind::HabitGrid => PIECE_IDS[14],
                _ => PIECE_IDS[7],
            },
        }
    }

    /// What it shows, for a place `wide` times as wide as tall.
    pub(super) fn kind(self, wide: f64) -> SourceKind {
        match self {
            Self::Clock(face) => SourceKind::Clock {
                face,
                seconds: true,
                hours24: true,
                color: [1.0; 4],
                glow: 0.0,
                // Digits always go wide; another face that can, when its place is wide.
                wide: face == ClockFace::Digital || (face.can_go_wide() && wide >= 2.0),
            },
            Self::Music => SourceKind::NowPlaying(NowPlaying {
                wide: wide as f32,
                ..NowPlaying::default()
            }),
            Self::Status => SourceKind::DeviceStatus(DeviceStatus {
                wide: wide as f32,
                ..DeviceStatus::default()
            }),
            Self::Panel(kind, mode) => {
                let mut cfg = WidgetConfig::preset(kind);
                if !mode.is_empty() {
                    cfg.mode = mode.to_string();
                }
                // A place much wider than tall gets the wide drawing.
                cfg.wide = wide >= 2.2;
                SourceKind::Widget(cfg)
            }
        }
    }
}

/// The season of the year, for the looks that drift with it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Season {
    /// March to May in the north.
    Spring,
    /// June to August in the north.
    Summer,
    /// September to November in the north.
    Autumn,
    /// December to February in the north.
    Winter,
}

impl Season {
    /// The season of `month` (1 to 12), the other way round south of the equator.
    #[must_use]
    pub fn of_month(month: u32, southern: bool) -> Self {
        let month = if southern {
            (month + 5) % 12 + 1
        } else {
            month
        };
        match month {
            3..=5 => Self::Spring,
            6..=8 => Self::Summer,
            9..=11 => Self::Autumn,
            _ => Self::Winter,
        }
    }

    /// The look that drifts over a hearth in it.
    #[must_use]
    pub const fn look(self) -> &'static str {
        match self {
            Self::Spring => "Cherry blossoms",
            Self::Summer | Self::Autumn => "Sky lanterns",
            Self::Winter => "Frost crystal",
        }
    }

    /// The subtle Room FX paired with a scanned seasonal hearth.
    #[must_use]
    pub const fn room_fx(self) -> RoomEffect {
        match self {
            Self::Spring => RoomEffect::Stillness,
            Self::Summer | Self::Autumn => RoomEffect::Lanterns,
            Self::Winter => RoomEffect::Frost,
        }
    }
}

/// The month (1 to 12) of the day `days` after 1 January 1970.
#[must_use]
pub fn month_of_day(days: i64) -> u32 {
    // Howard Hinnant's days-to-civil, months counted from March.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z - era * 146_097;
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    (if mp < 10 { mp + 3 } else { mp - 9 }) as u32
}

/// When an atmosphere is put up: the season.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct When {
    /// The season now.
    pub season: Season,
}

impl Default for When {
    fn default() -> Self {
        Self {
            season: Season::Autumn,
        }
    }
}

/// The named parts of the day a day look keeps to (morning to golden hour: sunrise to sunset
/// when the scene follows the sun) and the ones its night look keeps to (dusk to dawn). Kept by
/// name, they are worked out from each day's sun as it comes.
pub(super) fn day_and_night_spans() -> (Vec<Hours>, Vec<Hours>) {
    let hours = |names: &[&str]| -> Vec<Hours> {
        names
            .iter()
            .filter_map(|n| lumap_core::project::day_part(n).map(|p| p.hours))
            .collect()
    };
    (
        hours(&["morning", "midday", "afternoon", "golden"]),
        hours(&["dusk", "evening", "night", "dawn"]),
    )
}
