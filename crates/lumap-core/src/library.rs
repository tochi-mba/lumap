//! The one list of what is on the Library's shelves: every built-in thing a person can put on
//! the wall or start, with its kind, its name, a plain line about it and what it needs.
//!
//! The kind of a thing is said here and nowhere else ([`Item::kind`]). A person's own media and
//! the things they made are not in it: they belong to a show, not to lumap.
//!
//! The Library panel (`wall_apps_ui.rs`, `content_widgets.rs`, `bundled_library.rs`) and the
//! game launcher (`steps/game_launcher.rs`, `steps/game.rs`) read directly from this list.

use crate::arcade::GameKind;
use crate::illusion::IllusionShape;
use crate::looks::LOOKS;
use crate::project::{widget::WidgetKind, ClockFace, PaintInput, RoomEffect, TestPattern};
use std::sync::OnceLock;

/// What sort of thing it is. Everything on the shelves is exactly one of these.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Kind {
    /// An animated picture that needs no media.
    Look,
    /// Something to read at a glance: a clock, the weather, a list.
    Widget,
    /// Plays by itself on the room's own edges, ledges and shadows.
    RoomEffect,
    /// Used with the hands, a controller or a phone, with no goal to reach.
    WallApp,
    /// A creature, or a thing that seems to stand in the room.
    Creature,
    /// A live picture or a film. A treatment of somebody's own photo or film belongs here too.
    Media,
    /// Plain light, for the light itself.
    Light,
    /// A tool for lining up and checking the picture. It is not part of a show.
    SetUp,
    /// Has a goal, a score or a round to win.
    Game,
}

impl Kind {
    /// Every kind, in shelf order.
    pub const ALL: [Self; 9] = [
        Self::Look,
        Self::Widget,
        Self::RoomEffect,
        Self::WallApp,
        Self::Creature,
        Self::Media,
        Self::Light,
        Self::SetUp,
        Self::Game,
    ];

    /// The shelf's name, as its filter and its header say it.
    #[must_use]
    pub const fn label(self) -> &'static str {
        match self {
            Self::Look => "Looks",
            Self::Widget => "Widgets",
            Self::RoomEffect => "Room FX",
            Self::WallApp => "Wall apps",
            Self::Creature => "Creatures & 3D",
            Self::Media => "Project Media",
            Self::Light => "Light",
            Self::SetUp => "Set up",
            Self::Game => "Games",
        }
    }

    /// What one thing of this kind is called, inside a sentence.
    #[must_use]
    pub const fn one(self) -> &'static str {
        match self {
            Self::Look => "look",
            Self::Widget => "widget",
            Self::RoomEffect => "room effect",
            Self::WallApp => "wall app",
            Self::Creature => "creature or 3D object",
            Self::Media => "picture or film",
            Self::Light => "light",
            Self::SetUp => "set-up tool",
            Self::Game => "game",
        }
    }

    /// One line under the shelf's header.
    #[must_use]
    pub const fn line(self) -> &'static str {
        match self {
            Self::Look => "Moving pictures that are ready to use.",
            Self::Widget => "Clocks, lists and other things to read at a glance.",
            Self::RoomEffect => "Light that plays by itself on your room's edges and shadows.",
            Self::WallApp => {
                "Things you use on the wall with your hands, a controller or your phone."
            }
            Self::Creature => {
                "A creature for your wall, and things that seem to stand in the room."
            }
            Self::Media => "Live pictures, and films that come with lumap.",
            Self::Light => "Plain light in a colour you choose.",
            Self::SetUp => "Test pictures for lining up the projector.",
            Self::Game => "Games played on your walls.",
        }
    }
}

/// Something a thing on the shelves needs or does more with, beyond a projector and a surface.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum Need {
    /// A camera that sees the wall or the person.
    Camera,
    /// A scan of the room.
    Scan,
    /// Any game controller.
    Controller,
    /// A controller that feels how it is turned, such as a `PlayStation` one.
    MotionController,
    /// Music that lumap can hear.
    Music,
    /// A phone on the phone remote.
    Phone,
}

impl Need {
    /// Every need.
    pub const ALL: [Self; 6] = [
        Self::Camera,
        Self::Scan,
        Self::Controller,
        Self::MotionController,
        Self::Music,
        Self::Phone,
    ];

    /// The thing itself, to follow "Needs" or "Works with".
    #[must_use]
    pub const fn thing(self) -> &'static str {
        match self {
            Self::Camera => "a camera",
            Self::Scan => "a scan of the room",
            Self::Controller => "a controller",
            Self::MotionController => "a controller with motion",
            Self::Music => "music",
            Self::Phone => "a phone",
        }
    }
}

/// The plain lights with a soft edge, beside White.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum SolidLight {
    /// Soft amber.
    WarmAmber,
    /// The colour of a candle.
    CandleGlow,
    /// White like the day's.
    Daylight,
}

impl SolidLight {
    /// Every one, in shelf order.
    pub const ALL: [Self; 3] = [Self::WarmAmber, Self::CandleGlow, Self::Daylight];
}

/// The films that come with lumap: file name in `assets/library/`, name and line.
const FILMS: [(&str, &str, &str); 8] = [
    (
        "blender_aurora_portal.mp4",
        "Aurora Portal",
        "A knotted ring with cyan, magenta and violet light going round it.",
    ),
    (
        "blender_kintsugi_sunburst.mp4",
        "Kintsugi Sunburst",
        "Black plates open on seams of gold over a glowing core.",
    ),
    (
        "blender_neon_viper_portal.mp4",
        "Neon Viper Portal",
        "A twisting green tunnel lined with dark spheres.",
    ),
    (
        "blender_chrome_disco_hall.mp4",
        "Chrome Disco Hall",
        "A mirror ball catches gold, rose and cyan beams.",
    ),
    (
        "blender_equalizer_towers.mp4",
        "Equalizer Towers",
        "Dark metal columns with glowing cyan and coral tops.",
    ),
    (
        "blender_vinyl_hypnosis.mp4",
        "Vinyl Hypnosis",
        "A tilted record turns with gold and cyan rings in its grooves.",
    ),
    (
        "blender_crystal_prism_orb.mp4",
        "Crystal Prism Orb",
        "A crystal ball spins inside a wire cage and a red ring.",
    ),
    (
        "blender_laser_grid_horizon.mp4",
        "Laser Grid Horizon",
        "A floor of laser lines rolls towards you under neon arches.",
    ),
];

/// The clocks, in shelf order.
const CLOCKS: [ClockFace; 8] = [
    ClockFace::Pulse,
    ClockFace::Orbit,
    ClockFace::Analog,
    ClockFace::Digital,
    ClockFace::Word,
    ClockFace::SplitFlip,
    ClockFace::SolarHorizon,
    ClockFace::Bauhaus,
];

/// The test pictures, in shelf order.
const PATTERNS: [TestPattern; 4] = [
    TestPattern::Grid,
    TestPattern::Bars,
    TestPattern::Checker,
    TestPattern::Ramp,
];

/// One thing on the shelves.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Item {
    /// A built-in look, by its place in [`LOOKS`].
    Look(usize),
    /// The track that is playing.
    NowPlaying,
    /// The batteries and the Wi-Fi.
    DeviceStatus,
    /// A clock.
    Clock(ClockFace),
    /// Notifications going by on a band.
    Notifications,
    /// A glow for each notification.
    NoticeGlow,
    /// A room widget.
    Widget(WidgetKind),
    /// A room effect.
    RoomEffect(RoomEffect),
    /// Paint on the wall. By hand, its pen is `room/hand_pen.rs` in `lumap-session`.
    Paint(PaintInput),
    /// The wall takes the colour of a thing held in a ring of light.
    BorrowColour,
    /// Mote, the creature.
    Pet,
    /// A snow dome round a thing in the room.
    SnowDome,
    /// A 3D object.
    Illusion(IllusionShape),
    /// The live camera.
    Camera,
    /// A live window or display.
    Screen,
    /// A film that comes with lumap, by its file name in `assets/library/`.
    Film(&'static str),
    /// Warm white light.
    White,
    /// Light of another colour.
    SolidLight(SolidLight),
    /// The sunset at bedtime.
    LastLight,
    /// A glow from behind a thing.
    HiddenStrip,
    /// A test picture.
    Pattern(TestPattern),
    /// A built-in game.
    Game(GameKind),
}

/// Everything on the shelves, kind by kind in the order of [`Kind::ALL`].
#[must_use]
pub fn all() -> &'static [Item] {
    static ITEMS: OnceLock<Vec<Item>> = OnceLock::new();
    ITEMS.get_or_init(|| {
        let mut items: Vec<Item> = (0..LOOKS.len()).map(Item::Look).collect();
        items.extend([Item::NowPlaying, Item::DeviceStatus]);
        items.extend(CLOCKS.map(Item::Clock));
        items.extend([Item::Notifications, Item::NoticeGlow]);
        items.extend(WidgetKind::ALL.map(Item::Widget));
        items.extend(RoomEffect::ALL.map(Item::RoomEffect));
        items.extend(PaintInput::ALL.map(Item::Paint));
        items.push(Item::BorrowColour);
        items.extend([Item::Pet, Item::SnowDome]);
        items.extend(IllusionShape::ALL.map(Item::Illusion));
        items.extend([Item::Camera, Item::Screen]);
        items.extend(FILMS.map(|(file, _, _)| Item::Film(file)));
        items.push(Item::White);
        items.extend(SolidLight::ALL.map(Item::SolidLight));
        items.extend([Item::LastLight, Item::HiddenStrip]);
        items.extend(PATTERNS.map(Item::Pattern));
        items.extend(GameKind::ALL.map(Item::Game));
        items
    })
}

/// The things of one kind, in shelf order.
pub fn of(kind: Kind) -> impl Iterator<Item = Item> {
    all()
        .iter()
        .copied()
        .filter(move |item| item.kind() == kind)
}

impl Item {
    /// The one kind it is.
    #[must_use]
    pub const fn kind(self) -> Kind {
        match self {
            Self::Look(_) => Kind::Look,
            Self::NowPlaying
            | Self::DeviceStatus
            | Self::Clock(_)
            | Self::Notifications
            | Self::NoticeGlow
            | Self::Widget(_) => Kind::Widget,
            Self::RoomEffect(_) => Kind::RoomEffect,
            Self::Paint(_) | Self::BorrowColour => Kind::WallApp,
            Self::Pet | Self::SnowDome | Self::Illusion(_) => Kind::Creature,
            Self::Camera | Self::Screen | Self::Film(_) => Kind::Media,
            Self::White | Self::SolidLight(_) | Self::LastLight | Self::HiddenStrip => Kind::Light,
            Self::Pattern(_) => Kind::SetUp,
            Self::Game(_) => Kind::Game,
        }
    }

    /// Its name, as its tile says it. Empty for a look or a film that is not on the shelves.
    #[must_use]
    pub fn name(self) -> &'static str {
        self.words().0
    }

    /// One plain line about it.
    #[must_use]
    pub fn line(self) -> &'static str {
        self.words().1
    }

    /// Its name and its line.
    fn words(self) -> (&'static str, &'static str) {
        match self {
            Self::Look(i) => LOOKS.get(i).map_or(("", ""), |l| (l.name, l.blurb)),
            Self::NowPlaying => (
                "Now playing",
                "The track playing on your laptop, how it sounds, and how loud it is.",
            ),
            Self::DeviceStatus => (
                "Battery & Wi-Fi",
                "Your laptop's battery and Wi-Fi, and your linked phone's battery.",
            ),
            Self::Clock(face) => clock_words(face),
            Self::Notifications => (
                "Notifications banner",
                "Your computer's notifications go by on a dark band, with photos if you like.",
            ),
            Self::NoticeGlow => (
                "Notifications glow",
                "A soft glow that swells when a notification arrives.",
            ),
            Self::Widget(kind) => (kind.label(), kind.description()),
            Self::RoomEffect(effect) => (effect.label(), effect.blurb()),
            Self::Paint(input) => paint_words(input),
            Self::BorrowColour => (
                "Borrow a Colour",
                "Hold something with a colour in the ring of light, and the wall takes its colour.",
            ),
            Self::Pet => ("Mote Pet", "A little creature that lives on your wall."),
            Self::SnowDome => (
                "Dome over Your Mug",
                "A glass snow dome of light around a thing in your room.",
            ),
            Self::Illusion(shape) => (
                shape.label(),
                "A 3D object that looks right from where you sit.",
            ),
            Self::Camera => ("Camera", "What your camera sees, live."),
            Self::Screen => (
                "Screen or window",
                "Show a window or display live on a surface.",
            ),
            Self::Film(file) => FILMS
                .iter()
                .find(|(f, _, _)| *f == file)
                .map_or(("", ""), |&(_, name, line)| (name, line)),
            Self::White => ("White", "Warm white light with a soft edge."),
            Self::SolidLight(light) => light_words(light),
            Self::LastLight => (
                "Last Light",
                "A sunset to fall asleep by: it goes down at bedtime and rests last on your shelves.",
            ),
            Self::HiddenStrip => (
                "Hidden Strip Lights",
                "A soft glow from behind a shelf or a picture.",
            ),
            Self::Pattern(pattern) => pattern_words(pattern),
            Self::Game(kind) => (kind.title(), kind.blurb()),
        }
    }

    /// What it cannot do without: with one of these missing, nothing of it shows on the wall or
    /// it cannot be used.
    #[must_use]
    pub const fn needs(self) -> &'static [Need] {
        match self {
            // Room wonders that need real room structure from a scan to draw.
            Self::RoomEffect(
                RoomEffect::Blueprint
                | RoomEffect::Frost
                | RoomEffect::Lanterns
                | RoomEffect::Peekaboo
                | RoomEffect::Cobwebs
                | RoomEffect::FadeTheRoom,
            ) => &[Need::Scan],
            // For paint with light, the scan says where on the wall the camera sees the torch.
            Self::Paint(PaintInput::Light) => &[Need::Camera, Need::Scan],
            // A webcam facing the person who draws needs no scan.
            Self::Paint(PaintInput::Hand) | Self::Camera => &[Need::Camera],
            Self::Paint(PaintInput::Controller) => &[Need::MotionController],
            _ => &[],
        }
    }

    /// What it works without but does more with.
    #[must_use]
    pub fn better_with(self) -> Vec<Need> {
        let more = match self {
            Self::Look(i) if LOOKS.get(i).is_some_and(|l| l.audio_reactive) => vec![Need::Music],
            Self::NowPlaying | Self::Widget(WidgetKind::AudioScope | WidgetKind::KineticType) => {
                vec![Need::Music]
            }
            Self::Widget(WidgetKind::MessageBoard) => vec![Need::Phone],
            Self::RoomEffect(effect) => [
                (effect.watches_camera(true), Need::Camera),
                (!effect.scan_tags().is_empty(), Need::Scan),
                (effect.uses_controller(), Need::Controller),
                (effect.uses_audio(), Need::Music),
            ]
            .into_iter()
            .filter_map(|(yes, need)| yes.then_some(need))
            .collect(),
            // Without a camera a colour is matched on the phone, or picked.
            Self::BorrowColour => vec![Need::Camera, Need::Phone],
            Self::Game(GameKind::BeatCatch) => vec![Need::Controller, Need::Music],
            Self::SnowDome | Self::Game(_) => vec![Need::Controller],
            _ => Vec::new(),
        };
        let needed = self.needs();
        more.into_iter().filter(|n| !needed.contains(n)).collect()
    }
}

/// The name and the line of a clock.
const fn clock_words(face: ClockFace) -> (&'static str, &'static str) {
    match face {
        ClockFace::Pulse => (
            "Pulse clock",
            "Hours and minutes, with a slow pulse for the seconds.",
        ),
        ClockFace::Orbit => ("Orbit clock", "A ring of gold dots counts down the minute."),
        ClockFace::Analog => (
            "Clock with hands",
            "Lit clock hands, for a bowl, a door or a frame.",
        ),
        ClockFace::Digital => (
            "Clock with digits",
            "Clear digits that fit tall and wide surfaces.",
        ),
        ClockFace::Word => (
            "Word clock",
            "The time in lit words on a board of letters, to five minutes.",
        ),
        ClockFace::SplitFlip => (
            "Split flap clock",
            "Amber split-flap cards that flip at each minute, wide for a shelf.",
        ),
        ClockFace::SolarHorizon => (
            "Sun horizon clock",
            "The sun on today's path across the sky, with the time under it.",
        ),
        ClockFace::Bauhaus => (
            "Bauhaus clock",
            "A poster with a very large hour and a bar for the minutes.",
        ),
    }
}

/// The name and the line of a way to paint.
const fn paint_words(input: PaintInput) -> (&'static str, &'static str) {
    match input {
        PaintInput::Light => (
            "Paint with light",
            "Draw on the wall with a phone torch or a laser pointer.",
        ),
        PaintInput::Hand => (
            "Paint with your hand",
            "Pinch thumb and finger in front of the camera to draw on the wall.",
        ),
        PaintInput::Controller => (
            "Paint with a controller",
            "Point a controller at the wall and hold the trigger to draw.",
        ),
    }
}

/// The name and the line of a plain light.
const fn light_words(light: SolidLight) -> (&'static str, &'static str) {
    match light {
        SolidLight::WarmAmber => ("Warm amber", "Amber light with a soft edge."),
        SolidLight::CandleGlow => (
            "Candle glow",
            "Light the colour of a candle, with a wide soft edge.",
        ),
        SolidLight::Daylight => (
            "Daylight",
            "Clean white light like the day's, with a soft edge.",
        ),
    }
}

/// The name and the line of a test picture.
const fn pattern_words(pattern: TestPattern) -> (&'static str, &'static str) {
    match pattern {
        TestPattern::Grid => (
            "Grid",
            "Lines that show whether the picture is straight and sharp.",
        ),
        TestPattern::Bars => (
            "Colour bars",
            "Bars that show whether the colours are right.",
        ),
        TestPattern::Checker => (
            "Checker",
            "Squares that show whether the picture is sharp and even.",
        ),
        TestPattern::Ramp => (
            "Grey ramp",
            "Black to white, to see whether dark and bright parts still differ.",
        ),
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::HashSet;

    #[test]
    fn everything_built_in_is_on_the_shelves_once() {
        assert_eq!(of(Kind::Look).count(), LOOKS.len());
        for face in ClockFace::ALL {
            assert!(all().contains(&Item::Clock(face)), "{face:?}");
        }
        for (i, item) in all().iter().enumerate() {
            assert!(!all()[..i].contains(item), "{item:?} is listed twice");
        }
        let by_kind: Vec<Item> = Kind::ALL.into_iter().flat_map(of).collect();
        assert_eq!(by_kind, all(), "the list runs kind by kind");
    }

    #[test]
    fn wall_apps_are_paint_and_borrow_a_colour() {
        let names: Vec<&str> = of(Kind::WallApp).map(Item::name).collect();
        assert_eq!(
            names,
            [
                "Paint with light",
                "Paint with your hand",
                "Paint with a controller",
                "Borrow a Colour",
            ]
        );
    }

    #[test]
    fn every_kind_has_words_of_its_own_and_something_on_it() {
        let mut labels = HashSet::new();
        for kind in Kind::ALL {
            assert!(labels.insert(kind.label()), "{kind:?}");
            assert!(of(kind).next().is_some(), "{kind:?} is empty");
            for text in [kind.label(), kind.one(), kind.line()] {
                assert!(!text.is_empty() && text.is_ascii(), "{kind:?}: {text}");
            }
        }
    }

    #[test]
    fn every_name_is_ascii_and_no_two_things_share_one() {
        let mut names = HashSet::new();
        for item in all() {
            let name = item.name();
            assert!(!name.is_empty() && name.is_ascii(), "{item:?}: {name}");
            assert!(names.insert(name.to_ascii_lowercase()), "{name} twice");
            assert!(!item.line().is_empty(), "{name} says nothing");
        }
        assert_eq!(Item::Look(usize::MAX).name(), "");
        assert_eq!(Item::Film("nothing.mp4").line(), "");
    }

    #[test]
    fn what_a_thing_needs_is_not_also_what_it_is_better_with() {
        for item in all() {
            let better = item.better_with();
            assert!(!item.needs().iter().any(|n| better.contains(n)), "{item:?}");
        }
        assert_eq!(Item::Paint(PaintInput::Hand).needs(), [Need::Camera]);
        let borrow = Item::BorrowColour;
        assert!(borrow.needs().is_empty(), "a phone or a pick will do");
        assert_eq!(borrow.better_with(), [Need::Camera, Need::Phone]);
        let snow = Item::RoomEffect(RoomEffect::Snow);
        assert_eq!(
            snow.better_with(),
            [Need::Camera, Need::Scan, Need::Controller, Need::Music]
        );
        let things: HashSet<&str> = Need::ALL.into_iter().map(Need::thing).collect();
        assert_eq!(things.len(), Need::ALL.len());
    }

    #[test]
    fn every_film_on_the_shelves_is_in_the_folder() {
        let folder = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../assets/library");
        for (file, name, _) in FILMS {
            assert!(folder.join(file).is_file(), "{name}: {file}");
        }
    }
}
