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

Where it lives (checked 2026-12-22): crates/lumap-session/src/room/snow_dome.rs
(`apply_snow_dome`, `snow_dome_for_surface`, `take_off_snow_dome`), the settings in
lumap-core's `snow_dome` module (`read_snow_dome`, `write_snow_dome`, `is_snow_dome_source`), the
card in crates/lumap-app/src/editor/panels/steps/snow_dome_ui.rs, and the tile `Tile::SnowDome`
in crates/lumap-app/src/editor/panels/steps/content.rs. The CLI is `lumap render` (see
docs/reference/cli.md). The numbers are in an audit file in the session notes, not in the
repository; the fix is on the local branch in the hand-over note.

What a person notices today: they made a dome over their mug, then ran `lumap render`, or opened
the show after deleting the mug's surface, and the whole wall was white. At night that is a
flash of full white in a dark room.

Done looks like: a CLI test renders a show with a dome through `lumap render` and the picture
has no white outside the dome; a test opens a show saved by the old version (a literal old file)
and gets the same; a test deletes the object and nothing is drawn; a test at 16:30 shows the
flakes not all changing in one frame. The shape, and the settled snow that looks like a white
bar, are judged on the sheets by a person.

UI/UX: nothing new to press. If the dome's object is gone, the dome's card says so with the next
step: "The thing this dome sat on was removed. Put it on another thing, or take the dome off."
with both buttons; the wall stays dark there. Safety is the point of this to-do: never a full
white picture, in the app, in a render or in a saved show. Guide:
docs/design/creatures-and-illusions.md if it describes the dome; CHANGELOG under Fixed ("The dome
no longer fills the wall with white").

Split when taken: (1) the white wall, old shows and the missing object (the safety fix, first
and alone). (2) the dome's shape, the settling snow and the 16:30 change.

## Docs & ADRs to update

docs/design/creatures-and-illusions.md.

Note (2026-12-22, lumap-todos): 2026-12-22 hand-over: work is on the local branch refs/heads/todo/dome at 4e34cdb5 in the repository at the clone on the owner's PC (not pushed, not in PR 65). Written and committed, never compiled or tested. Next: build its example in release (lumap-session example dome_sheets, into Downloads\lumap visuals\dome), look at the sheets it writes, improve until good, remove the example, then cherry-pick onto claude/lumap-todos-1f7576, add its changelog line and run cargo xtask docs.  How to do each step is in lead-handover-2026-12-22.md in the session notes folder.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: Waits on the owner: D13 (work for this to-do exists only on an unpushed branch on the owner's PC; push it before anyone starts this again from nothing). Not reworded in the list pass of 2026-12-22 for that reason.
