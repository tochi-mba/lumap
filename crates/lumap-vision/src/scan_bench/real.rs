//! The cameras people really have. [`super::Camera`] alone is a good one held still at one
//! exposure; a [`Real`] one also follows the picture's brightness, burns, compresses, glows and
//! stands upright. Each fault is a field of its own that can be left out ([`Real::without`]),
//! and a [`Preset`] is the set of them that one kind of camera has, how strong being drawn from
//! the room's number.

use super::room::{Rng, Room};
use super::{Camera, Sizes};

/// An exposure that follows how bright the picture is.
///
/// How strong is told in levels, as lumap's own exposure solver counts it: 0.5 halves the
/// levels. A level is about the square root of the light, so the light is then a quarter.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Follow {
    /// What the levels are multiplied by once the camera has settled on the white picture.
    pub white: f64,
    /// And on the black one. Between the two, where half the picture is lit, it is 1.
    pub black: f64,
    /// How much of the way to where it settles the camera has gone when a photo is taken.
    pub pace: f64,
}

impl Follow {
    /// Where it settles for a picture whose brightness is `share` of the way from the black
    /// picture's to the white one's.
    #[must_use]
    pub fn settles(&self, share: f64) -> f64 {
        let part = 2.0 * share.clamp(0.0, 1.0);
        if part < 1.0 {
            self.black + (1.0 - self.black) * part
        } else {
            1.0 + (self.white - 1.0) * (part - 1.0)
        }
    }
}

/// How a phone makes a photo look better than the light was.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Tone {
    /// How much the bright end is squeezed to lift the middle: 0 not at all, 1 puts half the
    /// light at two thirds.
    pub shoulder: f64,
    /// How much darker the dark half and brighter the bright half is made, 0 to 1.
    pub contrast: f64,
}

/// A camera with the faults of a real one.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Real {
    /// The picture it sends, in pixels.
    pub size: (u32, u32),
    /// The share of the picture's width that shows the room when the camera stands upright and
    /// the rest is black bars.
    pub upright: Option<f64>,
    /// Its lens and its sensor. `bright` over 1 burns the picture.
    pub camera: Camera,
    /// How its exposure follows the picture.
    pub follow: Option<Follow>,
    /// Its tone curve.
    pub tone: Option<Tone>,
    /// The JPEG quality its frames are sent at.
    pub jpeg: Option<u32>,
    /// How many times louder than in good light the sensor is read, and its noise with it.
    pub amplify: f64,
    /// The share of the light that a smeared lens spreads far about.
    pub glow: f64,
    /// How uneven the paint in the room is: the spread of its lightness, as a share.
    pub grain: f64,
    /// How much of the light that goes from one thing to the next is drawn: 1 is what there is.
    pub bounce: f64,
    /// Whether it writes the date into the corner.
    pub stamp: bool,
    /// Strength of 3x3 unsharp-mask sharpening applied after the tone curve (0 disables).
    pub sharpen: f64,
    /// Video-stream 8x8 skip-block threshold in mean absolute level difference (0 disables).
    /// Blocks that changed by at most this keep the previous frame's pixels (compression ghost).
    pub ghost: u8,
    /// Probability (`0..=1`) that a frame freezes and repeats the previous frame verbatim.
    pub freeze: f64,
    /// Amplitude in camera pixels of smooth subpixel frame-to-frame picture slide (0 disables).
    pub slide: f64,
    /// The room's own light, as a share of the projector's white, when it is not the room's.
    pub daylight: Option<f64>,
}

/// Every fault by the name [`Real::without`] takes, and what it is.
pub const FAULTS: [(&str, &str); 14] = [
    ("exposure", "an exposure that follows the picture"),
    ("burnt", "light beyond what the sensor holds"),
    ("tone", "the tone curve"),
    ("jpeg", "compression"),
    ("noise", "noise"),
    ("lens", "a soft lens and dark corners"),
    ("upright", "black bars beside an upright picture"),
    ("small", "a small picture"),
    ("glow", "light a smeared lens spreads"),
    ("bounce", "light bounced between things"),
    ("grain", "uneven paint on the walls and things"),
    ("stamp", "the date in the corner"),
    ("sharpen", "edge sharpening halos"),
    ("ghost", "8x8 block ghosts from the previous frame"),
];

/// Where the bright end of the white photo lands when it is not burnt.
const NOT_BURNT: f64 = 0.8;

impl Real {
    /// `camera` with no fault but its own.
    #[must_use]
    pub fn plain(size: (u32, u32), camera: Camera) -> Self {
        Self {
            size,
            upright: None,
            camera,
            follow: None,
            tone: None,
            jpeg: None,
            amplify: 1.0,
            glow: 0.0,
            grain: 0.0,
            bounce: 0.0,
            stamp: false,
            sharpen: 0.0,
            ghost: 0,
            freeze: 0.0,
            slide: 0.0,
            daylight: None,
        }
    }

    /// The same camera without the fault called `name` (one of [`FAULTS`], plus `freeze` and
    /// `slide`); `None` when there is none of that name.
    #[must_use]
    pub fn without(mut self, name: &str) -> Option<Self> {
        match name {
            "exposure" => self.follow = None,
            "burnt" => self.camera.bright = self.camera.bright.min(NOT_BURNT),
            "tone" => (self.tone, self.camera.lift) = (None, 0.0),
            "jpeg" => self.jpeg = None,
            "noise" => self.camera.well = 0.0,
            "lens" => {
                self.camera.blur = Camera::PERFECT.blur;
                self.camera.vignette = 0.0;
            }
            "upright" => self.upright = None,
            "small" => self.size = Sizes::FULL.camera,
            "glow" => self.glow = 0.0,
            "bounce" => self.bounce = 0.0,
            "grain" => self.grain = 0.0,
            "stamp" => self.stamp = false,
            "sharpen" => self.sharpen = 0.0,
            "ghost" => self.ghost = 0,
            "freeze" => self.freeze = 0.0,
            "slide" => self.slide = 0.0,
            _ => return None,
        }
        Some(self)
    }

    /// Room number `seed` as this camera sees it: the bench's own room of that number, with the
    /// camera's picture made this one's. `None` for a number that makes no room.
    #[must_use]
    pub fn room(&self, seed: u64, projector: (u32, u32)) -> Option<Room> {
        // Chosen with one picture for every camera, so that all of them are asked for the same.
        let camera = Sizes::SMALL.camera;
        let (room, _) = Room::random(seed, Sizes { camera, projector })?;
        Some(self.in_room(room))
    }

    /// `room` with this camera in place of its own.
    #[must_use]
    pub fn in_room(&self, mut room: Room) -> Room {
        let (w, h) = self.size;
        let wide = self.upright.map_or(w, |part| {
            ((f64::from(w) * part / 2.0).round() as u32 * 2).clamp(2, w)
        });
        room.camera = room.camera.resized(self.size, [(w - wide) / 2, 0, wide, h]);
        room.daylight = self.daylight.unwrap_or(room.daylight);
        room
    }

    /// The level the camera gives for `light`, a share of what its sensor holds.
    #[must_use]
    pub fn level(&self, light: f64) -> u8 {
        let mut light = light.clamp(0.0, 1.0);
        let tone = self.tone.unwrap_or(Tone {
            shoulder: 0.0,
            contrast: 0.0,
        });
        light *= (1.0 + tone.shoulder) / (1.0 + tone.shoulder * light);
        let root = light.sqrt();
        let v = root + self.camera.lift * (root.sqrt() - root);
        let steep = v * v * (3.0 - 2.0 * v);
        ((v + tone.contrast * (steep - v)) * 255.0).round() as u8
    }
}

/// A kind of camera, or a place that is hard on any.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Preset {
    /// A good webcam in a dark room.
    GoodWebcam,
    /// A phone lying on its side.
    PhoneSideways,
    /// A phone standing upright: black bars fill 60 % of what it sends.
    PhoneUpright,
    /// An action camera: small, soft and hard pressed, with the date in the corner.
    ActionCamera,
    /// A webcam whose exposure stays where the dark room put it: the wall burns to white.
    BurntWall,
    /// A dim projector in a room with its lights on.
    DimProjector,
}

impl Preset {
    /// All of them.
    pub const ALL: [Self; 6] = [
        Self::GoodWebcam,
        Self::PhoneSideways,
        Self::PhoneUpright,
        Self::ActionCamera,
        Self::BurntWall,
        Self::DimProjector,
    ];

    /// What it is called on the command line and in the table.
    #[must_use]
    pub fn name(self) -> &'static str {
        match self {
            Self::GoodWebcam => "good-webcam",
            Self::PhoneSideways => "phone-sideways",
            Self::PhoneUpright => "phone-upright",
            Self::ActionCamera => "action-camera",
            Self::BurntWall => "burnt-wall",
            Self::DimProjector => "dim-projector",
        }
    }

    /// The one called `name`.
    #[must_use]
    pub fn named(name: &str) -> Option<Self> {
        Self::ALL.into_iter().find(|p| p.name() == name)
    }

    /// The camera of this kind that photographs room number `seed`.
    #[must_use]
    pub fn camera(self, seed: u64) -> Real {
        let mut rng = Rng::new(seed ^ 0x5ca7_ca3e_0000_0000);
        let mut pick = |lo: f64, hi: f64| rng.between(lo, hi);
        // A good webcam's, which the others are told apart from.
        let camera = Camera {
            blur: pick(0.6, 0.9),
            vignette: pick(0.0, 0.2),
            well: pick(6_000.0, 12_000.0),
            read: pick(0.0005, 0.0015),
            drift: pick(0.002, 0.008),
            lift: pick(0.0, 0.2),
            bright: pick(0.6, 0.9),
            seed: (pick(0.0, 1.0) * 1e15) as u64,
        };
        let mut follow = |white: [f64; 2], black: [f64; 2], pace: [f64; 2]| {
            Some(Follow {
                white: pick(white[0], white[1]),
                black: pick(black[0], black[1]),
                pace: pick(pace[0], pace[1]),
            })
        };
        let mild = follow([0.85, 0.95], [1.05, 1.15], [0.85, 1.0]);
        let strong = follow([0.55, 0.8], [1.2, 1.6], [0.6, 0.95]);
        let strongest = follow([0.4, 0.7], [1.3, 1.6], [0.6, 0.95]);
        let good = Real {
            follow: mild,
            jpeg: Some(pick(80.0, 90.0) as u32),
            glow: pick(0.005, 0.02),
            grain: pick(0.02, 0.05),
            bounce: 1.0,
            ..Real::plain((1280, 720), camera)
        };
        let phone = Real {
            camera: Camera {
                blur: pick(0.7, 1.1),
                well: pick(4_000.0, 8_000.0),
                bright: pick(0.3, 0.6),
                ..camera
            },
            follow: strong,
            tone: Some(Tone {
                shoulder: pick(0.3, 1.0),
                contrast: pick(0.1, 0.4),
            }),
            jpeg: Some(pick(55.0, 85.0) as u32),
            glow: pick(0.01, 0.03),
            sharpen: pick(0.15, 0.35),
            ghost: pick(2.0, 4.0) as u8,
            ..good
        };
        match self {
            Self::GoodWebcam => good,
            Self::PhoneSideways => phone,
            Self::PhoneUpright => Real {
                upright: Some(0.4),
                follow: strongest,
                ..phone
            },
            Self::ActionCamera => Real {
                size: (640, 360),
                camera: Camera {
                    blur: pick(1.0, 1.6),
                    well: pick(2_000.0, 5_000.0),
                    ..phone.camera
                },
                jpeg: Some(pick(35.0, 55.0) as u32),
                glow: pick(0.02, 0.05),
                sharpen: pick(0.25, 0.5),
                ghost: pick(3.0, 6.0) as u8,
                stamp: true,
                ..phone
            },
            Self::BurntWall => Real {
                camera: Camera {
                    bright: pick(3.0, 6.0),
                    ..camera
                },
                follow: None,
                jpeg: Some(pick(60.0, 85.0) as u32),
                glow: pick(0.02, 0.05),
                ..good
            },
            Self::DimProjector => Real {
                amplify: pick(4.0, 10.0),
                jpeg: Some(pick(60.0, 85.0) as u32),
                daylight: Some(pick(0.6, 1.5)),
                ..good
            },
        }
    }
}
