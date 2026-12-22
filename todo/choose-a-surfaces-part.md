---
id: choose-a-surfaces-part
title: The parts show as chips on the map, and a click gives a surface another part
status: open
priority: 2
area: scan
files: [crates/lumap-core/src/autoshow/cast.rs, crates/lumap-app/src/editor/panels/steps/map_inspector.rs]
depends: [every-surface-knows-its-part]
added: 2026-12-22
---
Split from every-surface-knows-its-part. The surface inspector says the part (*Part in a made show: Star*), and only a change of name changes it.

What is wanted: chips on the map (**Star: door**), and a choice of the seven parts, or *lumap decides*, on the chip and in the inspector (a combo box with an accessible name). The choice is one undo step and holds after saving and a new scan. `cast_surfaces` gives a chosen part first and casts the rest round it; a second Star chosen by hand takes the part from the first.

Built, never written-first: the choice is a new optional field of `Surface` in the show file (a serde default, no schema bump), with a test that an old file reads as before.

Done when: a UI test picks *Keep dark* for the door, makes the show, finds no made layer on the door, and one Undo brings the old part back.

## Docs & ADRs to update

- `docs/perform/show-maker.md`, `docs/design/surfaces.md`, `docs/terms.json` for the names of the parts, `CHANGELOG.md`, `docs/reference/whats-new/0-17.md`.
