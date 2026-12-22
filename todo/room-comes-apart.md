---
id: room-comes-apart
title: New room effect: The room comes apart into points of light and puts itself together
status: open
priority: 1
area: library
files: [crates/lumap-vision/src/room_fx/mod.rs]
depends: []
added: 2026-12-21
---
The scan already knows the wall photo, edges and rough depth: draw the real room as thousands of points exactly on top of itself, then let them lift off, swirl with the bass or round a controller, and fall back into place. Nearer things leave first. Must land to the pixel, since that is the wonder. A strong candidate for the moment after a scan (the-reveal-after-a-scan-is-amazing). Cost at 1920x1080 stated. From the TouchDesigner research of 2026-12-21. Several controllers and no controller, no camera, the effect kit, a dark wall and leaving it running are all thought through before it counts as done.

## Docs & ADRs to update

docs/design/room-effects.md or docs/design/library.md, whichever lists it.

Note (2026-12-22, lumap-todos): 2026-12-22 hand-over: work is on the local branch refs/heads/todo/room-comes-apart at 1fcaea7c in the repository at C:\Users\tochi\Documents\Code\lumap (not pushed, not in PR 65). Written and committed, never compiled or tested. Next: build its example in release (lumap-vision example apart_look), look at the sheets it writes, improve until good, remove the example, then cherry-pick onto claude/lumap-todos-1f7576, add its changelog line and run cargo xtask docs. Remove the // TIMING lines and apart_look.rs before merging.  How to do each step is in lead-handover-2026-12-22.md in the session notes folder.
