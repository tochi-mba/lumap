//! The moving pictures on the games' tiles: each game played by itself on this room's surfaces
//! ([`Demo`]). They cost little: one game plays on at a time, a few times a second, only while
//! its tile is on the screen, and each is drawn once and stands still when less movement was
//! asked for, to save the battery and during a show.

use crate::editor::Editor;
use eframe::egui;
use lumap_core::arcade::{mark_rgba, Demo, GameKind, OwnGame};
use lumap_core::game::StageKit;
use std::collections::BTreeMap;
use std::time::Duration;

/// How long after one picture the next is drawn, in seconds, whichever game it is of.
const EVERY: f64 = 0.125;
/// Minimum seconds between redraws of any single already-drawn tile (at most twice a second).
const MIN_REDRAW: f64 = 0.5;
/// How often the room is looked at again, in seconds.
const ROOM_EVERY: f64 = 2.0;
/// How long a game has been played on its first picture, in seconds: something is going on.
const OPENS: f32 = 5.0;
/// How wide a picture is drawn, in pixels.
const WIDTH: u32 = 280;

/// A game on a tile: a built-in one, or the show's own by its place in the list.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Tile {
    /// One of [`GameKind::ALL`].
    Game(GameKind),
    /// One of the show's own.
    Own(usize),
}

/// One game's film.
struct Reel {
    tile: Tile,
    /// The rules it was made from, for a game of one's own.
    rules: Option<OwnGame>,
    demo: Demo,
    drawn: Option<egui::TextureHandle>,
    /// When it was played on last.
    at: f64,
}

/// Every game's film, and which tile is chosen.
#[derive(Default)]
pub struct Films {
    /// The tile that Play starts, once somebody chose one.
    pub chosen: Option<Tile>,
    kit: Option<StageKit>,
    aspect: f32,
    looked: f64,
    reels: Vec<Reel>,
    turn: usize,
    next: f64,
    marks: BTreeMap<u8, egui::TextureHandle>,
}

impl Films {
    /// The width of the pictures over their height, on this room's wall.
    pub(super) fn aspect(&mut self, editor: &Editor, now: f64) -> f32 {
        if self.kit.is_none() || now - self.looked > ROOM_EVERY {
            self.looked = now;
            let kit = editor.stage_kit_for_games();
            if self.kit.as_ref() != Some(&kit) {
                // Another room: every film is of the old one.
                self.aspect = Demo::of(GameKind::LightChase, &kit).aspect();
                self.reels.clear();
                self.kit = Some(kit);
            }
        }
        self.aspect
    }

    /// The picture on `tile`, once there is one.
    pub(super) fn picture(&self, tile: Tile) -> Option<egui::TextureId> {
        let reel = self.reels.iter().find(|r| r.tile == tile)?;
        reel.drawn.as_ref().map(egui::TextureHandle::id)
    }

    /// How many pictures there are, for the tests.
    #[cfg(test)]
    pub(in crate::editor) fn drawn(&self) -> usize {
        self.reels.iter().filter(|r| r.drawn.is_some()).count()
    }

    /// For how long the film on `tile` has been played, for the tests.
    #[cfg(test)]
    pub(in crate::editor) fn played(&self, tile: Tile) -> f32 {
        let reel = self.reels.iter().find(|r| r.tile == tile);
        reel.map_or(0.0, |r| r.demo.played())
    }

    /// Plays one film on when it is time, of the tiles that are `seen`. Every other turn is of
    /// the one that is `looked_at`. `still`: each is drawn once and stays as it is.
    pub(super) fn turn(
        &mut self,
        ctx: &egui::Context,
        editor: &Editor,
        seen: &[Tile],
        looked_at: Option<Tile>,
        still: bool,
    ) {
        let own = &editor.project.game.own;
        self.reels.retain(|r| match r.tile {
            Tile::Game(_) => true,
            Tile::Own(place) => own.get(place) == r.rules.as_ref(),
        });
        let bare = seen.iter().find(|t| self.picture(**t).is_none());
        if seen.is_empty() || (still && bare.is_none()) {
            return;
        }
        let now = ctx.input(|i| i.time);
        if now < self.next {
            ctx.request_repaint_after(Duration::from_secs_f64(self.next - now));
            return;
        }
        self.next = now + EVERY;
        ctx.request_repaint_after(Duration::from_secs_f64(EVERY));
        self.turn = self.turn.wrapping_add(1);
        let in_turn = seen[(self.turn / 2) % seen.len()];
        let watched = looked_at.filter(|t| self.turn.is_multiple_of(2) && seen.contains(t));
        // Until every tile has a picture, those come first.
        let tile = bare.copied().or(watched).unwrap_or(in_turn);
        let Some(kit) = &self.kit else {
            return;
        };
        let at = self.reels.iter().position(|r| r.tile == tile);
        let at = at.unwrap_or_else(|| {
            let rules = match tile {
                Tile::Game(_) => None,
                Tile::Own(place) => own.get(place).cloned(),
            };
            let demo = match (tile, &rules) {
                (Tile::Game(kind), _) => Demo::of(kind, kit),
                (Tile::Own(_), Some(rules)) => Demo::of_own(rules, kit),
                (Tile::Own(_), None) => Demo::of(GameKind::OwnGame, kit),
            };
            self.reels.push(Reel {
                tile,
                rules,
                demo,
                drawn: None,
                at: now,
            });
            self.reels.len() - 1
        });
        let reel = &mut self.reels[at];
        let elapsed = now - reel.at;
        if reel.drawn.is_some() && elapsed < MIN_REDRAW {
            return;
        }
        let passed = elapsed as f32;
        reel.at = now;
        if reel.demo.played() < OPENS {
            // To where something goes on, in a few turns so that no frame waits for it.
            reel.demo.play(2.0);
            if reel.demo.played() < OPENS {
                return;
            }
        } else {
            reel.demo.play(passed);
        }
        let (rgba, [w, h]) = reel.demo.picture(WIDTH);
        let image = egui::ColorImage::from_rgba_unmultiplied([w as usize, h as usize], &rgba);
        if let Some(texture) = &mut reel.drawn {
            texture.set(image, egui::TextureOptions::LINEAR);
        } else {
            let name = format!("lumap-game-film-{tile:?}");
            reel.drawn = Some(ctx.load_texture(name, image, egui::TextureOptions::LINEAR));
        }
    }

    /// The shape of the player in `seat`, as the wall draws it.
    pub(super) fn mark(&mut self, ctx: &egui::Context, seat: u8) -> egui::TextureId {
        let mark = self.marks.entry(seat).or_insert_with(|| {
            const SIDE: usize = 48;
            let rgba = mark_rgba(seat, SIDE as u32);
            let image = egui::ColorImage::from_rgba_unmultiplied([SIDE, SIDE], &rgba);
            let name = format!("lumap-player-mark-{seat}");
            ctx.load_texture(name, image, egui::TextureOptions::LINEAR)
        });
        mark.id()
    }
}
