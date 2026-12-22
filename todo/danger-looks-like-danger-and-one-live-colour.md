---
id: danger-looks-like-danger-and-one-live-colour
title: Theme: destructive buttons look destructive, LIVE and DANGER are told apart or made one
status: open
priority: 2
area: ui
files: []
depends: []
added: 2026-12-22
---
Audit 2026-12-22 (words and accessibility), read from the code, not run. Fifteen destructive buttons are plain (for example 'Delete selected', steps/map_inspector.rs 471) while 'Pause the lab' and 'Stop game' are styled danger; five verbs for removing things; two 'Blackout' and two 'Go live' buttons in Perform. LIVE and DANGER are used for the same things (End blackout is DANGER in shell.rs 328 and LIVE in steps/bus.rs 210) and are 1.49:1 apart; theme::notice shows success and failure by edge colour only; CLAUDE.md says one accent plus live while theme.rs also has WARNING, DANGER and INFO - decide and make the two agree. The glyph in editor/panels/assistant.rs 245 is in no font shipped and prints as a box; '...' and the one-character ellipsis are mixed 77 to 65. Errors with no next step beyond what errors-say-the-next-step covers: 'autosave failed: {e}' and 'cannot recover: {e}' (lumap-session state/session.rs 315, 598) and seven more; 24 of 220 status lines start lowercase; toasts last 4 s whatever their length. Names not in one-word-for-one-thing: surface/Layers/screen/wall, 'screen' meaning five things, show/project/room, look/scene/effect/generator, 'put back' meaning three things, old workspace names 'Map' and 'Set up' in messages (steps/screens_picker.rs 510). Done: an xtask check that a button whose label starts with Delete/Remove/Clear/Forget is a danger_button; notices carry an icon or a word; toast time follows length; split the wording part when taken.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
