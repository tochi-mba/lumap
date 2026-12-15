use super::{
    clockface, default_brush_size, default_fps, default_one_f32, default_true, default_white,
    notice, BannerLook, BannerStyle, Brush, ClockFace, Deserialize, DeviceStatus, GeneratorKind,
    NowPlaying, PaintInput, PictureFrame, Playback, RoomEffect, RoomTuning, Serialize, TestPattern,
    WidgetConfig,
};

/// Where a surface's pixels come from.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum SourceKind {
    /// Built-in calibration pattern.
    TestPattern {
        /// Pattern name.
        pattern: TestPattern,
    },
    /// Flat colour, RGBA in `[0,1]`.
    Solid {
        /// Colour.
        color: [f32; 4],
    },
    /// Still image file, relative to the project file when not absolute.
    Image {
        /// Path to a PNG or JPEG.
        path: String,
    },
    /// Live texture from a Spout sender (Windows only).
    Spout {
        /// Sender name; empty means the active sender.
        #[serde(default)]
        sender: String,
    },
    /// A video file decoded through `ffmpeg`.
    Video {
        /// Path, relative to the project file when not absolute.
        path: String,
        /// Transport settings.
        #[serde(default)]
        playback: Playback,
    },
    /// A folder of numbered image frames, or an animated GIF.
    Sequence {
        /// Folder or `.gif` path, relative to the project file when not absolute.
        path: String,
        /// Frames per second for folders (GIFs carry their own timing).
        #[serde(default = "default_fps")]
        fps: f64,
        /// Transport settings.
        #[serde(default)]
        playback: Playback,
    },
    /// A live camera.
    Camera {
        /// The device as the camera list names it; empty means the show's camera.
        #[serde(default)]
        device: String,
    },
    /// An effect drawn from a projector's scan of the room and the live camera.
    Room {
        /// The projector whose scan it draws from.
        projector: String,
        /// Which effect.
        effect: RoomEffect,
        /// Tint colour, RGBA in `[0,1]`.
        #[serde(default = "default_white")]
        color: [f32; 4],
        /// Animation speed multiplier.
        #[serde(default = "default_one_f32")]
        speed: f32,
        /// Custom text for the `Letters` falling glyphs effect (empty uses the built-in poem).
        #[serde(default, skip_serializing_if = "String::is_empty")]
        text: String,
        /// How strong it is, how much it answers to sound, whether it keeps off clutter and
        /// whether the camera adds to it: `intensity`, `audio_react`, `respect_clutter`,
        /// `camera_react`.
        #[serde(flatten)]
        tuning: RoomTuning,
    },
    /// Strokes painted on the wall with a light or a hand, seen through the camera.
    Paint {
        /// The projector whose wall is painted on.
        projector: String,
        /// What draws.
        #[serde(default)]
        input: PaintInput,
        /// How strokes look.
        #[serde(default)]
        brush: Brush,
        /// Stroke colour, RGBA in `[0,1]` (the rainbow brush ignores it).
        #[serde(default = "default_white")]
        color: [f32; 4],
        /// Stroke width in projector pixels.
        #[serde(default = "default_brush_size")]
        size: f32,
        /// Seconds a stroke takes to fade away; `0` keeps strokes until cleared.
        #[serde(default)]
        fade_seconds: f32,
    },
    /// Content laid out on the room as the camera sees it. Its content source is stretched
    /// over the camera's whole picture of the room; every projector whose output has a scan
    /// shows its own share, warped through the scan's camera-to-projector map. A surface that
    /// shows a room view draws through that map instead of its own corners.
    RoomView {
        /// The source shown, in camera space (any kind but another room view).
        content: String,
    },
    /// The edges of the room, found in a projector's scan photo of the room with the projector
    /// dark (`black.png`), in camera space: content for a room view. A soft light runs along
    /// them.
    RoomEdges {
        /// The projector whose scan photo the edges are found in.
        projector: String,
        /// Line colour, RGBA in `[0,1]`.
        #[serde(default = "default_white")]
        color: [f32; 4],
        /// How fast the light runs along the edges; `0` holds them still.
        #[serde(default = "default_one_f32")]
        speed: f32,
    },
    /// A procedural animated pattern.
    Generator {
        /// Which pattern.
        pattern: GeneratorKind,
        /// Animation speed multiplier.
        #[serde(default = "default_one_f32")]
        speed: f32,
        /// Tint colour, RGBA in `[0,1]`.
        #[serde(default = "default_white")]
        color: [f32; 4],
        /// Whether it moves with the music that is playing (`/source/<id>/audio_reactive`):
        /// off unless asked for, and nothing changes while nothing plays.
        #[serde(default, skip_serializing_if = "std::ops::Not::not")]
        audio_reactive: bool,
        /// For a look with a pulse ([`GeneratorKind::cycle`]): how many beats of the song that
        /// plays one cycle lasts, on the song's own beats. `None` runs at its speed, and so does
        /// everything while no song with known beats is heard.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        beats_per_cycle: Option<f64>,
    },
    /// The time of day, drawn as a clock. Clear where nothing is drawn.
    Clock {
        /// Hands or digits.
        #[serde(default)]
        face: ClockFace,
        /// Whether seconds are shown.
        #[serde(default = "default_true")]
        seconds: bool,
        /// Twenty-four hour digits; otherwise 1 to 12.
        #[serde(default = "default_true")]
        hours24: bool,
        /// Colour, RGBA in `[0,1]`.
        #[serde(default = "default_white")]
        color: [f32; 4],
        /// A soft halo of the same colour round every stroke, 0 (none) to 1: a lit sign
        /// rather than a printed one.
        #[serde(default, skip_serializing_if = "clockface::no_glow")]
        glow: f32,
        /// Digits drawn three times as wide as tall, filling a wide place (a shelf, the
        /// space under a counter) instead of a square; hands ignore it.
        #[serde(default, skip_serializing_if = "clockface::not")]
        wide: bool,
    },
    /// The computer's own notifications as they arrive, scrolling across in large letters on
    /// a dark band. Clear while there is nothing new to show.
    Notifications {
        /// How fast the words go by, in band heights a second.
        #[serde(default = "notice::default_notice_speed")]
        speed: f32,
        /// The letters' colour, RGBA in `[0,1]`.
        #[serde(default = "default_white")]
        color: [f32; 4],
        /// How many times each notification goes across.
        #[serde(default = "notice::default_notice_passes")]
        passes: u32,
        /// How many times as wide as tall the band is: the shape of the place it sits (a door's
        /// top rail is long and thin), so the letters keep their own shape.
        #[serde(default = "notice::default_notice_wide")]
        wide: f32,
        /// Show the picture a notification carries (a message's photo or GIF) as a rounded
        /// thumbnail ahead of its words. Off keeps pictures off the wall, for privacy.
        #[serde(default = "default_true", skip_serializing_if = "notice::is_true")]
        images: bool,
        /// The brightest a picture gets, 0 to 1 of the letters' colour, so a white photo cannot
        /// flood the room.
        #[serde(
            default = "notice::default_notice_image_peak",
            skip_serializing_if = "notice::is_notice_image_peak"
        )]
        image_peak: f32,
        /// The picture's size, frame, frame colour rule and whether the words take the frame's
        /// colour: `picture_scale`, `frame`, `frame_harmony`, `text_follows_frame`.
        #[serde(flatten)]
        picture: PictureFrame,
        /// How the words are drawn: `style`, `entrance`, `plate`, `app_colours`.
        #[serde(flatten)]
        banner: BannerLook,
    },
    /// No words, only light, for a far-off or out-of-focus place: each notification swells from
    /// the centre in rings, breathes while the banner scrolls it, then fades. Clear while idle.
    /// `speed`, `passes` and `wide` are the banner's, so the two keep time.
    NoticeGlow {
        /// The light's colour, RGBA in `[0,1]`; the banner's warm amber when not given.
        #[serde(default = "notice::default_notice_amber")]
        color: [f32; 4],
        /// The brightest it gets, 0 to 1, so it never floods the room.
        #[serde(default = "notice::default_notice_peak")]
        peak: f32,
        /// The banner's speed, in band heights a second.
        #[serde(default = "notice::default_notice_speed")]
        speed: f32,
        /// The banner's passes.
        #[serde(default = "notice::default_notice_passes")]
        passes: u32,
        /// The banner's width over its height.
        #[serde(default = "notice::default_notice_wide")]
        wide: f32,
        /// Whether the banner shows pictures (they make its words take longer to cross).
        #[serde(default = "default_true", skip_serializing_if = "notice::is_true")]
        images: bool,
        /// The banner's style (a plain line is wider or narrower than a rich one).
        #[serde(default, skip_serializing_if = "BannerStyle::is_rich")]
        style: BannerStyle,
    },
    /// The laptop's battery, its Wi-Fi and the phone's battery, drawn live as icons.
    DeviceStatus(DeviceStatus),
    /// Currently playing track, spectrum visualizer, and system speaker volume.
    NowPlaying(NowPlaying),
    /// Built-in procedural room pet (Mote) animated along a feature path.
    Pet(crate::pet::PetConfig),
    /// Live 3D illusion object (`Globe`, `BoxHole`, `Sprite3d`) rendered for a viewpoint.
    Illusion(crate::illusion::IllusionConfig),
    /// Live ambient wall widget (timer, countdown, moon/sun, photo frame, quote, to-do, board, weather).
    Widget(WidgetConfig),
}

impl SourceKind {
    /// Transport settings, for the kinds that play.
    pub fn playback(&self) -> Option<&Playback> {
        match self {
            Self::Video { playback, .. } | Self::Sequence { playback, .. } => Some(playback),
            _ => None,
        }
    }

    /// Mutable transport settings.
    pub fn playback_mut(&mut self) -> Option<&mut Playback> {
        match self {
            Self::Video { playback, .. } | Self::Sequence { playback, .. } => Some(playback),
            _ => None,
        }
    }

    /// The file or folder path, for file-backed kinds.
    pub fn path(&self) -> Option<&str> {
        match self {
            Self::Image { path } | Self::Video { path, .. } | Self::Sequence { path, .. } => {
                Some(path)
            }
            _ => None,
        }
    }

    /// Short human label for the kind.
    pub fn label(&self) -> &'static str {
        match self {
            Self::TestPattern { .. } => "pattern",
            Self::Solid { .. } => "solid",
            Self::Image { .. } => "image",
            Self::Spout { .. } => "spout",
            Self::Camera { .. } => "camera",
            Self::Room { .. } => "room",
            Self::Paint { .. } => "paint",
            Self::RoomView { .. } => "room-view",
            Self::RoomEdges { .. } => "room-edges",
            Self::Video { .. } => "video",
            Self::Sequence { .. } => "sequence",
            Self::Generator { .. } => "generator",
            Self::Clock { .. } => "clock",
            Self::Notifications { .. } => "notifications",
            Self::NoticeGlow { .. } => "notice-glow",
            Self::DeviceStatus(_) => "device-status",
            Self::NowPlaying(_) => "now-playing",
            Self::Pet(_) => "pet",
            Self::Illusion(_) => "illusion",
            Self::Widget(_) => "widget",
        }
    }

    /// True when this source renders text or crisp panel UI that a full-wall backdrop must stay
    /// dim underneath (`Clock`, `Notifications`, `DeviceStatus`, `NowPlaying`, `Widget`).
    #[must_use]
    pub const fn is_text_bearing(&self) -> bool {
        matches!(
            self,
            Self::Clock { .. }
                | Self::Notifications { .. }
                | Self::DeviceStatus(_)
                | Self::NowPlaying(_)
                | Self::Widget(_)
        )
    }
}

/// A named pixel source.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Source {
    /// Unique id, used by surfaces and parameter addresses.
    pub id: String,
    /// What it is.
    #[serde(flatten)]
    pub kind: SourceKind,
}
