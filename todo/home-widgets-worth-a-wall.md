---
id: home-widgets-worth-a-wall
title: Habit, My day, tiles and System look like part of the room
status: open
priority: 2
area: library
files: [crates/lumap-sources/src/widget/productivity.rs]
depends: [widgets-drawn-for-the-wall]
added: 2026-12-22
---
A new tile card claims the front door is locked. System merges into Device status. Exact numbers, file:line and pictures: library-audit-widgets-2026-12-21.md in the session notes (audit: 2 out of 5; still pictures seen, the UI only read). Wait for widgets-drawn-for-the-wall.

Detail added 2026-12-22 (checked against the code by grep, nothing run).

**What is wanted, in full:** four smart-home and desk widgets (Habit, My day, the tiles, System) were judged 2 out of 5 in the audit of 2026-12-21: on a wall they look like a phone screen, not like part of the room. Two faults are named:
1. A new tile card shows example text that claims the front door is locked. A made-up state about somebody's real door must never be shown: an empty tile says "Not set up yet".
2. System shows the same things as Device status. Make them one widget.

**Where it lives:** crates/lumap-sources/src/widget/productivity.rs (the words a tile treats as an alert are at line 197), the widgets' settings in crates/lumap-app/src/editor/panels/steps/ambient_widgets.rs and ambient_widget_inspector.rs, the Library's Widgets filter in panels/steps/content_widgets.rs.

**Cannot be acted on as written:** the numbers, file lines and pictures are in library-audit-widgets-2026-12-21.md "in the session notes", which is not in this repository. Put it under docs/plans/ first. The text says to wait for widgets-drawn-for-the-wall, but `depends` is empty: add it to `depends`, or `todo.py next` will hand this out too early.

**On the wall:** big enough to read from the sofa (never under the size the wall's sharpness allows, or 28 px), light on black with no filled panel, three lines at most. Each fades in over a second and changes without a jump. Nothing flashes; an alert is a word and a shape, not a blinking colour.

**UI/UX:**
- Where: Design workspace, Library tab, Widgets filter. Tile names stay as they are; System goes, and a show that has a System widget opens with Device status in its place (no schema bump if it is a rename inside the widget's kind; a migration with a literal old file if not).
- An empty widget says what to do, on the wall and in its settings: "Not set up yet: pick what to show", never example data that looks real.
- A source that cannot be reached: "No answer from <name>" with the time of the last good value, not a stale value shown as current.
- Each setting has a label and a spoken name. Changes are one undo step.
- Live show: widgets are sources; Blackout covers them. Private words (a calendar entry) follow the rule in crates/lumap-core/src/private_parts.rs; check that these four do.

**Frame time:** widgets redraw only when their text changes; measure that an idle widget costs nothing in the frame.

**Done looks like:** a test makes a new tile through the Library and finds no state it was not given; a show file with a System widget opens as Device status (migration test with a literal old file if one is needed); renders of the four at 1 m of wall width were looked at; docs/design/widgets.md and docs/design/room-widgets.md; CHANGELOG.md.

## Docs & ADRs to update

docs/design/widgets.md.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: audit section 3: the body says it needs widgets-drawn-for-the-wall; added to depends.
