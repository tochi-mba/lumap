---
id: one-way-to-keep-a-moment
title: Perform: one button keeps what is on the wall, and one word names it
status: open
priority: 2
area: ui
files: [crates/lumap-app/src/editor/panels/steps/storyboard.rs, crates/lumap-app/src/editor/panels/steps/show.rs, docs/terms.json, crates/lumap-app/src/editor/ui_tests/show_tests.rs]
depends: []
added: 2026-12-22
---
Seen 2026-12-22 by drawing the real editor (lavapipe) at 1400 x 860, 1280 x 720 and 911 x 512 points (a 1366 x 768 laptop at 150 %) and looking at the pictures. What the pictures show. Perform, Storyboard, at every size: a wide bright "+ Save current room as moment" and, two lines under it, a small "Keep this look as a new cue". Both keep what is on the wall now. The difference (a 1 second fade against the name and fade typed on another tab) is only in the hover text. The heading says "Moments", the next tab says "Cues", the status bar says "Next cue" and the guide line says "Store cues (C)". A newcomer cannot tell that a moment and a cue are the same thing. The card that is on has a pill "live" while the top bar says "Output: Off".

Where it lives (read). `top_capture_bar` in `steps/storyboard.rs` (`editor.store_moment()` and `editor.store_cue(...)`); `store_row` in `steps/show.rs`; the pill is `pill_tone(ui, "live", ...)` in both files. `one-word-for-one-thing` already keeps "Live" for the locked show; take the pill here and leave a note there.

What is wanted.
- One button in the Storyboard: "Keep this look", as wide as the panel. It does what `store_moment` does. The second button goes from the Storyboard; the Cue list keeps its own row with name and fade.
- One word on both tabs. "Cue" is the word of the manual, the keys, OSC and the phone, so the Storyboard's heading becomes "Cues" with "3 cues" beside it. Storyboard and Cue list stay as the names of the two views. If the owner prefers "moment", change the other side, but not both.
- The pill of the cue that is on says "on now", as the library tile does.
- C keeps doing what the Storyboard's button does; see `keys-dead-c-and-sheets-that-eat-escape`.

UI/UX: hover: "Keeps what is on the wall now as the next cue, with a 1 second fade. Key: C." After a press the status line says "Kept as cue 4". One undo step.

Done looks like: a UI test opens the Storyboard, finds exactly one button that stores, presses it, and finds a new card and the status line; a second test reads both tabs and finds no "moment" on screen.

Size: one change.

## Docs & ADRs to update

- User documentation pages: `docs/perform/cues.md`, `docs/perform/show-maker.md`, `docs/get-started/` where the button is named; `docs/terms.json` (moment goes into 'also' of cue).
- UI copy, glossary & validation: `docs/terms.json` and `docs/ordinary-names.txt` only if a word on screen changes; then `cargo xtask docs`.
- `CHANGELOG.md`: one line under Fixed or Changed.
- Pictures: rerun the ignored `render_doc_screenshots` test and commit the images if this screen is in them.
- Architecture Decision Record: none expected.
