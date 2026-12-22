# earlier-versions-list-keeps-its-rows-while-it-reads

Written 2026-12-22. Nothing here was compiled or run; only `rustfmt` and `todo.py check` were.

## Files changed

- `crates/lumap-app/src/editor/panels/versions.rs`: the old rows stay while the list is read
  again, with *Put this one back* greyed out and a reason on hover; the spinner is only for the
  first read. The list is always as high as the window allows while it has rows, so *Undo putting
  it back* and *Close* under it do not move. Each row goes by its file, not by its place. Two
  fields that exist only in tests (`hold`, `held`) keep the thread's news from the window.
- `crates/lumap-app/src/editor/ui_tests/versions_reread_tests.rs` (new), `ui_tests/mod.rs`.
- `CHANGELOG.md`, `docs/reference/whats-new/0-16.md`. The site docs are not regenerated.

How a version is put back, undone, kept or deleted is not touched.

## Tests written

- `cargo nextest run -p lumap-app --all-features -E 'test(/versions_reread_tests/)'`
  - `undo_stays_under_the_pointer_when_the_list_comes_in_during_the_press`
- Touched by it:
  `cargo nextest run -p lumap-app --all-features -E 'test(/versions_tests|unused_scans|every_control|a11y/)'`

## To check by hand in the app

- A show with one or two earlier versions: the window is now as tall as with twenty, with empty
  room under the rows. Is that fine to look at?
- A saved show with no earlier version: the window is tall while it looks, then small.
- Put one back and press *Undo putting it back* at once, also at 800x500.

## To check on the real rig

Nothing: it never reaches the projector.

## Least sure of

- That `min_scrolled_height` with `auto_shrink` off gives the list its full height from the first
  frame (read in egui 0.37's `scroll_area.rs`, not seen).
- The test's press lasts three frames of 0.25 s, under egui's 0.8 s for a click. A changed frame
  length in `harness` would break it.
- That the notice over the list has settled before the test notes where the buttons are. The notice
  itself still moves them once, when it appears or its words change; that is at the press.
- That a greyed button gives up the keyboard's focus, so *Close* takes it as before.

## Left on the to-do

- `versions_tests.rs` is another crew's now. On this base it waits for two rows after opening, which
  is still needed, and has no wait for three rows. If their copy has one, it can go.

## Second reading

2026-12-22, by an agent that did not write it. Read only: nothing was built or run.

Checked and found right:
- Names, types, borrows, the test's helpers and the two test-only fields at the one place `Open` is built.
  `rustfmt --edition 2021` (the workspace's) is clean.
- Which file a press acts on is unchanged: the button still sends that row's own `row.file`, and
  `run_versions`, `put_back_version` and the store are not in the diff. The window deletes nothing itself.
- A press on a greyed row cannot act, also when the rows come in before the release. egui 0.37 takes the click
  sense from a disabled widget before it looks for what was pressed (`hit_test.rs`), notes what was pressed
  only at the press (`interaction.rs`), and needs the button enabled again at the release, for the mouse,
  Enter and a screen reader alike (`context.rs`). News is taken in before a frame is drawn, so the frame
  that shows the new rows is the first that can act on them.
- News of the reading before cannot end the wait: a new `Reader` has a new channel and the old one is dropped.
  If the thread cannot start, that comes as `Rows(Err)` and the wait ends. If it dies, the rows stay greyed
  (before: a spinner for ever); Undo and Close work.
- Rows cannot collide. Each is one file of one folder, so paths differ even when two versions are of the same
  second (their names on screen get a number). egui also mixes the place in the list into the id, so a press
  begun on a row that then moves is dropped, never taken for another row.
- `hold` and `held` are not compiled outside tests. In a test the news still comes from the real thread and
  goes through the same `match`; it only waits.
- `min_scrolled_height(max_h)`, `max_height(max_h)` and `auto_shrink` off down: `scroll_area.rs` takes the
  smaller of the room and `max_h`, raises it to `max_h`, and does not shrink it. So the list is `max_h` high
  from the first frame, whatever is in it. The width is always the full one now, also for a short text.
- The press in the test is 0.75 s against a limit of 0.8 s. Not flaky: the harness has a clock of its own,
  0.25 s a frame, one event a frame, however slow the computer is.
- The test fails without the change: the rows would be gone at once.

Fixed: nothing needed it.

Doubts, none that stops it:
- A show with one version gets a list up to 560 points high with some 400 of them empty. That is what keeps
  Undo and Close still, and the to-do asks for that. Fine to land; if the owner dislikes it when looking, the
  cure is a to-do for a lower height for a short list with room for one more row, since putting one back adds
  one.
- The notice over the list moves the window's parts once when it first shows or gets longer
  (`panels/versions.rs`, `sheet`). It is there from the click on, so not under a later press.

The change is only to how the list is drawn, but the window puts a person's saved work back. Have its test and
`versions_tests` pass before it lands.

Verdict: ready to build.
