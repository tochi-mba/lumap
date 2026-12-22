---
id: cues-several-at-once
title: Cues: select several, copy, paste, duplicate and delete them
status: open
priority: 2
area: ui
files: [crates/lumap-session/src/state/cue_edits.rs, crates/lumap-app/src/editor/panels/steps/show.rs, crates/lumap-app/src/editor/shortcuts.rs]
depends: [cues-edit-fast-and-keep-hand-work]
added: 2026-12-22
---
Split from cues-edit-fast-and-keep-hand-work (part 3). One cue is selected at a time (`Editor::selected_cue`), and there is no copy and paste for cues.

Done looks like (UI tests pressing real keys and buttons by name):
- Shift-click and Ctrl-click select several cues; Ctrl+C, Ctrl+V, Ctrl+D and Delete act on all of them; each is one undo step; pasting into another show works.
- In a list that runs itself the other cues keep their times, as `delete_cue` and `duplicate_cue` do for one cue through `lumap_core::timeline`. Doing the single edits in a loop would leave one undo step for each: it has to be one `edit_named`.
- Hits folded under a scene go with it, or the count says they do not: decide and say so.

UI/UX:
- Delete on several cues asks once ("Delete 4 cues?") only when more than one is selected, and is one undo either way. In show mode Delete does nothing.
- Selected cues are marked by more than colour (a tick or a bar at the row's start), and the list says "4 cues selected" for a screen reader.
- What a pasted cue sets that the other show does not have: keep it out and say how many, in one line.

To know: `show.rs` is close to 1000 lines, so the selection goes in a file of its own; the keys are in `shortcuts.rs`, which another crew was editing on 2026-12-22.

## Docs & ADRs to update

- User documentation pages: `docs/perform/cues.md`, `docs/reference/shortcuts.md`.
- UI copy, glossary & validation: update `docs/terms.json` and `docs/ordinary-names.txt` for new words, then `cargo xtask docs`.
- CHANGELOG.md, and `docs/reference/whats-new/0-16.md` under "New in 0.16.1".
- Architecture Decision Record (ADR / Plans): none expected.
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
