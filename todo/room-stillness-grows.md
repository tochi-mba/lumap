---
id: room-stillness-grows
title: New room effect: Hold still, flowers grow while you do and scatter when you move
status: open
priority: 1
area: library
files: [crates/lumap-vision/src/room_fx/mod.rs]
depends: []
added: 2026-12-21
---
teamLab's idea, on real edges: stay still and flowers climb the shelf and door nearest you; move and they all blow off at once, down to the real floor and shelves. Kind to a camera a second late, since growing takes seconds. A controller held still grows its own colour; a shake scatters. With no camera or controller it follows the music's quiet parts. From the TouchDesigner research of 2026-12-21. Several controllers and no controller, no camera, the effect kit, a dark wall and leaving it running are all thought through before it counts as done.

## Docs & ADRs to update

docs/design/room-effects.md or docs/design/library.md, whichever lists it.

Note (2026-12-22, lumap-todos): 2026-12-22 hand-over: work is on the local branch refs/heads/todo/stillness-grows at 88580baf in the repository at C:\Users\tochi\Documents\Code\lumap (not pushed, not in PR 65). Written and committed, never compiled or tested. Next: build its example in release (lumap-session example stillness_sheet, features test-sandbox; run again with "still moment --size 960x540" for the 8 ms limit), look at the sheets it writes, improve until good, remove the example, then cherry-pick onto claude/lumap-todos-1f7576, add its changelog line and run cargo xtask docs. room.rs is at exactly 1000 lines there.  How to do each step is in lead-handover-2026-12-22.md in the session notes folder.
