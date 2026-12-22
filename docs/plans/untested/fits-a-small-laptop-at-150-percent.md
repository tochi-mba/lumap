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
- All of the window's words scroll: `panels/looks_wrong.rs`, `scan/closer/sheet.rs`.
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
- That winit's `set_min_inner_size` leaves a maximised window maximised (it asks for the size the
  window has; read in winit 0.30.13).

## Left on the to-do

- The live console (`panels/show_mode.rs`) at 683 x 384.
- Not checked: the scan's sheet, the Co-Pilot drawer, the lab's menu, *Earlier versions* and the unused
  scans at that size. The scan's sheet scrolls as a whole, so *Stop scanning* can scroll away.

## Second reading

2026-12-22, by an agent that did not write it. Read against egui, eframe and egui-winit 0.37.0 and winit
0.30.13. Not compiled, no test run.

Widths of the top bar, from the advance widths in `assets/fonts` (paddings and gaps of `shell.rs`):

- With the bar as first written: `Output: Off` 575 points, `LIVE: 2 displays` 601, `PREVIEW WINDOW` 622,
  `BLACKOUT` with *End blackout* 604. The 652 said above cannot happen: under Blackout the pill always
  says `BLACKOUT` (`output_pill::classify`). So at 640 and 683 points Blackout was whole, except with a
  display whose long name is not `DISPLAY1` (about 656 to 732).
- At 525 points (200 % and the largest text, which the new smallest size allows) 50 to 100 points were
  missing, and they came off Blackout.

Fixed:

- `panels/shell.rs`: under 760 points the tabs get what Menu, Go live, the pill and Blackout leave, and
  scroll sideways. The workspace's *?* is not drawn there (Menu > Help has it). `output_pill.rs`: a long
  display name is cut to 10 characters there (`pill_words`).
- `panels/looks_wrong.rs`, `scan/closer/sheet.rs`: `Window::vscroll` does not shrink to its contents
  (egui `window.rs` 115 sets `auto_shrink(false)`), so both windows would have been as tall as the editor
  at every size. They use `sheet_words` now.
- `window_size.rs`: the order claimed is right (a new zoom counts from the next pass, and commands use the
  zoom of the end of the frame), but `monitor_size` is a frame later still. For one frame the least width
  was 832 points on a 683 point display, which winit answers by ending *maximised*. It now waits one frame
  more. The size told is compared in pixels, so a display scaled otherwise is told again.
- `panels/dialogs.rs`: *Save room spot* kept 160 points for its words, too many at 295 points of height.
- Three tests: Blackout clicked at its left edge at 640 and 525, the height of *It looks wrong*, and the
  smallest size told when the text is made larger.

Checked and right: Stop, confirm and cancel stand outside what scrolls, except in *It looks wrong* and the
close-up window, where they scroll with it; scroll area ids are unique per sheet; the tests' `click` scrolls
to its control first, and at 1400 x 900 no sheet scrolls; no projector window is touched (the least size
goes to the editor's window only); `frame.rs`, `shortcuts.rs` and `panels/start.rs` are not changed.

Doubts:

- The tabs' scroll bar (10 points) shows only where the tabs do not fit, under or over their lower edge.
  Look at it at 525 points. A workspace opened by its key does not scroll its tab into view.
- *Camera on* and the phone's stop button come after Blackout and may still be cut at 640 points while a
  projector is open. The camera's list is then reached from the wider window only.
- With a projector open the bar was computed, not tested: the test window would lie over it.
- `scan_first_tests` at 640 x 400 should pass: the scan card is the first thing in the left rail. It breaks
  if the coach line and the card's heading push the button below 360. No other test used `SMALLEST`.
- `every_control_of_every_workspace_can_be_reached_on_a_small_laptop` is the likeliest to fail, as said above.
- On Windows, a maximised window whose inside is lower than 304 points at 200 % would lose *maximised* when
  the least size is told. Try it there first.

Never-written-first: the top bar's change touches where Blackout stands, so it needs building, its tests and
a look before it lands.

Verdict: ready to build. Not ready to land until then.
