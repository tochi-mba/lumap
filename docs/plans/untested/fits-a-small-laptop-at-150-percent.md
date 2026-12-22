# fits-a-small-laptop-at-150-percent

Written 2026-12-22. Not compiled, no test run, no picture looked at.

## Files changed

- `crates/lumap-app/src/editor/window_size.rs`: smallest window 640 x 400 points (was 800 x 500), and
  less on a display with less room (1366 x 768 at 200 % leaves 683 x 304), told to Windows before the
  window is maximised. With larger text the smallest size is told once the new zoom counts, and
  again when the window's display changes.
- `crates/lumap-app/src/theme/primitives.rs`, `theme.rs`: `sheet_words` (the words of a sheet scroll,
  its buttons do not) and `TIGHT_BAR` (760 points).
- `crates/lumap-app/src/editor/panels/shell.rs`: under 760 points the top bar drops its padding, the
  wordmark and the Starter/Studio button, which moves to Menu.
- Fixed widths gone and words scroll: `panels/steps/game_kit.rs`, `panels/steps/film_kit.rs` (two sheets).
- Words scroll: `help_topics.rs` (the address sheet), `panels/steps/party_over.rs`,
  `panels/output_pill.rs` (the menu), `scan/align/sheet.rs`.
- The whole window scrolls: `panels/looks_wrong.rs`, `scan/closer/sheet.rs`.
- Lower least heights: `panels/settings.rs`, `panels/golive.rs`, `panels/dialogs.rs` (shortcuts),
  `panels/steps/screens_picker.rs`.
- `CHANGELOG.md`, `docs/get-started/window.md`, `docs/get-started/top-bar.md`. Site docs not regenerated.

## Tests written

- `ui_tests/small_window_tests.rs` (nine tests, at 683 x 384, 640 x 400 and 525 x 295):
  `cargo nextest run -p lumap-app --all-features -E 'test(/small_window_tests/)'`
- `window_size.rs`, `a_small_laptop_never_gets_a_window_larger_than_its_display`; and
  `it_opens_at_the_size_it_was_last_given` now expects 800 x 500 pixels at 125 % for a nonsense size,
  because the smallest window it pins is what this to-do changes:
  `cargo nextest run -p lumap-app --all-features -E 'test(/window_size/)'`
- `party_over.rs`, `its_answers_stay_in_a_very_low_window`:
  `cargo nextest run -p lumap-app --all-features -E 'test(/party_over/)'`
- Existing tests most likely to notice: `test(/layout_tests|scan_first_tests|text_size_tests|shell_tests|every_control_tests|a11y_tests|film_kit|game_kit|help_topics|output_pill|align_tests|looks_wrong|web_page_tests/)`

## To check by hand in the app

- Windows, 1366 x 768 (or that resolution set on a larger screen) at 150 % and 200 %: the window opens
  maximised, its bottom edge is above the taskbar, and it can be made smaller and restored.
- The same with Settings > Text size > Larger, changed while the window is maximised: it stays maximised.
- Drag the window from a large display at 100 % to the small one at 200 % and back.
- Open each sheet there; in *It looks wrong*, pick a drawing and see whether the answer below it is noticed.
- At a usual size every sheet looks as before.

## To check on the real rig

Nothing: no change on the projector.

## Least sure of

- Every number for the top bar was worked out from the Inter font's widths, not drawn. With `Output: Off`
  it needs about 604 points, with `LIVE: 2 displays` about 631, with `PREVIEW WINDOW` and *End
  blackout* together about 652 (over at 640, fine at 683). A camera mark or a phone's stop button beside
  those does not fit and is cut at the left end of the strip.
- `every_control_of_every_workspace_can_be_reached_on_a_small_laptop` is the test nobody can vouch for:
  the canvas toolbar, the coach line, Perform's strip and the status bar were read only in part, and
  may take more height or width than there is. What it names is the work left.
- `scan_first_tests` uses `SMALLEST`, so it now asks for *Scan the room* above the fold at 640 x 400.
- That a `ScrollArea` with equal `min_scrolled_height` and `max_height` shrinks to short words inside a
  modal and an area (Settings already does it in a window).
- That `Window::vscroll` with a default height as tall as the window leaves *It looks wrong* and the
  close-up window as tall as their contents and no taller (read in egui 0.37, not seen).
- That winit's `set_min_inner_size` leaves a maximised window maximised (it asks for the size the
  window has; read in winit 0.30.13).

## Left on the to-do

- Text size *Larger* at 200 % leaves 525 x 295 points: Menu, Go live, the workspaces and Settings are
  meant to fit, but the top bar's *Blackout* is cut off there. Blackout is not written-first work, so it was left
  (`B` and Perform's own button are untouched).
- The live console (`panels/show_mode.rs`) at 683 x 384, for the same reason.
- Not checked: the scan's sheet, the Co-Pilot drawer, the lab's menu, *Earlier versions* and the unused
  scans at that size. The scan's sheet scrolls as a whole, so *Stop scanning* can scroll away.
