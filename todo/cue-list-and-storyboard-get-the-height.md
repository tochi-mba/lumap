---
id: cue-list-and-storyboard-get-the-height
title: Perform: the moments and the running order get the room, not the settings above them
status: open
priority: 2
area: ui
files: [crates/lumap-app/src/editor/panels/steps/show.rs, crates/lumap-app/src/editor/panels/steps/storyboard.rs, crates/lumap-app/src/editor/panels/steps/record.rs, crates/lumap-app/src/editor/ui_tests/show_tests.rs]
depends: []
added: 2026-12-22
---
Seen 2026-12-22 by drawing the real editor (lavapipe) at 1400 x 860, 1280 x 720 and 911 x 512 points (a 1366 x 768 laptop at 150 %) and looking at the pictures. What the pictures show. The left panel of Perform is where the show is run, and its list is the smallest thing in it.
- 911 x 512, Storyboard: the heading, the bright button, Countdown and "Keep this look as a new cue" fill the panel. The cards get about 15 points: no moment can be read or played.
- 911 x 512, Cue list: "Recording" fills what is left and "Running order" is below the window, out of reach, because the panel itself does not scroll.
- 1280 x 720, Cue list: the first cue is cut in half and the other two are out of sight; 1400 x 860 shows one cue of three.
- Scrolling with the wheel moves whichever of the two inner lists is under the pointer, so the page seems stuck.

Where it lives (read). `cue_list` in `steps/show.rs`: the new-cue row, `countdown_settings`, then a scroll area for Recording with `max_height((available_height - RUNNING_ORDER).max(120.0))` (`RUNNING_ORDER` is 200), then `running_order` with a scroll of its own. `panel` in `steps/storyboard.rs`: `top_capture_bar`, then a scroll area with `max_height((available_height - 6.0).max(120.0))`: the 120 is asked for even when only 15 are left.

What is wanted.
- The list comes first and takes the height. The settings that are used once (New cue with its name and fade, Countdown, Recording) fold under it or above it, closed by default, each one line high when closed. What a person opened stays open.
- One scroll for the whole panel when the window is under about 640 points high.
- At 911 x 512 at least two whole moments or two whole cues can be seen without scrolling, and three at 1280 x 720.

UI/UX: a folded line says its state in words: "Recording: off", "Countdown: 5 s". The keys Space and C work as now. While the show is live the panel already hides the settings; keep that. Do not move Recording to another workspace in this change.

Done looks like: a UI test with three cues draws both views at the three sizes and finds the Play (or GO) button of the first two cues inside the window without scrolling; it opens Recording at 911 x 512 and reaches its last button and the last cue with the wheel.

Size: one change.

## Docs & ADRs to update

- User documentation pages: `docs/perform/cues.md` and `docs/perform/recording.md` (where the controls are).
- UI copy, glossary & validation: `docs/terms.json` and `docs/ordinary-names.txt` only if a word on screen changes; then `cargo xtask docs`.
- `CHANGELOG.md`: one line under Fixed or Changed.
- Pictures: rerun the ignored `render_doc_screenshots` test and commit the images if this screen is in them.
- Architecture Decision Record: none expected.
