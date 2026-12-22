---
id: the-dome-never-whites-out-the-wall
title: The dome over your mug never fills the wall with white
status: open
priority: 1
area: library
files: [crates/lumap-session/src/room/snow_dome.rs]
depends: []
added: 2026-12-22
---
The dome is stored as a full-frame white picture that only the running app replaces: lumap render draws a white wall, and a show whose object was deleted should do the same. Store black, treat saved domes the same, draw nothing without the object. Then its shape, its snow settling as a white bar, and all flakes changing at once at 16:30. Numbers in library-audit-creatures-2026-12-21.md in the session notes (audit: 2 out of 5).

## Docs & ADRs to update

docs/design/creatures-and-illusions.md.

Note (2026-12-22, lumap-todos): 2026-12-22 hand-over: work is on the local branch refs/heads/todo/dome at 4e34cdb5 in the repository at C:\Users\tochi\Documents\Code\lumap (not pushed, not in PR 65). Written and committed, never compiled or tested. Next: build its example in release (lumap-session example dome_sheets, into Downloads\lumap visuals\dome), look at the sheets it writes, improve until good, remove the example, then cherry-pick onto claude/lumap-todos-1f7576, add its changelog line and run cargo xtask docs.  How to do each step is in lead-handover-2026-12-22.md in the session notes folder.
