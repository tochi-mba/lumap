---
id: audit-every-library-category
title: Audit everything in the Library by how it looks, one category at a time
status: open
priority: 1
area: library
files: [crates/lumap-app/src/editor/panels/steps/content_features.rs]
depends: []
added: 2026-12-21
---
Asked for by the owner on 2026-12-21: audit all the widgets too, one agent for every Library category, the way the room effects were. Categories: Looks (59: Scenes, Illusions, Edges, Facade, Nature, Party, Romance, Seasonal, Classic), Widgets (every kind in project/widget.rs, and what the Widgets shelf adds), Creatures & 3D, Project Media, Light, Set up. Room FX is audited already.

Each is rendered at its real size to sheets (Downloads/lumap visuals/<category>-audit) and looked at: readable from 3 metres, beautiful at rest, a moment worth filming, true black, colour, no visible loop, empty and wrong data, very wide and very tall surfaces, several controllers where it takes them, milliseconds a frame. Scores 1 to 5; anything under 5 comes back with exact changes, and shared causes are fixed once before the single ones.

## Docs & ADRs to update

docs/design/library.md, and the page of whatever changes.
