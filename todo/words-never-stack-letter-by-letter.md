---
id: words-never-stack-letter-by-letter
title: Right panel: words and buttons never break letter by letter
status: open
priority: 1
area: ui
files: [crates/lumap-app/src/editor/panels/inspectors.rs, crates/lumap-app/src/editor/panels/mod.rs, crates/lumap-app/src/editor/panels/steps/rules_ui.rs, crates/lumap-app/src/editor/panels/steps/map_inspector.rs, crates/lumap-app/src/editor/panels/steps/sync_mode_ui.rs, crates/lumap-app/src/editor/ui_tests/layout_tests.rs]
depends: []
added: 2026-12-22
---
Seen 2026-12-22 by drawing the real editor (lavapipe) at 1400 x 860, 1280 x 720 and 911 x 512 points (a 1366 x 768 laptop at 150 %) and looking at the pictures. What the pictures show. In the right panel a word that does not fit is broken into single letters, one under another, and its button or combo grows to match:
- 1280 x 720, Ambient, Automations: "Try it" and "Delete" on a rule are columns of letters, drawn over the end of the rule's name; "AND IF no show running" is another.
- 1280 x 720, Interactive, Creatures: the "MIDI" button after Path and Scale reads M, I, D, I downwards.
- 1400 x 860, Perform, Music: "Audio and video sync" breaks as "Aud / io / and / vide / o / syn / c" beside a combo seven lines high.
- 911 x 512, Design and Rig: "Source" beside its combo is "S / o / ur / c / e", "Display" is "Disp / lay", and card titles end as "Colour ..." and "Edge ble...". The panel also gets a sideways scroll bar.

Why (read in the code). `inspector` in `panels/inspectors.rs` sets `wrap_mode = Wrap` for the whole panel, so a label or button left with 10 points wraps by letter instead of moving to the next line. The rule row is `card_header` in `steps/rules_ui.rs`: a checkbox with the name, then right-to-left buttons in what is left. The MIDI button is `midi_learn_button` in `panels/mod.rs`. The combos are `ComboBox::from_label`, which puts the name to the right of a fixed-width box.

What is wanted.
- A button's text never wraps. Give the shared helpers (`midi_learn_button`, the small row buttons) no-wrap text, and let the row wrap instead.
- A rule row: the name takes what is left and ends in "..." with the whole name on hover; "Try it" and "Delete" always keep one line. When the panel is too narrow for both, the buttons go on a second line.
- One helper for "a combo with a name" in this panel: name and box on one line when both fit, otherwise the name above the box at full width. Use it for Source, Blend, Display, Test pattern and Audio and video sync first; the rest can follow.
- No sideways scroll bar in the right panel at any of the three sizes.

UI/UX: nothing new to press and no words change. Accessible names stay as they are, so tests and screen readers still find "Source" and "Try it: <rule>".

Done looks like: a UI test draws Rig, Design (a surface on each of its three tabs), Ambient with one rule, Interactive with a creature, and Perform with a song, at the three sizes, and fails when a button in the right panel is taller than two text rows or when a one-word label is taller than one row. It must fail on the code of today.

Size: one change.

## Docs & ADRs to update

- User documentation pages: `docs/ambient/` and `docs/perform/music.md` only if a picture there shows the old layout, else N/A.
- UI copy, glossary & validation: `docs/terms.json` and `docs/ordinary-names.txt` only if a word on screen changes; then `cargo xtask docs`.
- `CHANGELOG.md`: one line under Fixed or Changed.
- Pictures: rerun the ignored `render_doc_screenshots` test and commit the images if this screen is in them.
- Architecture Decision Record: none expected.
