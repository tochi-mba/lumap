# A sound's place, dragged by hand

Written 2026-12-22. Not built, not run.

## Files changed

- `crates/lumap-app/src/editor/panels/steps/ambient/sound_place.rs` (new): the *From here...* button, the
  picture, the arrow keys, the two numbers, and the tests.
- `crates/lumap-app/src/editor/panels/steps/ambient/inspector.rs`: one call under *Piece sound*.
- `crates/lumap-app/src/editor/panels/steps/ambient.rs`: the `mod` line.
- `docs/ambient/sound.md`, `docs/ambient/pieces.md`, `todo/sound-placed-by-hand.md`.

It writes `PieceSound::at` and `PieceSound::depth`, which the show file already has. No field is new.

Wanted in a held file, `docs/ordinary-names.txt`, under
`# says what it does where it stands: a button, a field, a heading, a short message`
(`cargo xtask check-site-docs` fails without them):

```text
Back to the piece
From here...
Sound across
Sound far away
```

The site pages made from the two guides need `cargo xtask docs`.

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
