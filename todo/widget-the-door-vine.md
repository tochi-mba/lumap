---
id: widget-the-door-vine
title: New widget: The door vine, one leaf for each day you kept a habit
status: open
priority: 3
area: library
files: [crates/lumap-sources/src/widget/habit.rs, crates/lumap-vision/src/room_fx/vines.rs, crates/lumap-core/src/project/widget.rs, docs/design/widgets.md]
depends: []
added: 2026-12-15
---

Pitch: A vine climbs the real frame of your door, one leaf for each day you kept the habit.

The moment: You check in from the phone, and the bud at the tip opens while everyone is looking at
it.

How it works: It starts at the foot of the frame, goes up, over the top and down the other side;
the whole way round is a hundred check-ins. Each leaf is one day and stays where it grew, so the
same record always draws the same plant. A missed day leaves a short bare length of stem. It never
withers. Day 7, 30 and 100 are flowers. Second thing: the closed bud at the tip breathes until
today is done. Up to four habits or people climb together in their own colours. The leaves stir
lightly with the music. No people needed. No scan: it follows the outline of the door's surface.

What a guest sees: A glowing plant round the door, with a flower near the hinge that you look
oddly proud of.

Where the information comes from: The check-ins in the show file, made in the inspector, over OSC
or with `POST /api/widget/habit`, as the *Habit grid* does.

Private: What the habit is. No title on the wall unless you turn it on, and never the dates.

Missing or stale: With no check-ins there is one shoot at the floor. Two weeks without one and the
bud closes and goes dim; nothing falls and nothing scolds.

Settings: *Grows on* (a door or frame); *All the way round is* 30 to 365 days, default 100; *Show
the title*, default off; *Flowers at*, default 7, 30, 100.

Built from: `crates/lumap-sources/src/widget/habit.rs` (`days`, `streaks`), `checkins` in
`project/widget.rs`, the leaf and stem drawing in `crates/lumap-vision/src/room_fx/vines.rs`.

Hard part: The scan often finds a door frame as broken pieces. Use the outline of the door's own
surface as the path, which is always whole, and only lean on the scan to stay off clutter.

Done when: Adding one day changes only the tip in the picture; taking it back restores the picture
exactly; 100 check-ins with no gaps meet the foot on the other side.

Size: medium. Wow: 4

Where it lives (checked 2026-12-22): a widget kind is a variant of `WidgetKind` in
crates/lumap-core/src/project/widget.rs. Adding it to `WidgetKind::ALL` gives it a Library tile
by itself (`WidgetPreset::ALL`, `label` and `blurb` in
crates/lumap-app/src/editor/panels/steps/content_widgets.rs), in Design, Library, *Widgets*. Its
settings are drawn by crates/lumap-app/src/editor/panels/steps/ambient_widget_inspector.rs.
Widgets are drawn in crates/lumap-sources/src/widget/ and never see the scan. Things that use
the real room (ledges, edges, pins) are room effects, drawn in crates/lumap-vision/src/room_fx/
from `RoomFields`. `room-effects-read-live-information` (open) is the groundwork that lets one
thing do both. This to-do uses the real room (staying off clutter; the path itself is the door surface's own outline) but `depends` is empty: until that groundwork is done, only the no-scan version described above can be built. UI tests: crates/lumap-app/src/editor/ui_tests/ambient_widget_tests.rs and
content_tests.rs. Phone routes: crates/lumap-control/src/web/widget_routes.rs (`tile`, `habit`,
`message`), tested by tests/remote/. Pins are made in Map, *Tools*, *Pin a point*, and need a
scan.

UI/UX:
- Where: Design, Library, *Widgets*, a tile named **Door vine** (the owner may rename) whose
  moving picture is a vine with leaves going up a door frame, a bud at its tip. It belongs in whichever group `widgets-are-easy-to-find-and-set`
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
- **Grows on** is a surface picked by name (a door or a frame).
- A check-in is made in the inspector (**Done today**), over OSC, or from the phone with the
  existing `POST /api/widget/habit` route, as the Habit grid does. On the phone the button says
  "Done today" and then "Done. See you tomorrow." A second press the same day does nothing and
  says so.
- A check-in made by mistake: **Take back today** in the inspector and on the phone; one undo
  step in the editor. Only today can be taken back from the phone.
- Up to four habits or people: each has a name the owner types and its own leaf shape as well
  as its own colour, so they can be told apart without colour.
- *Show the title* is off by default; dates are never on the wall.
- Nothing scolds: two weeks without a check-in and the bud closes and dims. The inspector says
  "Last check-in: 3 December."
- Safety: thin stems and small leaves on a dark wall, stirring slowly; the bud opening is a
  slow bloom, not a flash.

Done looks like, added: a UI test presses *Done today* and *Take back today* by name and compares the pictures; a
test in tests/remote/ checks in from the phone and a second press changes nothing.

Frame time: 8 ms a frame at 1920x1080 is the target. Measure it over 200 frames the way
crates/lumap-session/examples/room_fx_sheets.rs does for room effects (ms a frame, the worst
frame, 19 in 20 under) and write the numbers in the change.

Size: medium, as marked.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/widgets.md` -- widget setup, styles, and safe placement.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-widget-the-door-vine.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
