# A sound's place, dragged by hand

Written 2026-12-22. Not built, not run.

## Files changed

- `crates/lumap-app/src/editor/panels/steps/ambient/sound_place.rs` (new): the *From here...* button, the
  picture, the arrow keys, the two numbers, and the tests.
- `crates/lumap-app/src/editor/panels/steps/ambient/inspector.rs`: one call under *Piece sound*.
- `crates/lumap-app/src/editor/panels/steps/ambient.rs`: the `mod` line.
- `docs/ambient/sound.md`, `docs/ambient/pieces.md`, `docs/terms.json`, `todo/sound-placed-by-hand.md`.

It writes `PieceSound::at` and `PieceSound::depth`, which the show file already has. No field is new.

The four new names on screen (*From here...*, *Sound across*, *Sound far away*, *Back to the piece*) are one
term in `docs/terms.json`, explained in `docs/ambient/sound.md`, so `docs/ordinary-names.txt` needs no line.

The glossary, made from that list, and the site pages need `cargo xtask docs`.

## Tests written

All in `sound_place.rs`, through the whole app's window:
`cargo nextest run -p lumap-app sound_place`

- `a_sound_is_dragged_along_the_wall_and_away_as_one_undo_step_and_saved`
- `a_sound_dropped_on_its_piece_belongs_to_the_piece_again`
- `the_arrow_keys_move_the_sound_and_the_button_puts_it_back`
- `each_sound_and_both_numbers_have_names`
- `a_sound_on_a_track_says_so_and_has_no_picture`

## To check by hand in the app

- Ambient, pick a piece with a sound, *From here...*: the picture fits the panel at its narrowest,
  and the names beside the grey dots can be read.
- Drag the dot with the scene up: the sound moves without a click or a gap. Undo puts it back in one step.
- Tab to the picture: the ring shows, the arrows move the dot, and Tab leaves it again.
- Type a number and press Enter: one undo step.

## To check on the real rig

- Two speakers: a sound dragged from the left edge to the right goes from left to right, and dragged up
  it grows quieter and duller.
- Two projectors: the dot covers the piece's own projector, so its left edge is the middle of the room for
  a piece on the right one.

## Least sure of

- That the live sound follows the drag: read in `lumap-sources/src/ambient_sound.rs` (`scene_key` holds
  the sound, `update_sounding` sets the new place), not heard.
- That the hover-only areas of the other dots never take a drag from the picture (read in egui's
  `hit_test.rs`).
- The panel scrolls while a test drags: the tests scroll the picture into view and wait 20 frames first.
- `keep_room_ambient` writes the room file after each arrow press, as the room canvas does after a drag.

## Left on the to-do

Never written first, because each needs a new field in the show file: a sound beside or behind you
(`place`) with its address, the snaps to behind, left and right and the hatched area; the line a sound walks;
*+ Sound only*. Also left: the lines for quiet hours and for no speakers set up.

## Changelog line

A piece's sound can be put where you want it: *From here...* under *Piece sound* opens a small picture of the room where you drag it along the wall and farther away.

## Second reading

Read, not built.

- Checked against the source: every name, signature, import and field in `sound_place.rs`, egui 0.37,
  egui_kittest and kittest included; the module line and the call; formatting; ASCII only.
- No field is new and no serde shape changes: only `PieceSound::at` and `depth` are written.
- Edits go through `Editor::edit_ambient_live`, then `commit` and `keep_room_ambient`, as the room
  canvas does for a zone. A drag merges into one `SetAmbient` step; each arrow press ends the step before
  it and its own.
- The numbers of the tests, by hand: the left wall runs from 0.03 to 0.98, so its middle is 0.505. The drag to
  0.52 is inside the snap of 0.03, and one arrow press gives 0.515. The tests use the shared `drag`.
- Fixed: the names check, with one term in `docs/terms.json` instead of four lines in the held
  `docs/ordinary-names.txt`. It is marked `H`, so no page gets a link by itself and no label needs a description.
- Fixed: a dot that was clicked or dragged now takes the keyboard, as the corners of the first light do.
  Before, the arrow keys did nothing until the picture was reached with Tab, which the guide does not say.
  The snap test presses an arrow after its drag to hold this.
- Fixed: the tests scroll the picture into view twice before a drag, as `click` does for a long panel.
- Not confirmed: that the live sound moves without a gap (the voice is kept and only its place is set, by
  reading), and that the picture has come to rest when a test drags.
- Watch when it compiles: run `cargo xtask docs` and commit the glossary and the site with it, before
  `check-site-docs`.
- For later: in show mode a drag is not autosaved at its end, as a zone moved on the room canvas is not.

Verdict: ready for the lane

## Proved by the lane

On the fourth crew's integration branch, merged on top of the pull request's tip 8eff8319, built on Linux.

- Stands at: tests pass.
- `cargo nextest run -p lumap-core -p lumap-vision --all-features --no-fail-fast`: 1546 tests run: 1545 passed, 1 failed, 2 skipped; the one failure, `every_reading_s_error_is_honest_on_twelve_drawn_rooms`, also fails on the pull request's tip. `cargo nextest run -p lumap-session -p lumap-app --all-features --no-fail-fast`: 3190 tests run: 3156 passed (1 slow), 34 failed, 8 skipped; the same 34 fail on the untouched tip 8eff8319 (34 run: 0 passed, 34 failed), none is this change's. `cargo clippy --workspace --all-targets --all-features -- -D warnings`: finished, no warning.
- Formatting, file lengths and the website's docs check pass on the same tree.
- Not done here: the Windows and macOS builds, and everything under "To check by hand" and "To check on the real rig".
