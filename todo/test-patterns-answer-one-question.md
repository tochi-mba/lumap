---
id: test-patterns-answer-one-question
title: Each test pattern answers one question from across the room
status: open
priority: 2
area: ui
files: [crates/lumap-sources/src/pattern.rs]
depends: []
added: 2026-12-21
---
From the Library's Set up audit, after a-test-pattern-always-comes-off. Four cards named by their question (Is it straight and square? Are the colours true? Is it sharp? Can you see the dark and the bright?), each saying what good looks like and which projector it is on, in letters you can read at 3 metres: true black ground, square cells counted from the centre, whole-pixel lines, a star for focus, numbered dark and bright patches. Drop the Checker and Save point, fold Crosshair into Grid, and make one list for the Library, Rig and the output pill. A pattern cannot be put into the show from the tile's menu. Then: is the projector resizing the picture, is it smooth, is the sound in time. The exact sizes and levels are in the report. Full report: the Set up audit of 2026-12-21 (1.5 out of 5), library-audit-setup-2026-12-21.md in the session notes.

Where it lives (checked 2026-12-22): the drawing is crates/lumap-sources/src/pattern.rs; the
kinds are `TestPattern` in crates/lumap-core/src/project/output.rs; there are three lists today,
which is the fault: the Library's Set up tiles (`PATTERNS` in
crates/lumap-app/src/editor/panels/steps/content.rs: Grid, Colour bars, Checker, Grey ramp), the
Rig picker (`TEST_PATTERNS` in crates/lumap-app/src/editor/panels/steps/setup.rs: Off, Grid,
Crosshair, Colour bars, Grey steps, Blend check (white), Checker, Black) and the tool stage's
names (crates/lumap-session/src/state/tool_stage.rs). The output pill is
crates/lumap-app/src/editor/panels/output_pill.rs. "Save point" was not found by grep in crates/.
UI tests: crates/lumap-app/src/editor/ui_tests/tool_tests.rs. Guide: docs/rig/test-patterns.md.
`a-test-pattern-always-comes-off` is no longer on the list (done). The exact sizes and levels
are in a report in the session notes, which is not in the repository: without it, take the sizes
from the branch in the hand-over note or ask the owner.

UI/UX:
- Where: Design, Library, *Set up*; the same list in Rig and on the output pill. One list, one
  set of names, in one place in the code.
- The four tiles are named by their question: **Is it straight and square?**, **Are the colours
  true?**, **Is it sharp?**, **Can you see the dark and the bright?** Under each, one line of
  what good looks like ("Every square is the same size and the lines are straight").
- On the wall, in letters readable from 3 metres (at least 1/20 of the picture's height): the
  question, what good looks like, and which projector this is ("Projector 1"). The words are part
  of the pattern, never editor UI.
- One click puts it up, a second click, Escape or *Take it off* takes it down, and it comes off
  by itself as tools do now. A pattern cannot be put into the show from the tile's menu.
- Old shows that hold Checker or Crosshair as content still open and show something sensible
  (map them to Grid); say so in the CHANGELOG.
- Safety: the dark and bright pattern has patches, not a full white picture; nothing flashes.
- In a live show the tiles are greyed with "Stop the show first"; blackout still works over a
  pattern.
- Each tile's accessible name is its question; keyboard reach as other tiles.
- Guide: docs/rig/test-patterns.md rewritten round the four questions; CHANGELOG line.

Done looks like: a unit test per pattern on its picture (true black ground, whole-pixel lines,
cells square and counted from the centre); one test that the Library, Rig and the pill list the
same names in the same order; a UI test in tool_tests.rs puts each up by its question and takes
it off; `lumap render` of a show that had Checker still works.

Split when taken: (1) the four patterns and the one list. (2) "Then": is the projector resizing
the picture (see `tool-plain-or-plaid`), is it smooth and is the sound in time (see
`tool-one-ball`). Those two already have their own to-dos: do not build them twice.

## Docs & ADRs to update

docs/design/library.md and docs/rig/test-patterns.md.

Note (2026-12-22, lumap-todos): 2026-12-22 hand-over: work is on the local branch refs/heads/todo/test-patterns at 3ccf3669 in the repository at the clone on the owner's PC (not pushed, not in PR 65). Written and committed, never compiled or tested. Next: build its example in release (lumap-sources example pattern_sheet), look at the sheets it writes, improve until good, remove the example, then cherry-pick onto claude/lumap-todos-1f7576, add its changelog line and run cargo xtask docs.  How to do each step is in lead-handover-2026-12-22.md in the session notes folder.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: Waits on the owner: D13 (work for this to-do exists only on an unpushed branch on the owner's PC; push it before anyone starts this again from nothing). Not reworded in the list pass of 2026-12-22 for that reason.
