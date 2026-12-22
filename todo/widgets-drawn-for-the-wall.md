---
id: widgets-drawn-for-the-wall
title: A widget has the shape of its surface, and its still part is drawn once and kept
status: open
priority: 1
area: library
files: [crates/lumap-sources/src/widget/mod.rs, crates/lumap-sources/src/source_set.rs]
depends: []
added: 2026-12-22
---
The first part of what was one large to-do (split 2026-12-22): shape, and the cached still layer.
Every later part stands on these two. The parts after it, in order, each useful alone:
`widgets-sharp-at-the-projectors-size`, `widgets-skip-letters-the-font-lacks`,
`widgets-keep-their-colour-when-bright`, `widgets-words-read-from-the-bed`,
`widgets-move-gently-and-never-burn-in`; and `countdown-starts-at-the-next-new-year`, which needs
only this one. Clocks on a tall surface are in `clocks-with-an-hour-moment`.

Before: a widget was drawn at 448 x 288 (or 720 x 288 with *Wide widget layout*) whatever its
surface, and that picture was stretched over the surface, so a ring on a door was a tall ellipse
and its words were squeezed. All of it was drawn again every second or oftener.

Wanted: each widget is laid out for the shape of its surface (a tall door, a square, a wide shelf
front). The part that does not change is drawn once and kept; a widget with nothing that moves is
not drawn again at all. Old shows keep their settings; nothing new to press.

Where it lives: crates/lumap-sources/src/widget/ (`shaped_size` and `draw_over` in mod.rs, the
kept layer in still.rs, `Ctx::graphic`, `column` and `stacked` in draw.rs), tests in
shape_tests.rs.

What is left (see docs/plans/untested/widgets-drawn-for-the-wall.md):
- crates/lumap-sources/src/source_set.rs:281, in `sync_one`: add `| SourceKind::Widget(_)` to the
  `shaped` list. Without it a widget is told its shape when it is opened, but not when its surface
  is moved, so it stays stretched until the show is opened again.
- The words of *Wide widget layout* in ambient_widget_inspector.rs and docs/design/widgets.md: on
  a surface it now means a finer picture, not a shape.
- Build, test, and look at every widget on a door, a square and a shelf.

## Docs & ADRs to update

docs/design/widgets.md; CHANGELOG under Changed.

Note (2026-12-22, lumap-todos): 2026-12-22 hand-over: work is on the local branch refs/heads/todo/widgets-for-the-wall at af908d25 in the repository at the clone on the owner's PC (not pushed, not in PR 65). Written and committed, never compiled or tested. Next: build its example in release (lumap-sources example widget_sheet), look at the sheets it writes, improve until good, remove the example, then cherry-pick onto claude/lumap-todos-1f7576, add its changelog line and run cargo xtask docs.  How to do each step is in lead-handover-2026-12-22.md in the session notes folder.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: Waits on the owner: D13 (work for this to-do exists only on an unpushed branch on the owner's PC; push it before anyone starts this again from nothing). Not reworded in the list pass of 2026-12-22 for that reason.

Note (2026-12-22, worktree-agent-a450c592703bcbe02): Written 2026-12-22, not built or run: see docs/plans/untested/widgets-drawn-for-the-wall.md
