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
