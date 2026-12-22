---
id: fading-bar-you-can-read
title: Perform: the bar that says a fade is running can be read
status: open
priority: 3
area: ui
files: [crates/lumap-app/src/editor/panels/steps/bus.rs, crates/lumap-app/src/editor/ui_tests/bus_tests.rs]
depends: []
added: 2026-12-22
---
Seen 2026-12-22 by drawing the real editor (lavapipe) at 1400 x 860, 1280 x 720 and 911 x 512 points (a 1366 x 768 laptop at 150 %) and looking at the pictures. What the pictures show. Perform during a crossfade, all sizes: beside "Next: 2 - Warm wash" there is a bar 90 x 10 points with the word "fading" in it. The word is taller than the bar, so its top and bottom are cut off, and it is white on the bright Signal fill, so it cannot be read once the bar passes it.

Where it lives (read). `transport` in `steps/bus.rs`: `egui::ProgressBar::new(...).desired_width(90.0).desired_height(10.0).fill(SIGNAL).text("fading")`.

What is wanted. The bar with no text in it, 6 points high, and the words beside it: "Fading to Warm wash, 2 s left". The words take the place of "Next: ..." while the fade runs, so the row does not get longer. A paused fade says "Fade held".

UI/UX: words in the usual text colour; the bar has an accessible name ("Fade to Warm wash") and its value. The row does not change height when a fade starts or ends, so GO never moves under the pointer. The same words in the live screen if it uses this row.

Done looks like: a UI test starts a 5 second fade, finds "Fading to" with the cue's name and falling seconds, and checks that the GO button's rectangle is the same before, during and after the fade.

Size: one change.

## Docs & ADRs to update

- User documentation pages: `docs/perform/cues.md` if it names the bar.
- UI copy, glossary & validation: `docs/terms.json` and `docs/ordinary-names.txt` only if a word on screen changes; then `cargo xtask docs`.
- `CHANGELOG.md`: one line under Fixed or Changed.
- Pictures: rerun the ignored `render_doc_screenshots` test and commit the images if this screen is in them.
- Architecture Decision Record: none expected.
