//! Types, sound events, and internal entities for Room Breaker.

/// Semantic arcade sound events emitted by [`super::RoomBreaker::step`] and drained via
/// [`super::RoomBreaker::take_sounds`].
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ArcadeSfx {
    /// Ball bounced cleanly off the paddle (or cracked a multi-hit brick).
    PaddleBounce,
    /// Brick shattered.
    BrickBreak,
    /// Ball warped through a linked room portal.
    PortalWarp,
    /// Final brick cleared while a Boss Vault Door is present.
    DoorUnlock,
    /// Ball entered an unlocked Boss Vault Door.
    DoorBreach,
    /// Wave cleared.
    WaveClear,
    /// Ball fell below the bottom edge.
    LifeLost,
    /// Player caught a falling power capsule.
    PowerUp,
    /// A beat of Beat Catch's own, when no song gives one.
    Tick,
    /// A quiet beat under a round, quicker towards its end.
    Pulse,
    /// Three notes as a round starts.
    Start,
    /// The winner's tune, after the sound of the end.
    Winner,
    /// The lowest of the six notes Echo the Room's surfaces sound; each one higher after it.
    Echo1,
    /// The second note.
    Echo2,
    /// The third note.
    Echo3,
    /// The fourth note.
    Echo4,
    /// The fifth note.
    Echo5,
    /// The highest note.
    Echo6,
}

impl ArcadeSfx {
    /// The six notes, lowest first.
    pub const ECHO: [Self; 6] = [
        Self::Echo1,
        Self::Echo2,
        Self::Echo3,
        Self::Echo4,
        Self::Echo5,
        Self::Echo6,
    ];

    /// All sound effect variants in stable order.
    pub const ALL: [Self; 18] = [
        Self::PaddleBounce,
        Self::BrickBreak,
        Self::PortalWarp,
        Self::DoorUnlock,
        Self::DoorBreach,
        Self::WaveClear,
        Self::LifeLost,
        Self::PowerUp,
        Self::Tick,
        Self::Pulse,
        Self::Start,
        Self::Winner,
        Self::Echo1,
        Self::Echo2,
        Self::Echo3,
        Self::Echo4,
        Self::Echo5,
        Self::Echo6,
    ];

    /// Converts this effect into a [`super::GameSound`] placed optionally at `[x, y]` (`0..=1`).
    #[must_use]
    pub fn with_place(self, place: Option<[f64; 2]>) -> super::GameSound {
        super::GameSound {
            at: place.map(|[x, y]| [x as f32, y as f32]),
            ..self.into()
        }
    }

    /// Converts this effect into a [`super::GameSound`] at normalised wall position `x` (`0..=1`).
    #[must_use]
    pub fn at_x(self, x: f64) -> super::GameSound {
        self.with_place(Some([x, 0.5]))
    }
}

/// An [`ArcadeSfx`] paired with an optional `[x, y]` normalised wall position (`0..=1`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct PlacedSfx {
    /// Which sound effect to trigger.
    pub sfx: ArcadeSfx,
    /// Optional normalised `[x, y]` position on the wall (`0..=1`), or `None` for centred.
    pub place: Option<[f64; 2]>,
}

impl PlacedSfx {
    /// Creates a placed SFX event with an optional wall coordinate `[x, y]`.
    #[must_use]
    pub const fn new(sfx: ArcadeSfx, place: Option<[f64; 2]>) -> Self {
        Self { sfx, place }
    }

    /// Creates a placed SFX event at normalised wall `x` (`0..=1`).
    #[must_use]
    pub const fn at_x(sfx: ArcadeSfx, x: f64) -> Self {
        Self {
            sfx,
            place: Some([x, 0.5]),
        }
    }
}

impl From<ArcadeSfx> for PlacedSfx {
    fn from(sfx: ArcadeSfx) -> Self {
        Self { sfx, place: None }
    }
}

impl From<PlacedSfx> for super::GameSound {
    fn from(event: PlacedSfx) -> Self {
        event.sfx.with_place(event.place)
    }
}

/// Per-frame player controls passed to [`super::RoomBreaker::step`].
#[derive(Debug, Clone, Copy, Default, PartialEq)]
#[allow(clippy::struct_excessive_bools)]
pub struct ArcadeInput {
    /// Move paddle left (`A`, `ArrowLeft`, or D-pad Left).
    pub left: bool,
    /// Move paddle right (`D`, `ArrowRight`, or D-pad Right).
    pub right: bool,
    /// Analog left-stick steering in `-1.0..=1.0` (`DS4Windows` / `XInput`).
    pub axis_x: f32,
    /// Launch ball from paddle (`Space` or Cross / A).
    pub launch: bool,
    /// Restart (`R` or Options / Start).
    pub restart: bool,
    /// Optional normalised pointer X (`0..=1`) from DS4 touchpad or camera tracking.
    pub pointer_x: Option<f32>,
    /// Move up (`W`, `ArrowUp`, or D-pad Up): games with a cursor that goes anywhere on the
    /// wall (Room Breaker's paddle only goes across).
    pub up: bool,
    /// Move down (`S`, `ArrowDown`, or D-pad Down).
    pub down: bool,
    /// Analog left-stick Y in `-1.0..=1.0`, positive up (as the pad reports it).
    pub axis_y: f32,
    /// Optional normalised pointer Y (`0..=1`, down the picture) from the touchpad or the
    /// canvas.
    pub pointer_y: Option<f32>,
    /// Player 2's controller, when one sits in that seat and has been pressed since the game
    /// opened: one that is only switched on is not playing.
    pub player2: Option<PadAim>,
    /// The same for Player 3 to Player 8, each in the place of their seat.
    pub more: [Option<PadAim>; super::MAX_PLAYERS - 2],
    /// Where the beat of the song that is heard is, when lumap knows it.
    pub beat: Option<HeardBeat>,
    /// The games keep their own pulse to themselves: music plays, or nobody wants it.
    pub quiet: bool,
    /// What somebody last pressed something on, so that the wall names the right button.
    pub held: Held,
    /// Nobody plays as Player 1: those who joined have other places.
    pub first_out: bool,
}

/// What was last played with.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum Held {
    /// The keyboard or the mouse.
    #[default]
    Keys,
    /// A controller.
    Pad,
    /// The phone's game pad.
    Phone,
}

impl Held {
    /// `words` for the keyboard, with the buttons this has in their place.
    pub(super) fn words(self, words: &str) -> String {
        let [launch, again, choose] = match self {
            Self::Keys => return words.to_string(),
            Self::Pad => ["CROSS OR A", "CROSS OR A", "STICK"],
            Self::Phone => ["PRESS LAUNCH", "PRESS RESTART", "STEER"],
        };
        words
            .replace("PRESS SPACE", again)
            .replace("SPACE", launch)
            .replace("LEFT RIGHT", choose)
            .replace("PRESS LAUNCH TO LAUNCH", "PRESS LAUNCH")
    }
}

/// The beat of the song that is heard, at the moment of the step.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct HeardBeat {
    /// Seconds since the latest beat fell.
    pub since: f32,
    /// The tempo there, in beats a minute.
    pub bpm: f32,
    /// Which beat of its bar that was, 0 to 3.
    pub in_bar: u8,
}

/// One more player's controller for a step: where its stick points and whether its Cross / A
/// was just pressed.
#[derive(Debug, Clone, Copy, Default, PartialEq)]
pub struct PadAim {
    /// Left stick X in `-1.0..=1.0`, positive right (after the deadzone).
    pub axis_x: f32,
    /// Left stick Y in `-1.0..=1.0`, positive up (after the deadzone).
    pub axis_y: f32,
    /// Cross / A pressed since the last step.
    pub launch: bool,
}

/// Read-only HUD snapshot for the editor UI card and tests.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
#[allow(clippy::struct_excessive_bools)]
pub struct ArcadeHud {
    /// Current score.
    pub score: u32,
    /// Best score seen in this session.
    pub high_score: u32,
    /// Current wave (1-based).
    pub wave: u32,
    /// Remaining lives.
    pub lives: u32,
    /// Current hit streak multiplier.
    pub combo: u32,
    /// Alive bricks remaining in this wave.
    pub bricks_left: usize,
    /// True once all bricks are cleared and a Boss Door is ready to breach.
    pub door_unlocked: bool,
    /// True when all lives are lost.
    pub game_over: bool,
    /// True while a ball sits on the paddle waiting for Launch (in Light Chase: the round
    /// waits for Launch to start).
    pub waiting_launch: bool,
    /// Which game this is.
    pub game: super::GameKind,
    /// Player 2's score, when a second player is in the game.
    pub rival_score: Option<u32>,
    /// Everybody's score (for Cool Wall their lives), each in the place of their seat, when two
    /// or more play against each other.
    pub scores: [Option<u32>; super::MAX_PLAYERS],
    /// The rival is the computer, not a second player (Paint the Room played alone).
    pub against_computer: bool,
    /// Whole seconds left in a timed round (`None` for a game without a clock).
    pub seconds_left: Option<u32>,
    /// How the night stands, when the rounds add up.
    pub night: Option<super::NightHud>,
    /// Who is in so far, while the wall still asks who plays.
    pub joining: Option<super::JoinHud>,
}

impl ArcadeHud {
    /// `game` with nothing scored and nothing running, for a game to fill in what it counts.
    #[must_use]
    pub(crate) fn of(game: super::GameKind) -> Self {
        Self {
            score: 0,
            high_score: 0,
            wave: 0,
            lives: 0,
            combo: 0,
            bricks_left: 0,
            door_unlocked: false,
            game_over: false,
            waiting_launch: false,
            game,
            rival_score: None,
            scores: [None; super::MAX_PLAYERS],
            against_computer: false,
            seconds_left: None,
            night: None,
            joining: None,
        }
    }
}

#[derive(Debug, Clone)]
pub(crate) struct SurfaceZone {
    pub bounds: [f32; 4],
    pub corners: [[f32; 2]; 4],
    pub flash: f32,
}

impl SurfaceZone {
    /// A zone that is the upright box `bounds` (`[x, y, w, h]`).
    pub fn upright(bounds: [f32; 4]) -> Self {
        let [x, y, w, h] = bounds;
        Self {
            bounds,
            corners: [[x, y], [x + w, y], [x + w, y + h], [x, y + h]],
            flash: 0.0,
        }
    }

    /// The middle of the zone's box.
    pub fn centre(&self) -> [f32; 2] {
        [
            self.bounds[0] + self.bounds[2] * 0.5,
            self.bounds[1] + self.bounds[3] * 0.5,
        ]
    }
}

/// One brick: `quad` is its four corners on the stage, following its bank's perspective.
#[derive(Debug, Clone)]
pub(crate) struct Brick {
    pub quad: [[f32; 2]; 4],
    pub color: [u8; 3],
    pub hp: u8,
    pub alive: bool,
    pub bank_index: usize,
}

impl Brick {
    /// The middle of the brick: the mean of its corners, always inside it.
    pub fn centre(&self) -> [f32; 2] {
        let sum = self
            .quad
            .iter()
            .fold([0.0, 0.0], |s, c| [s[0] + c[0], s[1] + c[1]]);
        [sum[0] * 0.25, sum[1] * 0.25]
    }
}

/// A ball. Its place is in normalised stage coordinates; its speed is in stage heights a
/// second both ways, so it flies as fast across the wall as up it.
#[derive(Debug, Clone)]
pub(crate) struct Ball {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub stuck: bool,
    pub warp_cooldown: f32,
    pub trail: [(f32, f32); 6],
    pub trail_len: usize,
    /// Time flown since the trail's newest point was dropped.
    pub trail_clock: f32,
    /// How often it bounced on the room's ledges since the paddle had it.
    pub ledge_hits: u8,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum PowerKind {
    Wide,
    Multi,
    Slow,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct PowerCapsule {
    pub x: f32,
    pub y: f32,
    pub vy: f32,
    pub kind: PowerKind,
}

#[derive(Debug, Clone, Copy)]
pub(crate) struct Particle {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub life: f32,
    pub max_life: f32,
    pub color: [u8; 3],
}

#[cfg(test)]
mod tests {
    use super::Held;

    #[test]
    fn the_wall_names_the_buttons_of_what_is_held() {
        let how = "LEFT RIGHT TO CHOOSE - SPACE TO START";
        assert_eq!(Held::Keys.words(how), how);
        let pad = Held::Pad.words(how);
        assert_eq!(pad, "STICK TO CHOOSE - CROSS OR A TO START");
        assert_eq!(Held::Pad.words("TIE - PRESS SPACE"), "TIE - CROSS OR A");
        assert_eq!(Held::Phone.words("SPACE TO LAUNCH"), "PRESS LAUNCH");
        assert_eq!(
            Held::Phone.words("TIE - PRESS SPACE"),
            "TIE - PRESS RESTART"
        );
    }

    #[test]
    fn placed_sfx_preserves_optional_wall_coordinates() {
        let plain: super::super::GameSound = super::PlacedSfx::from(super::ArcadeSfx::Tick).into();
        assert_eq!(plain.at, None);

        let left: super::super::GameSound =
            super::PlacedSfx::at_x(super::ArcadeSfx::BrickBreak, 0.1).into();
        assert_eq!(left.sfx, super::ArcadeSfx::BrickBreak);
        assert_eq!(left.at, Some([0.1, 0.5]));

        let placed = super::ArcadeSfx::PaddleBounce.with_place(Some([0.85, 0.9]));
        assert_eq!(placed.at, Some([0.85, 0.9]));
    }
}
