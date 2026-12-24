#![allow(clippy::unwrap_used)]
use super::*;
use crate::arcade::{Night, NightMode};
use crate::game::build_stage_kit;
use crate::project::demo_project;

const DT: f32 = 0.02;

fn asks(kind: GameKind) -> Join {
    let kit = build_stage_kit(&demo_project());
    let night = Night::new(kind, &kit, Difficulty::Normal, NightMode::Single, 1);
    Join::new(Box::new(night), &kit)
}

/// The controller in `seat`, with its Cross held or not.
fn pad(seat: u8, holding: bool) -> Joiner {
    Joiner {
        seat,
        name: format!("Pad {seat}"),
        held: Held::Pad,
        holding,
        pressed: false,
        here: true,
    }
}

fn list(players: &[Joiner], waiting: usize) -> JoinList {
    JoinList {
        players: players.to_vec(),
        waiting,
        ..JoinList::default()
    }
}

/// `secs` of steps with `who`, or until the game has started.
fn run(j: &mut Join, who: &JoinList, secs: f32) {
    for _ in 0..(secs / DT).round() as usize {
        if joining(j).is_none() {
            return;
        }
        j.meet(who);
        j.step(DT, ArcadeInput::default());
    }
}

fn joining(j: &Join) -> Option<JoinHud> {
    j.hud().joining
}

fn picture(j: &Join) -> Vec<u8> {
    let (w, h) = j.frame_size();
    let mut out = vec![0; (w * h * 4) as usize];
    j.render_rgba(w, h, &mut out);
    out
}

/// How many pixels of `picture` are nearly `rgb`.
fn like(picture: &[u8], rgb: [u8; 3]) -> usize {
    let near = |px: &&[u8]| px.iter().zip(rgb).all(|(a, b)| a.abs_diff(b) < 12);
    picture.chunks_exact(4).filter(near).count()
}

#[test]
fn three_of_four_join_and_the_game_starts_with_three() {
    let mut j = asks(GameKind::LightChase);
    run(&mut j, &list(&[], 4), 1.0);
    let hud = j.hud();
    assert!(hud.waiting_launch);
    assert_eq!(hud.line(), "Nobody is in yet, 4 more controllers are on");
    let in_now = |holding| [pad(1, holding), pad(2, holding), pad(4, holding)];
    run(&mut j, &list(&in_now(false), 1), 5.0);
    assert_eq!(hud_players(&j), 3, "it waits for them, not for the fourth");
    let shown = picture(&j);
    for seat in [0, 1, 3] {
        assert!(like(&shown, colour(seat)) > 200, "player {}", seat + 1);
    }
    assert_eq!(like(&shown, colour(2)), 0, "nobody is Player 3");

    // Two hold, the third not yet.
    let two = [pad(1, true), pad(2, true), pad(4, false)];
    run(&mut j, &list(&two, 1), 2.0);
    assert!(joining(&j).is_some());
    run(&mut j, &list(&in_now(true), 1), 1.0);
    let hud = j.hud();
    assert!(hud.joining.is_none() && !hud.waiting_launch && !hud.game_over);
    assert_eq!(hud.scores[..4], [Some(0), Some(0), None, Some(0)]);
}

fn hud_players(j: &Join) -> u8 {
    joining(j).unwrap().players
}

#[test]
fn one_alone_starts_by_themselves() {
    for kind in GameKind::ALL {
        let mut j = asks(kind);
        run(&mut j, &list(&[], 1), 3.0);
        assert!(
            joining(&j).is_some(),
            "a controller that lies there starts nothing"
        );
        run(&mut j, &list(&[pad(1, false)], 0), 1.0);
        assert_eq!(joining(&j).unwrap().starts_in, Some(2), "{kind:?}");
        run(&mut j, &list(&[pad(1, false)], 0), 1.2);
        assert!(joining(&j).is_none(), "{kind:?}");
        // The first throw of Mote Fetch is aimed; every other round runs.
        assert_eq!(j.hud().waiting_launch, kind == GameKind::MoteFetch);
    }
}

#[test]
fn the_count_stops_when_somebody_else_comes() {
    let mut j = asks(GameKind::CoolWall);
    run(&mut j, &list(&[pad(1, false)], 0), 1.5);
    run(&mut j, &list(&[pad(1, false), pad(2, false)], 0), 4.0);
    assert_eq!(joining(&j).unwrap().starts_in, None);
    // They leave: the one who stays is alone, and has the whole count again.
    run(&mut j, &list(&[pad(1, false)], 0), 1.0);
    assert!(joining(&j).is_some());
}

#[test]
fn the_press_somebody_joins_with_starts_nothing() {
    let mut j = asks(GameKind::LightChase);
    let key = |seat, pressed| Joiner {
        held: Held::Keys,
        pressed,
        ..pad(seat, false)
    };
    // Two at one keyboard's worth of presses: each comes in with one.
    let come = list(&[key(1, true), key(2, true)], 0);
    j.meet(&come);
    j.step(DT, ArcadeInput::default());
    run(&mut j, &list(&[key(1, false), key(2, false)], 0), 0.5);
    assert!(joining(&j).is_some());
    // A press of one counts for a while, so the other has time to press too.
    j.meet(&list(&[key(1, true), key(2, false)], 0));
    j.step(DT, ArcadeInput::default());
    run(&mut j, &list(&[key(1, false), key(2, false)], 0), 2.0);
    assert!(joining(&j).is_some());
    j.meet(&list(&[key(1, false), key(2, true)], 0));
    j.step(DT, ArcadeInput::default());
    assert!(joining(&j).is_none());
}

#[test]
fn somebody_out_of_reach_is_drawn_hollow_and_not_waited_for() {
    let mut j = asks(GameKind::LightChase);
    let away = Joiner {
        here: false,
        ..pad(2, false)
    };
    run(&mut j, &list(&[pad(1, false), pad(2, false)], 0), 3.0);
    let both = like(&picture(&j), colour(1));
    run(&mut j, &list(&[pad(1, false), away.clone()], 0), 0.5);
    let hollow = like(&picture(&j), colour(1));
    assert!(hollow < both, "{hollow} of {both}");
    run(&mut j, &list(&[pad(1, true), away], 0), 1.0);
    assert!(joining(&j).is_none());
    assert_eq!(j.hud().rival_score, None, "they are not in the game");
}

#[test]
fn the_last_one_in_is_a_moment_for_everybody() {
    let mut j = asks(GameKind::PaintTheRoom);
    run(&mut j, &list(&[pad(1, false)], 1), 0.5);
    assert_eq!(j.take_rumble(), Some(RumblePulse::TAP));
    j.take_sfx();
    run(&mut j, &list(&[pad(1, false), pad(2, false)], 0), 0.1);
    assert!(j.take_sfx().contains(&ArcadeSfx::WaveClear));
    assert_eq!(j.take_rumble(), Some(RumblePulse::BRICK));
    assert_eq!(j.take_player_rumble(1), Some(RumblePulse::BRICK));
    let lit = |j: &Join| -> u64 { picture(j).iter().map(|c| u64::from(*c)).sum() };
    let bright = lit(&j);
    run(&mut j, &list(&[pad(1, false), pad(2, false)], 0), 3.0);
    assert!(lit(&j) < bright, "and it is over");
    assert!(!j.take_sfx().contains(&ArcadeSfx::WaveClear), "once");
}

#[test]
fn start_now_starts_with_whoever_is_in_or_the_keyboard() {
    let mut j = asks(GameKind::BeatCatch);
    run(&mut j, &list(&[], 2), 0.5);
    j.begin_now();
    j.step(DT, ArcadeInput::default());
    assert!(joining(&j).is_none() && !j.hud().waiting_launch);
    // From then on it is the game: starting again asks nobody.
    j.restart();
    assert!(j.hud().waiting_launch && joining(&j).is_none());

    // Nobody took the first place: nobody plays there.
    let mut j = asks(GameKind::BeatCatch);
    run(&mut j, &list(&[pad(2, false), pad(3, false)], 1), 0.5);
    j.begin_now();
    j.step(DT, ArcadeInput::default());
    assert_eq!(j.hud().scores[..3], [None, Some(0), Some(0)]);
}

#[test]
fn restart_and_a_new_difficulty_keep_those_who_are_in() {
    let mut j = asks(GameKind::LightChase);
    run(&mut j, &list(&[pad(1, false), pad(2, false)], 0), 0.5);
    j.restart();
    j.set_difficulty(Difficulty::Chill);
    run(&mut j, &list(&[pad(1, false), pad(2, false)], 0), 0.1);
    assert_eq!(hud_players(&j), 2);
    assert_eq!(j.difficulty(), Difficulty::Chill);
}

#[test]
fn every_wall_gets_a_picture_that_is_black_beside_what_is_told_and_never_white() {
    let code = JoinCode {
        side: 33,
        dark: (0..33 * 33).map(|n| n % 3 == 0).collect(),
    };
    for shape in [0.45, 1.78, 3.56] {
        let mut kit = build_stage_kit(&demo_project());
        kit.surfaces.clear();
        kit.projectors.clear();
        kit.canvas_height = 1000;
        kit.canvas_width = (1000.0 * shape) as u32;
        let game = GameKind::LightChase.build(&kit, Difficulty::Normal);
        let mut j = Join::new(game, &kit);
        let eight: Vec<Joiner> = (1..=8).map(|n| pad(n, true)).collect();
        for players in [&eight[..0], &eight[..1], &eight[..3], &eight[..]] {
            for calm in [false, true] {
                let mut who = list(players, 1);
                who.code = Some(Arc::new(code.clone()));
                who.calm = calm;
                j.meet(&who);
                j.step(DT, ArcadeInput::default());
                let shown = picture(&j);
                let lit = shown.chunks_exact(4).filter(|p| p[..3] != [0; 3]).count();
                let all = shown.len() / 4;
                assert!(lit > all / 200, "{shape}: {} in", players.len());
                assert!(lit < all / 2, "{shape}: {} in", players.len());
                let white = |p: &[u8]| p[..3].iter().all(|c| *c > 245);
                assert!(!shown.chunks_exact(4).any(white), "{shape}");
            }
        }
    }
}

#[test]
fn a_wall_nobody_comes_to_grows_dim() {
    let mut j = asks(GameKind::LightChase);
    let total = |j: &Join| -> u64 { picture(j).iter().map(|c| u64::from(*c)).sum() };
    run(&mut j, &list(&[], 0), 1.0);
    let at_first = total(&j);
    run(&mut j, &list(&[], 0), 70.0);
    assert!(total(&j) < at_first);
    let mut lamp = list(&[], 0);
    lamp.note = Some("Pad 3 is a lamp here".into());
    run(&mut j, &lamp, 0.1);
    assert!(
        (j.level() - 1.0).abs() < 1e-6,
        "somebody is there after all"
    );
}

#[test]
fn a_name_the_wall_cannot_write_is_the_name_of_the_colour() {
    let called = |name: &str| {
        Join::name(&Joiner {
            name: name.into(),
            ..pad(2, false)
        })
    };
    assert_eq!(called("Ana's pad"), "ANA'S PAD");
    assert_eq!(called(""), "BLUE");
    assert_eq!(called("Мила"), "BLUE");
}

#[test]
fn how_the_joining_stands_is_told_in_words() {
    let words = |players, waiting, starts_in| {
        JoinHud {
            players,
            waiting,
            starts_in,
        }
        .words()
    };
    assert_eq!(words(1, 0, Some(2)), "Starts in 2");
    assert_eq!(words(1, 1, None), "1 is in, 1 more controller is on");
    assert_eq!(words(3, 0, None), "3 are in");
}
