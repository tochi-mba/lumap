//! What every built-in room game is to the editor: the [`RoomGame`] trait (a step with the
//! frame's input, a picture drawn over black onto the mapped surfaces, the sound and rumble it
//! asks for) and the picker's list of games, [`GameKind`].

use super::crowd::Choice;
use super::{
    ArcadeHud, ArcadeInput, ArcadeSfx, BeatCatch, CoolWall, Difficulty, EchoTheRoom, GameSound,
    JoinList, LightChase, MoteFetch, OwnGame, OwnPlay, PaintTheRoom, PassItOn, RoomBreaker,
};
use crate::game::{RumblePulse, StageKit};

/// A built-in game played on the room's mapped surfaces. The editor holds the running one as
/// a `Box<dyn RoomGame>`, steps it once a frame, draws it into the game source, and plays the
/// sound effects and rumble it asks for.
pub trait RoomGame: Send + std::fmt::Debug {
    /// Which game it is.
    fn kind(&self) -> GameKind;
    /// Plays `dt` seconds (held to a 20th of one) with this frame's `input`.
    fn step(&mut self, dt: f32, input: ArcadeInput);
    /// Starts it again from the beginning, on the same surfaces.
    fn restart(&mut self);
    /// Draws the game over pure black into `out` (`width * height * 4` RGBA bytes).
    fn render_rgba(&self, width: u32, height: u32, out: &mut [u8]);
    /// The size in pixels to draw it at: square pixels on the wall.
    fn frame_size(&self) -> (u32, u32);
    /// A number that changes whenever what [`Self::render_rgba`] draws may have.
    fn revision(&self) -> u64;
    /// How many times [`Self::step`] has run.
    fn steps(&self) -> u64;
    /// The score, the round and what the player is to be told, for the editor's card.
    fn hud(&self) -> ArcadeHud;
    /// Takes the rumble Player 1's controller is to feel.
    fn take_rumble(&mut self) -> Option<RumblePulse>;
    /// Takes the rumble Player 2's controller is to feel (none in a one-player game).
    fn take_second_rumble(&mut self) -> Option<RumblePulse> {
        self.take_player_rumble(1)
    }
    /// Takes the rumble the controller of `player` is to feel (0 is Player 1).
    fn take_player_rumble(&mut self, player: usize) -> Option<RumblePulse> {
        if player == 0 {
            self.take_rumble()
        } else {
            None
        }
    }
    /// Takes the sound effects to play.
    fn take_sounds(&mut self) -> Vec<GameSound>;
    /// Takes them without whose they are and where.
    fn take_sfx(&mut self) -> Vec<ArcadeSfx> {
        self.take_sounds().into_iter().map(|s| s.sfx).collect()
    }
    /// Plays at `difficulty` from now on (a change starts it again).
    fn set_difficulty(&mut self, difficulty: Difficulty);
    /// How hard it plays.
    fn difficulty(&self) -> Difficulty;
    /// Where the player is along the picture, 0 to 1: the score is written there.
    fn home_x(&self) -> f32;
    /// Where Player 1 is across the picture, 0 to 1: Room Breaker's paddle, Light Chase's
    /// cursor.
    fn paddle_x(&self) -> f32;
    /// The colour `player`'s light bar (0 is Player 1's) is to show while the game runs, when
    /// the game has something to say with it: the heat under them in Cool Wall.
    fn light(&self, _player: usize) -> Option<[u8; 3]> {
        None
    }
    /// What the player is to know about the surfaces it is played on, when they are not simply
    /// the room's: too few of them, or more than it can use.
    fn notice(&self) -> Option<String> {
        None
    }
    /// Two safe, rule-compliant choices the watching crowd may vote on over the next 10 seconds,
    /// or `None` while waiting, over, or when the game has nothing for the crowd.
    fn crowd_choice(&self) -> Option<[Choice; 2]> {
        None
    }
    /// Applies the crowd's winning choice (`0` or `1` from [`Self::crowd_choice`]). Invalid or
    /// stale choices are ignored so the crowd never breaks rules or picks a winner.
    fn apply_crowd_choice(&mut self, _choice: &Choice) {}
    /// Hears who is in, once a step, while the wall asks who plays ([`super::Join`]).
    fn meet(&mut self, _who: &JoinList) {}
    /// Starts with those who are in, without waiting for the others ([`super::Join`]).
    fn begin_now(&mut self) {}
    /// What somebody who knows the game would do now: it plays itself with this for the moving
    /// picture on its tile ([`super::Demo`]).
    fn would_do(&self) -> ArcadeInput {
        ArcadeInput::default()
    }
}

/// The built-in games the picker offers.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash)]
pub enum GameKind {
    /// Bricks on the walls, portals and a door to unlock.
    #[default]
    RoomBreaker,
    /// A light runs from surface to surface; catch it with your cursor, two pads race.
    LightChase,
    /// The surfaces flash in a growing sequence; play it back.
    EchoTheRoom,
    /// The surfaces heat up in turn; get to a cool one before the surge strikes.
    CoolWall,
    /// Flood the surfaces with your colour; after a minute the most wall wins.
    PaintTheRoom,
    /// Notes fall down the surfaces in time with the song; be there when they land.
    BeatCatch,
    /// One controller goes round, ticking; whoever holds it at the bang is out.
    PassItOn,
    /// Throw a ball of light onto the ledges; Mote runs and brings it back.
    MoteFetch,
    /// A game somebody made, kept with the show ([`OwnGame`]). It is none of [`Self::ALL`].
    OwnGame,
}

impl GameKind {
    /// Every game, in the picker's order.
    pub const ALL: [Self; 8] = [
        Self::RoomBreaker,
        Self::LightChase,
        Self::EchoTheRoom,
        Self::CoolWall,
        Self::PaintTheRoom,
        Self::BeatCatch,
        Self::PassItOn,
        Self::MoteFetch,
    ];

    /// The games in which everybody has a score of their own, so a round of them has a first, a
    /// second and a third.
    pub const RACES: [Self; 4] = [
        Self::LightChase,
        Self::CoolWall,
        Self::PaintTheRoom,
        Self::BeatCatch,
    ];

    /// The name a command or OSC uses (`room_breaker`, `light_chase`).
    #[must_use]
    pub const fn name(self) -> &'static str {
        match self {
            Self::RoomBreaker => "room_breaker",
            Self::LightChase => "light_chase",
            Self::EchoTheRoom => "echo_the_room",
            Self::CoolWall => "cool_wall",
            Self::PaintTheRoom => "paint_the_room",
            Self::BeatCatch => "beat_catch",
            Self::PassItOn => "pass_it_on",
            Self::MoteFetch => "mote_fetch",
            Self::OwnGame => "own_game",
        }
    }

    /// The name people read.
    #[must_use]
    pub const fn title(self) -> &'static str {
        match self {
            Self::RoomBreaker => "Room Breaker",
            Self::LightChase => "Light Chase",
            Self::EchoTheRoom => "Echo the Room",
            Self::CoolWall => "Cool Wall",
            Self::PaintTheRoom => "Paint the Room",
            Self::BeatCatch => "Beat Catch",
            Self::PassItOn => "Pass it on",
            Self::MoteFetch => "Mote Fetch",
            Self::OwnGame => "Your own game",
        }
    }

    /// What it is, in a line, for the launcher's tile.
    #[must_use]
    pub const fn blurb(self) -> &'static str {
        match self {
            Self::RoomBreaker => "Bricks on your walls, warp portals, a door to unlock.",
            Self::LightChase => {
                "A light runs across your surfaces: catch it. The pad buzzes as you close in; \
                 others race you with a pad each."
            }
            Self::EchoTheRoom => {
                "Your surfaces flash in a growing sequence, each with its own note: play it back."
            }
            Self::CoolWall => {
                "Your surfaces heat up from amber to red: stand on a cool one when the surge \
                 strikes. With others, the last one standing wins."
            }
            Self::PaintTheRoom => {
                "Your brush floods the surface it is on: hold the most wall after a minute, \
                 against the computer or the others."
            }
            Self::BeatCatch => {
                "Notes fall down your surfaces in time with the song: be under them when they \
                 land, press on the beat for double."
            }
            Self::PassItOn => {
                "One controller goes round and ticks faster and faster: whoever holds it at the \
                 bang is out."
            }
            Self::MoteFetch => {
                "Throw a ball of light onto the tops of your surfaces: Mote runs along the \
                 ledges and brings it back."
            }
            Self::OwnGame => "The game you wrote.",
        }
    }

    /// How it is played, for the status line when it starts.
    #[must_use]
    pub const fn how_to_play(self) -> &'static str {
        match self {
            Self::RoomBreaker => "Space to launch, A/D or Arrows to steer",
            Self::LightChase => "Space to start, Arrows, WASD or the stick to chase the light",
            Self::EchoTheRoom => {
                "Space to start, watch the flashes, then go to each surface in order and press \
                 Space or Cross"
            }
            Self::CoolWall => {
                "Space to start, then Arrows, WASD or the stick to a surface that stays cool"
            }
            Self::PaintTheRoom => {
                "Space to start, then Arrows, WASD or the stick: stay on a surface and your \
                 paint spreads"
            }
            Self::BeatCatch => {
                "Space to start, A/D, Left and Right or the stick to get under the notes, Space \
                 or Cross on the beat for double"
            }
            Self::PassItOn => {
                "Left and Right for how many you are, Space to start, then whoever is handed the \
                 controller presses Space or Cross to take it"
            }
            Self::MoteFetch => {
                "Arrows, WASD or the stick to aim, Space or Cross to throw so the ball lands on \
                 top of a surface"
            }
            Self::OwnGame => "Space to start, then Arrows, WASD or the stick",
        }
    }

    /// The game called `text`: its name or its title, any case, spaces or dashes for the
    /// underscore.
    #[must_use]
    pub fn parse(text: &str) -> Option<Self> {
        let t = text.trim().to_ascii_lowercase().replace([' ', '-'], "_");
        Self::ALL.into_iter().find(|k| k.name() == t)
    }

    /// A new game of this kind on the surfaces in `kit`, at `difficulty`.
    #[must_use]
    pub fn build(self, kit: &StageKit, difficulty: Difficulty) -> Box<dyn RoomGame> {
        match self {
            Self::RoomBreaker => {
                Box::new(RoomBreaker::from_stage_kit(kit).with_difficulty(difficulty))
            }
            Self::LightChase => {
                Box::new(LightChase::from_stage_kit(kit).with_difficulty(difficulty))
            }
            Self::EchoTheRoom => at(EchoTheRoom::from_stage_kit(kit), difficulty),
            Self::CoolWall => at(CoolWall::from_stage_kit(kit), difficulty),
            Self::PaintTheRoom => at(PaintTheRoom::from_stage_kit(kit), difficulty),
            Self::BeatCatch => at(BeatCatch::from_stage_kit(kit), difficulty),
            Self::PassItOn => at(PassItOn::from_stage_kit(kit), difficulty),
            Self::MoteFetch => at(MoteFetch::from_stage_kit(kit), difficulty),
            Self::OwnGame => at(OwnPlay::new(kit, &OwnGame::default()), difficulty),
        }
    }
}

/// Pointing at `at` and doing nothing else.
pub(super) fn pointing(at: [f32; 2]) -> ArcadeInput {
    ArcadeInput {
        pointer_x: Some(at[0]),
        pointer_y: Some(at[1]),
        ..ArcadeInput::default()
    }
}

/// `game` at `difficulty`, boxed.
fn at<G: RoomGame + 'static>(mut game: G, difficulty: Difficulty) -> Box<dyn RoomGame> {
    game.set_difficulty(difficulty);
    Box::new(game)
}

impl RoomGame for RoomBreaker {
    fn would_do(&self) -> ArcadeInput {
        // Under the ball that comes down first, and not always with the middle of the paddle.
        let coming = self.balls.iter().filter(|b| b.vy > 0.0 || b.stuck);
        let ball = coming.max_by(|a, b| a.y.total_cmp(&b.y));
        let aside = 0.35 * self.paddle_w * (1.3 * self.clock).sin();
        let mut input = pointing([ball.map_or(self.paddle_x, |b| b.x + aside), 0.9]);
        input.launch = self.game_over || self.balls.iter().any(|b| b.stuck);
        input
    }
    fn kind(&self) -> GameKind {
        GameKind::RoomBreaker
    }
    fn step(&mut self, dt: f32, input: ArcadeInput) {
        RoomBreaker::step(self, dt, input);
    }
    fn restart(&mut self) {
        RoomBreaker::restart(self);
    }
    fn render_rgba(&self, width: u32, height: u32, out: &mut [u8]) {
        RoomBreaker::render_rgba(self, width, height, out);
    }
    fn frame_size(&self) -> (u32, u32) {
        RoomBreaker::frame_size(self)
    }
    fn revision(&self) -> u64 {
        RoomBreaker::revision(self)
    }
    fn steps(&self) -> u64 {
        RoomBreaker::steps(self)
    }
    fn hud(&self) -> ArcadeHud {
        RoomBreaker::hud(self)
    }
    fn take_rumble(&mut self) -> Option<RumblePulse> {
        RoomBreaker::take_rumble(self)
    }
    fn take_sounds(&mut self) -> Vec<GameSound> {
        RoomBreaker::take_sounds(self)
    }
    fn set_difficulty(&mut self, difficulty: Difficulty) {
        RoomBreaker::set_difficulty(self, difficulty);
    }
    fn difficulty(&self) -> Difficulty {
        RoomBreaker::difficulty(self)
    }
    fn home_x(&self) -> f32 {
        RoomBreaker::home_x(self)
    }
    fn paddle_x(&self) -> f32 {
        RoomBreaker::paddle_x(self)
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::game::build_stage_kit;
    use crate::project::demo_project;

    #[test]
    fn games_are_named_parsed_and_described() {
        for kind in GameKind::ALL {
            assert_eq!(GameKind::parse(kind.name()), Some(kind));
            assert_eq!(GameKind::parse(kind.title()), Some(kind));
            assert!(!kind.blurb().is_empty() && !kind.how_to_play().is_empty());
            assert_eq!(kind.play_label(), format!("Play {}", kind.title()));
            assert!(!kind.launch_label().is_empty());
            assert!(kind.players().starts_with('1'));
        }
        assert_eq!(GameKind::parse(" LIGHT-chase "), Some(GameKind::LightChase));
        assert_eq!(GameKind::parse("pong"), None);
        assert_eq!(GameKind::default(), GameKind::RoomBreaker);
    }

    #[test]
    fn every_game_plays_behind_the_trait() {
        let kit = build_stage_kit(&demo_project());
        for kind in GameKind::ALL {
            let mut game = kind.build(&kit, Difficulty::Arcade);
            assert_eq!(game.kind(), kind);
            assert_eq!(game.hud().game, kind);
            assert_eq!(game.difficulty(), Difficulty::Arcade);
            let before = game.revision();
            game.step(
                0.02,
                ArcadeInput {
                    launch: true,
                    right: true,
                    ..ArcadeInput::default()
                },
            );
            assert_eq!(game.steps(), 1);
            assert!(game.revision() > before);
            let (w, h) = game.frame_size();
            assert!(w > 0 && h == 540);
            let mut buf = vec![7u8; (w * h * 4) as usize];
            game.render_rgba(w, h, &mut buf);
            assert_eq!(&buf[0..4], &[0, 0, 0, 255], "{kind:?} draws over black");
            let hud = game.hud();
            assert!(hud.line().starts_with(&hud.headline()));
            for (waiting_launch, game_over, door_unlocked) in [
                (true, false, false),
                (false, true, false),
                (false, false, true),
                (false, false, false),
            ] {
                let told = ArcadeHud {
                    waiting_launch,
                    game_over,
                    door_unlocked,
                    rival_score: Some(3),
                    ..hud
                };
                assert!(!told.prompt().is_empty() && !told.headline().is_empty());
                assert!(!told.details().is_empty() && !told.line().is_empty());
            }
            assert!((0.0..=1.0).contains(&game.home_x()));
            assert!((0.0..=1.0).contains(&game.paddle_x()));
            let _ = game.take_rumble();
            let _ = game.take_sfx();
            game.set_difficulty(Difficulty::Chill);
            assert_eq!(game.difficulty(), Difficulty::Chill);
            game.restart();
            assert!(game.hud().waiting_launch, "{kind:?} waits for Launch again");
            assert!(!game.hud().game_over);
        }
        let mut breaker = GameKind::RoomBreaker.build(&kit, Difficulty::Normal);
        assert_eq!(breaker.take_second_rumble(), None, "one player");
        assert_eq!(breaker.hud().seconds_left, None);
        assert_eq!(breaker.crowd_choice(), None);
    }

    #[test]
    fn crowd_choices_are_offered_while_running_and_safe_behind_trait() {
        let kit = build_stage_kit(&demo_project());
        for kind in [
            GameKind::CoolWall,
            GameKind::BeatCatch,
            GameKind::LightChase,
        ] {
            let mut game = kind.build(&kit, Difficulty::Normal);
            assert_eq!(
                game.crowd_choice(),
                None,
                "{kind:?} offers none while ready"
            );
            game.step(
                0.02,
                ArcadeInput {
                    launch: true,
                    ..ArcadeInput::default()
                },
            );
            let Some(choices) = game.crowd_choice() else {
                panic!("active game offers 2 choices");
            };
            assert_ne!(choices[0].id, choices[1].id);
            game.apply_crowd_choice(&choices[0]);
            game.apply_crowd_choice(&Choice::new("bogus:invalid", "Nope"));
        }
    }
}
