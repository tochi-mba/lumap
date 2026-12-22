---
id: editor-room-views-mark-missing-content
title: The stage and whole-room views mark a surface whose content is missing
status: open
priority: 2
area: ui
files: [crates/lumap-app/src/editor/canvas.rs, crates/lumap-app/src/editor/stage.rs]
depends: []
added: 2026-12-22
---
Split out of a grab-bag to-do on 2026-12-22; checked by reading the code then, nothing was run.

**What is true today.** `trouble_marks::on_canvas` is called from `canvas.rs` only. `stage.rs`, the room canvas and the wall simulator have no mark at all.

**What a person meets.** A film's file is gone. The projector view shows the mark; the room view shows a dark patch that looks like a surface with nothing on it.

**Done looks like.** The same mark, for the same reasons, is on that surface in the stage and whole-room views, and clicking it leads to the same fix. A kittest opens a show with a missing file, goes to each view and finds the mark by name.

**UI/UX.** The icon and words of the canvas's mark, with an accessible name that says surface and reason ("Door: its film is missing"). It keeps a readable size when the view is zoomed out. The mark is for the editor and is never drawn on the projector. The phone does not change. Signal and live are the only colours (D8); say trouble with words and an icon.

**Owner decision.** none of D1 to D14 binds it.

## Docs & ADRs to update

- `docs/design/whole-room.md`, `docs/rig/stage-view.md`.
- `CHANGELOG.md` and the 0.17 notes (`docs/reference/whats-new/0-17.md`, D5) if a person would notice.
- ADR: none expected unless the change alters a file format or a protocol.

Note (2026-12-22, worktree-agent-ad94eb8b50287d3b3): Written 2026-12-22, not built or run: see docs/plans/untested/editor-room-views-mark-missing-content.md
