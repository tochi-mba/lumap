# Lamp games, part 1: Pass it on

Written 2026-12-22, not built and not run. Only `rustfmt`, `todo.py check` and `tryout.py check` ran.

## Files changed

- `crates/lumap-core/src/arcade/pass_it_on.rs` (new): the game and its tests.
- `crates/lumap-core/src/arcade/mod.rs`: the module and its export.
- `crates/lumap-core/src/arcade/games.rs`: `GameKind::PassItOn` in the enum, `ALL` (now 8), `name`,
  `title`, `blurb`, `how_to_play`, `build` and the import. It stands between Beat Catch and Mote
  Fetch. Another writer is in this file: if they add a game too, the length of `ALL` is where the
  merge meets.
- `crates/lumap-core/src/arcade/{words,players,sound,lobby_seat}.rs`: its words, one controller, no
  pulse under it, the phone's tap pad.
- `crates/lumap-session/src/state/game_tests.rs`, `crates/lumap-app/src/editor/ui_tests/game_pictures.rs`: tests.
- `docs/interactive/each-game.md`, `docs/interactive/room-games.md`, `docs/nav.json`,
  `docs/terms.json`, `.claude/skills/lumap-show/references/games.md`,
  `tryout/pass-it-on-round-the-room.md`, `todo/game-lamp-games.md`.
- For the lane: `cargo xtask docs` makes `docs/reference/glossary.md`, `site/terms.json` and the
  site's pages from these.

## Tests written

`cargo nextest run -p lumap-core pass_it_on`:

- `a_press_takes_it_and_the_light_bar_is_the_new_holders`
- `whoever_holds_it_at_the_bang_is_out_and_the_last_one_wins`
- `left_and_right_set_how_many_play_one_at_a_push`
- `it_ticks_faster_in_the_ear_and_in_the_hand_until_the_bang`
- `no_two_rounds_are_as_long_and_harder_ones_are_shorter`
- `the_bang_is_a_slow_swell_and_never_a_flash`
- `it_plays_and_draws_in_every_room_at_every_difficulty`

`cargo nextest run -p lumap-session pass_it_on`:

- `pass_it_on_lights_the_one_controller_in_the_colour_of_who_has_it`

`cargo nextest run -p lumap-app pictures_of_pass_it_on` (saves pictures only when the pictures folder
is set).

Tests that exist and now cover it because they go through `GameKind::ALL`:
`cargo nextest run -p lumap-core arcade` (names, the trait, `nothing_runs_through_a_message`),
`cargo nextest run -p lumap-session every_game_starts_by_name`,
`cargo nextest run -p lumap-app every_built_in_game_has_a_tile_that_plays_it`.

## To check by hand in the app

- The tile is on the Game card, says "1 controller, 2 to 8 people" and starts the game.
- Left and Right change how many play, Space starts, Space passes it on, R and Escape work.
- With two controllers on, only the first one plays and the card says so.
- The card says "Best 0", as every game does before its first score. This game keeps no best score.

## To check on the real rig

`tryout/pass-it-on-round-the-room.md`.

## Least sure of

- How it feels: the lengths of a round, the ticks and the 0.6 s hold are judged, not tried.
- Light: written as game content. The bang is one swell of 0.25 s up and 1.75 s down at 45 % of a
  player's colour, and colours change at most every 0.6 s. A second reader should check that against
  the flash rule.
- The numbers in `the_bang_is_a_slow_swell_and_never_a_flash` (60 a step, 120 to 300 at the brightest)
  were worked out on paper.
- A phone in any seat can also press to take it (`somebody_pressed`), but the phone's tap pad cannot
  change how many play; the computer or the controller does.

## Left on the to-do

- *Keep the flame*, *Hot and cold* and finding one lamp during a game (`locate_one`). Finding a lamp
  changes light bars and turns the wall black during a show, so it is never written-first; the two
  games need it. `scan/beacon.rs` is not changed.
- No line is needed in a file somebody else holds.

## Changelog line

Pass it on, a new room game for one controller: hand it round while it ticks faster and faster, and whoever holds it at the bang is out.

## Second reading

Read 2026-12-22, not built or run.

**Checked.** Every name, signature, field and visibility used in `pass_it_on.rs` and the tests, against
the source. Every `match` on `GameKind` in the workspace: `name`, `title`, `blurb`, `how_to_play`,
`build`, `play_label`, `headline`, `prompt`, `most_players`, `urgency`, `for_game` and the picture
tests' `Bot` have an arm; the ones with a `_` arm or a `matches!` (`players`, `launch_label`,
`up_launches`, `goes_up_and_down`, `press_plays`, `of_the_round`) give the right answer. Everything
that lists games walks `ALL` (the tiles, the palette, the best scores, the lab's error); no table has a
row or an index for each game, and `RACES` rightly leaves this one out. The assertions were worked by
hand and hold. Light bar and rumble go through `RoomGame::light` and `take_rumble`, with no new `cfg`.

**Light.** No limiter exists at the output yet (`made-things-stay-safe` is open), so this game has only
its own drawing to keep it safe. Worked out with a sum outside the repository, the ring, marks,
outlines and bang drawn in five rooms (one to twelve surfaces) for all eight colours, and measured the
way `generator/flash_tests.rs` does (8 by 8 places, a tenth of full light, a quarter of the picture):
changing the holder, or going between waiting and playing, moves no place by more than 0.05, and the
bang by at most 0.02. That is under what counts as a flash at any speed. The words were not in the sum.
In normal play the colour changes at most every 0.6 s, which is under one flash a second, and two bangs
are at least 8 s apart. Restart and Launch pressed in turn have no such hold, as in every game here.
`the_bang_is_a_slow_swell_and_never_a_flash` reads one pixel while nobody passes, so it proves the
swell and not the rule.

**Fixed.** `docs/interactive/players.md` and `docs/rig/controllers.md` said that only Room Breaker takes
one controller.

**For the lane.**

- Light and people: build it and run its tests before it lands. A test that must exist first, say
  `passing_as_fast_as_it_goes_never_flashes`: at Arcade with 8 players, press on every step until the
  game is over, then press Restart and Launch in turn for three seconds, and count the flashes over
  8 by 8 places as `generator/flash_tests.rs` does: three a second at most.
- After a bang the next player already has it, but the words on the screen and in the guide tell whoever
  is handed the controller to press. A press later than 2.6 s after the bang (2 s shown, 0.6 s held)
  passes it on once too often, and the wall then names the wrong person. Decide: the round after a bang
  waits for the press, or the words say not to press then. No test covers it.
- A phone with a seat gets the tap pad, which cannot steer, while the wall tells it `STEER TO CHANGE`.
  The Left and Right buttons of the phone remote do work. No row is needed in `lumap-control`.
- A stick held at the end of the count still ticks once a push, though nothing changes.
- `cargo xtask docs` has to run: the glossary, `site/terms.json` and the site's pages are stale until then.
- `ALL` is `[Self; 8]`: another new game in the same merge makes it 9.

Verdict: ready for the lane, with doubts (the flash test above must exist and pass before it lands; a press after a bang can name the wrong holder)
