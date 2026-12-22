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

## Second reading 2026-12-22

Read only: not built, not run.

**A press that straddles the shift is safe.** egui 0.37 (`interaction.rs`, `interact`) keeps the id
that was pressed and clicks that id on release, wherever it is drawn by then; the press is tested
against the picture of the frame before, the one the person saw (`hit_test.rs`). The ids are by file
(`UiBuilder::scope_id` sets the child's `unique_id`, and its widgets count on from there), so the
version pressed is the version put back. A button that was grey at the press never clicks.

**A press just after the shift was not safe.** Aimed at a row while the buttons were grey, made after
the new row came in on top: another version was under the pointer, and pressable at once. Fixed: the
buttons stay grey for 0.5 s after a new list has moved the rows (`MOVED_FOR`). One frame would not
do: a hand already on its way needs a few tenths of a second. A press later than that is on a row the
person has had time to see.

**A wrong version can be undone.** `put_back_version` keeps what is open now, unsaved edits included,
as a version first and puts nothing back if that fails; then the change is one undo step, and Undo
brings back the project from memory. As any Undo, it leaves values set live, where the walk's photos
are, and a film's place alone.

**The test hook** (`held`, `hold_news`, `let_news_in`, `holds_a_list`) is all `#[cfg(test)]`: a real
build has no field to stay held. If the reading thread died, the buttons would stay grey (before,
the spinner stayed); Close and Undo still work.

**Names and ids.** The id is the whole path, so the same file name in two folders is two ids. The
accessible names are the times, which `reader.rs` keeps apart (seconds, then a number).

Added: `a_press_just_after_the_rows_moved_puts_nothing_back`. Without `moved_at` the press puts
"three" back. It counts on 0.25 s a harness frame: drawn at 0.25 s, pressed on what that frame drew.

For the lane, first:
`WGPU_BACKEND=vulkan cargo nextest run -p lumap-app --all-features -E 'test(/versions_tests/)'`.
Most likely not to compile: `#[cfg(test)] { ... return; }` before `self.take(news, ctx)` in
`take_news` (a lint more than an error); `accesskit_node().id()` in the test; `same_places` with
`self.rows.as_ref()`. Most likely to fail: `still_at` for Close, by the list's fixed height.

## Last reading 2026-12-22

**READY** for the lane. Read only: not built, not run. Only the 0.5 s was read. No code changed.

- **The clock** is egui's `time`, which eframe sets from the computer's clock at each frame. If frames
  stall, the time goes on, and the next frame ends the wait. `let_the_rows_rest` asks for that frame
  itself. Nobody is stranded.
- **Close and Undo** never look at `why_none`: they are never grey.
- **A folder being written to** cannot keep the buttons grey. The list is read once when the window
  opens and once after each press on *Put this one back* or *Undo*, never by itself, and each reader
  sends one list. Each list greys the buttons once.
- **What the person is told** in the 0.5 s, on hover: "lumap is reading the list again. This takes a
  moment." By then it has been read. Harmless, and can wait.
- **The test.** The harness runs one frame of 0.25 s for each event. The press is tested against the
  buttons drawn at 0.25 s, which are grey; the release comes later and clicks nothing. Without the
  fix they are pressable at 0.25 s, and "three" comes back. A longer harness frame makes the test
  fail; a shorter one keeps it true. It could pass by accident only if the top row were scrolled out
  of sight: three rows fit in the window at 1400x900 (by sum, not seen).
