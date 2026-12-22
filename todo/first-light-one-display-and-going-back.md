---
id: first-light-one-display-and-going-back
title: First light: works when the projector is the only display, and Back does not cost a scan
status: open
priority: 2
area: ui
files: []
depends: []
added: 2026-12-22
---
Audit 2026-12-22, read from the code, not run. With the projector as the only display first light says 'Plug in your projector' (first_light.rs 87, words.rs 84); the only other way is the practice wall. Back or Escape on the Pick page returns to Look and the only way forward is a new one-minute scan (first_light/mod.rs 84, 459, 508). A bright room gets the title 'Turn the camera a little' (words.rs 191); a failed scan can show an unrelated status line or an empty reason (first_light.rs 262, words.rs 120). The laptop's lid camera counts as a camera; the warm light can land on the laptop's screen; one Escape can end the run on the practice path; the 'camera wakes up' page has no time limit; help shows a QR code instead of the guide. Done: one display is offered 'This screen is my projector' with a 10 s keep-or-revert; Back keeps the scan; each failure has its own title and next step; a UI test per case.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
