//! What this computer keeps of the built-in games between two starts of lumap: the best scores
//! of each game at each difficulty, how loud the effects are and where they play, and how the
//! rounds count. None of it is part of a show.

use super::game::GameRuntime;
use super::Editor;
use lumap_core::arcade::{ArcadeHud, Difficulty, GameKind, NightMode};
use lumap_sources::game_sfx::SfxRoute;
use serde::{Deserialize, Serialize};
use std::time::{Duration, Instant};

/// How many scores are kept for a game at one difficulty.
pub const KEPT: usize = 10;
/// A change is written down once it has stood this long, so a slider does not write a file for
/// every step of the way.
const SETTLED: Duration = Duration::from_secs(1);

/// One of the best scores.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BestScore {
    /// The game's name (`light_chase`).
    pub game: String,
    /// How hard it played.
    pub difficulty: Difficulty,
    /// The score.
    pub score: u32,
}

/// The built-in games' part of the computer's settings.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(default)]
#[allow(clippy::struct_excessive_bools)] // independent choices
pub struct RoomGameSettings {
    /// The best scores, the highest of a game and difficulty first.
    pub best: Vec<BestScore>,
    /// How loud the effects are, 0 to 1.
    pub volume: f32,
    /// The effects are off.
    pub muted: bool,
    /// The games have their quiet pulse.
    pub pulse: bool,
    /// The effects play on the controller's speaker.
    pub controller_speaker: bool,
    /// How the rounds count, by its place in [`NightMode::ALL`].
    pub rounds: usize,
    /// The games leave out what the room scan found.
    pub only_surfaces: bool,
}

impl Default for RoomGameSettings {
    fn default() -> Self {
        Self::of(&GameRuntime::default())
    }
}

impl RoomGameSettings {
    fn of(game: &GameRuntime) -> Self {
        let rounds = NightMode::ALL.iter().position(|&m| m == game.night);
        Self {
            best: game.scores.best.clone(),
            volume: game.sfx_volume,
            muted: game.sfx_muted,
            pulse: game.pulse,
            controller_speaker: game.sfx_route == SfxRoute::Controller,
            rounds: rounds.unwrap_or(0),
            only_surfaces: game.only_surfaces,
        }
    }
}

/// The best scores, and what was last written down.
#[derive(Debug, Clone, Default)]
pub struct GameScores {
    /// The best scores, the highest of a game and difficulty first.
    pub best: Vec<BestScore>,
    /// The game, its score and whether it was over, a step ago.
    last: Option<(GameKind, u32, bool)>,
    /// What changed, and when.
    changed: Option<(RoomGameSettings, Instant)>,
}

impl GameScores {
    /// The best scores of `kind` at `difficulty`, the highest first.
    pub fn of(&self, kind: GameKind, difficulty: Difficulty) -> impl Iterator<Item = u32> + '_ {
        self.best
            .iter()
            .filter(move |b| b.game == kind.name() && b.difficulty == difficulty)
            .map(|b| b.score)
    }

    fn add(&mut self, kind: GameKind, difficulty: Difficulty, score: u32) {
        if score == 0 {
            return;
        }
        let mut scores: Vec<u32> = self.of(kind, difficulty).chain([score]).collect();
        scores.sort_unstable_by_key(|&s| std::cmp::Reverse(s));
        scores.truncate(KEPT);
        self.best
            .retain(|b| !(b.game == kind.name() && b.difficulty == difficulty));
        self.best.extend(scores.into_iter().map(|score| BestScore {
            game: kind.name().to_string(),
            difficulty,
            score,
        }));
    }

    /// Looks at the running game after its step, and keeps the score of a round that ended.
    pub(super) fn watch(&mut self, hud: &ArcadeHud, difficulty: Difficulty) {
        let before = self.last.replace((hud.game, hud.score, hud.game_over));
        let Some((kind, score, was_over)) = before.filter(|(kind, ..)| *kind == hud.game) else {
            return;
        };
        if kind == GameKind::OwnGame {
            // Every one of them has rules of its own, and they change.
            return;
        }
        if kind == GameKind::MoteFetch {
            // It has no end: a row of fetches is over when the count starts again.
            if hud.score < score {
                self.add(kind, difficulty, score);
            }
        } else if hud.game_over && !was_over {
            // Cool Wall counts lives for several players, and the surges one survived alone.
            let best = if kind == GameKind::CoolWall {
                hud.score
            } else {
                hud.scores
                    .iter()
                    .flatten()
                    .copied()
                    .max()
                    .unwrap_or(hud.score)
            };
            self.add(kind, difficulty, best);
        }
    }
}

impl Editor {
    /// Takes over what this computer kept of the built-in games.
    pub fn restore_game_settings(&mut self, kept: &RoomGameSettings) {
        let game = &mut self.game;
        game.scores.best.clone_from(&kept.best);
        game.scores.changed = None;
        if kept.volume.is_finite() {
            game.sfx_volume = kept.volume.clamp(0.0, 1.0);
        }
        game.sfx_muted = kept.muted;
        game.pulse = kept.pulse;
        game.sfx_route = if kept.controller_speaker {
            SfxRoute::Controller
        } else {
            SfxRoute::RoomSpeakers
        };
        game.night = NightMode::ALL.get(kept.rounds).copied().unwrap_or_default();
        game.only_surfaces = kept.only_surfaces;
    }

    /// Takes over what `old`, the editor this one replaces, has of them.
    pub(super) fn adopt_game_settings(&mut self, old: &Self) {
        self.restore_game_settings(&RoomGameSettings::of(&old.game));
    }

    /// What is to be written down now, when it is not `kept` any more and has settled.
    pub fn game_settings_to_keep(
        &mut self,
        kept: &RoomGameSettings,
        now: Instant,
    ) -> Option<RoomGameSettings> {
        let is = RoomGameSettings::of(&self.game);
        let changed = &mut self.game.scores.changed;
        if is == *kept {
            *changed = None;
            return None;
        }
        match changed {
            Some((seen, at)) if *seen == is => {
                (now.saturating_duration_since(*at) >= SETTLED).then_some(is)
            }
            _ => {
                *changed = Some((is, now));
                None
            }
        }
    }

    /// Forgets every best score.
    pub fn clear_best_scores(&mut self) {
        self.game.scores.best.clear();
        self.status = "The best scores are cleared".into();
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use lumap_core::project::demo_project;

    /// The HUD of a real game of `kind` that has just started.
    fn started(kind: GameKind) -> ArcadeHud {
        let mut e = Editor::new(demo_project(), None);
        e.start_room_game(kind);
        e.builtin_game_hud().unwrap()
    }

    /// `started` with `score`.
    fn hud(started: ArcadeHud, score: u32, game_over: bool) -> ArcadeHud {
        ArcadeHud {
            score,
            game_over,
            scores: [None; 8],
            ..started
        }
    }

    #[test]
    fn the_ten_best_of_each_game_and_difficulty_are_kept() {
        let mut s = GameScores::default();
        let chase = started(GameKind::LightChase);
        let fetch = started(GameKind::MoteFetch);
        for score in [3, 0, 9, 5, 12, 1, 2, 4, 6, 7, 8, 10] {
            s.watch(&hud(chase, score, false), Difficulty::Normal);
            s.watch(&hud(chase, score, true), Difficulty::Normal);
            s.watch(&hud(chase, score, true), Difficulty::Normal);
        }
        let of = |s: &GameScores, k, d| s.of(k, d).collect::<Vec<_>>();
        assert_eq!(
            of(&s, GameKind::LightChase, Difficulty::Normal),
            [12, 10, 9, 8, 7, 6, 5, 4, 3, 2]
        );
        assert!(of(&s, GameKind::LightChase, Difficulty::Chill).is_empty());
        // Mote Fetch: the row that was lost.
        for score in [1, 2, 3, 0, 1] {
            s.watch(&hud(fetch, score, false), Difficulty::Chill);
        }
        assert_eq!(of(&s, GameKind::MoteFetch, Difficulty::Chill), [3]);
        // Of several players the best one's.
        let mut race = hud(chase, 1, false);
        (race.scores[0], race.scores[1]) = (Some(1), Some(40));
        s.watch(&race, Difficulty::Arcade);
        race.game_over = true;
        s.watch(&race, Difficulty::Arcade);
        assert_eq!(of(&s, GameKind::LightChase, Difficulty::Arcade), [40]);
    }

    #[test]
    fn settings_come_back_and_are_written_once_they_settle() {
        let mut e = Editor::new(demo_project(), None);
        let mut kept = RoomGameSettings::default();
        let t0 = Instant::now();
        assert_eq!(e.game_settings_to_keep(&kept, t0), None, "nothing changed");
        e.set_game_sfx_volume(0.25);
        e.game.night = NightMode::Party;
        e.game.only_surfaces = true;
        e.game.pulse = false;
        e.game
            .scores
            .add(GameKind::BeatCatch, Difficulty::Chill, 30);
        assert_eq!(e.game_settings_to_keep(&kept, t0), None, "still moving");
        let soon = t0 + Duration::from_millis(500);
        assert_eq!(e.game_settings_to_keep(&kept, soon), None);
        let later = t0 + Duration::from_secs(2);
        kept = e.game_settings_to_keep(&kept, later).unwrap();
        assert_eq!(e.game_settings_to_keep(&kept, later), None, "written");

        let text = toml::to_string(&kept).unwrap();
        let back: RoomGameSettings = toml::from_str(&text).unwrap();
        assert_eq!(back, kept);
        assert_eq!(
            toml::from_str::<RoomGameSettings>("").unwrap(),
            RoomGameSettings::default()
        );
        let mut again = Editor::new(demo_project(), None);
        again.restore_game_settings(&back);
        assert_eq!(again.game.night, NightMode::Party);
        assert!(again.game.only_surfaces && !again.game.sfx_muted && !again.game.pulse);
        assert_eq!(again.game.scores.best, e.game.scores.best);
        again.clear_best_scores();
        assert!(again.game.scores.best.is_empty());
    }
}
