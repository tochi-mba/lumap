---
id: names-on-screen-not-ids
title: Surfaces show what is on them by name: Northern lights, not look-northern-lights
status: open
priority: 2
area: ui
files: [crates/lumap-app/src/editor/panels/steps/map_inspector.rs, crates/lumap-app/src/editor/panels/steps/outliner.rs, crates/lumap-session/src/pace.rs, crates/lumap-core/src/project/source_def.rs, crates/lumap-app/src/editor/ui_tests/surface_inspector_tests.rs]
depends: []
added: 2026-12-22
---
Seen 2026-12-22 by drawing the real editor (lavapipe) at 1400 x 860, 1280 x 720 and 911 x 512 points (a 1366 x 768 laptop at 150 %) and looking at the pictures. What the pictures show. A person clicks the tile "Northern lights" in the Library. From then on the app calls it "look-northern-lights": in the row of the surface in Layers, in the combo "Source" of the inspector, and in the line of the live screen that says "look-northern-lights is heavy". Next to that combo a second one, "Pattern", says "Northern lights", so the same thing stands twice with two names. "Source" is also a word a newcomer does not know.

Where it lives (read). `ComboBox::from_label("Source")` in `steps/map_inspector.rs` lists `s.id`; the row in `steps/outliner.rs` writes `surface.source`; `pace.rs` in lumap-session says `{name} is heavy`. The types are in `project/source_def.rs`.

What is wanted. One function that gives a source its name for people: the look's, effect's or widget's own name, the file name of a film or picture, the camera's name, "Test grid". When two have the same name, add "2". Use it in the three places, and in the other lists that offer sources when they are cheap to change. The combo is called "Shows". The id stays in the hover line together with the OSC address, because OSC, MIDI and show files use it.

UI/UX: "wall-left" with "Northern lights" beside it in Layers; "Northern lights is slowing the show" on the live screen, with its id nowhere. Search in the Library and Ctrl+K find by both.

Done looks like: a unit test for the function (each kind of source, two of the same kind, a source whose file is gone); a UI test that puts on Northern lights and finds no text starting with "look-" on the Design, Ambient and Perform screens.

Size: one change.

## Docs & ADRs to update

- User documentation pages: `docs/design/surfaces.md`, `docs/terms.json` (Source), and pages that show the old name.
- UI copy, glossary & validation: `docs/terms.json` and `docs/ordinary-names.txt` only if a word on screen changes; then `cargo xtask docs`.
- `CHANGELOG.md`: one line under Fixed or Changed.
- Pictures: rerun the ignored `render_doc_screenshots` test and commit the images if this screen is in them.
- Architecture Decision Record: none expected.
