---
id: cue-keys-back-stop-next-previous
title: Cues: keys for Back, Stop all, next and previous cue, in the key sheet
status: open
priority: 2
area: ui
files: [crates/lumap-app/src/editor/shortcuts.rs, crates/lumap-app/src/editor/panels/steps/bus.rs, docs/reference/shortcuts.md]
depends: []
added: 2026-12-22
---
Split from cues-edit-fast-and-keep-hand-work (part 2). The cue list has one key (Space); Back and Stop all are mouse only. NOT written-first: live keys, so build, test and have it reviewed. On 2026-12-22 another crew was editing shortcuts.rs.

Done looks like (UI tests in `ui_tests/show_tests.rs` and `shortcut_tests.rs`, pressing real keys):
- Keys for Back, Stop all, next cue and previous cue work in show mode and are in the key sheet (`?` / `F1`) and in `docs/reference/shortcuts.md`; a test over both lists fails when they differ.
- `ui_tests/show_tests/live_keys.rs` pins which keys act in a live show: add the new ones there.

UI/UX:
- Check `shortcuts.rs` for clashes first. Proposed: `Backspace` for Back in show mode (outside it, Backspace deletes: see `editor-delete-removes-only-what-is-shown`), `Shift+Escape` for Stop all (Escape twice already leaves show mode, so it must not be Escape alone), `Down` and `Up` to move the selection in the cue list without firing. The Storyboard has Up, Down and Enter already (`panels/steps/storyboard.rs`). Held keys must not repeat (see `blackout-always-works`).
- Phone remote: say whether Back and Stop all are there for the Show and Full links (`crates/lumap-control/src/web/roles.rs`); do not widen what a guest may do.

## Docs & ADRs to update

- User documentation pages: `docs/reference/shortcuts.md`, `docs/perform/cues.md`.
- UI copy, glossary & validation: update `docs/terms.json` and `docs/ordinary-names.txt` for new words, then `cargo xtask docs`.
- CHANGELOG.md, and `docs/reference/whats-new/0-16.md` under "New in 0.16.1".
- Architecture Decision Record (ADR / Plans): none expected.
- Implementer note: add any extra doc pages, ADRs, screenshots, or try-out cards discovered while building.
