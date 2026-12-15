//! Rounds, points, the table and the rest after a round.

#![allow(clippy::unwrap_used, clippy::float_cmp)]

use super::super::table::tests::room;
use super::*;
use crate::arcade::PadAim;

const DT: f32 = 0.05;

/// A game that ends when it is told to, with the scores it is given.
#[derive(Debug)]
struct Bot {
    kind: GameKind,
    scores: [Option<u32>; MAX_PLAYERS],
    over: bool,
}

impl RoomGame for Bot {
    fn kind(&self) -> GameKind {
        self.kind
    }
    fn step(&mut self, _dt: f32, input: ArcadeInput) {
        if self.over && input.somebody_pressed() {
            self.over = false;
        }
    }
    fn restart(&mut self) {
        self.over = false;
    }
    fn render_rgba(&self, _width: u32, _height: u32, out: &mut [u8]) {
        out.fill(0);
    }
    fn frame_size(&self) -> (u32, u32) {
        (320, 180)
    }
    fn revision(&self) -> u64 {
        0
    }
    fn steps(&self) -> u64 {
        0
    }
    fn hud(&self) -> ArcadeHud {
        ArcadeHud {
            game_over: self.over,
            scores: self.scores,
            ..ArcadeHud::of(self.kind)
        }
    }
    fn take_rumble(&mut self) -> Option<RumblePulse> {
        None
    }
    fn take_sounds(&mut self) -> Vec<GameSound> {
        Vec::new()
    }
    fn set_difficulty(&mut self, _difficulty: Difficulty) {}
    fn difficulty(&self) -> Difficulty {
        Difficulty::Normal
    }
    fn home_x(&self) -> f32 {
        0.5
    }
    fn paddle_x(&self) -> f32 {
        0.5
    }
}

fn night(mode: NightMode) -> Night {
    let kit = room(&[
        [0.1, 0.2, 0.2, 0.3],
        [0.4, 0.2, 0.2, 0.3],
        [0.7, 0.2, 0.2, 0.3],
    ]);
    Night::new(GameKind::LightChase, &kit, Difficulty::Normal, mode, 7)
}

fn pressed() -> ArcadeInput {
    ArcadeInput {
        launch: true,
        ..ArcadeInput::default()
    }
}

/// Ends a round in which the players had `scores`, and waits out the rest after it.
fn round(n: &mut Night, scores: &[u32]) {
    assert_eq!(n.phase, Phase::Playing);
    let kind = n.kind();
    n.game = Box::new(Bot {
        kind,
        scores: std::array::from_fn(|p| scores.get(p).copied()),
        over: true,
    });
    n.step(DT, ArcadeInput::default());
    for _ in 0..(REST / DT) as u32 + 2 {
        n.step(DT, ArcadeInput::default());
    }
}

#[test]
fn no_press_counts_right_after_a_round() {
    let mut n = night(NightMode::Single);
    n.game = Box::new(Bot {
        kind: GameKind::BeatCatch,
        scores: [None; MAX_PLAYERS],
        over: true,
    });
    n.step(DT, ArcadeInput::default());
    let mut press = pressed();
    press.player2 = Some(PadAim {
        launch: true,
        ..PadAim::default()
    });
    press.more[1] = press.player2;
    for _ in 0..(2.0 / DT) as u32 {
        n.step(DT, press);
        assert!(n.hud().game_over, "the result stays");
    }
    for _ in 0..(0.7 / DT) as u32 {
        n.step(DT, ArcadeInput::default());
    }
    assert_eq!(n.phase, Phase::Result, "and goes on staying");
    n.step(DT, press);
    assert!(!n.hud().game_over);
    assert_eq!(n.phase, Phase::Playing);
    assert_eq!(n.hud().night, None, "nothing adds up");
}

#[test]
fn a_round_is_counted_in_and_has_a_pulse_unless_it_is_to_be_quiet() {
    for quiet in [false, true] {
        let mut n = night(NightMode::Single);
        n.step(DT, ArcadeInput { quiet, ..pressed() });
        let mut heard = n.take_sfx();
        assert!(heard.contains(&ArcadeSfx::Start));
        let idle = ArcadeInput {
            quiet,
            ..ArcadeInput::default()
        };
        for _ in 0..40 {
            n.step(DT, idle);
            heard.extend(n.take_sfx());
        }
        assert_eq!(heard.contains(&ArcadeSfx::Pulse), !quiet);
    }
}

#[test]
fn best_of_three_is_the_same_game_until_somebody_won_twice() {
    let mut n = night(NightMode::BestOfThree);
    round(&mut n, &[3, 5]);
    assert_eq!(n.points()[..3], [Some(0), Some(1), None]);
    let hud = n.hud().night.unwrap();
    assert_eq!((hud.round, hud.over), (1, false));
    assert_eq!(hud.next, Some(GameKind::LightChase));
    // Nothing to choose.
    n.step(
        DT,
        ArcadeInput {
            right: true,
            ..ArcadeInput::default()
        },
    );
    assert_eq!(n.next, GameKind::LightChase);
    n.step(DT, pressed());
    round(&mut n, &[4, 4]);
    assert_eq!(n.points()[..2], [Some(0), Some(1)], "a tie is nobody's");
    n.step(DT, pressed());
    round(&mut n, &[1, 2]);
    assert!(n.hud().night.unwrap().over);
    assert_eq!(n.title(), "P2 WINS THE NIGHT!");
    // Another night begins at nothing.
    n.step(DT, pressed());
    assert_eq!(n.points(), [None; MAX_PLAYERS]);
    assert_eq!(n.hud().night.unwrap().round, 1);
}

#[test]
fn a_party_goes_over_five_different_rounds() {
    let mut n = night(NightMode::Party);
    let mut kinds = vec![n.kind()];
    for k in 0..5 {
        // Player 1 wins every time, two share the second place, the last gets nothing.
        round(&mut n, &[90, 4, 4, 1]);
        assert_eq!(n.phase, Phase::Table);
        if k < 4 {
            assert_eq!(n.title(), format!("ROUND {} OF 5", k + 1));
            n.step(DT, pressed());
            assert_ne!(n.kind(), *kinds.last().unwrap(), "another game");
            kinds.push(n.kind());
        }
    }
    assert_eq!(n.points()[..4], [Some(15), Some(10), Some(10), Some(0)]);
    assert_eq!(n.title(), "P1 WINS THE NIGHT!");
    let hud = n.hud();
    assert!(hud.details().iter().any(|d| d.starts_with("Points P1 15")));
    assert!(hud.prompt().contains("next game"));
    assert!(GameKind::RACES.contains(&n.next));
}

#[test]
fn the_next_game_is_chosen_with_a_stick() {
    let mut n = night(NightMode::Party);
    round(&mut n, &[1, 2]);
    let offered = n.next;
    let mut stick = ArcadeInput {
        player2: Some(PadAim {
            axis_x: 1.0,
            ..PadAim::default()
        }),
        ..ArcadeInput::default()
    };
    n.step(DT, stick);
    assert_ne!(n.next, offered);
    let after = n.next;
    n.step(DT, stick);
    assert_eq!(n.next, after, "once for a push");
    n.step(DT, ArcadeInput::default());
    stick.player2 = None;
    stick.axis_x = -1.0;
    n.step(DT, stick);
    assert_eq!(n.next, offered, "and back");
    // R at the table goes on: the points are not lost by a wrong key.
    n.step(
        DT,
        ArcadeInput {
            restart: true,
            ..ArcadeInput::default()
        },
    );
    assert_eq!(n.kind(), offered);
    assert_eq!(n.points()[..2], [Some(2), Some(3)]);
}

#[test]
fn teams_are_the_odd_seats_against_the_even() {
    let mut n = night(NightMode::Teams);
    for _ in 0..3 {
        // First, fourth and sixth against second, third and fifth: those are higher on the whole.
        round(&mut n, &[9, 8, 3, 7, 0, 1]);
        if !n.over {
            n.step(DT, pressed());
        }
    }
    assert!(n.over);
    let points = n.points();
    assert_eq!(points[0], points[2], "a side shares its points");
    assert_eq!(n.lines().len(), 2);
    assert_eq!(n.title(), "THE EVEN SIDE WINS!");
    assert_eq!((points[0], points[1]), (Some(0), Some(3)));
}

#[test]
fn a_night_is_drawn_and_passes_the_game_through() {
    for mode in NightMode::ALL {
        assert!(!mode.label().is_empty() && !mode.about().is_empty());
        let mut n = night(mode);
        let mut buf = vec![0u8; 480 * 270 * 4];
        n.render_rgba(480, 270, &mut buf);
        assert!(buf.chunks_exact(4).any(|p| p[0] > 100), "the game");
        round(&mut n, &[5, 4, 3, 2, 1, 0, 7, 6]);
        n.render_rgba(480, 270, &mut buf);
        assert_eq!(
            buf.chunks_exact(4).any(|p| p[0] > 100),
            mode != NightMode::Single,
            "the table"
        );
    }
    // The winner's colour is over the wall for a moment.
    let mut n = night(NightMode::Single);
    n.game = Box::new(Bot {
        kind: GameKind::LightChase,
        scores: std::array::from_fn(|p| (p < 2).then_some(p as u32)),
        over: true,
    });
    n.step(DT, ArcadeInput::default());
    assert!(n.take_sounds().contains(&ArcadeSfx::Winner.by(1)));
    let mut buf = vec![0u8; 320 * 180 * 4];
    n.render_rgba(320, 180, &mut buf);
    assert!(
        buf[2] > buf[0] && buf[2] > 60,
        "Player 2's blue: {:?}",
        &buf[..3]
    );

    let mut n = night(NightMode::Single);
    let (steps, revision) = (n.steps(), n.revision());
    n.step(f32::NAN, ArcadeInput::default());
    assert!(n.steps() > steps && n.revision() > revision);
    n.set_difficulty(Difficulty::Chill);
    assert_eq!(n.difficulty(), Difficulty::Chill);
    assert_eq!(n.frame_size(), (960, 540));
    assert_eq!((n.home_x(), n.paddle_x(), n.light(0)), (0.5, 0.5, None));
    assert_eq!(n.notice(), None);
    assert!(n.take_player_rumble(0).is_none() && n.take_sfx().is_empty());
}

#[test]
fn the_points_of_the_table_end_at_one_place() {
    let row = |p: usize, points: &str| {
        let who = format!("P{}", p + 1);
        (Some(p), colour(p), who, points.to_string())
    };
    let rows = [row(0, "3"), row(1, "12"), row(3, "1"), row(2, "0")];
    let units = |words: &str| super::super::hud_font::layout(words).1 as f32;
    let (longest, at) = columns(&rows);
    for ((_, _, who, points), [name, score]) in rows.iter().zip(at) {
        assert_eq!(name - 0.5 * units(who), MARK as f32, "{who}");
        assert_eq!(score + 0.5 * units(points), longest as f32, "{points}");
        assert!(name + 0.5 * units(who) < score - 0.5 * units(points));
    }
}
