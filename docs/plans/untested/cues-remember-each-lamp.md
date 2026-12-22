# cues-remember-each-lamp

Written 2026-12-22, not built or run.

**THIS CHANGES WHAT IS SAVED IN THE SHOW FILE. It is the never-written-first kind: it must be read
by a second agent, built and tested before it lands on the shared branch.** New cues hold two more
entries a lamp in `[cues.values]`: `/game/lamp/<n>/rgb` (text: `#rrggbb`, or `room`) and
`/game/lamp/<n>/brightness`. The map was always open and optional, so there is no schema bump, no
migration and no new struct field. Opening an old show writes nothing into its cues.

## Files changed

- `crates/lumap-core/src/cues.rs`: `live_addresses` and `capture` take the lamps; a lamp's colour
  is text, so `Entry` carries the two shades a fade goes between (`lamp_shades`, `faded`);
  `Cue::lamps` counts them. `blend_value` is unchanged: any other text value still jumps.
- `crates/lumap-core/src/game/lamps.rs`: `lamp_looks`; `forget_pad` and `same_pad` are
  `pub(crate)` now and return the number of the lamp that went.
- `crates/lumap-core/src/project/forget.rs`: `Project::forget_pad` and `Project::same_pad`. A
  lamp's number is its place in the list, so forgetting lamp 1 made lamp 2 lamp 1: cues, MIDI and
  camera mappings and rules now follow. Without this a cue would colour the wrong lamp.
- `crates/lumap-session/src/state/lamps.rs`: *Forget it* is one step of the whole show (it was a
  step of the game settings only), so Undo brings the cues back too.
- `crates/lumap-session/src/state/pads.rs`: the other caller, `known_at_last`.
- `crates/lumap-session/src/plain_words.rs`: "lamp 2 colour", "lamp 2 brightness".
- `crates/lumap-app/src/editor/panels/steps/storyboard.rs`, `show.rs` (980 lines): the hover text
  of a cue's name ends "Also keeps 2 lamps".
- Tests: `cues/tests.rs`, `project/forget_tests.rs`, `state/lamps_tests.rs`, `storyboard_tests.rs`,
  `ui_tests/lamp_tests.rs`.
- Docs: `docs/perform/cues.md`, `docs/ambient/controller-lamps.md`, and two cells of the generated
  `docs/reference/osc.md`, changed by hand to what the generator should say. The lane regenerates
  it and runs `cargo xtask docs`.

`project/params.rs` needed nothing: the addresses are read and written there already.

## Tests written

- An old show, word for word, whose cues must send exactly the patches they always sent, leave the
  lamps alone and be saved as they were. A guard: it should pass on the old code too.
  `cargo nextest run -p lumap-core an_old_shows_cues_open_and_replay_exactly_as_before`
- `cargo nextest run -p lumap-core a_cue_fades_one_lamp_while_another_follows_the_room`
- `cargo nextest run -p lumap-core a_lamp_fades_into_the_rooms_light_and_out_of_it`
- `cargo nextest run -p lumap-core a_cue_leaves_alone_a_lamp_added_after_it`
- `cargo nextest run -p lumap-core a_forgotten_lamp_goes_from_the_cues`
- `cargo nextest run -p lumap-session a_stored_cue_brings_each_lamps_own_colour_back`
- `cargo nextest run -p lumap-session forgetting_a_lamp_takes_it_out_of_the_cues`
- `cargo nextest run -p lumap-session addresses_and_values_read_like_the_screen` (two lines added)
- `cargo nextest run -p lumap-app a_cue_says_how_many_lamps_it_keeps`
- `cargo nextest run -p lumap-app a_cue_kept_in_perform_brings_a_lamps_own_colour_back`
- Also run what is near: `cargo nextest run -p lumap-core cues lamps forget`,
  `cargo nextest run -p lumap-session lamps pads undo_live`,
  `cargo nextest run -p lumap-app docs_reference storyboard pad_cards`.

## To check by hand in the app

- Interactive: make a controller a lamp and untick *Glow with the room's colour*. Perform: keep the
  look, change the lamp, GO: the colour comes back. Point at the cue's name: "Also keeps 1 lamp".
- Open a show from before this change: its cues say nothing of lamps until one is saved over.

## To check on the real rig

- Two lamps, one with its own colour. GO with a 5 s fade: one fades, the other follows the room.
  Blackout in the middle puts both out.
- A fade between a lamp's own colour and *Glow with the room's colour* has no jump at either end.

## Least sure of

- A fade to or from the room uses the show's lamp colour and brightness (`/lightbar`). When the room
  lamp is on an effect or Ambient Glow the bar shows something else, and there is a small jump.
- A show file edited by hand whose cue already held `/game/lamp/<n>/rgb` now fades to it where it
  jumped at the start of the fade. Nothing in the app could write such a cue.
- Undo of *Forget it* after a cue has moved a later lamp: `undo_live.rs` keeps live values by
  address, and the number names another lamp by then, so that lamp may get the other's colour. It
  could happen before with OSC; GO makes it likelier.
- *Forget it* pressed while a fade is running: the fade keeps the old numbers to its end.
- The phone is sent the new addresses too, because its state is made from `capture`. Not read: whether
  a phone page or its tests count them.
- `edit_named` in place of `game_settings` also ends a rule or look being tried. Nothing else was
  seen to differ.

## Left on the to-do

- Nothing of the code. The to-do closes when this is built, read and passing.
- `docs/perform/cues.md` says a cue captures master and blackout. It does not (`live_addresses`, and
  `capture_covers_every_live_address` asserts it). It was wrong before and is not changed here.
- `docs/reference/whats-new/0-16.md` has no 0.16.1 heading yet: add the line below when it does.

## Changelog line

A cue keeps each controller lamp's own colour and brightness, and GO fades them; cues from older shows play as before.
