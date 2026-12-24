//! Who plays a built-in room game: how many it takes, and the colour and the shape of each
//! player, the colour the same on the wall and on the light bar of the controller in their
//! hand. A player is counted from 0 in here and in the games; a seat is counted from 1.

use super::render::Canvas;
use super::{ArcadeInput, GameKind};

/// The most who can play one game.
pub const MAX_PLAYERS: usize = 8;

/// The colours of the first four players: orange, blue, green and pink.
pub const PLAYER_COLOURS: [[u8; 3]; 4] = [
    [232, 111, 44],
    [56, 189, 248],
    [74, 222, 128],
    [217, 70, 239],
];

/// The colour of the player in seat `seat` (from 1). Past the fourth they are hues as far apart
/// as they come, however many play.
#[must_use]
#[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
pub fn player_rgb(seat: u8) -> [u8; 3] {
    let first = PLAYER_COLOURS.get(usize::from(seat.max(1)) - 1);
    first.copied().unwrap_or_else(|| {
        let hue = (0.17 + f32::from(seat) * 0.618_034).fract() * 6.0;
        let channel = |shift: f32| {
            let d = ((hue + shift).rem_euclid(6.0) - 3.0).abs() - 1.0;
            (255.0 * d.clamp(0.0, 1.0)).round() as u8
        };
        [channel(0.0), channel(4.0), channel(2.0)]
    })
}

/// What the colour of the player in seat `seat` (from 1) is called, for those who cannot tell
/// it by eye and for a player with no name of their own.
#[must_use]
pub const fn colour_name(seat: u8) -> &'static str {
    match seat {
        0 | 1 => "Orange",
        2 => "Blue",
        3 => "Green",
        4 => "Pink",
        5 => "Lime",
        6 => "Rose",
        7 => "Aqua",
        8 => "Amber",
        _ => "Player",
    }
}

/// What the shape of the player in seat `seat` (from 1) is called.
#[must_use]
pub const fn shape_name(seat: u8) -> &'static str {
    match seat {
        0 | 1 => "circle",
        2 => "square",
        3 => "triangle",
        4 => "diamond",
        5 => "plus",
        6 => "cross",
        7 => "two bars",
        _ => "arrow",
    }
}

/// The shape of the player in seat `seat` (from 1) in their colour, `side` pixels either way, as
/// RGBA with nothing around it: for the editor, which shows the players as the wall does.
#[must_use]
pub fn mark_rgba(seat: u8, side: u32) -> Vec<u8> {
    let mut buf = vec![0; (side * side * 4) as usize];
    let half = side as f32 * 0.5;
    if let Some(mut canvas) = Canvas::over_black(&mut buf, side, side) {
        let player = usize::from(seat.max(1)) - 1;
        draw_mark(&mut canvas, player, [half; 2], [half * 0.7; 2]);
    }
    let rgb = player_rgb(seat);
    let full = f32::from(rgb.into_iter().max().unwrap_or(255).max(1));
    for px in buf.chunks_exact_mut(4) {
        // How much of the colour is there is how solid it is.
        let lit = f32::from(px[0].max(px[1]).max(px[2]));
        px[3] = (255.0 * lit / full).round().min(255.0) as u8;
        px[..3].copy_from_slice(&rgb);
    }
    buf
}

/// How many can play `kind` at once, each with a controller of their own.
#[must_use]
#[allow(clippy::cast_possible_truncation)]
pub const fn most_players(kind: GameKind) -> u8 {
    match kind {
        // Pass it on is one controller in turn, whoever holds it.
        GameKind::RoomBreaker | GameKind::PassItOn => 1,
        GameKind::LightChase
        | GameKind::EchoTheRoom
        | GameKind::CoolWall
        | GameKind::PaintTheRoom
        | GameKind::BeatCatch
        | GameKind::MoteFetch
        | GameKind::OwnGame => MAX_PLAYERS as u8,
    }
}

impl ArcadeInput {
    /// The controller of player `player` (1 is Player 2). Player 1 has the rest of the input,
    /// so there is none for them here.
    #[must_use]
    pub fn aim(&self, player: usize) -> Option<super::PadAim> {
        match player {
            0 => None,
            1 => self.player2,
            _ => self.more.get(player - 2).copied().flatten(),
        }
    }

    /// Whether `player` is in the game: Player 1 is unless nobody took that place when the wall
    /// asked who plays, the others while they have a controller that they have pressed.
    #[must_use]
    pub fn plays(&self, player: usize) -> bool {
        if player == 0 {
            !self.first_out
        } else {
            self.aim(player).is_some()
        }
    }

    /// Whether `player` pressed Launch since the last step.
    #[must_use]
    pub fn pressed(&self, player: usize) -> bool {
        if player == 0 {
            self.launch
        } else {
            self.aim(player).is_some_and(|aim| aim.launch)
        }
    }

    /// Whether anybody pressed Launch since the last step.
    #[must_use]
    pub fn somebody_pressed(&self) -> bool {
        (0..MAX_PLAYERS).any(|p| self.pressed(p))
    }

    /// Whether Player 1 plays alone.
    #[must_use]
    pub fn alone(&self) -> bool {
        !(1..MAX_PLAYERS).any(|p| self.plays(p))
    }
}

/// The colour of player `player`.
pub(super) fn colour(player: usize) -> [u8; 3] {
    player_rgb(u8::try_from(player + 1).unwrap_or(1))
}

/// The players for whom `here` is set, in order.
pub(super) fn seated(here: [bool; MAX_PLAYERS]) -> impl Iterator<Item = usize> {
    (0..MAX_PLAYERS).filter(move |&p| here[p])
}

/// Who of those `here` has the most of `scores`: nobody when they share it, or with only one.
pub(super) fn leader(scores: &[u32; MAX_PLAYERS], here: [bool; MAX_PLAYERS]) -> Option<usize> {
    let best = seated(here).max_by_key(|&p| scores[p])?;
    let others = seated(here).filter(|&p| p != best);
    let mut others = others.map(|p| scores[p]).peekable();
    let alone = others.peek().is_none();
    (!alone && others.all(|s| s < scores[best])).then_some(best)
}

/// The scores of those `here` for the editor's card: nothing when only one plays.
pub(super) fn tally(
    scores: &[u32; MAX_PLAYERS],
    here: [bool; MAX_PLAYERS],
) -> [Option<u32>; MAX_PLAYERS] {
    let crowd = seated(here).count() > 1;
    std::array::from_fn(|p| (crowd && here[p]).then_some(scores[p]))
}

/// Draws player `player`'s shape in their colour, `r` pixels either way around `at`: a colour
/// alone is not enough for everybody to tell themselves apart by.
pub(super) fn draw_mark(canvas: &mut Canvas<'_>, player: usize, at: [f32; 2], r: [f32; 2]) {
    let rgb = colour(player);
    let spot = |x: f32, y: f32| [at[0] + x * r[0], at[1] + y * r[1]];
    let half = 0.34 * r[0].min(r[1]);
    match player {
        // A dot.
        0 => canvas.disc(at, r, rgb, 1.0),
        // A square.
        1 => {
            let quad = [
                spot(-0.9, -0.9),
                spot(0.9, -0.9),
                spot(0.9, 0.9),
                spot(-0.9, 0.9),
            ];
            canvas.quad(quad, 0.5, rgb, 1.0);
        }
        // A triangle: its top side is too short to see.
        2 => {
            let quad = [
                spot(-0.05, -1.2),
                spot(0.05, -1.2),
                spot(1.2, 0.9),
                spot(-1.2, 0.9),
            ];
            canvas.quad(quad, 0.5, rgb, 1.0);
        }
        // A diamond.
        3 => {
            let quad = [
                spot(0.0, -1.35),
                spot(1.35, 0.0),
                spot(0.0, 1.35),
                spot(-1.35, 0.0),
            ];
            canvas.quad(quad, 0.5, rgb, 1.0);
        }
        // A plus.
        4 => {
            canvas.line(spot(-1.2, 0.0), spot(1.2, 0.0), half, rgb, 1.0);
            canvas.line(spot(0.0, -1.2), spot(0.0, 1.2), half, rgb, 1.0);
        }
        // A cross.
        5 => {
            canvas.line(spot(-1.0, -1.0), spot(1.0, 1.0), half, rgb, 1.0);
            canvas.line(spot(-1.0, 1.0), spot(1.0, -1.0), half, rgb, 1.0);
        }
        // Two bars.
        6 => {
            canvas.line(spot(-0.7, -1.1), spot(-0.7, 1.1), half, rgb, 1.0);
            canvas.line(spot(0.7, -1.1), spot(0.7, 1.1), half, rgb, 1.0);
        }
        // An arrow's head.
        _ => {
            canvas.line(spot(-1.2, 0.8), spot(0.0, -0.8), half, rgb, 1.0);
            canvas.line(spot(0.0, -0.8), spot(1.2, 0.8), half, rgb, 1.0);
        }
    }
}

#[cfg(test)]
#[allow(clippy::unwrap_used)]
mod tests {
    use super::*;
    use crate::arcade::PadAim;

    #[test]
    fn every_seat_has_a_colour_of_its_own() {
        let all: Vec<[u8; 3]> = (1..=12).map(player_rgb).collect();
        assert_eq!(all[..4], PLAYER_COLOURS);
        for (i, a) in all.iter().enumerate() {
            assert!(a.iter().any(|c| *c > 200), "seat {} is bright", i + 1);
            assert!(all[..i].iter().all(|b| a != b), "{all:?}");
        }
        assert_eq!(player_rgb(0), PLAYER_COLOURS[0]);
        let names: std::collections::BTreeSet<_> = (1..=8).map(colour_name).collect();
        assert_eq!(names.len(), MAX_PLAYERS, "and a name for it");
        let shapes: std::collections::BTreeSet<_> = (1..=8).map(shape_name).collect();
        assert_eq!(shapes.len(), MAX_PLAYERS, "and for its shape");
    }

    #[test]
    fn every_game_takes_somebody() {
        assert!(GameKind::ALL.iter().all(|k| most_players(*k) >= 1));
        assert_eq!(most_players(GameKind::RoomBreaker), 1);
        assert_eq!(most_players(GameKind::PassItOn), 1, "it is handed round");
        assert_eq!(usize::from(most_players(GameKind::LightChase)), MAX_PLAYERS);
    }

    #[test]
    fn a_controller_in_any_seat_plays_and_presses_for_itself() {
        let mut input = ArcadeInput::default();
        assert!(input.alone() && input.plays(0) && !input.plays(1));
        input.more[3] = Some(PadAim {
            launch: true,
            ..PadAim::default()
        });
        assert!(!input.alone() && input.plays(5) && input.pressed(5));
        assert!(input.somebody_pressed() && !input.pressed(0));
        assert!(!input.plays(4) && !input.plays(MAX_PLAYERS));
        assert_eq!(input.aim(0), None);
        input.player2 = Some(PadAim::default());
        assert!(input.plays(1) && !input.pressed(1));
        input.first_out = true;
        assert!(!input.plays(0) && input.plays(1), "nobody is Player 1");
    }

    #[test]
    fn the_leader_is_the_one_with_the_most_of_those_who_play() {
        let mut scores = [0; MAX_PLAYERS];
        scores[..4].copy_from_slice(&[3, 9, 5, 5]);
        let here = |who: &[usize]| std::array::from_fn(|p| who.contains(&p));
        assert_eq!(leader(&scores, here(&[0, 1, 2, 3])), Some(1));
        assert_eq!(leader(&scores, here(&[0, 2])), Some(2), "Player 2 left");
        assert_eq!(leader(&scores, here(&[0, 2, 3])), None, "a tie");
        assert_eq!(leader(&scores, here(&[0])), None, "no race");
        assert_eq!(tally(&scores, here(&[0])), [None; MAX_PLAYERS]);
        assert_eq!(tally(&scores, here(&[0, 2]))[..3], [Some(3), None, Some(5)]);
    }

    #[test]
    fn the_editors_shape_is_the_walls_with_nothing_around_it() {
        for seat in 1..=8 {
            let mark = mark_rgba(seat, 24);
            assert_eq!(mark.len(), 24 * 24 * 4);
            assert_eq!(mark[3], 0, "its corner is clear");
            assert_eq!(mark[..3], player_rgb(seat));
            let solid = mark.chunks_exact(4).filter(|p| p[3] > 200).count();
            assert!((30..500).contains(&solid), "seat {seat}: {solid}");
        }
        assert_eq!(mark_rgba(0, 8), mark_rgba(1, 8));
    }

    #[test]
    fn every_player_has_a_shape_of_their_own() {
        // In white and black, so only the shape counts.
        let drawn: Vec<Vec<bool>> = (0..MAX_PLAYERS)
            .map(|p| {
                let mut buf = vec![0u8; 40 * 40 * 4];
                let mut canvas = Canvas::over_black(&mut buf, 40, 40).unwrap();
                draw_mark(&mut canvas, p, [20.0, 20.0], [10.0, 10.0]);
                let lit = |p: &[u8]| p[..3].iter().any(|&c| c > 60);
                buf.chunks_exact(4).map(lit).collect()
            })
            .collect();
        for (i, a) in drawn.iter().enumerate() {
            assert!(a.iter().filter(|&&on| on).count() > 60, "{i} can be seen");
            for b in &drawn[..i] {
                let apart = a.iter().zip(b).filter(|(a, b)| a != b).count();
                assert!(apart > 40, "{i}: {apart}");
            }
        }
    }
}
