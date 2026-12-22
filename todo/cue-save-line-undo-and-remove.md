---
id: cue-save-line-undo-and-remove
title: Cues: an Undo button after saving into a cue, and remove one kept address
status: open
priority: 3
area: ui
files: [crates/lumap-app/src/editor/panels/steps/cue_keeps.rs, crates/lumap-app/src/editor/panels/shell_chrome.rs, crates/lumap-session/src/state/cue_edits.rs]
depends: [cues-edit-fast-and-keep-hand-work]
added: 2026-12-22
---
Left over from cues-edit-fast-and-keep-hand-work (part 1). Saving into a cue says "Changed 2 settings in Opening. Kept 3 more that it sets." in a toast that cannot be clicked: Ctrl+Z works, but there is no *Undo* on it. And a kept address can only be got rid of by making a new cue.

Done looks like: *Undo* beside that line takes the save back; each line under *Also sets 3 more things* has a *Remove* named for it ("Remove logo z from Opening"), one undo step each; UI tests press both.

## Docs & ADRs to update

- User documentation pages: `docs/perform/cues.md`.
- UI copy, glossary & validation: update `docs/terms.json` and `docs/ordinary-names.txt` for new words, then `cargo xtask docs`.
- CHANGELOG.md, and `docs/reference/whats-new/0-16.md` under "New in 0.16.1".
- Architecture Decision Record (ADR / Plans): none expected.
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
