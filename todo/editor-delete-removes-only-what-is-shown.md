---
id: editor-delete-removes-only-what-is-shown
title: Editor: Delete removes what is shown as selected, and asks before a projector
status: open
priority: 1
area: ui
files: []
depends: []
added: 2026-12-22
---
Audit 2026-12-22, read from the code, not run. Escape clears the main selection but not the Shift/Ctrl-added surfaces (lumap-session state/session.rs 522 'self.selection = Selection::None'), so a later Delete removes them. With a cut-out selected and other surfaces Ctrl-selected, Delete removes the surfaces and keeps the cut-out (handles.rs 512, objects.rs 361). Backspace deletes too (shortcuts.rs 630-631); the same one-press path runs from six buttons; a deleted projector's window is not reopened by Undo; a surface delete writes no status line. Delete on a point of a three-point cut-out deletes the whole cut-out (selection.rs 424, shortcuts.rs 474). Done: Escape clears everything selected; Delete acts on exactly what is drawn as selected; a projector asks first and Undo brings its window back; every delete says what went and that Ctrl+Z brings it back; Backspace does not delete; a triangle refuses to lose a point with words.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
