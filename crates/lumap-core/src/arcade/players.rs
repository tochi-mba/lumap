//! Who plays a built-in room game: how many it takes, and the colour of each player, the same
//! on the wall and on the light bar of the controller in their hand.

use super::GameKind;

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

/// How many can play `kind` at once, each with a controller of their own.
#[must_use]
pub const fn most_players(kind: GameKind) -> u8 {
    match kind {
        GameKind::RoomBreaker | GameKind::EchoTheRoom => 1,
        GameKind::LightChase
        | GameKind::CoolWall
        | GameKind::PaintTheRoom
        | GameKind::BeatCatch
        | GameKind::MoteFetch => 2,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_seat_has_a_colour_of_its_own() {
        let all: Vec<[u8; 3]> = (1..=12).map(player_rgb).collect();
        assert_eq!(all[..4], PLAYER_COLOURS);
        for (i, a) in all.iter().enumerate() {
            assert!(a.iter().any(|c| *c > 200), "seat {} is bright", i + 1);
            assert!(all[..i].iter().all(|b| a != b), "{all:?}");
        }
        assert_eq!(player_rgb(0), PLAYER_COLOURS[0]);
    }

    #[test]
    fn every_game_takes_somebody() {
        assert!(GameKind::ALL.iter().all(|k| most_players(*k) >= 1));
        assert_eq!(most_players(GameKind::LightChase), 2);
    }
}
