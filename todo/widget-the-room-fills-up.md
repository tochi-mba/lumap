---
id: widget-the-room-fills-up
title: New widget: The room fills up, a timer as a waterline with a paper boat
status: open
priority: 2
area: library
files: [crates/lumap-vision/src/room_fx/ripples.rs, crates/lumap-core/src/project/widget.rs, docs/design/widgets.md]
depends: [room-effects-read-live-information]
added: 2026-12-15
---

Pitch: A timer as water: the level rises up the wall from the floor, past the shelf and the light
switch, and when it reaches the top, someone pulls the plug.

The moment: The last minute, when the waterline is at the ceiling. Then a whirlpool opens at the
door handle and the whole room drains in six seconds.

How it works: Only the surface of the water is lit: a moving line 8 pixels thick, a short shimmer
below it and a few bubbles, so the wall stays dark. The water's height is the share of the time
gone. It slaps and splashes as it passes each real ledge, and frames let go a string of bubbles as
they go under. A paper boat rides the surface with the minutes left on its sail. Second thing: the
boat bumps along under the shelf until the water lifts it round the end and on top. Music makes
the surface choppier. A person's shadow pushes waves with the live camera on. No scan: a level
line with the boat, and nothing to bump into.

What a guest sees: The room is flooding, slowly, and everyone starts watching the line.

Where the information comes from: The minutes you set and the computer's clock. Nothing else.

Private: Nothing, unless you type a label.

Missing or stale: After the drain the boat stays stranded on its side on the top shelf with "+3
MIN" counting up, so a timer missed is still seen. Keep the end time in the show file, so a
restart of lumap comes back to the right level.

Settings: *Minutes* 1 to 90, default 10; *Start*, *Pause*, *Reset* (the addresses the timer has
now); *Plug* (a pin, default "door handle"); *Number on the sail*, default on.

Built from: `pomodoro` in `widget/kinds.rs` and the timer clock in `widget/source.rs`; waves from
`crates/lumap-vision/src/room_fx/ripples.rs`; droplets from `waterfall.rs`; `steps_proj` in
`room_fields/mod.rs`.

Hard part: One long line breaks where a doorway steps back. Do not try to hide it: end the line in
a little foam on each side of every depth step, so it looks like water meeting an edge.

Done when: At half time the line is at half height to within 2 % in the render; the boat's path
never crosses a ledge in a test; the boat's number reads from 4 m.

Size: medium. Wow: 5

Note (2026-12-15, angry-hermann): The waterline over real depth exists: water_level_mask in crates/lumap-vision/src/depth.rs, tested and not used, reading ScanData::room3d(). The first camera's up is not the room's: take the floor plane, or let the person level it once. Test that water covers the low parts first, and that an unknown depth falls back to the level line.

Where it lives (checked 2026-12-22): a widget kind is a variant of `WidgetKind` in
crates/lumap-core/src/project/widget.rs. Adding it to `WidgetKind::ALL` gives it a Library tile
by itself (`WidgetPreset::ALL`, `label` and `blurb` in
crates/lumap-app/src/editor/panels/steps/content_widgets.rs), in Design, Library, *Widgets*. Its
settings are drawn by crates/lumap-app/src/editor/panels/steps/ambient_widget_inspector.rs.
Widgets are drawn in crates/lumap-sources/src/widget/ and never see the scan. Things that use
the real room (ledges, edges, pins) are room effects, drawn in crates/lumap-vision/src/room_fx/
from `RoomFields`. `room-effects-read-live-information` (open) is the groundwork that lets one
thing do both. This to-do waits for it. The note below says the waterline over real depth already exists (`water_level_mask` in crates/lumap-vision/src/depth.rs). UI tests: crates/lumap-app/src/editor/ui_tests/ambient_widget_tests.rs and
content_tests.rs. Phone routes: crates/lumap-control/src/web/widget_routes.rs (`tile`, `habit`,
`message`), tested by tests/remote/. Pins are made in Map, *Tools*, *Pin a point*, and need a
scan.

UI/UX:
- Where: Design, Library, *Widgets*, a tile named **The room fills up** (the owner may rename) whose
  moving picture is a waterline half way up a wall with a paper boat on it. It belongs in whichever group `widgets-are-easy-to-find-and-set`
  makes. One click puts it on the selected surface; with none selected the tile says "Pick a
  surface first". Press the tile on a second surface and it is a second one with its own
  settings.
- Settings are in the inspector under the names given above, each with an accessible name
  (`labelled_by` for fields and sliders) and a default that works with nothing typed. Each gets
  a parameter address so OSC, MIDI, cues and undo work.
- It fades in when put on and fades out when taken off. With reduce motion on (Settings) it
  keeps its meaning and drops the lively parts. A live show and Blackout treat it as any
  content; nothing of the editor reaches the projector.
- Instructions and errors are said in the inspector, never drawn on the wall: guests read the
  wall.
- Guide: docs/design/room-widgets.md (and docs/design/widgets.md); its name in docs/terms.json;
  CHANGELOG under Added.
- **Minutes**, **Start**, **Pause**, **Reset** are the timer's own controls and addresses (the
  Timer widget's; do not make new ones). If the phone remote shows the timer's buttons, it
  shows these in the same place.
- The boat's number is at least 90 projector px tall. *Number on the sail* is on by default.
- **Plug** lists pins by name (default "door handle"); with no such pin the whirlpool opens at
  the bottom middle and the inspector says "Pin your door handle in Map to pull the plug
  there."
- *Reset* in the middle drains at once (two seconds, not six). *Pause* stops the water where it
  is and the boat says "PAUSED".
- After the drain the boat counts up ("+3 MIN"), so a missed timer is seen; *Reset* clears it.
- The end time is kept in the show file, so closing lumap and opening it again shows the right
  level. A show opened after the end shows the stranded boat.
- The drain is the big moment: six seconds of moving water, no flash, never a full-white
  surface. With reduce motion on the line simply sinks. Music makes the surface choppier, at
  most 3 slaps a second.
- No scan: a level line and the boat. The first camera's up is not the room's (see the note
  below): take the floor plane, or let the person level it once with a **Level** handle.

Done looks like, added: a UI test starts, pauses and resets it by name and reads PAUSED; a test that the level
after a restart matches the saved end time; the tests above.

Frame time: 8 ms a frame at 1920x1080 is the target. Measure it over 200 frames the way
crates/lumap-session/examples/room_fx_sheets.rs does for room effects (ms a frame, the worst
frame, 19 in 20 under) and write the numbers in the change.

Size: medium. Split when taken: (1) the level line, the boat, the drain and the count-up
with no scan. (2) the water over real depth, ledges, bubbles and the plug at a pin.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/widgets.md` -- widget setup, styles, and safe placement.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-widget-the-room-fills-up.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
