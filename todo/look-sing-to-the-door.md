---
id: look-sing-to-the-door
title: New look: Sing to the door, and sand draws the note
status: open
priority: 1
area: library
files: [crates/lumap-core/src/looks.rs]
depends: []
added: 2026-12-21
---
Grains of light on a door or panel gather into the pattern of the note you sing or play (Chladni figures: the still lines of a vibrating plate), and burst into the next when the note changes. The mic only, so there is no camera delay. Each surface has its own shape and so its own patterns. Says once that the microphone is on and that sound stays here. Music works too; in silence the last pattern settles slowly. From the TouchDesigner research of 2026-12-21. Several controllers and no controller, no camera, the effect kit, a dark wall and leaving it running are all thought through before it counts as done.

## Docs & ADRs to update

docs/design/room-effects.md or docs/design/library.md, whichever lists it.

Note (2026-12-22, lumap-todos): 2026-12-22 hand-over: work is on the local branch refs/heads/todo/sing-to-the-door at 23355f1f in the repository at C:\Users\tochi\Documents\Code\lumap (not pushed, not in PR 65). Written and committed, never compiled or tested. Next: build its example in release (lumap-sources example sing_sheet), look at the sheets it writes, improve until good, remove the example, then cherry-pick onto claude/lumap-todos-1f7576, add its changelog line and run cargo xtask docs. Opens the microphone behind the consent book: needs an independent privacy review before merging. Talking still moves the door 75 % of the time.  How to do each step is in lead-handover-2026-12-22.md in the session notes folder.
