---
id: ambient-design-my-room-and-manual-room-fx-picker
title: Add Design My Room assistant flow and manual room-FX picker in Ambient panel
status: open
priority: 2
area: ambient
files: [crates/lumap-app/src/editor/panels/steps/ambient.rs, crates/lumap-app/src/editor/panels/steps/ambient_sections.rs, crates/lumap-app/src/editor/panels/steps/ambient_inspectors.rs, crates/lumap-session/src/state/ambient_studio.rs, crates/lumap-session/src/state/ambient_ask.rs, crates/lumap-session/src/state/ambient_recipes.rs, crates/lumap-session/src/state/ambient_atmosphere.rs]
depends: []
added: 2026-12-30
---

**What:** Build a cohesive "Design my room" guided flow backed by `ambient_ask.rs`, `ambient_recipes.rs`, and `ambient_atmosphere.rs`, paired with a direct manual room-FX picker in the Ambient panel so users can either pick a whole-room mood in one click or browse and assign individual room effects surface by surface.
**Why the user would notice:** Today ambient recipes, atmosphere presets, and individual room effects are spread across separate inspector controls and prompt flows. Users who just want their room to look good quickly need a single "Design my room" starting point, while tinkerers need a clean visual picker to swap individual room effects directly.
**How:**
- Wire a "Design my room" card in `panels/steps/ambient.rs` and `ambient_sections.rs` that invokes `ambient_ask.rs` / `ambient_recipes.rs` / `ambient_atmosphere.rs` to propose balanced wall, floor, and ceiling layers as a single undoable step.
- Add a searchable, categorized manual room-FX picker in `ambient_inspectors.rs` showing live swatch/thumbnail hints, mood tags, and compatibility notes (e.g. needs a scan vs works flat).
- Keep all edits routed through `ambient_studio.rs` so preview, undo, autosave, and live-show safety stay consistent.
- Ensure plain-English labels match `docs/terms.json` and `docs/ordinary-names.txt`.
**Done when:** Headless UI/session tests cover applying a "Design my room" recipe with undo/redo, filtering and picking an individual room effect manually, and keeping incompatible effects clearly labeled.
**Size:** large. **Value:** 4. **Sure:** 4.

## Docs & ADRs to update

- `docs/ambient/` pages describing "Design my room" and the manual room-FX picker.
- `docs/terms.json` and `docs/ordinary-names.txt` for any new user-facing labels.
