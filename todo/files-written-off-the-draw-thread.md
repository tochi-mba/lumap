---
id: files-written-off-the-draw-thread
title: Saving never holds the wall: shows, autosaves and the room file are written on a thread
status: open
priority: 3
area: app
files: [crates/lumap-session/src/state/session.rs, crates/lumap-session/src/state/keep.rs, crates/lumap-session/src/state/ambient_room.rs]
depends: []
added: 2026-12-15
---

Split from nothing-lost-while-live. The autosave (every 10 s while something is not saved), the projector settings kept in a live show (state/keep.rs write_kept) and the ambient room file are written and flushed (sync_all) on the thread that draws the projector windows; a slow disk or a virus scanner is a missed picture. Do: take a copy of the show on the draw thread and write it on one writer thread that keeps the order, so a delete (drop_autosave after a save) never overtakes the write before it, and closing waits for it. Errors come back to the status line. Done: a test with a writer that takes a second shows frames going on, and save then delete leaves no autosave.

## Docs & ADRs to update

- User documentation pages:
  - `docs/ambient/room-switch.md` -- Room Mode / Ambient state lifecycle.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
