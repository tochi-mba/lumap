---
id: lumap-show-asks-before-the-wall-lights
title: lumap show after an unclean exit asks before the wall lights, and Escape means not now
status: open
priority: 2
area: app
files: [crates/lumap-app/src/editor/mod.rs, crates/lumap-app/src/editor/panels/dialogs.rs, crates/lumap-app/src/editor/shortcuts.rs]
depends: [show-stop-save-and-crash]
added: 2026-12-22
---
Split from cues-edit-fast-and-keep-hand-work (part 4). `lumap show` after an unclean exit comes up live behind the recovery question ("Recover autosave?", `panels/dialogs.rs`, offered from `first_show` in `editor/mod.rs`) and Escape cannot dismiss it. Read from the code, not run. `show-stop-save-and-crash` owns the rule (D6: the wall holds black, 'Carry on from here?', one key says yes); this is the question at the start of `lumap show`, if that to-do has not done it already. NOT written-first: the projector's picture and saved work; a reviewer reads it.

Done looks like: `lumap show` after an unclean exit asks before the wall lights, and the wall holds black behind it; Escape means "not now" and the show starts from the saved file; a UI test drives both answers.

UI/UX: on the laptop only, in plain words: "lumap closed unexpectedly last time. Use the safety copy from 21:40, or the show as it was saved?" with *Use the safety copy* and *Use the saved show*. Escape or 30 s without an answer uses the saved show and says so in the status line, so a show started by a timer is not stuck.

## Docs & ADRs to update

- User documentation pages: `docs/perform/when-something-fails.md`.
- UI copy, glossary & validation: update `docs/terms.json` and `docs/ordinary-names.txt` for new words, then `cargo xtask docs`.
- CHANGELOG.md, and `docs/reference/whats-new/0-16.md` under "New in 0.16.1".
- Architecture Decision Record (ADR / Plans): none expected.
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
