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

## Second reading

Read 2026-12-22 by somebody who did not write it, from the source; nothing was compiled or run.

**Blackout.** No new line writes it: `game_pause.rs` reads `project.blackout` in three places and sets
only the game's own fields. `toggle_blackout`, `/show/blackout`, `undimmed_scene` and the held files
are untouched, so the wall is black in the frame it always was, with a game playing, paused, over or
starting again. Restart and End do not touch it either, and a controller can do neither in the dark.
The words are painted only under `if !blackout` in `outputs.rs`, and are taken down as well. After it
the picture comes back once and the words fade in over 0.22 s.

**Who may send `/game/pause` and `/game/resume`.** The same as `/game/rumble`: OSC (this computer only
unless the network is switched on), MIDI, rules, the lab, MCP and a Full link. Show, Room, Guest and
Game links may not. A cue cannot hold them. Any of these can resume a game that a person paused, as
Resume game does; none can step it in a blackout.

**Undo, autosave, the show file.** Nothing: no `Command`, no `dirty`, no project field.

**Controllers.** A button already down when the controller comes, when the pause begins or when the
blackout ends counts for nothing until it is let go. A controller that leaves loses its hold. Of two
players holding, the lower place wins.

**Phones.** A person's pause and a blackout both take the phone's pause over, and a phone's heartbeat
cannot end either. No phone loses its seat meanwhile.

**Fixed.** `resume_game` left `pause.by` set until the next frame. When a controller had gone away
during the pause, the wait for it began in that same frame with the old pause still named, so a tap of
Options played on without that player and a hold started again. It is cleared at once now, and
`a_controller_lost_in_the_dark_is_waited_for_once_the_game_goes_on` checks it.

**To-dos.** New: `game-ended-with-share-opens-no-microphone` (Share is also push to talk once no game
runs, so ending a game with it opens the companion's ears until it is let go). Notes on
`games-pause-button-on-the-phone` (players on phones alone cannot resume after a blackout) and on
`games-and-a-live-show-ask-about-each-other` (a controller can end a game in a live show, Escape cannot).

**Tests.** No existing test was changed. None was found that restarts with Options, or with R in the
middle of a round. The UI tests should not lose the ball on a slow machine: a step is never longer than
0.05 s of the game, however long the frame took. One place reads the real clock: the words in
`options_on_a_controller_pauses_the_game_and_r_does_not_restart_it` go a second after the last frame.

**Watch when it compiles.** The borrows in `mind_the_pause_buttons` (`game.pads` read while
`game.pause` is written) and in `say_who_paused`; `clippy::too_many_lines` on `tick_builtin_game`,
which is near 100. `cargo xtask docs` must run: the site pages of the four guides are stale. No line is
needed in `docs/ordinary-names.txt`. By hand: press pause fast, again and again, and look at the words.

Built and tested before it lands: it is the blackout kind.

Verdict: ready for the lane, with doubts (a round stays paused after a blackout, which leaves players on
phones alone waiting for the computer; Share held to end a game starts push to talk)
