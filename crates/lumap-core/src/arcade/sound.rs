//! What a game asks to be heard: [`GameSound`], an effect with whose it is and where on the
//! picture it happened; and the quiet [`Pulse`] under a round, which quickens as the end comes
//! near.

use super::{ArcadeHud, ArcadeSfx, GameKind};

/// How long before the end of a round the pulse begins to quicken, in seconds.
const NEAR: f32 = 20.0;
/// Beats a minute of the pulse far from the end.
const CALM: f32 = 66.0;
/// How many more it has at the very end.
const HURRY: f32 = 74.0;

/// An effect to play.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct GameSound {
    /// Which effect.
    pub sfx: ArcadeSfx,
    /// Whose it is (0 is Player 1), when it is somebody's: each player has a voice of their
    /// own.
    pub player: Option<usize>,
    /// Where on the games' picture it happened, 0 to 1 across and down.
    pub at: Option<[f32; 2]>,
    /// How loud, 0 to 1, under the effects' own volume.
    pub loud: f32,
}

impl From<ArcadeSfx> for GameSound {
    fn from(sfx: ArcadeSfx) -> Self {
        Self {
            sfx,
            player: None,
            at: None,
            loud: 1.0,
        }
    }
}

impl ArcadeSfx {
    /// The effect as `player`'s (0 is Player 1).
    #[must_use]
    pub fn by(self, player: usize) -> GameSound {
        GameSound {
            player: Some(player),
            ..self.into()
        }
    }

    /// The effect at a place on the picture.
    #[must_use]
    pub fn at(self, at: [f32; 2]) -> GameSound {
        GameSound::from(self).at(at)
    }

    /// Whether it is a big moment, for which the music makes room.
    #[must_use]
    pub const fn is_big(self) -> bool {
        matches!(self, Self::WaveClear | Self::DoorBreach | Self::Winner)
    }
}

impl GameSound {
    /// The same sound at a place on the picture.
    #[must_use]
    pub fn at(self, at: [f32; 2]) -> Self {
        Self {
            at: Some(at),
            ..self
        }
    }
}

/// How near the end of the round is, 0 to 1, or nothing for a game without a pulse: in Echo the
/// Room and Beat Catch the notes are the game, Mote Fetch has no end, Pass it on ticks by
/// itself, and in a game of one's own every new light ticks.
fn urgency(hud: &ArcadeHud) -> Option<f32> {
    if hud.waiting_launch || hud.game_over {
        return None;
    }
    match hud.game {
        GameKind::EchoTheRoom
        | GameKind::BeatCatch
        | GameKind::PassItOn
        | GameKind::MoteFetch
        | GameKind::OwnGame => None,
        GameKind::RoomBreaker | GameKind::CoolWall => Some(if hud.lives <= 1 { 0.6 } else { 0.0 }),
        GameKind::LightChase | GameKind::PaintTheRoom => {
            let left = hud.seconds_left.map_or(NEAR, |s| s as f32);
            Some((1.0 - left / NEAR).clamp(0.0, 1.0))
        }
    }
}

/// The pulse under a round.
#[derive(Debug, Clone, Copy, Default)]
pub(super) struct Pulse {
    /// Seconds until the next beat.
    next: f32,
}

impl Pulse {
    /// `dt` seconds of a round that stands as `hud` says: a beat, when one is due.
    pub(super) fn step(&mut self, dt: f32, hud: &ArcadeHud) -> Option<GameSound> {
        let Some(near) = urgency(hud) else {
            *self = Self::default();
            return None;
        };
        self.next -= dt;
        if self.next > 0.0 {
            return None;
        }
        self.next = 60.0 / (CALM + HURRY * near);
        Some(GameSound {
            loud: 0.35 + 0.45 * near,
            ..ArcadeSfx::Pulse.into()
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// How many beats ten seconds have, and how loud the last is.
    fn beats(hud: &ArcadeHud) -> (usize, f32) {
        let mut pulse = Pulse::default();
        let heard: Vec<_> = (0..200).filter_map(|_| pulse.step(0.05, hud)).collect();
        (heard.len(), heard.last().map_or(0.0, |s| s.loud))
    }

    fn running(game: GameKind) -> ArcadeHud {
        ArcadeHud {
            waiting_launch: false,
            game_over: false,
            ..ArcadeHud::of(game)
        }
    }

    #[test]
    fn the_pulse_quickens_and_grows_towards_the_end() {
        let at = |seconds_left| {
            beats(&ArcadeHud {
                seconds_left: Some(seconds_left),
                ..running(GameKind::LightChase)
            })
        };
        let (calm, soft) = at(45);
        let (quick, loud) = at(3);
        assert!((10..=12).contains(&calm), "{calm}");
        assert!(quick > calm + 5 && loud > soft, "{quick} {loud}");
        let lives = |lives| {
            beats(&ArcadeHud {
                lives,
                ..running(GameKind::CoolWall)
            })
            .0
        };
        assert!(lives(1) > lives(3));
    }

    #[test]
    fn there_is_no_pulse_before_after_or_where_notes_are_the_game() {
        for game in [
            GameKind::EchoTheRoom,
            GameKind::BeatCatch,
            GameKind::PassItOn,
            GameKind::MoteFetch,
        ] {
            assert_eq!(beats(&running(game)).0, 0, "{game:?}");
        }
        let mut hud = running(GameKind::PaintTheRoom);
        hud.waiting_launch = true;
        assert_eq!(beats(&hud).0, 0);
        (hud.waiting_launch, hud.game_over) = (false, true);
        assert_eq!(beats(&hud).0, 0);
    }

    #[test]
    fn a_sound_says_whose_it_is_and_where() {
        let s = ArcadeSfx::PowerUp.by(2).at([0.25, 0.5]);
        assert_eq!((s.sfx, s.player), (ArcadeSfx::PowerUp, Some(2)));
        assert_eq!(s.at, Some([0.25, 0.5]));
        assert_eq!(ArcadeSfx::Tick.at([0.0, 0.0]).player, None);
        assert!(ArcadeSfx::Winner.is_big() && !ArcadeSfx::Tick.is_big());
    }
}
