//! What a made thing may be handed by the room: one list of names, the same for every way of
//! making, and what each one carries.

/// One thing the room can hand to something a person made. Its [`name`](Self::name) is what a
/// file writes; nothing outside this list is accepted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RoomInput {
    /// The room's real edges, from the scan.
    Edges,
    /// The surfaces the person mapped.
    Surfaces,
    /// How far things stand off the wall, from the scan.
    Depth,
    /// People's shadows, from the live camera.
    People,
    /// Hands in the light, from the live camera.
    Hands,
    /// The lamps standing in the room.
    Lamps,
    /// The music that is playing.
    Music,
    /// The running time and the time of day.
    Time,
    /// The room's mood: how lively and how cheerful it is.
    Mood,
}

/// What one [`InputField`] holds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FieldType {
    /// A number from 0 to 1.
    Share,
    /// Any other number, in the unit its [`InputField::about`] names.
    Number,
    /// A place in the picture, across and down.
    Place,
    /// The corners of a shape in the picture, in order round it.
    Outline,
    /// Red, green and blue, each 0 to 1.
    Colour,
    /// One number for every pixel of the picture.
    Picture,
}

/// One value a [`RoomInput`] carries.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct InputField {
    /// Its name within the input.
    pub name: &'static str,
    /// What it holds.
    pub holds: FieldType,
    /// What it says, in plain words.
    pub about: &'static str,
}

/// Something a room has to have before an input says anything.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum RoomNeed {
    /// A scan of the room.
    Scan,
    /// A mapped surface.
    Surface,
    /// A live camera.
    Camera,
    /// A lamp lumap knows the place of.
    Lamp,
    /// Music playing.
    Music,
}

impl RoomNeed {
    /// What a tile calls it, after "Needs".
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Scan => "a scan of the room",
            Self::Surface => "a surface",
            Self::Camera => "a camera",
            Self::Lamp => "a lamp",
            Self::Music => "music",
        }
    }
}

const fn field(name: &'static str, holds: FieldType, about: &'static str) -> InputField {
    InputField { name, holds, about }
}

impl RoomInput {
    /// Every input.
    pub const ALL: [Self; 9] = [
        Self::Edges,
        Self::Surfaces,
        Self::Depth,
        Self::People,
        Self::Hands,
        Self::Lamps,
        Self::Music,
        Self::Time,
        Self::Mood,
    ];

    /// The name a file writes.
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::Edges => "edges",
            Self::Surfaces => "surfaces",
            Self::Depth => "depth",
            Self::People => "people",
            Self::Hands => "hands",
            Self::Lamps => "lamps",
            Self::Music => "music",
            Self::Time => "time",
            Self::Mood => "mood",
        }
    }

    /// The input a file means by `name`.
    #[must_use]
    pub fn parse(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|i| i.name() == name)
    }

    /// What the room must have for it; `None` for what every room has.
    #[must_use]
    pub const fn needs(self) -> Option<RoomNeed> {
        match self {
            Self::Edges | Self::Depth => Some(RoomNeed::Scan),
            Self::Surfaces => Some(RoomNeed::Surface),
            Self::People | Self::Hands => Some(RoomNeed::Camera),
            Self::Lamps => Some(RoomNeed::Lamp),
            Self::Music => Some(RoomNeed::Music),
            Self::Time | Self::Mood => None,
        }
    }

    /// Whether there may be several of it, each with its own [`fields`](Self::fields).
    #[must_use]
    pub const fn many(self) -> bool {
        matches!(self, Self::Surfaces | Self::Hands | Self::Lamps)
    }

    /// The values it carries. They are the ones lumap measures today: `RoomFields`, `Lamp` and
    /// the room effects' `Drive` in lumap-vision, `AudioPulse` in lumap-sources (levels, not
    /// frequency bands) and [`crate::companion`]'s mood.
    #[must_use]
    pub const fn fields(self) -> &'static [InputField] {
        use FieldType::{Colour, Number, Outline, Picture, Place, Share};
        match self {
            Self::Edges => {
                const {
                    &[
                        field("distance", Picture, "Pixels to the nearest edge."),
                        field(
                            "outward_normal",
                            Picture,
                            "Outward-facing edge direction encoded per pixel, pointing onto open wall.",
                        ),
                        field(
                            "projectable",
                            Picture,
                            "Projectable wall mask, 0 to 1, excluding unreached gaps and clutter.",
                        ),
                        field(
                            "anchors",
                            Picture,
                            "Calibrated anchor strength per pixel, 0 to 1, along shelves, ledges, and corners.",
                        ),
                    ]
                }
            }
            Self::Surfaces => const { &[field("outline", Outline, "Where the surface is.")] },
            Self::Depth => {
                const {
                    &[
                        field(
                            "relief",
                            Picture,
                            "How far things stand off the wall, 0 to 1.",
                        ),
                        field(
                            "occluders",
                            Picture,
                            "Cleaned occluder and obstacle silhouette, 0 to 1.",
                        ),
                    ]
                }
            }
            Self::People => const { &[field("shadow", Picture, "Above 0 where somebody is.")] },
            Self::Hands => const { &[field("place", Place, "Where the hand is.")] },
            Self::Lamps => {
                const {
                    &[
                        field("place", Place, "Where the lamp stands."),
                        field("colour", Colour, "The colour it shows."),
                        field(
                            "pulled",
                            Share,
                            "1 when its trigger is pulled, then fading.",
                        ),
                        field("held", Share, "How far its trigger is held down."),
                    ]
                }
            }
            Self::Music => {
                const {
                    &[
                        field("loudness", Share, "How loud it is right now."),
                        field("swell", Share, "How loud the last bar or so has been."),
                        field("beat", Share, "1 on a beat, then fading."),
                        field("beat_phase", Share, "How far it is to the next beat."),
                    ]
                }
            }
            Self::Time => {
                const {
                    &[
                        field("seconds", Number, "Seconds since it started."),
                        field("hour", Number, "The time of day in hours, 0 to 24."),
                    ]
                }
            }
            Self::Mood => {
                const {
                    &[
                        field("energy", Share, "How lively the room is."),
                        field("cheer", Share, "How cheerful the room is."),
                    ]
                }
            }
        }
    }
}
