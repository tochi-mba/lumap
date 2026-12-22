---
id: widget-a-real-thing-tells-the-time
title: New widget: A real thing tells the time, its long shadow is the hour hand
status: open
priority: 2
area: library
files: [crates/lumap-sources/src/room_light.rs, crates/lumap-vision/src/room_fields/anchors.rs, crates/lumap-core/src/project/mod.rs, crates/lumap-core/src/project/widget.rs, docs/design/widgets.md]
depends: []
added: 2026-12-15
---

Two brainstormers, one idea: any small real thing (a switch, a handle, a hook) pinned in Map
throws a drawn shadow that goes round it once in twelve hours.

Pitch: The light switch stands in a pool of warm light and throws a long shadow, and the shadow
goes round it as the hour hand.

The moment: You look for the lamp that makes the shadow, and there is none.

How it works: A soft round pool about four times the switch's size, brightest at the middle and
gone to nothing at the rim. The shadow is simply left unlit, so it is as dark as the wall can be.
The present hour is written large at its tip, and a bright bead creeps from one hour to the next
to give the minutes. Second thing: every other pin you set (a frame's corner, the door handle)
throws its shadow the same way, so the whole room agrees. Choose *Real sun* and it points where
the true sun would put it. No scan, music or people needed.

What a guest sees: A shadow that points the wrong way for every lamp in the room.

Where the information comes from: The computer's clock; *Real sun* uses the place set for the
Ambient scene.

Private: Nothing. The place is never shown.

Missing or stale: No pin, nothing drawn. *Real sun* with no place set falls back to the clock and
the inspector says so.

Settings: *Cast by* (one to four pins); *Shadow follows* clock or real sun, default clock; *Pool
size* 3 to 8 plates, default 4; *Show the hour*, default on.

Built from: `ClockFace` and `timepiece/mod.rs`, `status/canvas.rs`, `sun.rs`, `Pin`.

Hard part: In a lit room the shadow washes out, because it can only be as dark as the wall already
is. Keep the middle of the pool above half of full light, and use the room light reading
(`crates/lumap-sources/src/room_light.rs`) to drop the bead and the marks and keep only shadow and
hour.

Done when: Tests put the shadow at 90 degrees at 3:00 and back at the same place twelve hours
later; in the render the rim has no visible edge.

Size: small. Wow: 4

Also asked for as "Your door handle tells the time" (room fx), to fold in:

(Room features)

Pitch: Pick one real thing that sticks out, a handle, a hook, the light switch, and it throws a
long shadow that was not there before, and the shadow points at the hour.

The moment: "Wait, that is right."

How it works: A round pool of light that fades to nothing, with the chosen thing in the middle. A
long soft wedge is left unlit, starting at the real thing and pointing where the hour hand would.
Twelve short strokes mark the hours; small drawn dots run out to the shadow's tip at each quarter.
Evening light is warm, night light is moonlight. The second thing: on the hour a bird's shadow
lands on it and leaves. No camera, music or people. No scan: place the middle by hand.

Hard part: The projector's real shadow of the same thing is always there and points one way. Offer
things that stand out a little, and make the drawn shadow at least five times as long, so there is
no doubt which one is the hand.

Where it lives (checked 2026-12-22): a widget kind is a variant of `WidgetKind` in
crates/lumap-core/src/project/widget.rs. Adding it to `WidgetKind::ALL` gives it a Library tile
by itself (`WidgetPreset::ALL`, `label` and `blurb` in
crates/lumap-app/src/editor/panels/steps/content_widgets.rs), in Design, Library, *Widgets*. Its
settings are drawn by crates/lumap-app/src/editor/panels/steps/ambient_widget_inspector.rs.
Widgets are drawn in crates/lumap-sources/src/widget/ and never see the scan. Things that use
the real room (ledges, edges, pins) are room effects, drawn in crates/lumap-vision/src/room_fx/
from `RoomFields`. `room-effects-read-live-information` (open) is the groundwork that lets one
thing do both. This one needs only pins and the clock, so it can be built now; the hourly bird and "every pin throws a shadow" want the scan's ledges and wait for the groundwork. UI tests: crates/lumap-app/src/editor/ui_tests/ambient_widget_tests.rs and
content_tests.rs. Phone routes: crates/lumap-control/src/web/widget_routes.rs (`tile`, `habit`,
`message`), tested by tests/remote/. Pins are made in Map, *Tools*, *Pin a point*, and need a
scan.

UI/UX:
- Where: Design, Library, *Widgets*, a tile named **Shadow clock** (the owner may rename) whose
  moving picture is a light switch in a pool of light with a long shadow going round. It belongs in whichever group `widgets-are-easy-to-find-and-set`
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
- **Cast by** lists the show's pins by name, one to four. No pins: "Nothing to throw a shadow
  yet. Pin a point on a real thing in Map, or drag the middle here." With no scan there are no
  pins, so the middle is dragged on the canvas (arrow keys nudge it).
- **Shadow follows**: *clock* or *real sun*. *Real sun* with no place set falls back to the
  clock and the inspector says "No place set, so the shadow follows the clock. Set your place
  in Ambient." with the button.
- The hour's number is at least 90 projector px tall so it reads from the bed. In a bright room
  (the room light reading) only the shadow and the hour stay, as said above.
- Two write-ups are folded in above. Build the first (pool, shadow, hour, bead). The twelve
  strokes, the quarter dots and the bird on the hour are a second change.
- Safety: the pool's middle is above half light and below full white; the shadow is simply
  unlit; nothing flashes; the bead creeps.
- Phone remote: nothing to do there.

Done looks like, added: a UI test puts it on from its tile by name, picks a pin in *Cast by* by keyboard and reads
the fallback sentence for *Real sun* with no place; the render with no pin draws nothing.

Frame time: 8 ms a frame at 1920x1080 is the target. Measure it over 200 frames the way
crates/lumap-session/examples/room_fx_sheets.rs does for room effects (ms a frame, the worst
frame, 19 in 20 under) and write the numbers in the change.

Size: small for the first write-up. Split when taken: (1) one pin, clock or real sun.
(2) every pin throws a shadow, the strokes and the bird.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/widgets.md` -- widget setup, styles, and safe placement.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-widget-a-real-thing-tells-the-time.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
