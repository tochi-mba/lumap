//! A game of one's own: every sentence can be played to its end, and the rules do what they say.

#![allow(clippy::unwrap_used)]

use super::super::table::tests::room;
use super::super::{HeardBeat, Night, NightMode, PadAim, RoomGame};
use super::*;
use crate::arcade::Difficulty;

const THREE: [[f32; 4]; 3] = [
    [0.05, 0.2, 0.2, 0.3],
    [0.4, 0.2, 0.2, 0.3],
    [0.75, 0.2, 0.2, 0.3],
];

fn rules(goal: Goal, hurts: Hurts, cost: Cost, ends: Ends) -> OwnGame {
    OwnGame {
        goal,
        hurts,
        cost,
        ends,
        ..OwnGame::default()
    }
}

fn start(rules: &OwnGame, two: bool) -> OwnPlay {
    let mut game = OwnPlay::new(&room(&THREE), rules);
    let launch = ArcadeInput {
        launch: true,
        player2: two.then(PadAim::default),
        ..ArcadeInput::default()
    };
    RoomGame::step(&mut game, 0.01, launch);
    assert_eq!(game.phase, Phase::Running);
    game
}

/// Where somebody who knows the rules points.
fn bot(game: &OwnPlay) -> ArcadeInput {
    let zones = &game.table.zones;
    let place = match game.rules.goal {
        Goal::InOrder => Some(game.visited[0] % zones.len()),
        Goal::StayOff => (0..zones.len()).find(|&i| Some(i) != game.lit && !game.red[i]),
        _ => game.lit,
    };
    let at = place.map_or([0.5, 0.9], |i| zones[i].centre());
    ArcadeInput {
        pointer_x: Some(at[0]),
        pointer_y: Some(at[1]),
        launch: game.rules.goal == Goal::Press && game.phase == Phase::Running,
        ..ArcadeInput::default()
    }
}

#[test]
fn every_sentence_is_played_to_its_end_or_says_why_not() {
    let mut played = 0;
    for &goal in Goal::ALL {
        for &every in Every::ALL {
            for &hurts in Hurts::ALL {
                for &cost in Cost::ALL {
                    for &ends in Ends::ALL {
                        let rules = OwnGame {
                            every,
                            ..rules(goal, hurts, cost, ends)
                        };
                        if rules.problem().is_some() {
                            assert!(
                                ends == Ends::LastStanding
                                    || (goal == Goal::StayOff && ends == Ends::TenPoints),
                                "{}",
                                rules.sentence()
                            );
                            continue;
                        }
                        let mut game = start(&rules, false);
                        let mut steps = 0;
                        while game.phase == Phase::Running {
                            let input = bot(&game);
                            RoomGame::step(&mut game, 0.05, input);
                            steps += 1;
                            assert!(steps < 6100, "it hangs: {}", rules.sentence());
                        }
                        played += 1;
                    }
                }
            }
        }
    }
    assert!(played > 400, "{played}");
}

#[test]
fn light_chase_can_be_written_and_is_won_by_whoever_gets_there() {
    let chase = rules(Goal::Touch, Hurts::Nothing, Cost::Point, Ends::Minute);
    assert_eq!(
        chase.sentence(),
        "Everyone must touch the lit surface. A new one lights every 2 seconds. What hurts: \
         nothing. The winner is whoever has most after 60 seconds."
    );
    let mut game = start(&chase, true);
    while game.phase == Phase::Running {
        let mut input = bot(&game);
        input.player2 = Some(PadAim::default());
        RoomGame::step(&mut game, 0.05, input);
    }
    let hud = game.score();
    assert!(hud.game_over && hud.score >= 20, "{}", hud.score);
    assert_eq!(hud.scores[1], Some(0));
    assert_eq!(game.winner(), Some(0));
}

#[test]
fn it_hurts_only_when_the_next_one_lights_and_the_last_one_standing_wins() {
    let lava = rules(Goal::Touch, Hurts::BareWall, Cost::Life, Ends::LastStanding);
    let mut game = start(&lava, true);
    game.lives = [1; MAX_PLAYERS];
    game.table.hands[0] = game.table.zones[0].centre();
    game.table.hands[1] = [0.5, 0.9];
    let still = ArcadeInput {
        player2: Some(PadAim::default()),
        ..ArcadeInput::default()
    };
    RoomGame::step(&mut game, 0.05, still);
    assert_eq!(game.lives[1], 1, "there is time to get away");
    game.until = 0.0;
    RoomGame::step(&mut game, 0.05, still);
    assert_eq!((game.lives[0], game.lives[1]), (1, 0));
    assert_eq!(game.phase, Phase::Over);
    assert_eq!(game.winner(), Some(0));
    assert_eq!(game.score().scores[0], Some(1), "the lives are what counts");
}

#[test]
fn staying_off_red_and_the_numbers_are_kept() {
    let away = rules(Goal::StayOff, Hurts::Nothing, Cost::Point, Ends::Minute);
    let mut game = start(&away, false);
    let lit = game.lit.unwrap();
    game.table.hands[0] = game.table.zones[lit].centre();
    game.scores[0] = 3;
    game.pay();
    assert_eq!(game.scores[0], 2);
    game.table.hands[0] = [0.5, 0.9];
    game.pay();
    assert_eq!(game.scores[0], 3);

    let order = rules(Goal::InOrder, Hurts::Nothing, Cost::Point, Ends::TenPoints);
    let mut game = start(&order, false);
    assert_eq!(game.lit, None);
    game.table.hands[0] = game.table.zones[1].centre();
    game.earn(0.05, &ArcadeInput::default());
    assert_eq!(game.scores[0], 0, "the first comes first");
    for i in 0..2 {
        game.table.hands[0] = game.table.zones[i].centre();
        game.earn(0.05, &ArcadeInput::default());
    }
    assert_eq!(game.scores[0], 2);
}

#[test]
fn a_new_one_lights_on_the_first_beat_of_a_bar() {
    let song = OwnGame {
        every: Every::Song,
        ..OwnGame::default()
    };
    let mut game = start(&song, false);
    let beat = |in_bar| ArcadeInput {
        beat: Some(HeardBeat {
            since: 0.0,
            bpm: 120.0,
            in_bar,
        }),
        ..ArcadeInput::default()
    };
    let lights = game.lights;
    for _ in 0..30 {
        RoomGame::step(&mut game, 0.05, beat(3));
    }
    assert_eq!(game.lights, lights);
    RoomGame::step(&mut game, 0.05, beat(0));
    assert_eq!(game.lights, lights + 1);
    RoomGame::step(&mut game, 0.05, beat(0));
    assert_eq!(game.lights, lights + 1, "once for a bar");
}

#[test]
fn the_surfaces_with_a_role_are_used_when_there_are_any() {
    let mut kit = room(&THREE);
    let doors = OwnGame {
        role: "door".to_string(),
        ..OwnGame::default()
    };
    let without = OwnPlay::new(&kit, &doors);
    assert!(without.table.notice.unwrap().contains("door"));
    kit.surfaces[1].role = "door".to_string();
    // One door is too few to play on, so it is split.
    let with = OwnPlay::new(&kit, &doors);
    assert!(with.table.zones.iter().all(|z| z.bounds[0] >= 0.39));
}

#[test]
fn the_starting_points_can_be_won_and_are_drawn_and_a_night_plays_them() {
    for own in OwnGame::starting_points() {
        assert_eq!(own.problem(), None, "{}", own.name);
        let text = toml::to_string(&own).unwrap();
        assert_eq!(toml::from_str::<OwnGame>(&text).unwrap(), own);
        let mut night = Night::own(
            &own,
            &room(&THREE),
            Difficulty::Chill,
            NightMode::BestOfThree,
            7,
        );
        assert_eq!(night.kind(), GameKind::OwnGame);
        let mut buf = vec![0u8; 320 * 180 * 4];
        night.render_rgba(320, 180, &mut buf);
        let launch = ArcadeInput {
            launch: true,
            ..ArcadeInput::default()
        };
        night.step(0.05, launch);
        night.step(0.05, ArcadeInput::default());
        night.render_rgba(320, 180, &mut buf);
        assert!(buf.chunks(4).any(|px| px[0] > 60), "{}", own.name);
        assert!(!night.hud().waiting_launch);
    }
    let never = rules(Goal::Touch, Hurts::Nothing, Cost::Life, Ends::LastStanding);
    assert!(never.problem().is_some());
    let never = rules(Goal::StayOff, Hurts::Red, Cost::Point, Ends::LastStanding);
    assert!(never.problem().is_some());
}
