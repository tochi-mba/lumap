# Games: a pause everyone can press, and a blackout that stops the clock

Written 2026-12-22, not built or run. It touches the blackout: a second person reads it first.

## Files changed

- `crates/lumap-session/src/state/game_pause.rs` (new): who paused, the two buttons, the hold during a
  blackout, the words on the wall, `/game/pause` and `/game/resume`. It reads the blackout and never
  sets it.
- `crates/lumap-session/src/state/game.rs`: the tick asks `game_pause.rs` first; Options no longer
  restarts; R restarts only once a game is over.
- `arcade_play.rs`, `game_players.rs`, `control_room_ext.rs`, `mod.rs` beside it: the wiring.
- `crates/lumap-app/src/editor/panels/steps/osc_addresses.rs`, `arcade_banner.rs`,
  `crates/lumap-app/src/editor/panels/widgets.rs`: the OSC table, a hover text, the key list.
- `crates/lumap-core/src/arcade/types.rs`: one comment.
- `docs/interactive/room-games.md`, `docs/interactive/game-mode.md`, `docs/reference/osc.md`,
  `docs/reference/shortcuts.md`.

## Tests written

`cargo nextest run -p lumap-session game_pause` (`game_pause_tests.rs`):

- `a_blackout_stops_the_round_and_nothing_in_the_game_goes_on_or_ends_it`
- `the_blackout_goes_on_and_off_at_once_while_a_game_plays_is_paused_or_starts_again`
- `after_a_blackout_a_round_waits_for_somebody_and_one_not_begun_does_not`
- `a_game_paused_before_the_blackout_is_still_that_players_pause_after_it`
- `a_controller_lost_in_the_dark_is_waited_for_once_the_game_goes_on`
- `options_pauses_for_everybody_says_who_and_goes_on_when_pressed_again`
- `only_a_hold_on_a_paused_game_starts_again_and_the_r_key_does_not`
- `share_held_on_a_paused_game_ends_it`
- `osc_pauses_and_resumes_and_a_button_let_go_does_nothing`
- `a_notice_on_the_wall_is_not_covered_by_the_words_about_the_pause`

`cargo nextest run -p lumap-app game_pause` (`ui_tests/game_pause_tests.rs`), through the real app:

- `the_blackout_key_works_while_a_game_plays_is_paused_and_starts_again`
- `resume_and_restart_in_a_blackout_leave_the_wall_dark_and_the_game_still`
- `a_blackout_pressed_with_the_keyboard_on_the_pause_button_still_works`
- `options_on_a_controller_pauses_the_game_and_r_does_not_restart_it`

Also run, since they pin what changed: `game_players`, `player_seats`, `arcade_play`, `game_input`
(session), `docs_reference`, `game_tests`, `pad_cards` (app).

## To check by hand in the app

- Play Light Chase, press B: the wall is black at once and the seconds stand still. B again: the wall
  says the game is paused, and Resume game plays on with the seconds it had.
- Press Resume game and Restart in the dark: the wall stays black.
- The same with B pressed in a projector window.

## To check on the real rig

- Options on a PlayStation controller and Start on an Xbox one pause, and the words read from the sofa.
- Holding for a second and a half feels meant, and is not done by accident with a pad in the lap.
- With music playing, a blackout in a game leaves the music as the show has it.

## Least sure of

- After a blackout a round stays paused until somebody presses; the to-do only says that a blackout
  pauses.
- The words are long: they wrap to several lines on a narrow wall.
- The UI tests play Room Breaker in real time: on a very slow machine the ball could be lost before B.

## Left on the to-do

Split into `games-a-lost-phone-is-said-on-the-wall`, `games-and-a-live-show-ask-about-each-other`,
`games-pause-button-on-the-phone` and `games-restart-in-the-editor-is-a-hold`.

No line in a held file is needed for this part. For the split ones, in
`crates/lumap-app/src/editor/shortcuts.rs`: delete `let restart = i.consume_key(egui::Modifiers::NONE,
egui::Key::R);` and the `restart,` beside `launch,` when R leaves the games. `B` is still not heard
there with a dialog open, on Home, in first light or while a widget has the keyboard, game or no game:
`blackout-always-works` moves `if k.blackout` above those returns.

## Changelog line

- Games: Options / Start pauses for any player and the wall says who paused; held it starts again, and
  Share / Back held ends the game. A blackout holds a game still until it ends. R no longer restarts a
  round being played. `/game/pause` and `/game/resume` over OSC.
