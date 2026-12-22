---
id: widgets-are-easy-to-find-and-set
title: Widgets in groups, dates from a picker, two of the same are two
status: open
priority: 1
area: library
files: [crates/lumap-app/src/editor/panels/steps/content_widgets.rs]
depends: [widgets-drawn-for-the-wall]
added: 2026-12-22
---
27 tiles in one flat list with jargon names; the date is typed as YYYY-MM-DD; pressing a tile twice gives one shared widget; to-dos have no ticks here; each kind is told apart by an icon and a word, not by a colour of its own (D8: Signal and live are the only colours); instructions belong in the inspector, not on the wall. Exact numbers, file:line and pictures: library-audit-widgets-2026-12-21.md in the session notes (audit: 2 out of 5; still pictures seen, the UI only read). Wait for widgets-drawn-for-the-wall.

Where it lives (checked 2026-12-22): the tiles are `WidgetPreset::ALL` in
crates/lumap-app/src/editor/panels/steps/content_widgets.rs (twelve fixed presets: Now playing,
Device status, eight clocks, Notifications banner, Notifications glow; then one per
`WidgetKind::ALL`, fifteen kinds in crates/lumap-core/src/project/widget.rs), with `label` and
`blurb` there. They are drawn under the header "Live widgets (N)" in steps/content.rs. A tile
makes its content in `WidgetPreset::source_kind` and `apply_tile_to_surfaces` (content.rs). The
settings are in steps/ambient_widget_inspector.rs: the date is a text field with the hint
"YYYY-MM-DD or YYYY-MM-DD HH:MM". The instruction "Set a date as YYYY-MM-DD" is drawn on the
wall by crates/lumap-sources/src/widget/draw.rs. To-dos are read by `todo_items` in
crates/lumap-sources/src/widget/kinds.rs. UI tests: crates/lumap-app/src/editor/ui_tests/
ambient_widget_tests.rs and content_tests.rs. The exact numbers are in an audit file in the
session notes, which is not in the repository. The text above says to wait for
`widgets-drawn-for-the-wall`, but `depends` is empty.

What a person notices today: 27 tiles in one long row with names like "Device status"; a date
that has to be typed in a code; press the timer tile on two walls and both show one timer;
a to-do list that cannot be ticked from here; a line of instructions shining on the wall.

UI/UX:
- Where: Design, Library, *Widgets*. The tiles are in a few groups with plain headers, in the
  order a person looks for them. The audit names the groups; if it cannot be read, propose them
  to the owner (for example: Clocks, Time and dates, Music, Words and lists, Photos, This
  computer, Notifications) before building.
- Names say what a thing shows, not how it is made: no "HUD", "tiles", "scope", "kinetic".
  Each tile keeps a one-line blurb and a moving picture. Old names still find the tile
  wherever tiles can be found by typing a name.
- Dates: a picker with a calendar and the time beside it, and the field still takes typing for
  the fast path. A wrong date is said in the inspector, beside the field: "That is not a date.
  Pick one, or type 2027-01-01." Never on the wall: the wall shows nothing, or the last good
  value.
- Two of the same are two: pressing a tile again on another surface makes a second widget with
  its own settings. The inspector's title says which ("Timer on Door"). To show the same one in
  two places, a clear choice: *Show this one here too*.
- To-dos get ticks in the inspector: each line is a tick box named by its text; ticking writes
  the file or the typed lines as `[x]`, one undo step.
- One accent for all widgets by default (the palette has one accent: see theme.rs); "a colour of
  its own for each kind" in the audit means on the wall, where the person may choose.
- Mistakes: a widget dropped on a surface too small or too blurred is refused with the reason,
  as the gallery already does ("refuses blurry or tiny spots" in ambient_widget_tests.rs).
- A live show: tiles can still be read; adding content follows the show's own rules; nothing of
  the Library reaches the projector.
- Every tile, group header, picker and tick box has an accessible name; groups can be reached
  and folded by keyboard; nothing is told by colour alone.
- Phone remote: unchanged, except ticks if the remote gets them (`widget-ants-carry-it-off`
  asks for a tick list there; do it once).
- Guide: docs/design/widgets.md and docs/design/room-widgets.md; CHANGELOG under Changed.

Done looks like: UI tests that (1) read the group headers and find every widget in exactly one
group; (2) pick a date with the picker by keyboard and read it back; type a wrong one and read
the words; (3) press the timer tile on two surfaces and change one without the other changing;
(4) tick a to-do by its name and find `[x]` in the file; and a render test that no widget draws
an instruction on the wall.

Split when taken: (1) groups and names. (2) the date picker and no instructions on the wall.
(3) two of the same are two. (4) ticks in the inspector.

## Docs & ADRs to update

docs/design/widgets.md.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: D8 decided: 'a colour of its own for each kind' read as a want for more colours; kinds are told apart by icon and word. Added widgets-drawn-for-the-wall to depends (the body says to wait for it). The audit file library-audit-widgets-2026-12-21.md it points to is not in the repository.
