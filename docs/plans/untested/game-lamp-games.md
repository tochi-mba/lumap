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
- `after_a_bang_the_round_does_not_start_by_itself`
- `a_press_long_after_the_bang_names_who_was_handed_it`
- `a_phone_is_not_told_to_steer`
- `passing_as_fast_as_it_goes_never_flashes`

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

## Rework after the second reading

Written 2026-12-22, not built or run. Where this differs from the sections above, this is what holds.

**Light.** The count of `generator/flash_tests.rs` (a quarter of the picture) was never passed: at most
4 of the 64 places change by a tenth of full light. But the second reading left the words out of its
sum, and they do flash: with Restart and Launch pressed in turn on every picture, two places went up
and down by 0.15 and flashed 15 times a second, and the controller's light bar went on and off as
fast. So the game now has one rule for every press: what the wall says stands for 0.6 s (`GRIP`)
before a press changes it. Restart still works at once, and starts that time again. A new game
takes the first press at once. The bang goes by its own time.

`passing_as_fast_as_it_goes_never_flashes` is the test the reader named, stricter in one way: it
allows three flashes a second in *any* place, not only in a quarter of them, so it fails without the
hold. It draws at 640 by 360, because at 320 by 180 the letters are so thin that no place notices them.

Checked with a throwaway port of the drawing, words included, and of the rules to Python, outside
the repository (flashes a second: the 17th worst place, which is the rule / the worst place):

| | with the hold | without |
|---|---|---|
| A press on every picture, Arcade, 8 people, whole game (2728 pictures) | 0 / 0 | not measured |
| Restart and Launch in turn, every picture | 0 / 1 | 0 / 15 |
| every 2nd | 0 / 1 | 0 / 7 |
| every 5th | 0 / 1 | 0 / 3 |
| every 10th and 20th | 0 / 1 | 0 / 1 |

That is the room of the tests at 640 by 360. The same numbers came out at 960 by 540, and at 640 by
360 with no surface (the keyboard's and the controller's words) and with one. Rooms with two and with
twelve surfaces were only looked at with every pair of pictures at 960 by 540: again no more than 4
places change by a tenth.

**The rule after a bang.** The next round waits (`Phase::Handed`) until whoever was handed the
controller presses. The wall says `P2 IS NEXT` and `SPACE TO TAKE IT` (the button of what is held), the
light bar has their colour, nothing ticks, and that press starts the round without passing it on. A
press while the bang is shown, or in the first 0.6 s after it, does nothing.

**A phone in a seat** is told only how many play, not `STEER TO CHANGE`. The guide says to set it with the
controller or the arrow keys.

**Least sure of.** Whether 0.6 s before a press counts feels slow to somebody who presses the moment
they get the controller. A phone on the plain remote page, whose Left and Right buttons do work, loses the
hint on the wall too: the game is only told that a phone was used, not which page. The new flash test
draws about 3300 pictures at 640 by 360 and may take some seconds.

**For the lane.** Nothing in a file somebody else holds. Changed: `pass_it_on.rs`,
`docs/interactive/each-game.md`, the try-out card and the to-do. `cargo xtask docs` has to run.

## Second reading of the rework

Read 2026-12-22 by somebody who did not write it, not built or run. **Light and people: build it and see
its tests pass before it lands.**

**Light, checked.** The picture changes in a big step when somebody starts, passes, takes it after a bang,
restarts, or plays again, and at a bang, after it and at the winner. A press needs 0.6 s since the last
such change. Restart is at once, but does nothing while the game waits for Launch, and starts the 0.6 s
again. A bang comes at least 6 s after a start and stands for 2 s. So no second holds more than five of
these changes, which is two flashes. Paused time does not count towards the 0.6 s, a slow picture counts
as at most 0.05 s, and a press exactly at 0.6 s changes nothing in the sum. A player who joins or leaves
draws nothing. How many play moves no place by more than 0.02, at any speed.

**Fixed: one way was left.** The words name the buttons of whatever was used last, and that had no hold.
With Restart on the keyboard and Launch on a phone, the line along the top changed on every picture: 2
to 4 of the 64 places went up and down by 0.13 to 0.15, 15 times a second. (Leaving the steering words
out for a phone is what made that step big enough to count.) The names now stand for 0.6 s too
(`name_buttons`). That adds at most two changes a second, so three flashes is the most there can be.
`passing_as_fast_as_it_goes_never_flashes` now also plays this pair, and by the sum fails without the fix.

Worked out with the writer's port and a second one of the rules, worst place, flashes a second (640 by
360, the room of the tests):

| | with the fix | without |
|---|---|---|
| Restart on the keyboard, Launch on a phone, every picture | 0 | 15 |
| every 2nd / every 5th | 2 / 2 | 7 / 3 |
| Launch held, Restart at the first moment it does anything, names changed whenever they can be, 30 and 60 pictures a second | 1 | not measured |
| 300 random games of 12 s, 30 and 60 pictures a second | 3 | not measured |

A quarter of the picture never flashes, with or without the fix.

**The flash test.** `worst_second` is the same count, line for line, as in `generator/flash_tests.rs`, and
light is the same formula. Two differences, both stricter or as strict: a place is the mean of all its
pixels, not of 16 points, and three a second is the most for any place, not for the 17th worst. Without
the hold on presses the port gives 15, so the test would fail.

**The four changed tests** are honest: nothing in them was removed or loosened. They only gained the press
after a bang, the 0.6 s wait before playing again, and a check that a press too early does nothing.
The bang's test now skips the pictures of `Handed`; the flash test covers those.

**Also checked.** Every `match` on `Phase` is complete; casts are ones the workspace allows; the file is
806 lines; the game is in every list of games; words are ASCII; no file of another crew is changed.

**Could not confirm, or left.**

- **The rule for a phone in a seat does not reach the app.** `merge_phone_seats_input` sets
  `Held::Phone`, but `tick_builtin_game` (`lumap-session/src/state/game.rs`) overwrites it on the next line
  with `who_holds`, which does not know the seats: a tap there counts as the keyboard. So a seated phone
  still sees `SPACE TO START - LEFT RIGHT TO CHANGE`. Only the plain remote page counts as a phone, and its
  Left and Right do work, so it is the one that loses the hint. This was so before this game and is wrong
  in every game. `a_phone_is_not_told_to_steer` gives the game `Held::Phone` itself and cannot see it. The
  mend is in `who_holds` (count `input.held == Held::Phone` as a phone), with a test through
  `tick_builtin_game`; it changes the words of every game, so it is not done here.
- A new game takes its first press at once. Starting the game from its tile and pressing Space in turn has
  no hold, as with every game: 2 to 4 places of 64, as fast as two people can press.
- The ports are not the drawing itself. Only the built test proves the numbers.

**For the lane**, in this order:

- `cargo nextest run -p lumap-core pass_it_on` (the flash test draws about 3600 pictures and may be slow)
- `cargo nextest run -p lumap-core arcade`
- `cargo nextest run -p lumap-session pass_it_on`
- `cargo nextest run -p lumap-session every_game_starts_by_name`
- `cargo nextest run -p lumap-app pictures_of_pass_it_on`
- `cargo nextest run -p lumap-app every_built_in_game_has_a_tile_that_plays_it`
- `cargo clippy -p lumap-core -p lumap-session -p lumap-app --all-targets -- -D warnings`
- `cargo xtask docs`, then `cargo xtask check-site-docs`

Verdict: ready for the lane, with doubts (light and people: the flash test must pass on a build before it lands; the words for a phone in a seat do not reach the app)

## Proved by the lane

On the fourth crew's integration branch, merged on top of the pull request's tip 8eff8319 and the crew's first eleven changes, built on Linux.

- Stands at: tests pass.
- `cargo nextest run --workspace --all-features --no-fail-fast` on the merged tree: 6353 tests run: 6314 passed (1 slow), 39 failed, 16 skipped; 37 of the 39 are on the list of failures of the untouched tip, the other two (a beam test once under load, the source inspector's pattern test) passed when run again alone and each has a to-do. `cargo clippy --workspace --all-targets --all-features -- -D warnings`: finished, no warning, after the lane's two small fixes. `the_bang_is_a_slow_swell_and_never_a_flash`: PASS.
- Formatting, file lengths and the website's docs check pass on the same tree.
- Not done here: the Windows and macOS builds, and everything under "To check by hand" and "To check on the real rig".
