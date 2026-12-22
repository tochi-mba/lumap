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

## Second reading

Read, not built or run. The cue half (what is kept, how it fades, old shows) reads right. The
renumbering half has holes that light the wrong lamp, and none is a one-line fix.

**Faults, all in to-do `lamp-numbers-follow-everywhere`:**

1. Undo of *Forget it* after a later GO is wrong; the writer had it as a doubt, and it follows from
   the code. Lamps A and B, forget A, GO: `apply_fade` notes `/game/lamp/1/rgb` as live. Undo puts A
   back as lamp 1, then `keep_live_values` writes B's live colour to `/game/lamp/1`, so A gets B's
   colour and B loses its own. Redo is wrong the same way after an undo and a GO. Before this change
   it took OSC to get there; now every GO of a new cue notes every lamp. Undo with no GO between
   restores every address and the lamp exactly.
2. *Forget it* during a fade: `CueRunner` holds parsed addresses, so the rest of the fade goes to the
   old numbers, and the end colours stay on the wrong lamps.
3. Two stored places are missed: `Project::extra` holds addresses in `wall_buttons` (a `param` action)
   and `rules_held` (a `param` target). `rewrite_extra.rs` walks both for other ids;
   `renumber_lamps` walks neither. The live `rules.held` in the editor is a third copy. The app
   offers no `param` action for a wall button, so that one needs a file made another way; a held
   rule on a lamp can be made in the app.
4. `known_at_last` calls `same_pad` outside Undo. An older `SetGame` step restores only the game, so
   undoing it brings the old list back beside cues already renumbered, and the next frame renumbers
   them again. It needs a controller known by its place whose own address already has a part: rare,
   but it loses a lamp's look from every cue.

**Right as read:**

- `renumber_lamps` compares a parsed number, not a prefix, so lamp 10 is never lamp 1; the forgotten
  lamp's entries go, later ones move down one, earlier ones
  stay, and a number that never was a lamp stays none. Two keys of a cue cannot meet. `walk_addresses` does not visit rules, so none moves twice.
  Cues, MIDI and camera mappings and `rules` are covered. The show maker stores only surface
  opacities, follow-ons hold no address, and the storyboard reads the cues.
- `same_pad`: the number returned is right in both arms, and a plain change of name moves nothing.
- Old shows: nothing is written into a cue on opening or saving, and an entry with no lamp address
  has no shades, so the patches are the old ones. The guard's file is literal and its numbers hold by
  hand; its cues are short ones (no `/output/...` or `/source/...` values), so it is not a whole old
  capture. Its lamps are in the file, so it does show that they are left alone.
- The lumap before this opens such a show: `SCHEMA_VERSION` is the same, `cue.values` is an open map,
  and nothing refuses the save. It plays the lamp values too, the colour jumping at the start of the
  fade, but its *Forget it* does not renumber.
- Fades: `#rrggbb`, names and `room` parse as `lamp_apply` parses them; garbage gives no shades and
  is refused by `apply_patch` as before. Rounding stays in 0 to 255. The end is the stored value
  itself, so `room` comes back as following. A fade to `room` cut short (Stop, or a GO of an older
  cue) leaves the lamp on a colour of its own.
- Blackout reaches the lamps through `lamp_shade`, which is unchanged; the master does not reach them
  and did not before.
- Flashing (D7): yes, something new. `pads.rs` and `lamps.rs` hold a lamp's own colour still through
  the room's blinking, and until now no cue could move it. A list made by hand with short follow
  times can now flash such a lamp faster than three times a second. Lamps that follow the room could
  already be flashed so through `/lightbar`. No limiter was seen on this path. Shows lumap makes
  store no lamp values.
- Phone: two more values a lamp, sent to the Full link only; `may_see` and `may_set` keep
  `/game/lamp/` from Show, Room, Guest and Game links, so no smaller link gains a lamp.
- OSC feedback now also sends each lamp's colour on every step of a fade.
- Held files are untouched. `show.rs` is 980 lines and `storyboard.rs` 878. No existing test was
  changed except two lines added to one. rustfmt is clean. No compile error was found.
- No name was added for `docs/ordinary-names.txt`: the new text uses *Save what is on now into this
  cue*, which the lane's `check-site-docs` will confirm or refuse.

**Tests missing:** undo after a GO, redo, forgetting during a fade, a lamp numbered 10 or more, and
the two `extra` tables. `forgetting_a_lamp_takes_it_out_of_the_cues` avoids the first by undoing in a
second editor that never had a GO.

**For the lane, once it comes back:** regenerate `docs/reference/osc.md` and the site pages of the
three changed guides with `cargo xtask docs`. The two hand-made `yes` cells agree with the generator:
its sample show has a lamp. Watch clippy's `type_complexity` on `Entry`, and in the UI test that
"GO shelf glow" and "Keep this look as a new cue" are each found once.

Nothing in the code was changed by this reading.

Verdict: send back (undo of *Forget it* after a GO, a running fade, and the stored places above can light the wrong lamp)
