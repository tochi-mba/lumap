# Game Mode follows hands by itself

Written 2026-12-22, not built or run.

**Build it and have a second agent read it before it lands: it is about hands in a live show.** With
Game Mode on and its box ticked, hands are now followed and sent to the game, live too. A hand that is
followed *only* for the game is kept from everything else in lumap: the hand cursor (menus, grabbing,
presence), signs (Camera learn, automations, Blackout), the companion and the fist that wipes paint.
What to read first: `only_sent` in `watching.rs`, and `for_the_show`, `for_the_game`,
`only_for_a_game` and `hand_cursor` in `live_hands.rs`. Blackout itself is not touched.

## Files changed

- `crates/lumap-session/src/state/game_input.rs`: `Editor::game_hears_hands`.
- `crates/lumap-app/src/editor/watching.rs`: the new reason to follow hands.
- `crates/lumap-app/src/editor/live_hands.rs`: hands followed only for a game reach nothing else.
- `crates/lumap-app/src/editor/panels/steps/game.rs`, `game_dev_ui.rs`: the line under the box.
- `crates/lumap-app/src/editor/ui_tests/mod.rs`: one `mod` line.
- `docs/developers/game-kit.md`, `docs/developers/touchdesigner.md` (its workaround is gone). The site
  pages have to be made again with `cargo xtask docs`.

## Tests written

- `cargo nextest run -p lumap-session a_game_of_ones_own_hears_hands`:
  `a_game_of_ones_own_hears_hands_while_they_can_be_sent_to_it`.
- `cargo nextest run -p lumap-app game_hands_tests` (new file, through `LumapApp::frame`):
  `game_mode_alone_sends_the_game_a_hand_until_its_box_is_unticked`,
  `the_game_card_says_why_no_hand_is_followed_and_mends_it`.
- `cargo nextest run -p lumap-app only_for_a_game`:
  `a_hand_followed_only_for_a_game_does_nothing_in_a_live_show`,
  `a_fist_followed_only_for_a_game_wipes_no_paint`.

The hand itself is put in the worker's report, and only when the worker was asked for hands: no hand
model runs in these tests. Run the neighbours too: `cargo nextest run -p lumap-app hand game watching
camera_use live_tests`.

## To check by hand in the app

Interactive, *For game developers*: tick the Spout box with a webcam in place. *Following hands.* shows
under *Send what the camera sees to the game (OSC)*, and *OSC monitor* lists `/lumap/hand/0`. Turn the
camera off, turn *Follow hands* off, and take the camera away: each line has its button.

## To check on the real rig

- A game in Unity, Godot or TouchDesigner gets the hand, before and after going live.
- Live, with Game Mode alone: pinches and fists change nothing on the wall but the game.
- *Set the camera for quick hands* now also takes shorter pictures for a game: whether zones and the
  torch still read well in the darker picture.

## Least sure of

- That the fake camera, which sends no picture, stays watched long enough in the frame tests. The same
  is done in `live_hands_tests.rs`, but without the whole frame.
- Labels are looked for by part of their words: a second match would make the test panic.
- With a desk camera that draws, the line tells of the hand at the desk, while the game is sent the
  hands at the wall.
- When the show's camera was moved and a second one took over, the hand from that second camera no
  longer reaches the wall while only a game follows hands. It is not sent to the game either, as before.

## Left on the to-do

- Unticking the box, or switching Game Mode off, sends no last "gone": the game keeps the last hand it
  was sent. That was so before.
- No line shows when the port is 0 or the address waits for a yes; other notices say those.

## Changelog line

A game on Game Mode now gets the hands the camera sees without anything else switched on.
