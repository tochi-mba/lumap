use super::{
    clockface, default_brush_size, default_fps, default_one_f32, default_true, default_white,
    notice, BannerLook, BannerStyle, Brush, ClockFace, Deserialize, DeviceStatus, GeneratorKind,
    LookTuning, NowPlaying, PaintInput, PictureFrame, Playback, RoomEffect, RoomTuning, Serialize,
    TestPattern, WidgetConfig,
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
        /// For a look with a dial of its own ([`GeneratorKind::dial`]): where it is set, 0 to
        /// 1 (`/source/<id>/dial`). `None` is the look's own default, which draws the picture
        /// the look always drew; a look without a dial ignores it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        dial: Option<f32>,
        /// Bumped by Start again (`/source/<id>/restart`) to run a look with a beginning from
        /// that beginning; never saved.
        #[serde(skip)]
        restart_token: u32,
        /// What only some looks are given: the call for a big moment.
        #[serde(skip)]
        own: LookTuning,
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
    /// A live window or display captured on this computer.
    Screen(ScreenShare),
    /// Photos and films of the show, one after another on one surface.
    Turns(super::Turns),
    /// A user picture brought to life against the scanned room (e.g. peeking behind furniture).
    BringToLife(BringToLife),
}

/// Which *Bring it to life* treatment runs on a user picture.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MediaTreatment {
    /// Any picture peeks round an upright furniture edge and ducks on movement.
    #[default]
    BehindTheWardrobe,
}

impl MediaTreatment {
    /// Every treatment offered in the *Bring it to life* Library section.
    pub const ALL: [Self; 1] = [Self::BehindTheWardrobe];

    /// Plain-English tile and menu label.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::BehindTheWardrobe => "Something is behind the wardrobe",
        }
    }

    /// Short description for search and hover text.
    #[must_use]
    pub const fn blurb(self) -> &'static str {
        match self {
            Self::BehindTheWardrobe => {
                "Any picture hides behind real furniture, peeks round the edge, and ducks when you move"
            }
        }
    }

    /// One-line privacy statement shown beneath the tile.
    #[must_use]
    pub const fn keeps_line(self) -> &'static str {
        match self {
            Self::BehindTheWardrobe => "Keeps: only where your picture is on the disk.",
        }
    }

    /// True when this treatment works best with a room scan.
    #[must_use]
    pub const fn needs_scan(self) -> bool {
        matches!(self, Self::BehindTheWardrobe)
    }
}

const fn default_btl_shyness() -> f32 {
    0.60
}

const fn default_btl_size() -> f32 {
    0.25
}

const fn default_btl_every_seconds() -> f32 {
    20.0
}

/// Persistent settings for a *Bring it to life* picture treatment (`kind = "bring_to_life"`).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct BringToLife {
    /// The projector whose scan and motion it reads.
    pub projector: String,
    /// Show source id or relative `<show>.media/` filename of the picture it uses.
    pub content: String,
    /// Which treatment runs on the picture.
    pub treatment: MediaTreatment,
    /// How eagerly room motion makes it duck (`0.0..=1.0`, default `0.60`).
    #[serde(default = "default_btl_shyness")]
    pub shyness: f32,
    /// Height share of the wall (`0.05..=0.60`, default `0.25`).
    #[serde(default = "default_btl_size")]
    pub size: f32,
    /// Seconds between peek cycles (`5.0..=120.0`, default `20.0`).
    #[serde(default = "default_btl_every_seconds")]
    pub every_seconds: f32,
    /// Which detected hiding edges are enabled; empty means all edges.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hiding_places: Vec<usize>,
}

impl Default for BringToLife {
    fn default() -> Self {
        Self {
            projector: String::new(),
            content: String::new(),
            treatment: MediaTreatment::BehindTheWardrobe,
            shyness: default_btl_shyness(),
            size: default_btl_size(),
            every_seconds: default_btl_every_seconds(),
            hiding_places: Vec::new(),
        }
    }
}

const fn default_screen_fps() -> u32 {
    30
}

/// Whether a screen share captures one window or a whole display.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ScreenShows {
    /// One application window.
    #[default]
    Window,
    /// A whole display/monitor.
    Display,
    /// An unrecognised `shows` value in a project file; opens as "Choose again".
    #[serde(other)]
    Unknown,
}

impl ScreenShows {
    /// Short lowercase name for files and diagnostics.
    #[must_use]
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Window => "window",
            Self::Display => "display",
            Self::Unknown => "unknown",
        }
    }
}

/// Persistent settings for a live window or display share (`kind = "screen"`).
///
/// Window titles, OS handles, and folder paths are never stored here.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default)]
pub struct ScreenShare {
    /// The person's own name for this screen share.
    pub called: String,
    /// Whether this captures one window or a whole display (`"window"` or `"display"`).
    pub shows: ScreenShows,
    /// Plain program executable name (e.g. `"vlc.exe"`), never a folder path or window title.
    pub app: String,
    /// Target capture rate in frames per second (default `30`).
    #[serde(default = "default_screen_fps")]
    pub fps: u32,
    /// Whether the mouse pointer is included in the capture (`/source/<id>/pointer`).
    #[serde(default = "default_true")]
    pub pointer: bool,
}

impl Default for ScreenShare {
    fn default() -> Self {
        Self {
            called: String::new(),
            shows: ScreenShows::Window,
            app: String::new(),
            fps: default_screen_fps(),
            pointer: true,
        }
    }
}

impl ScreenShare {
    /// Default capture frame rate (30 frames per second).
    pub const DEFAULT_FPS: u32 = 30;
    /// Eco-mode capture frame rate (15 frames per second).
    pub const ECO_FPS: u32 = 15;

    /// Strips any directory components from `raw` so only the plain program file name
    /// (e.g. `"vlc.exe"`) is ever stored.
    #[must_use]
    pub fn sanitize_app(raw: &str) -> String {
        raw.trim()
            .rsplit(['/', '\\'])
            .find(|part| !part.is_empty())
            .unwrap_or("")
            .to_string()
    }

    /// Plain default label derived from a program file name (e.g. `"vlc.exe"` -> `"Vlc"`,
    /// `"VLC.exe"` -> `"VLC"`), never using any window title or path.
    #[must_use]
    pub fn default_called_from_app(app: &str) -> String {
        let base = Self::sanitize_app(app);
        let stem = base
            .strip_suffix(".exe")
            .or_else(|| base.strip_suffix(".EXE"))
            .unwrap_or(&base);
        let stem = stem.trim();
        if stem.is_empty() {
            return "Screen".to_string();
        }
        if stem.chars().all(|c| !c.is_ascii_uppercase()) {
            let mut chars = stem.chars();
            if let Some(first) = chars.next() {
                return format!("{}{}", first.to_ascii_uppercase(), chars.as_str());
            }
        }
        stem.to_string()
    }

    /// Reads a live parameter under `/source/<id>/...` (`pointer`).
    #[must_use]
    pub fn param(&self, rest: &[&str]) -> Option<crate::params::ParamValue> {
        match rest {
            ["pointer"] => Some(crate::params::ParamValue::Bool(self.pointer)),
            _ => None,
        }
    }

    /// Applies a live parameter patch under `/source/<id>/...` (`pointer`).
    pub fn apply(&mut self, rest: &[&str], value: &crate::params::ParamValue) -> Option<bool> {
        match rest {
            ["pointer"] => Some(value.as_bool().is_some_and(|b| {
                self.pointer = b;
                true
            })),
            _ => None,
        }
    }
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
            Self::Screen(_) => "screen",
            Self::Turns(_) => "turns",
            Self::BringToLife(_) => "bring-to-life",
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

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::params::ParamValue;

    #[test]
    fn screen_share_defaults_round_trip_without_titles_or_paths() {
        let minimal: Source = toml::from_str("id = \"film\"\nkind = \"screen\"\n").unwrap();
        let SourceKind::Screen(share) = &minimal.kind else {
            panic!("expected screen source");
        };
        assert_eq!(share.called, "");
        assert_eq!(share.shows, ScreenShows::Window);
        assert_eq!(share.app, "");
        assert_eq!(share.fps, 30);
        assert!(share.pointer);
        assert_eq!(minimal.kind.label(), "screen");

        let full = Source {
            id: "film".into(),
            kind: SourceKind::Screen(ScreenShare {
                called: "Film".into(),
                shows: ScreenShows::Display,
                app: "vlc.exe".into(),
                fps: 30,
                pointer: false,
            }),
        };
        let toml_text = toml::to_string(&full).unwrap();
        assert!(!toml_text.contains("title"));
        assert!(!toml_text.contains("hwnd"));
        assert_eq!(toml::from_str::<Source>(&toml_text).unwrap(), full);
    }

    #[test]
    fn unknown_screen_shows_opens_as_unknown() {
        let src: Source =
            toml::from_str("id = \"s\"\nkind = \"screen\"\nshows = \"portal\"\n").unwrap();
        let SourceKind::Screen(share) = &src.kind else {
            panic!("expected screen source");
        };
        assert_eq!(share.shows, ScreenShows::Unknown);
    }

    #[test]
    fn screen_share_pointer_param_and_app_sanitization() {
        let mut share = ScreenShare::default();
        assert_eq!(share.param(&["pointer"]), Some(ParamValue::Bool(true)));
        assert_eq!(
            share.apply(&["pointer"], &ParamValue::Bool(false)),
            Some(true)
        );
        assert!(!share.pointer);
        assert_eq!(
            share.apply(&["pointer"], &ParamValue::Text("maybe".into())),
            Some(false)
        );
        assert_eq!(share.apply(&["other"], &ParamValue::Bool(true)), None);

        assert_eq!(
            ScreenShare::sanitize_app(r"C:\Program Files\VideoLAN\VLC\vlc.exe"),
            "vlc.exe"
        );
        assert_eq!(
            ScreenShare::default_called_from_app("VLC.exe"),
            "VLC".to_string()
        );
        assert_eq!(
            ScreenShare::default_called_from_app("chrome.exe"),
            "Chrome".to_string()
        );
    }

    #[test]
    fn bring_to_life_round_trips_and_old_source_toml_still_parses() {
        let legacy: Source =
            toml::from_str("id = \"old\"\nkind = \"solid\"\ncolor = [1.0, 1.0, 1.0, 1.0]\n")
                .unwrap();
        assert_eq!(legacy.kind.label(), "solid");

        let minimal: Source = toml::from_str(
            "id = \"peek\"\nkind = \"bring_to_life\"\nprojector = \"left\"\ncontent = \"cat.png\"\n",
        )
        .unwrap();
        let SourceKind::BringToLife(btl) = &minimal.kind else {
            panic!("expected bring_to_life source");
        };
        assert_eq!(btl.projector, "left");
        assert_eq!(btl.content, "cat.png");
        assert_eq!(btl.treatment, MediaTreatment::BehindTheWardrobe);
        assert!((btl.shyness - 0.60).abs() < 1e-6);
        assert!((btl.size - 0.25).abs() < 1e-6);
        assert!((btl.every_seconds - 20.0).abs() < 1e-6);
        assert!(btl.hiding_places.is_empty());
        assert_eq!(minimal.kind.label(), "bring-to-life");

        let full = Source {
            id: "peek".into(),
            kind: SourceKind::BringToLife(BringToLife {
                projector: "right".into(),
                content: "poster".into(),
                treatment: MediaTreatment::BehindTheWardrobe,
                shyness: 0.85,
                size: 0.35,
                every_seconds: 12.0,
                hiding_places: vec![0, 2],
            }),
        };
        let toml_text = toml::to_string(&full).unwrap();
        assert_eq!(toml::from_str::<Source>(&toml_text).unwrap(), full);
    }
}
