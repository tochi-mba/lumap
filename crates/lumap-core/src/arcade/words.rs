//! What each game is called and what the player is told while it runs: the one place the
//! editor's card, the bar over the canvas, the phone remote and the command palette take their
//! words from.

use super::{ArcadeHud, GameKind, NightHud};

impl GameKind {
    /// The words on the button that starts it.
    #[must_use]
    pub const fn play_label(self) -> &'static str {
        match self {
            Self::RoomBreaker => "Play Room Breaker",
            Self::LightChase => "Play Light Chase",
            Self::EchoTheRoom => "Play Echo the Room",
            Self::CoolWall => "Play Cool Wall",
            Self::PaintTheRoom => "Play Paint the Room",
            Self::BeatCatch => "Play Beat Catch",
            Self::PassItOn => "Play Pass it on",
            Self::MoteFetch => "Play Mote Fetch",
            Self::OwnGame => "Play your own game",
        }
    }

    /// How many can play it, for the launcher's tile.
    #[must_use]
    pub const fn players(self) -> &'static str {
        match self {
            Self::RoomBreaker => "1 player",
            Self::EchoTheRoom => "1 to 8 players, as a relay",
            Self::PassItOn => "1 controller, 2 to 8 people",
            Self::MoteFetch => "1 to 8 players, in turn",
            _ => "1 to 8 players",
        }
    }

    /// The button shown while the game waits for Launch.
    #[must_use]
    pub const fn launch_label(self) -> &'static str {
        match self {
            Self::RoomBreaker => "Launch ball",
            Self::MoteFetch => "Throw the ball",
            _ => "Start round",
        }
    }

    /// Whether its cursor goes anywhere on the wall, not only across it: the phone then offers
    /// Up and Down too.
    #[must_use]
    pub const fn goes_up_and_down(self) -> bool {
        !matches!(self, Self::RoomBreaker | Self::BeatCatch | Self::PassItOn)
    }

    /// Whether the keys that go up (`W`, `ArrowUp`) launch as well: not where pressing means
    /// something and up is a way to go.
    #[must_use]
    pub const fn up_launches(self) -> bool {
        matches!(
            self,
            Self::RoomBreaker
                | Self::LightChase
                | Self::CoolWall
                | Self::PaintTheRoom
                | Self::BeatCatch
        )
    }

    /// Whether Launch does something while the game runs (choose, catch, throw), so a click on
    /// the canvas presses it and not only starts the round.
    #[must_use]
    pub const fn press_plays(self) -> bool {
        matches!(
            self,
            Self::EchoTheRoom | Self::BeatCatch | Self::PassItOn | Self::MoteFetch | Self::OwnGame
        )
    }
}

impl ArcadeHud {
    /// The score, as the game counts it.
    #[must_use]
    pub fn headline(&self) -> String {
        if self.scores.iter().flatten().count() > 1 {
            let unit = if self.game == GameKind::PaintTheRoom {
                "%"
            } else {
                ""
            };
            let each = self.scores.iter().enumerate();
            let each = each.filter_map(|(p, s)| s.map(|s| format!("P{} {s}{unit}", p + 1)));
            let all = each.collect::<Vec<_>>().join("  ");
            // The last one standing wins it, so the lives are what count.
            return if self.game == GameKind::CoolWall {
                format!("Lives {all}")
            } else {
                all
            };
        }
        match (self.game, self.rival_score) {
            (GameKind::RoomBreaker, _) | (GameKind::BeatCatch, None) => {
                format!("Score {}", self.score)
            }
            (
                GameKind::LightChase | GameKind::CoolWall | GameKind::BeatCatch | GameKind::OwnGame,
                Some(p2),
            ) => {
                format!("P1 {}  P2 {p2}", self.score)
            }
            (GameKind::LightChase, None) => format!("Caught {}", self.score),
            (GameKind::EchoTheRoom, _) => format!("Repeated {}", self.score),
            (GameKind::CoolWall, None) => format!("Survived {}", self.score),
            (GameKind::PaintTheRoom, p2) => {
                let rival = if self.against_computer {
                    "Painter"
                } else {
                    "P2"
                };
                format!("P1 {}%  {rival} {}%", self.score, p2.unwrap_or(0))
            }
            (GameKind::PassItOn, _) => format!("{} still in", self.lives),
            (GameKind::MoteFetch, _) => format!("Fetched {}", self.score),
            (GameKind::OwnGame, None) => format!("Points {}", self.score),
        }
    }

    /// What else there is to know: the clock, the lives, how long the sequence is.
    #[must_use]
    pub fn details(&self) -> Vec<String> {
        let mut all = self.of_the_round();
        if let Some(night) = &self.night {
            let each = night.points.iter().enumerate();
            let each = each.filter_map(|(p, n)| n.map(|n| format!("P{} {n}", p + 1)));
            let points = each.collect::<Vec<_>>().join("  ");
            all.push(format!("Round {}", night.round));
            if !points.is_empty() {
                all.push(format!("Points {points}"));
            }
        }
        all
    }

    fn of_the_round(&self) -> Vec<String> {
        if let Some(secs) = self.seconds_left {
            return vec![format!("{}:{:02} left", secs / 60, secs % 60)];
        }
        match self.game {
            GameKind::EchoTheRoom => vec![format!("Steps {}", self.wave)],
            GameKind::CoolWall if self.scores[0].is_some() => {
                vec![format!("Surge {}", self.wave)]
            }
            GameKind::CoolWall => vec![
                format!("Surge {}", self.wave),
                format!("Lives {}", self.lives),
            ],
            GameKind::PassItOn => vec![format!("Bangs {}", self.wave)],
            GameKind::MoteFetch => vec![format!("Best {}", self.high_score)],
            GameKind::OwnGame => vec![format!("Lives {}", self.lives)],
            _ => vec![
                format!("Wave {}", self.wave),
                format!("Lives {}", self.lives),
            ],
        }
    }

    /// What the player is to do next.
    #[must_use]
    pub const fn prompt(&self) -> &'static str {
        if self.joining.is_some() {
            return "Press any button on a controller to join: everybody holds Cross (A) to \
                    start, or press Start now";
        }
        if let Some(NightHud { next: Some(_), .. }) = self.night {
            return "Left and Right choose the next game, Space or Cross starts it";
        }
        match self.game {
            GameKind::RoomBreaker if self.game_over => "Game over - press Space or hold Restart",
            GameKind::RoomBreaker if self.waiting_launch => "Press Space to launch ball",
            GameKind::RoomBreaker if self.door_unlocked => "Door unlocked! Hit the door to advance",
            GameKind::RoomBreaker => "A/D, Arrows or the stick to steer",
            GameKind::LightChase | GameKind::PaintTheRoom | GameKind::BeatCatch
                if self.game_over =>
            {
                "Time! Press Space or hold Restart for another round"
            }
            GameKind::LightChase if self.waiting_launch => {
                "Press Space to start: any button on another pad joins the race, up to 8"
            }
            GameKind::LightChase => {
                "Arrows, WASD, the stick or the canvas move your ring · the pad buzzes as you \
                 close in"
            }
            GameKind::EchoTheRoom if self.game_over => {
                "Wrong surface: the right one blinks · press Space or hold Restart"
            }
            GameKind::EchoTheRoom if self.waiting_launch => "Press Space to see the first flash",
            GameKind::EchoTheRoom => {
                "Watch, then go to each surface in the same order and press Space or Cross"
            }
            GameKind::CoolWall if self.game_over => {
                "Out of lives! Press Space or hold Restart for another go"
            }
            GameKind::CoolWall if self.waiting_launch => {
                "Press Space to start: any button on another pad joins, up to 8"
            }
            GameKind::CoolWall => {
                "Get onto a surface that stays cool before the surge strikes: the bare wall is \
                 no refuge"
            }
            GameKind::PaintTheRoom if self.waiting_launch => {
                "Press Space to start: any button on another pad paints against you, up to 8, \
                 else the computer does"
            }
            GameKind::PaintTheRoom => {
                "Stay on a surface and your paint spreads over it, on top of theirs too: big \
                 ones count for more"
            }
            GameKind::BeatCatch if self.waiting_launch => {
                "Press Space to start: play a song lumap has listened to and the notes keep its \
                 beat"
            }
            GameKind::BeatCatch => {
                "Be under each note when it reaches the gold bar; press Space or Cross right \
                 then for double"
            }
            GameKind::PassItOn | GameKind::MoteFetch | GameKind::OwnGame if self.game_over => {
                "Press Space or hold Restart to play again"
            }
            GameKind::PassItOn if self.waiting_launch => {
                "Stand in a ring: Left and Right set how many you are, Space or Cross starts it"
            }
            GameKind::PassItOn => {
                "Hand the controller on: whoever gets it presses Space or Cross to take it"
            }
            GameKind::MoteFetch if self.waiting_launch => {
                "Aim at the top of a surface and press Space or Cross to throw"
            }
            GameKind::MoteFetch => {
                "Mote is on it: the row goes on while the ball stays on the stage"
            }
            GameKind::OwnGame if self.waiting_launch => {
                "Press Space to start: any button on another pad joins, up to 8"
            }
            GameKind::OwnGame => "Gold is lit, red hurts when the line at the top runs out",
        }
    }

    /// Score, details and where the game is, in one line for the phone.
    #[must_use]
    pub fn line(&self) -> String {
        if let Some(join) = self.joining {
            return join.words();
        }
        let mut parts = vec![self.headline()];
        parts.extend(self.details());
        if self.game_over {
            parts.push("Game over".into());
        } else if self.waiting_launch {
            parts.push("Ready to launch".into());
        }
        parts.join(" - ")
    }
}
