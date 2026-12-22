---
id: blackout-always-works
title: Show: Blackout and GO work with a dialog open, and a held key does not repeat
status: open
priority: 1
area: app
files: []
depends: []
added: 2026-12-22
---
Audit 2026-12-22, read from the code, not run. Blocker. Blackout (B) and GO do nothing while any dialog is open in a live show, including the Help sheet F1 opens live (shortcuts.rs 347 'if modal_open {' returns before 422 'if k.blackout {'). Held keys repeat: a held B strobes the wall, a held Space runs through the cue list (shortcuts.rs 629, 632; outputs.rs 587; egui's consume_key includes repeats) - also a photosensitivity fault. The GO guard is off by default (lumap-core project/mod.rs 329 'go_guard: 0.0'), so a doubled GO skips a cue. Space in a projector window is GO even while editing. Done: B is read before the modal check in show mode; repeats are ignored for B, Space and Escape; go_guard defaults to 0.3 s for new shows; a UI test presses B with Help open and holds Space.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
