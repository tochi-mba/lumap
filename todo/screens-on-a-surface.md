---
id: screens-on-a-surface
title: Show a window or a display on a surface: pick it, see where it goes, take it off
status: open
priority: 2
area: library
files: [crates/lumap-app/src/editor/panels/steps/content.rs, crates/lumap-app/src/editor/panels/steps/content_drop.rs, crates/lumap-app/src/editor/panels/source_settings.rs, crates/lumap-app/src/editor/outputs.rs, crates/lumap-app/src/editor/displays.rs, crates/lumap-session/src/settings.rs, crates/lumap-session/src/state/objects.rs, docs/design/media.md, docs/nav.json, docs/plans/screens-on-surfaces.md]
depends: [screens-capture-a-window]
added: 2026-12-15
---
The first thing a person can use: a film on the wall, a browser on the door. The plan is
docs/plans/screens-on-surfaces.md, "What the person sees".

What to build:
- Library, *Live input*: a tile **Screen or window** beside *Camera*, and the same in *+ Add*. It is
  found by "screen", "window", "monitor", "display", "browser", "desktop" and "widget", because
  people will look there.
- It opens a picker: *Windows* first, *Whole displays* below, each with a small live picture (only
  those in view, two a second, stopped when the picker closes), the program's name and its title.
  One line: "Menus that drop out of a window are not in its picture. A whole display has them."
- Before the press you see where it goes: the surface is outlined on the canvas and the button says
  **Put on Door**. Click another surface to change it; with none selected, **Put on...** lists them.
- A name field, filled with the program's plain name ("VLC"), never the title. The second one is
  "VLC 2".
- The content panel says the state in words: Starting, On the wall, Standing still, Minimised,
  Closed, Covered, Only on Windows. Minimised offers **Open it again**, Closed offers **Choose
  again**.
- **Take off** stands in the same place as *Put on*: it ends the capture and gives the surface back
  what it showed before. Undo puts the content back but starts no capture: it comes back waiting.

The rule that must hold from the first version: a show file can never start a capture. A screen that
was not started in this run of lumap is black, with **Show it** in the panel; one press lists that
program's windows (one window: that is all; several: the picker). The same after a restart by the
watchdog or with Windows.

Hall of mirrors:
- The display a projector window is on is in the list, greyed, with the reason: "lumap's own picture
  is here."
- The display the editor is on: while it is captured, send `ViewportCommand::ContentProtected(true)`
  to lumap's windows there (winit sets WDA_EXCLUDEFROMCAPTURE), and off again when the capture ends.
  Say it: "lumap's window is left out of this picture, and of screenshots, while it is shown."
  Before Windows 10 version 2004 it would be a black box: refuse the display there.
- lumap's own windows are never listed. If a projector window is moved onto a captured display, end
  that capture and say why.

More edges:
- The surface is deleted while its screen runs: the capture ends.
- The same window on two surfaces: one capture.
- Show mode: nothing can be added; taking off still works.
- Eco: 15 pictures a second.
- A program run as administrator: capture works; say that lumap cannot move its window.

Tests (egui_kittest, the fake backend): add, name, take off, undo, reopen the show (no capture
starts), the projector's display refused, a closed window says so. Docs: a page
docs/design/screens.md in docs/nav.json, and a row in docs/design/media.md.

Done when: on the rig a browser window shows on one surface, and taking it off brings the old look
back.
