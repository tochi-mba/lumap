# slider-tests-flaky-on-macos: a content's first picture arrives late, moves the slider and gives it a new id

Written 2026-12-22 from the source alone. Nothing here was built or run, and no CI log was read.

## The cause, step by step

1. The app draws content on the `lumap-content` thread (`frame.rs`, `tick`: `enable_content_thread`
   then `poll_sources(false)`, which never waits). The test harness has run frames before the test
   adds its content, so the thread is already on and `add_source` only sends a `Reload` command.
   How many frames pass before the first picture is there depends on real time and on load.
2. `source_inspector` (`panels/inspectors.rs`) drew the picture (up to 220 points high) and its
   size only once `sources.frame(id)` was there, above the controls. When it arrives:
   - the slider moves down by the height of the picture, so a press at the place read before lands
     on the picture: the speed stays exactly 1, which is what the to-do quotes;
   - the slider's id changes. `egui::Slider` takes its id from the number of widgets before it
     (`Ui::next_auto_id`: "NOT stable"), and egui remembers a drag by id (`interaction.rs`), so a
     drag that is under way stops. This half is a fault in the app too, for a person's hand.
3. The harness's own clock is not involved: `egui_kittest` adds a fixed `step_dt` to egui's time,
   sets a fixed scale and size, and a slider senses drags only, so it needs no distance or time.
   Every test in the file holds `settings_guard()`.
4. The other failure on the to-do, `slider_tests.rs:318` at ef73efb7, is not a drag: it is the undo
   count after typing in a widget's Title. The same change of id takes the focus from a text field.
   `c6f32b78` already gave those fields an id of their own.
5. The two earlier cures (scroll and wait 22 frames; two looks that agree) count frames, not the
   arrival: both looks can agree before the picture is there.

## Files changed

- `crates/lumap-app/src/editor/panels/inspectors.rs`: the picture is in a `ui.scope` that is always
  there and counts as one widget, so the ids below it stay. `source_picture` is the old code, moved.
- `crates/lumap-app/src/editor/ui_tests/mod.rs`: `content_drawn`, which waits for the content
  thread's answer (`poll_sources_now`, a condition variable, not a sleep) and lays out again.
- `crates/lumap-app/src/editor/ui_tests/slider_tests.rs`: `slider_rect` calls it, and so do the
  tests that click in the inspector of content they have just selected. No assertion changed.
- `CHANGELOG.md`, `CONTRIBUTING.md` (how to write such a test).

## Tests written (name, and the exact command that runs them)

- `a_drag_goes_on_when_the_contents_first_picture_arrives_above_the_slider`: content that gives no
  picture until told to; the picture arrives while the button is held. Without the scope the slider
  gets a new id, the speed stays near 2 and `after > 3.0` fails. It covers the change in the app.
- The change in the harness has no test of its own: only many runs show it.

`cargo nextest run -p lumap-app --all-features -E 'test(/slider_tests/)'`

## What macOS must show before the to-do is closed

Ten green macOS jobs in a row, as the to-do says. Cheaper and stronger, on a macOS runner, on
purpose only, with other tests running beside it for load:
`cargo nextest run -p lumap-app --all-features -E 'test(/slider_tests/)' --stress-count 50`
Run it on the commit before this one too: if that never fails, the green runs prove nothing. If a
slider test still fails after this change, the cause above is not the only one.

## To check by hand in the app

- Add a heavy look, select it and drag *Animation speed* at once: the drag goes on when the picture
  appears. The inspector looks as before once the picture is there.

## To check on the real rig

Nothing.

## Least sure of (the specific lines or assumptions most likely not to compile or not to work, and why)

- That this is what failed on macOS. The mechanism is in the code; that it was the one that struck
  is inferred. The time between reading the place and the press is about four frames, so the
  picture has to arrive just then, more than twenty frames after it was asked for. That needs a
  loaded runner.
- An empty scope still takes one row gap (about 6 points) before the picture arrives.
- `moved.top() > r.top() + 50.0` in the new test assumes the inspector was not scrolled.

## Left on the to-do

The runs on macOS. Other UI tests that select content and click below its picture without
`content_drawn` have the same race (`residents_tests.rs` and `param_menu_tests.rs` were not changed).
