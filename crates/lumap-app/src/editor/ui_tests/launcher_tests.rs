//! The people and the games on the Game card, found by the names a screen reader says, at three
//! widths of the window.

use super::pad_cards_tests::sony;
use super::*;
use crate::editor::panels::steps::game::{GO_ON, HOLD, NEXT_GAME, NEXT_NOW, START_NOW};
use crate::editor::panels::steps::game_films::Tile;
use crate::editor::panels::steps::game_launcher::{play_name, tile_name, NOBODY_NO_PHONES};
use egui_kittest::kittest::NodeT;
use lumap_core::arcade::{Cost, Ends, GameKind, OwnGame};
use lumap_sources::live_input::gamepad::GamepadButtons;

fn room(width: f32, height: f32) -> Harness<'static, LumapApp> {
    let editor = Editor::new(demo_project(), None);
    let mut h = Harness::builder()
        .with_size(egui::Vec2::new(width, height))
        .build_ui_state(|ui, app: &mut LumapApp| app.frame(ui), app(editor));
    crate::theme::apply(&h.ctx);
    h.run_steps(3);
    workspace(&mut h, "Interactive");
    h
}

fn tile(h: &Harness<'static, LumapApp>, kind: GameKind) -> String {
    tile_name(&h.state().editor, Tile::Game(kind))
}

fn says(h: &Harness<'static, LumapApp>, words: &str) -> bool {
    h.query_all_by_label_contains(words).next().is_some()
}

#[test]
fn chips_and_tiles_are_found_by_name_at_three_widths() {
    let _settings = settings_guard();
    for (width, height) in [(1920.0, 1080.0), (1366.0, 768.0), (900.0, 700.0)] {
        let mut h = room(width, height);
        assert!(says(&h, NOBODY_NO_PHONES), "{width}: how to become one");
        h.state_mut().editor.set_pads(&[sony(0), sony(1)]);
        settle(&mut h);
        assert!(!says(&h, NOBODY_NO_PHONES));
        let first = h.get_by_label("Player 1, Pad 1, orange circle, switched on, battery high");
        let first = first.rect();
        let second = h.get_by_label("Player 2, Pad 2, blue square, switched on, battery high");
        assert!(!first.intersects(second.rect()), "{width}");

        let mut rects = Vec::new();
        for kind in GameKind::ALL {
            let name = tile(&h, kind);
            let rect = h.get_by_label(&name).rect();
            assert!(
                rect.width() > 90.0 && rect.right() <= width,
                "{name}: {rect:?}"
            );
            for (other, before) in &rects {
                let overlap = rect.intersect(*before);
                assert!(!overlap.is_positive(), "{name} is on {other} at {width}");
            }
            rects.push((name, rect));
        }
        // For two, the game that is chosen until somebody chooses is one for two.
        assert!(h
            .query_by_label(GameKind::LightChase.play_label())
            .is_some());
        let beat = tile(&h, GameKind::BeatCatch);
        click(&mut h, &beat);
        click(&mut h, GameKind::BeatCatch.play_label());
        assert_eq!(
            h.state().editor.builtin_game_kind(),
            Some(GameKind::BeatCatch)
        );
        assert!(h.state().editor.room_game_asks());
    }
}

#[test]
fn a_game_that_cannot_be_played_says_why_on_its_tile() {
    let _settings = settings_guard();
    let mut h = room(1400.0, 900.0);
    let endless = OwnGame {
        name: "Endless".into(),
        cost: Cost::Point,
        ends: Ends::LastStanding,
        ..OwnGame::default()
    };
    let why = endless.problem().unwrap();
    let place = h.state_mut().editor.add_own_game(endless).unwrap();
    settle(&mut h);
    let name = tile_name(&h.state().editor, Tile::Own(place));
    assert!(name.contains(why), "{name}");
    click(&mut h, &name);
    let play = play_name(&h.state().editor, Tile::Own(place));
    assert_eq!(play, "Play Endless");
    assert!(h.get_by_label(&play).accesskit_node().is_disabled());
    h.state_mut()
        .editor
        .change_own_game(place, |own| own.cost = Cost::Life);
    h.state_mut()
        .editor
        .change_own_game(place, |own| own.ends = Ends::Minute);
    settle(&mut h);
    click(&mut h, &play);
    assert!(h.state().editor.room_game_asks());
}

#[test]
fn the_pictures_move_only_while_they_are_seen_and_stand_still_when_asked_to() {
    let _settings = settings_guard();
    let mut h = room(1400.0, 1600.0);
    let chase = Tile::Game(GameKind::LightChase);
    for _ in 0..400 {
        h.step();
    }
    let films = &h.state().panels.films;
    assert_eq!(films.drawn(), GameKind::ALL.len(), "each has its picture");
    let before = films.played(chase);
    for _ in 0..400 {
        h.step();
    }
    let after = h.state().panels.films.played(chase);
    assert!(after > before, "{before} -> {after}");

    // On another page nothing is played.
    workspace(&mut h, "Perform");
    let before = h.state().panels.films.played(chase);
    for _ in 0..100 {
        h.step();
    }
    assert!((h.state().panels.films.played(chase) - before).abs() < 1e-3);

    h.state_mut().settings.reduce_motion = true;
    workspace(&mut h, "Interactive");
    settle(&mut h);
    let before = h.state().panels.films.played(chase);
    for _ in 0..200 {
        h.step();
    }
    assert!((h.state().panels.films.played(chase) - before).abs() < 1e-3);
    assert!(h.state().editor.game.calm, "and the wall is calm too");
}

#[test]
fn while_a_game_runs_the_card_has_scores_pause_next_and_who_is_away() {
    let _settings = settings_guard();
    let mut h = room(1400.0, 900.0);
    let mut two = [sony(0), sony(1)];
    let show = |h: &mut Harness<'static, LumapApp>, pads: &[_]| {
        h.state_mut().editor.set_pads(pads);
        settle(h);
    };
    show(&mut h, &two);
    h.state_mut().editor.open_room_game(GameKind::LightChase);
    settle(&mut h);
    for pad in &mut two {
        pad.state.buttons = GamepadButtons(GamepadButtons::DPAD_UP);
    }
    show(&mut h, &two);
    for pad in &mut two {
        pad.state.buttons = GamepadButtons::default();
    }
    show(&mut h, &two);
    assert!(says(&h, "2 are in"));
    click(&mut h, START_NOW);
    assert!(says(&h, "Player 1, Pad 1, orange circle, score"));
    assert!(says(&h, "Player 2, Pad 2, blue square, score"));

    click(&mut h, HOLD);
    assert!(h.state().editor.builtin_game_paused());
    click(&mut h, GO_ON);
    assert!(!h.state().editor.builtin_game_paused());

    show(&mut h, &two[..1]);
    assert!(says(&h, "Player 2, Pad 2, blue square, away"));
    show(&mut h, &two);
    click(&mut h, NEXT_GAME);
    if h.query_by_label(NEXT_NOW).is_some() {
        click(&mut h, NEXT_NOW);
    }
    assert_eq!(
        h.state().editor.builtin_game_kind(),
        Some(GameKind::EchoTheRoom)
    );
    assert!(says(&h, "2 are in"), "they came along");
}

#[test]
fn keyboard_arrows_move_between_tiles_and_enter_plays_chosen() {
    let _settings = settings_guard();
    let mut h = room(1400.0, 900.0);
    let first = tile(&h, GameKind::ALL[0]);
    click(&mut h, &first);
    assert_eq!(
        h.state().panels.films.chosen,
        Some(Tile::Game(GameKind::ALL[0]))
    );
    h.get_by_label(&first).focus();
    settle(&mut h);
    h.key_press(Key::ArrowRight);
    settle(&mut h);
    assert_eq!(
        h.state().panels.films.chosen,
        Some(Tile::Game(GameKind::ALL[1]))
    );
    h.key_press(Key::ArrowLeft);
    settle(&mut h);
    assert_eq!(
        h.state().panels.films.chosen,
        Some(Tile::Game(GameKind::ALL[0]))
    );
    h.key_press(Key::ArrowRight);
    settle(&mut h);
    h.key_press(Key::Enter);
    settle(&mut h);
    assert_eq!(
        h.state().editor.builtin_game_kind(),
        Some(GameKind::ALL[1])
    );
}
