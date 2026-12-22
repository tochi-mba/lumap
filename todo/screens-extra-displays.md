---
id: screens-extra-displays
title: Extra screens: lumap knows a virtual display, puts it on a surface and lays them out as in the room
status: open
priority: 3
area: rig
files: [crates/lumap-session/src/displays.rs, crates/lumap-app/src/editor/displays.rs, crates/lumap-session/src/state/readiness.rs, crates/lumap-app/src/editor/panels/steps/setup.rs, crates/lumap-app/src/editor/canvas.rs, docs/rig/projectors.md, docs/plans/screens-on-surfaces.md]
depends: [screens-behind-the-picture]
added: 2026-12-15
---

For a person who has an extra-screen driver, or an HDMI dummy plug. lumap does not ship or download
a driver: the reasons (no way yet to take the last screen away, open reports of black displays) are
in docs/plans/screens-on-surfaces.md.

What to do:
- The windows helper names each display's maker. Virtual ones are *extra screens*, not projectors,
  in the picker and on the Screens card: **Put on Door**. Showing one is an ordinary display
  capture.
- **Arrange as in the room:** from the surfaces' places work out the order in which the displays
  touch, edge to edge, with the laptop below or beside and the projector's own display at a far
  corner. Show the small plan first. **Use this** applies it (SetDisplayConfig in the helper, for
  this session, not saved). **Put back** stands in the same place and restores what was there; so do
  closing lumap and the next start after a crash. Never during a show or a scan.
- **Find my pointer:** a ring at the pointer's place, bent with the surface, for three seconds. If
  it is on a display nobody sees, say which and offer to bring it to the laptop.
- **Bring everything back** also empties extra screens. When lumap closes with windows on one: "2
  windows are on screens you will not see. Bring them back?"
- A guide, *Extra screens*: what a driver asks (administrator, once), how to take it away, that
  managed laptops may refuse it, that its effect on anti-cheat programs is unknown, the dummy plug
  as the way without a driver, and that three screens share one projector's pixels.
- Look again at PR 533 of VirtualDrivers/Virtual-Display-Driver. Once a release has ATTACH and
  DETACH, lumap may offer **Add a screen** and **Take it away** through its pipe, with the person's
  yes. Not before: what turns on must turn off.

Edges: the driver is gone after an update: the surface is black and the card says which screen is
missing. Over Remote Desktop Windows refuses to arrange displays: say so. One extra screen on two
surfaces: one capture, two crops.

Done when: with one extra screen the person drags a window onto
the door and works there.

Review 2026-12-22 (list review): the sections from here to the docs list were added to complete the task; the text above is unchanged.

## Where it lives (checked by grep 2026-12-22)

The windows helper and capture: `crates/lumap-sources/src/live_input/screens/`. The picker: `crates/lumap-app/src/editor/panels/steps/screens_picker.rs`. Displays and projectors: `crates/lumap-session/src/displays.rs`, `crates/lumap-app/src/editor/displays.rs`, the question for a new display `display_ask.rs`. Windows coming back: `windows_back_ui.rs`. Anything that calls Windows (SetDisplayConfig) lives only under `lumap-sources::live_input`. The plan: `docs/plans/screens-on-surfaces.md`.

## UI/UX (beyond what the task already words)

- An extra screen must never be taken for a projector: in the picker and on Rig's *Projectors* card it is listed under its own heading "Extra screens" with the maker's name, and lumap never opens a projector window on it.
- *Arrange as in the room* changes Windows' display layout: show the small plan first, in words too ("Door left of Wall, laptop below"), then *Use this* / *Cancel*. After *Use this* a line stays: "Screens arranged for this session." with *Put back*. If the picture goes wrong the person may not see the button: put it back by itself after 15 s unless *Keep it* is pressed, the way Windows does for a new resolution.
- *Find my pointer* has a shortcut listed in `docs/reference/shortcuts.md`, since the person who needs it cannot see where to click.
- Refusals with a next step: "Windows will not arrange screens over Remote Desktop. Sit at the computer."; "Screen 3 is gone (its driver was removed by an update). The Door is dark." with *Take off* and a link to the guide.
- Closing: "2 windows are on screens you will not see. Bring them back?" *Bring them back* (default) / *Leave them*.
- Never during a show or a scan: the buttons are off with the reason as hover. Blackout is not touched. Nothing of this is on the projector except the pointer ring, which is part of the show's picture only while *Find my pointer* runs.
- Accessible names on all of these; keyboard reach.
- Guide: new page *Extra screens* under `docs/design/` (add it to `docs/nav.json`), `docs/design/screens.md`. CHANGELOG under Added.

## Done looks like

Besides the task's own line: tests with the fake helper for the maker's name sorting a display under "Extra screens", for *Arrange* and *Put back* (also after a simulated crash), and a UI test that the buttons are off during a show.

## Split when taken

(1) Extra screens told apart and shown on a surface, with *Bring everything back*. (2) *Arrange as in the room* and *Put back*. (3) *Find my pointer*. (4) The guide. (5) Later, when the driver has ATTACH and DETACH: *Add a screen*.

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/projectors.md` -- projector setup and display assignment.
  - `docs/plans/screens-on-surfaces.md` -- already named in task; update behavior and examples to match final code.
  - `docs/design/screens.md` -- window/display capture, privacy cover, and phone trackpad.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-screens-extra-displays.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
