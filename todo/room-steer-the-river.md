---
id: room-steer-the-river
title: New room effect: Steer the river with the controller
status: open
priority: 2
area: library
files: [crates/lumap-vision/src/room_fx/mod.rs]
depends: []
added: 2026-12-21
---
A stream of light runs down the wall round real shelves, frames and doors; a controller or a phone puts down a bank of light and the water finds another way. Lead it to a dry corner and something grows there. Two controllers build two banks. Leaves calmly by itself when nobody plays. Builds on waterfall.rs. From the TouchDesigner research of 2026-12-21. Several controllers and no controller, no camera, the effect kit, a dark wall and leaving it running are all thought through before it counts as done.

## Docs & ADRs to update

docs/design/room-effects.md or docs/design/library.md, whichever lists it.

Note (2026-12-22, lumap-todos): 2026-12-22 hand-over: work is on the local branch refs/heads/todo/steer-river at a74d948c in the repository at C:\Users\tochi\Documents\Code\lumap (not pushed, not in PR 65). Written and committed, never compiled or tested. Next: build its example in release (lumap-session example river_sheet, features test-sandbox), look at the sheets it writes, improve until good, remove the example, then cherry-pick onto claude/lumap-todos-1f7576, add its changelog line and run cargo xtask docs.  How to do each step is in lead-handover-2026-12-22.md in the session notes folder.
