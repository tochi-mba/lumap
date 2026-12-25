# every-surface-knows-its-part

Written 2026-12-22. Not built, not run.

## Files changed

- `crates/lumap-core/src/autoshow/cast.rs` (new): the seven parts, the card, `surface_cards`, `cast_surfaces`.
- `crates/lumap-core/src/autoshow/cast_tests.rs` (new).
- `crates/lumap-core/src/autoshow/mod.rs`: `canvases` picks the main surface by part, `Stage::light` and
  `Stage::hit` skip Keep dark and a waiting Star, `make` refuses a room that is all Keep dark.
- `crates/lumap-session/src/state/surface_parts.rs` and `surface_parts_tests.rs` (new): the cards with what the scan
  measured. `state/mod.rs`: one `mod` line.
- `crates/lumap-session/src/scan/surface/mod.rs`: `TEXT_PX` is `pub`.
- `crates/lumap-app/src/editor/panels/steps/map_inspector.rs`: the line "Part in a made show: ...".
- `crates/lumap-app/src/editor/ui_tests/surface_inspector_tests.rs`: one test.
- `docs/perform/show-maker.md`: the table of parts (the site pages need `cargo xtask docs`).
- `todo/`: this to-do rewritten to what is left, and two split off.

## Tests written

`cargo nextest run -p lumap-core autoshow::cast`
- `a_door_two_frames_and_a_box_get_the_same_parts_in_any_order`
- `one_room_has_all_seven_parts`
- `each_projector_has_its_stage_and_a_thing_with_a_name_is_the_star`
- `a_name_that_says_where_a_thing_is_does_not_make_it_that_thing`
- `hidden_and_cluttered_surfaces_are_kept_dark`
- `a_scan_that_finds_no_room_for_words_takes_the_reading_place_back`
- `a_card_measures_in_heights_of_the_picture`
- `a_made_show_keeps_the_star_dark_until_the_first_big_part`
- `a_door_that_is_the_biggest_thing_still_waits_and_another_carries_the_quiet_part`
- `a_door_that_is_all_its_projector_has_is_lit_in_every_scene` (added by the second reader)
- `a_made_show_leaves_clutter_dark_and_turns_off_what_was_on_it`
- `a_word_inside_the_name_of_something_else_does_not_count` (this and the next four: the rework)
- `what_would_dazzle_or_hide_the_way_out_is_dark_wherever_its_word_stands`
- `a_door_that_is_the_biggest_thing_is_never_hit_brighter_than_a_main_surface`
- `surfaces_kept_dark_take_no_place_from_those_that_are_lit`
- `a_refusal_names_the_surfaces_that_are_kept_dark`

`cargo nextest run -p lumap-session surface_parts`
- `a_scan_fills_in_the_card_and_without_one_it_stays_unsaid`
- `clutter_the_scan_found_on_a_surface_keeps_it_dark`

`cargo nextest run -p lumap-app the_inspector_says_the_part`
- `the_inspector_says_the_part_a_surface_plays_and_a_name_changes_it`

Existing tests this change could move: all of `autoshow::` in lumap-core, `music`, `new_show`, `party`, `beat` and
`cue_edits` in lumap-session, `music_tests` and `cue_pictures` in lumap-app.

## To check by hand in the app

- Design, Surfaces, a surface: the line under "Also called" reads well, and its hover too.
- Demo project, *Make the show*: the logo stays dark until the first loud scene, then comes in.
- Add "cables" to a surface's "Also called" and make the show again: nothing is lit on it.

## To check on the real rig

- With a surface named "door": is holding the door back until the big part worth it on the wall?
- Do the sizes that part Stage, Chorus, Line and Spark fit real rooms?

## Least sure of

- The limits at the top of `cast.rs` (0.2 of the picture is big, 5 to 1 is a line, 1.5 is alike, half under clutter
  is dark) are guesses, tried on no real room.
- The word lists are English. A dropped picture's surface may be named after its file, which can make it the Star.
- *Make the show* now gives another show on the demo and on any room with a named thing. No existing test was seen
  that needs the old one, but none was run.
- `clutter_the_scan_found...` counts on a 192 by 108 px box holding a 48 px line of text on the made-up wall of
  `beam_wall`; read from `text_bands`, not run.
- What `surface_cards` costs with a scan ("a few milliseconds a surface") is the estimate in `text_bands.rs`.
- If a door is all its projector has, it is lit from the start.

## Left on the to-do

- The show maker casts from the show file alone, not from the scan: `state/music.rs` is held by the second crew. In
  `finish_show` it needs `let parts = self.surface_parts();` and `&parts` after `&soft` in
  `autoshow::build_keeping(...)`, together with a `parts` argument in the core functions (see the to-do) and in the
  calls in `state/rebuild_song.rs` and `state/new_show/party.rs`.
- Split off as `light-walks-across-the-room`: the chase, one a beat. Left out on purpose: it is repeated flashes, so
  the flash limit, which is never written-first.
- Split off as `choose-a-surfaces-part`: changing a part with a click. Left out on purpose: it is kept in the show
  file, which is never written-first.

## Changelog line

Every surface has a part (Stage, Star, Chorus, Line, Spark, Reading place or Keep dark), shown in its inspector: a made show keeps the Star, such as a door, dark until the first big part of the music, and puts no looks on what is best kept dark.

## Second reading

Read on 2026-12-22 against the source, not built. Every name, signature, field, import and struct literal the change
uses was looked up; the numbers in the tests were worked by hand.

Fixed: the guide and the inspector's hover said "tells" where lumap guesses (English words only, sizes tried in no
room) and "no looks at all" where a look on the wall behind and room effects still cross the surface; one test added
for a door alone on its projector, lit in every scene.

What was checked:
- `autoshow/mod.rs` is touched in: the `mod`/`pub use` lines, `Canvas`, `canvases`, `Stage` (one field), the new
  `Stage::is_lit`, `Stage::light`, `Stage::hit`, `make` (the empty check and the `Stage` literal) and the head of
  `lighting`. `clear`, `build`, `build_with`, `build_keeping`, `cue_list` and the `own`/`keep_surfaces` block in `make`
  are not touched or moved. `Canvas` and `Stage` have one literal each, both updated.
- No made show is black: each projector with anything not Keep dark has a main surface, and a main surface is always
  lit. All Keep dark is refused and the project is left as it was. A show with no big part lights the Star at once.
- The cast is the same in any order: a sort by size, then id, and a `BTreeMap`; no `HashMap`.
- The Star comes in as one fade at the first big scene, and never goes back to waiting. How often light hits is unchanged.

For the lane to watch:
- Light: the main surface can now be a smaller one (the biggest is a door or is cluttered). A door that is the
  biggest thing then takes the hit of an accent (0.55) where it took the main one (0.2). No faster, but brighter over a
  bigger area. Somebody has to look at this before it lands: light and people is never written-first.
- `autoshow/mod.rs` is at 958 lines of 1000, and another crew is adding to it.
- The site's docs pages are stale until `cargo xtask docs`.
- Not confirmed: `a_scan_fills_in_the_card...` and `clutter_the_scan_found...` rest on what `text_bands` and `seen`
  measure on `beam_wall`.

Doubts about the design, none fixed here:
- A name decides much: a picture called "cable car" is kept dark, and a clock can become the Star. A room whose only
  surface is called "switch" is refused with "Add a surface in Design first", which does not say why.
- Keep dark surfaces still count among the seven biggest of a projector, so they can crowd out one that would be lit.

Verdict: ready for the lane, with doubts (the brighter hit on a big door; names that mislead the cast)

## Rework after the second reading

Written on 2026-12-22, not built, not run. In `autoshow/cast.rs`, `cast_tests.rs`, line-local edits in
`autoshow/mod.rs` (963 lines now; `keep_surfaces` and `clear` untouched) and `docs/perform/show-maker.md`.

- **The hit on a big door.** The old code had no size limit: the main surface was the biggest of its projector, by the
  box round its corners. So a surface as big as its projector's main one, or bigger, now takes the main hit (0.2) whatever its
  part (`Canvas::big`). No surface that was hit before is hit brighter now. The looks of a scene still go by the part.
- **Names.** The last word of a name says what the thing is, but for a side or a size after it ("door left"); from a
  word of place on ("by", "above") a name is not read. So "light switch" and "socket by the door" stay dark, and "cable
  car" is lit. A name with a listed thing elsewhere in it, and a clock, a radiator, a thermostat or a vent, never makes
  the Star. "Switchback" is one word, never a switch: it can be the Star, as any name of its own can.
- **Dark wherever the word stands:** mirror (throws the beam into eyes), cot and crib (a baby cannot turn away), exit
  (the way out must stay easy to see). A place ("panel by the mirror") does not
  count. These words are new; the reasons are at `NEVER_LIT`.
- **Kept dark does not count** among a projector's seven biggest. All of them are still turned off by the scenes.
- **The refusal** names the surfaces kept dark (four, then "and 2 more") and says what to do. It reaches the screen
  through `Editor::problem` (the status bar) and, for a party, through the error dialog. A project with no surface keeps the old words.

To check by hand: a project whose only surface is called "cables", *Make the show*: does the sentence fit the status bar?

Least sure of: the word lists are still guesses. A wall called "mirror wall" or a door called "exit door" is now dark, which some will not want.
A Star bigger than the main surface still shows the looks for smaller surfaces, at up to full level: not a hit, and
as slow as any scene, but look at it on the wall.

## Second reading of the rework

Read on 2026-12-22 against the source, not built. Only the rework commit was read, against the branch as it stands.
The numbers of its five tests were worked by hand and should hold.

Fixed:
- "cables on the wall" was read as a wall (its last word), and "cables at the door" as the door, so the Star: both lit.
  What stands before "on", "in", "at" or "to" now says what the thing is (`SPOT_WORDS`). `NEVER_LIT` still reads past these
  words, so "baby in the cot" stays dark. Names added to the two name tests.
- `NEVER_LIT` had "mirrors" but not "cots", "cribs", "exits": added.
- The guide said such a surface "stays dark", while a look on the wall behind still crosses it. It now says "kept dark", that
  this is a guess and not a safety check, and that a part cannot be chosen yet (`choose-a-surfaces-part` holds that).

What was checked:
- `Canvas` has one literal, and it sets `big`. It is worked out after `main`, from the same `area`, before any scene or hit is
  made. Same project, same answer: the sort is stable, and two of equal size are both `big`. The main one is always `big`.
- No hit is brighter than before this whole change: the biggest that may be lit is always `big` (0.2, as before), any other gets
  0.2 or 0.55 where it got 0.55. A surface that dark ones used to crowd out is hit for the first time, at 0.55 or less.
- No black show: `retain` drops a lit surface only after seven lit ones, so a projector with any lit surface keeps one. At most
  one Star exists, so `main` is found, and `is_lit` is true for a main surface that is not Keep dark. If its Stage is eighth or
  smaller it is dropped, and the biggest that is not the Star is the main one. A projector whose surfaces are all kept dark
  gets no looks of its own (a scanned one still gets the room effects); if that is every projector, the show is refused.
- The reasons for mirror, cot, crib and exit are written at `NEVER_LIT`. They match whole words only, capitals and a number at the
  end aside: "Exit 2" and "fire-exit" are dark; "exited", "exitway" and "exitsign" are not, and as names of their own could even
  be the Star. After a place word they do not count: "panel by the mirror" is lit.
- `Canvas` has three bools, the most clippy pedantic allows: a fourth fails the lint. `autoshow/mod.rs` is at 963 lines;
  `keep_surfaces` and `clear` are untouched.

**The writer's doubt is right: the looks can be brighter over a big area than before this change.** Before, the biggest
surface of a projector always got the `main` looks of a scene. Now, when the biggest is not the main one (a door bigger than
all the rest, or anything bigger than the Stage), `Stage::light` gives it the `accent` looks. For the same look:

| Scene | Look | Before | Now |
|---|---|---|---|
| Marble run | radar | 0.5 | 0.9 |
| Wire cube | scanner | 0.5 (with the cube at 1.0) | 1.0 (alone) |
| Everything at once | disco, which beats with the music | 0.5 (with two more) | 1.0 (alone) |
| First light | soft outline | 0.9 | 1.0 |

In most other scenes the accent looks are fewer or lower. How bright different looks are beside each other was not measured.
The top level, 1.0, is no higher than a main surface got before in other scenes.

The fix, not made here because light and people is never written-first: in `Stage::light`, choose the looks by `big`, not
`main` (the first `self.canvases[c].main`, in `let (main, output)`). The biggest surface then shows what it showed before.
`alone` stays right, as a big surface that is not the main one is itself another. It needs a test: with the door the biggest,
no cue lights `show-door-radar` over 0.5.

For the lane to watch:
- That fix, built and tested, before this lands. The change of the hit (`big`) is light too: run its test, look at it on a wall.
- `a_door_that_is_the_biggest_thing_is_never_hit_brighter_than_a_main_surface` and `surfaces_kept_dark_take_no_place...`.
- The site's docs pages are stale until `cargo xtask docs`.
- The refusal is one ASCII sentence, but for the surfaces' own names in it, which are not cut short.

Verdict: ready for the lane, with doubts (looks on a surface bigger than the main one are brighter than before in some scenes; choose them by `big` in `Stage::light`, with a test, before it lands)

## Proved by the lane

On the fourth crew's integration branch, merged on top of the pull request's tip 8eff8319 and the crew's first eleven changes, built on Linux.

- Stands at: tests pass.
- `cargo nextest run --workspace --all-features --no-fail-fast` on the merged tree: 6353 tests run: 6314 passed (1 slow), 39 failed, 16 skipped; 37 of the 39 are on the list of failures of the untouched tip, the other two (a beam test once under load, the source inspector's pattern test) passed when run again alone and each has a to-do. `cargo clippy --workspace --all-targets --all-features -- -D warnings`: finished, no warning, after the lane's two small fixes. The lane's own fix (looks by size) has a test that was seen to fail before it and pass after: `cargo nextest run -p lumap-core autoshow`: 48 tests run: 48 passed.
- Formatting, file lengths and the website's docs check pass on the same tree.
- Not done here: the Windows and macOS builds, and everything under "To check by hand" and "To check on the real rig".
