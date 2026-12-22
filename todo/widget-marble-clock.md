---
id: widget-marble-clock
title: New widget: Marble clock, the marbles on the shelves are the time
status: open
priority: 3
area: library
files: [crates/lumap-vision/src/physics/balls.rs, crates/lumap-sources/src/timepiece/mod.rs, crates/lumap-core/src/project/widget.rs, docs/design/widgets.md]
depends: []
added: 2026-12-15
---

Pitch: Every minute a marble drops, rolls along the real edges of the room and lands on a shelf,
and the marbles lying on the shelves are the time.

The moment: Ten o'clock. All the trays tip at once and the whole hour comes rattling down the
furniture.

How it works: Three shelves are three trays: single minutes, fives, hours. The fifth minute marble
tips its tray and one goes on to the fives; the twelfth five tips that one to the hours. Beside
each tray its count is written large, so it reads at a glance (9, 35, +4). With one long shelf it
is divided in three by small pegs of light. Second thing: a little lift at the door frame carries
the marbles back up, one notch a second. Each marble glints on the beat when music plays. No
people needed; shadows do not move them, because the time must stay right. No scan: three drawn
lines in the surface.

What a guest sees: Balls running along your shelves. Then they work out what they are counting.

Where the information comes from: The computer's clock.

Private: Nothing.

Missing or stale: It cannot go stale. Started at 9:39, the trays are already full to 9:39.

Settings: *Trays* (automatic or pick three ledges); *Marble size*, default a twelfth of the
shortest tray; *Show the numbers*, default on; *Rattle* sound, default off.

Built from: rolling marbles in `crates/lumap-vision/src/physics/balls.rs`, `RoomAnchors::rails`,
`WallClock` in `crates/lumap-sources/src/timepiece/mod.rs`.

Hard part: Physics must never decide the time. The trays are drawn from the clock alone; only the
one marble on its way is simulated, and it is swapped for a tray marble when it arrives or after
eight seconds, whichever is first. Shelves shorter than twelve marbles of 24 pixels use numbers
only.

Done when: A test checks the tray counts for all 720 minutes of a half day from a cold start; at
the hour every marble but the hour's has left within eight seconds.

Size: medium. Wow: 5

Where it lives (checked 2026-12-22): a widget kind is a variant of `WidgetKind` in
crates/lumap-core/src/project/widget.rs. Adding it to `WidgetKind::ALL` gives it a Library tile
by itself (`WidgetPreset::ALL`, `label` and `blurb` in
crates/lumap-app/src/editor/panels/steps/content_widgets.rs), in Design, Library, *Widgets*. Its
settings are drawn by crates/lumap-app/src/editor/panels/steps/ambient_widget_inspector.rs.
Widgets are drawn in crates/lumap-sources/src/widget/ and never see the scan. Things that use
the real room (ledges, edges, pins) are room effects, drawn in crates/lumap-vision/src/room_fx/
from `RoomFields`. `room-effects-read-live-information` (open) is the groundwork that lets one
thing do both. This to-do uses the real room (the shelves, `RoomAnchors::rails`) but `depends` is empty: until that groundwork is done, only the no-scan version described above can be built. UI tests: crates/lumap-app/src/editor/ui_tests/ambient_widget_tests.rs and
content_tests.rs. Phone routes: crates/lumap-control/src/web/widget_routes.rs (`tile`, `habit`,
`message`), tested by tests/remote/. Pins are made in Map, *Tools*, *Pin a point*, and need a
scan.

UI/UX:
- Where: Design, Library, *Widgets*, a tile named **Marble clock** (the owner may rename) whose
  moving picture is three shelves with marbles lying on them and one rolling. It belongs in whichever group `widgets-are-easy-to-find-and-set`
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
- **Trays**: *automatic* or pick three ledges by name from the scan. Fewer than three ledges
  found: one long shelf divided by pegs, as said above. No scan: three drawn lines, and the
  inspector says "Scan the room and the marbles will use your real shelves."
- The count beside each tray (9, 35, +4) is at least 90 projector px tall; *Show the numbers*
  is on by default because without them only the owner can read the time.
- **Rattle** (sound) is off by default and never louder than the music level. At the hour the
  trays tip together: that is movement, not a flash, and with reduce motion on the marbles
  simply fade from their trays.
- Shelves too short say so: "This shelf is too short for marbles. Showing numbers only here."
- It cannot be wrong: it is drawn from the clock. If lumap was asleep, it wakes with the right
  trays, with no catching-up animation.
- Safety: small bright marbles on a dark wall, glints on the beat at most 3 a second.
- Phone remote: nothing.

Done looks like, added: a UI test puts it on, picks a ledge in *Trays* by keyboard and reads the too-short
sentence on a short shelf; the 720-minute test above.

Frame time: 8 ms a frame at 1920x1080 is the target. Measure it over 200 frames the way
crates/lumap-session/examples/room_fx_sheets.rs does for room effects (ms a frame, the worst
frame, 19 in 20 under) and write the numbers in the change.

Size: medium. Split when taken: (1) the trays and counts from the clock on three drawn
lines (no scan). (2) real shelves, the rolling marble and the lift, after the groundwork.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/widgets.md` -- widget setup, styles, and safe placement.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
  - `docs/design/creatures-and-illusions.md` -- depth-aware creatures and 3D illusions.
  - `docs/design/room-effects.md` -- room effects responding to real room geometry.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-widget-marble-clock.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
