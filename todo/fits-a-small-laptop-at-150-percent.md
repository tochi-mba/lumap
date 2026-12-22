---
id: fits-a-small-laptop-at-150-percent
title: Window: it fits a 1366 x 768 laptop at 150 % and 200 % scaling
status: open
priority: 2
area: ui
files: []
depends: []
added: 2026-12-22
---
Audit 2026-12-22 (words and accessibility), read from the code, not run. The minimum window is 800 x 500 pt (editor/window_size.rs 13). A 1366 x 768 laptop fits at 125 %, but at 150 % only 432 pt of height is left and at 200 % neither side fits; three sheets have fixed widths and two windows do not scroll. Done: minimum 640 x 400, every sheet is at most the window and scrolls, a UI test draws each workspace and sheet at 683 x 384 pt and finds every button inside the window.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
