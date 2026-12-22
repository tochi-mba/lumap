---
id: room-a-second-ago
title: New room effect: A second ago, the wall shows you in slices of time
status: open
priority: 1
area: library
files: [crates/lumap-vision/src/room_fx/mod.rs]
depends: []
added: 2026-12-21
---
Your picture from the camera is cut into bands along the room's real edges, each a little older than the last, so an arm wave runs across the wardrobe like a ribbon. A late camera is the effect, not a fault: the lag is the first slice. Drawn as light on black from the outline and its colours, never a grey camera picture. Stays on this computer; nothing is kept. Without a camera the tile says so and offers the phone as one. From the TouchDesigner research of 2026-12-21. Several controllers and no controller, no camera, the effect kit, a dark wall and leaving it running are all thought through before it counts as done.

## Docs & ADRs to update

docs/design/room-effects.md or docs/design/library.md, whichever lists it.

Note (2026-12-22, lumap-todos): 2026-12-22 hand-over: work is on the local branch refs/heads/todo/a-second-ago at a7b7a246 in the repository at C:\Users\tochi\Documents\Code\lumap (not pushed, not in PR 65). Written and committed, never compiled or tested. Next: build its example in release (lumap-session example second_ago_sheet, features test-sandbox), look at the sheets it writes, improve until good, remove the example, then cherry-pick onto claude/lumap-todos-1f7576, add its changelog line and run cargo xtask docs. room.rs is at exactly 1000 lines there.  How to do each step is in lead-handover-2026-12-22.md in the session notes folder.
