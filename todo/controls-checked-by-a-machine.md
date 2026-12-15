---
id: controls-checked-by-a-machine
title: A test that opens every screen and fails on two controls of one name, words cut off, or a switch that does not say if it is on
status: open
priority: 2
area: ui
files: [crates/lumap-app/src/editor/ui_tests/mod.rs, crates/lumap-app/src/editor/ui_tests/a11y_tests.rs, crates/lumap-app/src/editor/ui_tests/layout_tests.rs]
depends: [controls-shared-pieces]
added: 2026-12-15
---
`every_control_has_a_name` (a11y_tests.rs:41) already fails on a button without a name. Nothing checks the
other three, and the faults in docs/plans/every-control.md that a machine can see are of those kinds.

**How.** A new module `every_control_tests.rs` in ui_tests:

1. `fn full_show() -> Project`: `one_of_each_kind()` (a11y_tests.rs) on two projectors, plus a group, a masked
   and a curved surface, four cues, two songs, a rule, three ambient pieces of which two are texts, a widget, a
   dead zone, a camera zone, a MIDI mapping; the app with the fake monitors, two fake controllers and a saved
   room. Keep it in mod.rs: pictures and other tests want it too.
2. A list of `(name, fn(&mut Harness<'static, LumapApp>))`, one for each screen: the welcome page; the five
   workspaces, each with nothing, a projector, a surface, a source and a piece selected; every tab
   (`design_surfaces`, `design_library`, Cues, Layers, Controls); each dialog that
   `every_dialog_names_its_controls` opens; the Menu, "+ Add", the palette and the list of displays open; show
   mode; every folded section opened.
3. For each screen at 1400x900, 1024x680 and 800x500, and with `TextSize` at 150 % at 1400x900
   (`harness_sized` in layout_tests.rs), walk `h.root().children_recursive()` and keep the nodes whose
   `rect()` meets the window:
   - **Same name.** Group the `INTERACTIVE` nodes by role and name in lower case. Two on one screen fail.
     Print the screen and both rectangles. A row's button passes because its name holds the row's title.
   - **Cut or stacked words.** For every label and button, lay its text out on one line with the context's
     fonts. Fail when the node is narrower than its longest word (a letter a line), or its rectangle sticks out
     of the window or of its scroll area. Text cut with "..." passes only when its name has it whole.
   - **No state.** Fail on a node whose name begins with Show, Hide, Enable, Mute, Hold, Lock or Toggle and
     that has no `toggled`, `expanded` or `selected`, unless pressing it changes its name. Surer than words:
     let `widgets::toggle` and `widgets::choice` be the only callers, and have `cargo xtask check-docs` (its
     reader of on-screen strings, on todos/app-ui) refuse `.selectable_label(`, `.toggle_value(` and
     `Button::selectable(` outside widgets.rs and the closure of a `show_ui` or `menu_button`.
   - **Too small.** An interactive node under 24 by 24 points with another one closer than 24.
4. A list `KNOWN` of (screen, name, why) that may only shrink: the test also fails on an entry that no longer
   fails. So it can be merged on the first day, and each `controls-*` task empties its part.

**What would fail today.** Counted by script: 74 frameless toggles standing on panels, in about 40 files. Seen
in code or in pictures, so at the least: "Stage view" twice on the canvas bar; two "Use left ... (67%)" in a
text's inspector; the section arrows "Toggle ..." and the eye and lock of every surface, without a state;
"Widget brightness cap" cut at 1400 points. The rest cannot be counted by reading: run it once and write the
numbers here.

**What it cannot see.** A name that lies ("Hold on wall"). Two names for one action ("Delete" beside "Delete
surface"). A state told to the eye by colour alone. What the press does. Text painted on the canvas, the Stage
or a thumbnail, which has no nodes. The phone, which needs the same checks in tests/remote over its page.

Done when: it runs in CI in about a minute, `KNOWN` is filled from its first run, and breaking any one rule on
purpose fails with the screen and the control named.

Rules by number: docs/plans/every-control.md. Read from the code of todos/app-ui on 2026-12-15, not run:
line numbers are of that branch and may have moved. Where a label changes, change the UI tests that
click it, the pages in docs/ that name it, and docs/images/ if it is in a picture.
