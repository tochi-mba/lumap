---
id: focus-you-can-see-and-menus-without-a-mouse
title: Keyboard: focus shows on bright and danger buttons, and nothing needs a right-click or a drag
status: open
priority: 2
area: ui
files: []
depends: []
added: 2026-12-22
---
Audit 2026-12-22 (words and accessibility), read from the code, not run. primary_button, danger_button and pills override fill and stroke (theme/primitives.rs 89-90, 126-127), so a focused 'Delete for good' looks unfocused. Cue reordering is a 10 pt drag grip or a right-click menu (steps/storyboard.rs 626, steps/show.rs 316); about a dozen other menus are right-click only (theme::more is used in three places); the canvas has no accessible name (editor/canvas.rs 426). Control borders (LINE) are 1.36:1 against the panel; eighteen painted labels are 9 to 10.5 pt. Done: a focus ring on every branded widget; every context menu also opens from a 'more' button and the menu key; Alt+Up/Down move a cue; the canvas is named; borders reach 3:1; no text under 12 pt.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
