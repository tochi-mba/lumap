---
id: palette-opens-with-what-you-need
title: Ctrl+K opens with what helps now, and its names line up
status: open
priority: 3
area: ui
files: [crates/lumap-app/src/editor/panels/command_palette.rs, crates/lumap-app/src/editor/ui_tests/every_control_tests.rs]
depends: []
added: 2026-12-22
---
Seen 2026-12-22 by drawing the real editor (lavapipe) at 1400 x 860, 1280 x 720 and 911 x 512 points (a 1366 x 768 laptop at 150 %) and looking at the pictures. What the pictures show. Ctrl+K with nothing typed, at 1400 x 860 and 911 x 512: the first line is "AI Companion" and then a run of "Ambient preset: ..." lines. Nothing about the workspace a person is in, nothing they used before, and Save, Undo, Go live and Blackout are not in sight. The names start at different places, because the little tag before each ("Panel", "Action", "Room effect") is as wide as its word. The empty field says "Jump to any step, card, surface...", and a "step" is a word the app no longer uses.

Where it lives (read). `palette_modal` in `panels/command_palette.rs`: with an empty query every item has the same score, so the sort falls to the alphabet, then `truncate(40)`. The rows are a tag, a selectable button and the key at the right.

What is wanted with nothing typed.
- First "Recent": the last five things chosen here, kept with the settings.
- Then "Here": four to six for the workspace (Rig: Scan the room, Add a projector, Identify; Design: Add a surface, Add media, Check alignment; Perform: Keep this look, GO, Go live; and so on), from one table in the file.
- Then "Always": Save, Undo, Blackout, Go live, Settings. After that the rest by kind, not by the alphabet.
- The names start in one column: the kind goes to the right as quiet text, or the tag gets one width.
- The hint is "Find a control, surface, cue or effect".

UI/UX: typing works as now. Enter takes the first line, so the first line is never something that changes the wall by surprise: Blackout and Go live are not first. Things that cannot run say why, as now, and are not among the first.

Done looks like: a UI test opens the palette in each workspace and reads the first three names; it runs one, opens the palette again and finds it first; all names have the same left edge.

Size: one change.

## Docs & ADRs to update

- User documentation pages: `docs/get-started/window.md` (the Ctrl+K part), `docs/terms.json` if it has the words of the palette.
- UI copy, glossary & validation: `docs/terms.json` and `docs/ordinary-names.txt` only if a word on screen changes; then `cargo xtask docs`.
- `CHANGELOG.md`: one line under Fixed or Changed.
- Pictures: rerun the ignored `render_doc_screenshots` test and commit the images if this screen is in them.
- Architecture Decision Record: none expected.
