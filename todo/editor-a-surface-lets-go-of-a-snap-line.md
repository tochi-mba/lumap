---
id: editor-a-surface-lets-go-of-a-snap-line
title: A surface resting on a snap line can be moved a little without Alt
status: open
priority: 2
area: ui
files: [crates/lumap-app/src/editor/handles/drag.rs, crates/lumap-app/src/editor/handles.rs]
depends: []
added: 2026-12-22
---
Split out of a grab-bag to-do on 2026-12-22; checked by reading the code then, nothing was run.

**What is true today.** `snap_body` in `handles/drag.rs` pulls a dragged surface to the nearest line inside `SNAP_RADIUS`. It has no rule for letting go, so a surface that already rests on a line is pulled back until the hand has moved further than the radius. Alt turns snapping off.

**What a person meets.** Somebody wants a picture two pixels lower. It does not move, does not move, and then jumps.

**Done looks like.** The line the drag started on does not pull until the surface has left it once. Other lines pull as today. A kittest drags a surface that rests on a line by less than the radius and sees it move by that much; dragging another surface up to that line still snaps.

**UI/UX.** No new control. The snap line is drawn only while it really holds the surface. The status bar's hint about Alt stays. Phone: no change. On the wall lines show only while *Edit on the wall* is on.

**Owner decision.** none of D1 to D14 binds it.

## Docs & ADRs to update

- `docs/design/align-lock-order.md` or `docs/design/corner-pin.md`, whichever explains Snap.
- `CHANGELOG.md` and the 0.17 notes (`docs/reference/whats-new/0-17.md`, D5) if a person would notice.
- ADR: none expected unless the change alters a file format or a protocol.

Note (2026-12-22, worktree-agent-a9731177f55135572): Written 2026-12-22, not built or run: see docs/plans/untested/editor-a-surface-lets-go-of-a-snap-line.md
