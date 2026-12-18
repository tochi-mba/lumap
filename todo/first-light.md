---
id: first-light
title: First light: a first run of about five clicks that ends with something on the wall and a saved show
status: open
priority: 2
area: ui
files: [crates/lumap-app/src/editor/lab/placed.rs, crates/lumap-app/src/editor/frame_actions.rs, crates/lumap-app/src/editor/live.rs, crates/lumap-app/src/editor/panels/start.rs]
depends: []
added: 2026-12-15
---

The plan: First light.

What: a guided first run, full screen, one question per page, ending with something beautiful on
the wall and a saved show. See the drawing below. Why: from 14 clicks and 12 words to about 5
clicks and 3 words. How: `panels/first_light.rs`, a state machine over parts that exist: create a
show with one projector on the free display and open its window at once with a soft glow (no test
grid); blink it and compare every camera's pictures (`lab/placed.rs` already compares white with
black) to choose the camera by itself; `start_scan`; then six looks and effects that play on the
wall when touched, over "the whole wall" or a found object; then save by itself as "Living room,
15 December" in Documents/lumap. Each page has **Not now** and **I need help**. The editor opens
with the result selected. Files: new `panels/first_light.rs`, `frame_actions.rs`,
`editor/live.rs`, `panels/start.rs`. Needs: `scan-moves-in-with-the-show`. Risk and fallback: no camera: four corners dragged on the wall,
starting from a full picture. No projector: the same pages in Wall Sim. The scan fails: the last
page still works on the whole picture. Done when: a UI test with a fake camera goes from the
welcome page to a saved show in at most 6 clicks. A first-timer does it on the rig in under 5
minutes. Size: large. Value 5. Sure 4.

Paths are under crates/ unless they start with docs/ or todo/; `state/` is
crates/lumap-session/src/state/, `panels/` is crates/lumap-app/src/editor/panels/. Read from the
code on 2026-12-15, not run: line numbers may have moved.

## Docs & ADRs to update

- User documentation pages:
  - `docs/developers/lab.md` -- local HTTP /lab routes and automation contracts.
  - `docs/rig/projectors.md` -- projector setup and display assignment.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
