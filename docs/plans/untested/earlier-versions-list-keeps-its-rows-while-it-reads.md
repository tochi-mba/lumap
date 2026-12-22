# earlier-versions-list-keeps-its-rows-while-it-reads: the list, Close and Undo stay put while the list is read again

Written by reading on 2026-12-22. Not built, not run.

## Files changed

- `crates/lumap-app/src/editor/panels/versions.rs`: the old rows stay, greyed out, while a new list
  is read; the list and the sentence over it share one fixed height; each row's widgets are named
  by the version's file; three `#[cfg(test)]` methods and one field that hold the news back.
- `crates/lumap-app/src/editor/ui_tests/versions_tests.rs`: one new test and two helpers.
- `docs/get-started/files.md`, `CHANGELOG.md`: a sentence each.

**The generated pages under `site/docs` need `cargo xtask docs`.**

Which versions are kept or deleted is not touched: nothing in `lumap-session` changed.

**Could the list put back the wrong version?** Not through the old code's order of events, as the
rows were gone while it read. But a row's button was named by its place, so with rows that stay, a
press on one could have become a click on the version that moved into its place. Two things stop
that: nothing can be pressed while the list is read, and each button now belongs to its version's
file. What is asked for (`Do::PutBack`) always was the file itself.

## Tests written (name, and the exact command that runs them)

`WGPU_BACKEND=vulkan cargo nextest run -p lumap-app --all-features -E 'test(/versions_tests/)'`

- `the_rows_stay_while_the_list_is_read_again_and_undo_does_not_move`: fails without the change at
  "the old one stands" (the rows were a spinner). Each part has its own check: without the grey
  buttons, the press on the other version puts it back; without the fixed height, Close or Undo has
  moved; without the names by file, the third check of the widgets' ids fails.
- The other tests there are unchanged. The to-do's "waits for three rows" were no longer in the file.

## To check by hand in the app

- A show with 1, 3 and 20 versions: put one back, undo it at once, again and again without moving
  the mouse off the button. Nothing jumps, nothing flashes.
- The same in a small window (900 x 640 and less) and at the largest text size.
- With one version only, whether the empty space under the row looks wrong.

## To check on the real rig

Nothing: this never reaches the projector.

## Least sure of

- The fixed height: `min_scrolled_height(room)`, `max_height(room)` and `auto_shrink([true, false])`
  together should give exactly `room` in egui 0.37 (read in `scroll_area.rs`, not seen). A list of
  one or two versions therefore has empty space under it: the price of buttons that never move.
- The buttons still move once when the first read ends with no version or an error, as that window
  shrinks to its sentence; and in a very low window, when what was said leaves the list under 60 points.
- The new row comes in on top, so the rows under it go down by one as the buttons turn from grey to
  pressable. A person who presses just then, aiming at an older place, gets the version that is
  now there. It says which one it put back, and Undo reverses it.
- While greyed, a row still says how it differed from the show before the change.
- The test's time: a harness frame is taken as 0.25 s, and a press over 0.8 s is no click. It
  releases after 0.5 s. If the default frame changes, the release does nothing.
- `accesskit_node().id()` printed with `{:?}` as the widget's identity in the test.

## Left on the to-do

Nothing but the proving.
