//! A game that plays itself ([`Demo`]): the moving picture on its tile in the editor, drawn on
//! this room's own surfaces. No sound, no rumble, and nothing of it reaches the wall.

use super::{ArcadeInput, Difficulty, GameKind, OwnGame, OwnPlay, RoomGame};
use crate::game::StageKit;

/// The longest step it is played in, in seconds.
const STEP: f32 = 1.0 / 30.0;

/// A built-in game played by somebody who knows it.
#[derive(Debug)]
pub struct Demo {
    game: Box<dyn RoomGame>,
    played: f32,
}

impl Demo {
    /// `kind` on the surfaces in `kit`.
    #[must_use]
    pub fn of(kind: GameKind, kit: &StageKit) -> Self {
        Self::with(kind.build(kit, Difficulty::Normal))
    }

    /// The game that `rules` say on the surfaces in `kit`.
    #[must_use]
    pub fn of_own(rules: &OwnGame, kit: &StageKit) -> Self {
        Self::with(Box::new(OwnPlay::new(kit, rules)))
    }

    fn with(game: Box<dyn RoomGame>) -> Self {
        Self { game, played: 0.0 }
    }

    /// Plays on for `seconds`, two at the most.
    pub fn play(&mut self, seconds: f32) {
        let mut left = if seconds.is_finite() {
            seconds.clamp(0.0, 2.0)
        } else {
            0.0
        };
        while left > 1e-4 {
            let dt = left.min(STEP);
            let input = ArcadeInput {
                quiet: true,
                ..self.game.would_do()
            };
            self.game.step(dt, input);
            left -= dt;
            self.played += dt;
        }
        self.game.take_sounds();
    }

    /// How long it has been played, in seconds.
    #[must_use]
    pub fn played(&self) -> f32 {
        self.played
    }

    /// Its picture's width over its height.
    #[must_use]
    pub fn aspect(&self) -> f32 {
        let (w, h) = self.game.frame_size();
        w as f32 / h.max(1) as f32
    }

    /// Its picture as it is now, `width` across, and its size: RGBA over black.
    #[must_use]
    pub fn picture(&self, width: u32) -> (Vec<u8>, [u32; 2]) {
        let width = width.clamp(8, 1920);
        let height = ((width as f32 / self.aspect()).round() as u32).clamp(8, 1920);
        let mut out = vec![0; (width * height * 4) as usize];
        self.game.render_rgba(width, height, &mut out);
        (out, [width, height])
    }

    /// What it has scored.
    #[must_use]
    pub fn score(&self) -> u32 {
        self.game.hud().score
    }
}

#[cfg(test)]
mod tests {
    use super::super::table::tests::rooms;
    use super::*;

    #[test]
    fn every_game_plays_itself_and_gets_somewhere_in_every_room() {
        for (place, kit) in rooms().iter().enumerate() {
            for kind in GameKind::ALL {
                let mut demo = Demo::of(kind, kit);
                let mut best = 0;
                let (first, size) = demo.picture(160);
                assert_eq!(first.len(), (size[0] * size[1] * 4) as usize);
                for _ in 0..60 {
                    demo.play(0.5);
                    best = best.max(demo.score());
                }
                // Room 2 has one surface smaller than a hand: a ball may never stay on it.
                assert!(best > 0 || place == 2, "{kind:?} scores in room {place}");
                assert!((demo.played() - 30.0).abs() < 0.1);
                assert_ne!(demo.picture(160).0, first, "{kind:?} moves");
            }
        }
    }

    #[test]
    fn a_game_of_ones_own_plays_itself_too() {
        let kit = &rooms()[0];
        for rules in OwnGame::starting_points() {
            let mut demo = Demo::of_own(&rules, kit);
            let (first, _) = demo.picture(160);
            for _ in 0..20 {
                demo.play(0.5);
            }
            assert_ne!(demo.picture(160).0, first, "{}", rules.name);
        }
    }

    #[test]
    fn it_never_plays_for_long_at_once() {
        let mut demo = Demo::of(GameKind::LightChase, &rooms()[0]);
        demo.play(f32::NAN);
        demo.play(-1.0);
        assert!(demo.played() < 1e-6);
        demo.play(600.0);
        assert!((demo.played() - 2.0).abs() < 0.05);
    }
}
