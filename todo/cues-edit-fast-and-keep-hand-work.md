---
id: cues-edit-fast-and-keep-hand-work
title: Cues: Save what is on now keeps hand-written addresses; keys for Back and Stop; several at once
status: open
priority: 2
area: ui
files: []
depends: []
added: 2026-12-22
---
Audit 2026-12-22 (the show programmer and developer), read from the code, not run. 'Save what is on now into this cue' deletes every address a person wrote into the cue by hand (cue_edits.rs 154). The cue list has one key (Space); Back and Stop all are mouse only; one cue is selected at a time; no copy and paste for cues. lumap show after an unclean exit comes up live behind the recovery question and Escape cannot dismiss it (editor/mod.rs 161, shortcuts.rs 299). A panic outside the graphics library ends a live show with no restart (recover.rs 189, Cargo.toml 119 panic = abort; see show-stop-save-and-crash). Done: saving merges and says what changed; keys for Back, Stop all, next and previous cue, listed in the key sheet; Shift and Ctrl select several cues, Ctrl+C/V/D and Delete work on them, one undo each; the recovery question is asked before going live and Escape answers 'not now'.

## Docs & ADRs to update

- User documentation pages: list `docs/<section>/<page>.md` files (or note N/A if internal).
- UI copy, glossary & validation: update `docs/terms.json`, `docs/ordinary-names.txt`, and rebuild `site/` if user-facing.
- Architecture Decision Record (ADR / Plans): `docs/adr/NNNN-<id>.md` if a notable architecture, protocol, or schema decision applies (else none expected).
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
