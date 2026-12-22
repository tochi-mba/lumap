---
id: keys-dead-c-and-sheets-that-eat-escape
title: Keys: C does what the status bar says, and seven sheets take Escape before the show does
status: open
priority: 1
area: ui
files: []
depends: []
added: 2026-12-22
---
Audit 2026-12-22 (words and accessibility), read from the code, not run. 'C' is advertised in editor/panels/status_bar.rs 262 (("C", "Keep look")) and shell.rs 131 ('Store cues (C)') but no Key::C is read anywhere. handle_shortcuts (editor/frame.rs 776) consumes Escape at shortcuts.rs 628 before seven sheets are drawn, so Escape never reaches them and B, Space, Delete, R, M act on the show behind: confirm-delete, newer file, earlier versions, unused scans, film kit export and import, smart-home asks - they are outside ActiveModal. Confirm with a test through LumapApp::frame. See blackout-always-works for the other half. Done: C keeps the look or the hint goes; every sheet is an ActiveModal, Escape closes the top one, edit keys are held while one is open (Blackout still works live); a test per sheet.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
