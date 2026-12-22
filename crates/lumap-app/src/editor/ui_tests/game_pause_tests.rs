//! A built-in game held still through the real UI: Options (Start) on a controller, the Pause
//! button, and the Blackout key, which works whatever the game is doing.

use super::pad_cards_tests::xbox;
use super::*;
use crate::editor::panels::steps::arcade_banner::{PAUSE, PAUSED_PILL, RESTART, RESUME};
use lumap_sources::live_input::gamepad::GamepadButtons;

/// Room Breaker with the ball in play.
fn playing() -> Harness<'static, LumapApp> {
    let mut h = harness(Editor::new(demo_project(), None));
    workspace(&mut h, "Interactive");
    click(
        &mut h,
        lumap_core::arcade::GameKind::RoomBreaker.play_label(),
    );
    launch(&mut h);
    h
}

fn launch(h: &mut Harness<'static, LumapApp>) {
    h.key_press(Key::Space);
    settle(h);
    let hud = h.state().editor.builtin_game_hud().unwrap();
    assert!(!hud.waiting_launch);
}

fn ticks(h: &Harness<'static, LumapApp>) -> u64 {
    h.state().editor.game.ticks
}

/// Presses B twice: the wall goes dark with the game standing still in it, then comes back.
fn blackout_works(h: &mut Harness<'static, LumapApp>, when: &str) {
    assert!(
        !h.state().editor.project.blackout,
        "{when}: never by itself"
    );
    h.key_press(Key::B);
    settle(h);
    assert!(h.state().editor.project.blackout, "{when}: B");
    let before = ticks(h);
    h.run_steps(10);
    assert_eq!(ticks(h), before, "{when}: the game stands still");
    assert!(h.state().editor.project.blackout, "{when}: it stays dark");
    h.key_press(Key::B);
    settle(h);
    assert!(!h.state().editor.project.blackout, "{when}: B again");
}

#[test]
fn the_blackout_key_works_while_a_game_plays_is_paused_and_starts_again() {
    let _settings = settings_guard();
    let mut h = playing();
    blackout_works(&mut h, "playing");
    // The round waits for somebody to be ready.
    assert!(h.query_by_label(PAUSED_PILL).is_some());
    click(&mut h, RESUME);
    assert!(!h.state().editor.builtin_game_paused());

    click(&mut h, PAUSE);
    blackout_works(&mut h, "paused with the button");
    assert!(h.state().editor.builtin_game_paused());

    h.state_mut().editor.restart_builtin_game();
    blackout_works(&mut h, "started again");
    assert!(
        !h.state().editor.builtin_game_paused(),
        "a ball not launched yet waits by itself"
    );
    launch(&mut h);
}

#[test]
fn resume_and_restart_in_a_blackout_leave_the_wall_dark_and_the_game_still() {
    let _settings = settings_guard();
    let mut h = playing();
    h.key_press(Key::B);
    settle(&mut h);
    let before = ticks(&h);
    click(&mut h, RESUME);
    assert!(h.state().editor.status.contains("end the blackout first"));
    if h.state().editor.builtin_game_hud().unwrap().score == 0 {
        click(&mut h, RESTART);
    }
    h.run_steps(10);
    assert!(h.state().editor.project.blackout);
    assert_eq!(ticks(&h), before);
}

#[test]
fn a_blackout_pressed_with_the_keyboard_on_the_pause_button_still_works() {
    let _settings = settings_guard();
    let mut h = playing();
    h.get_by_label(PAUSE).focus();
    settle(&mut h);
    h.get_by_label(PAUSE).click_accesskit();
    settle(&mut h);
    assert!(h.state().editor.builtin_game_paused());
    blackout_works(&mut h, "paused from the keyboard");
}

#[test]
fn options_on_a_controller_pauses_the_game_and_r_does_not_restart_it() {
    let _settings = settings_guard();
    let mut h = playing();
    let options = |h: &mut Harness<'static, LumapApp>, down: bool| {
        let mut pad = xbox(0);
        if down {
            pad.state.buttons = GamepadButtons(GamepadButtons::OPTIONS);
        }
        h.state_mut().editor.set_pads(&[pad]);
        settle(h);
    };
    h.key_press(Key::R);
    settle(&mut h);
    let hud = h.state().editor.builtin_game_hud().unwrap();
    assert!(!hud.waiting_launch, "R does not start a round again");

    options(&mut h, false);
    options(&mut h, true);
    assert!(h.query_by_label(PAUSED_PILL).is_some());
    let editor = &h.state().editor;
    let (words, ..) = editor.active_wall_toast(std::time::Instant::now()).unwrap();
    assert!(words.starts_with("Paused - P1 pressed pause."), "{words}");
    options(&mut h, false);
    assert!(h.state().editor.builtin_game_paused());
    options(&mut h, true);
    options(&mut h, false);
    assert!(h.query_by_label(PAUSED_PILL).is_none());
}
