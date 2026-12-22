---
id: choices-look-like-choices
title: A choice looks like a choice: Room, Show and Control, creatures, Practice wall
status: open
priority: 3
area: ui
files: [crates/lumap-app/src/editor/panels/steps/ambient/studio.rs, crates/lumap-app/src/editor/panels/steps/controllers.rs, crates/lumap-app/src/editor/panels/steps/residents.rs, crates/lumap-app/src/editor/panels/steps/map.rs, crates/lumap-app/src/theme/switches.rs, crates/lumap-app/src/editor/ui_tests/switch_tests.rs]
depends: []
added: 2026-12-22
---
Seen 2026-12-22 by drawing the real editor (lavapipe) at 1400 x 860, 1280 x 720 and 911 x 512 points (a 1366 x 768 laptop at 150 %) and looking at the pictures. What the pictures show. The app has one good way to show "one of these": a frame with a ring in it, filled when chosen (left and right, Surfaces and Library, Storyboard and Cue list). Four places do it otherwise:
- Ambient, "Room": "On Now", "Auto Between Shows" and "Off" are bare words in a row and only the chosen one has a ground. "Room On Now" reads as a sentence that says the room is on.
- Perform, right: "Show" is a solid bright block like the main button of a page, "Control" a plain button. A bright block means "press me" everywhere else, and here it is the tab that is open.
- Interactive, Creatures: the list of pets and illusions is bare words.
- The bar over the canvas: "Practice wall" is a bare word when off.

Where it lives (read). `room_switch` in `steps/ambient/studio.rs` (`Button::selectable`), the tab row of `panel` in `steps/controllers.rs` (`Button::new(...).fill(SIGNAL)`), the `selectable_label` in `steps/residents.rs`, `toolbar` in `steps/map.rs`. The good ones are `theme::choice`, `theme::toggle` and `theme::Switch`.

What is wanted. Use `theme::choice` for the first three and `theme::toggle` for Practice wall (skip that one if `canvas-toolbar-tidy-at-every-width` moved it into a menu). The little dot that says something is running behind the tab stays, with a word on hover ("Music is ready").

UI/UX: the chosen one shows by its ring and its frame, not by colour alone; each says "selected" or "on" to a screen reader. After the change a solid bright fill is only ever the main action.

Done looks like: a UI test finds the four groups with their toggled state in the accessibility tree and switches each; a source check, or a line in the review list, that `.fill(crate::theme::SIGNAL)` is used only in `theme/`.

Size: one change.

## Docs & ADRs to update

- User documentation pages: `docs/ambient.md` and `docs/perform/control.md` if their pictures show the old rows.
- UI copy, glossary & validation: `docs/terms.json` and `docs/ordinary-names.txt` only if a word on screen changes; then `cargo xtask docs`.
- `CHANGELOG.md`: one line under Fixed or Changed.
- Pictures: rerun the ignored `render_doc_screenshots` test and commit the images if this screen is in them.
- Architecture Decision Record: none expected.
