---
id: widget-the-next-train
title: New widget: The next train, it reaches the platform when your appointment starts
status: open
priority: 3
area: library
files: [crates/lumap-sources/src/widget/agenda.rs, crates/lumap-core/src/project/widget.rs, docs/design/widgets.md]
depends: [room-effects-read-live-information]
added: 2026-12-15
---

Pitch: A small lit train runs along your real shelf and pulls into the platform at the far end
exactly when your next appointment starts.

The moment: You look up from a conversation, see it nearly at the platform, and know you have ten
minutes without reading anything.

How it works: The shelf is the next two hours. The train's place on it is the time left, so half
way along is an hour. At the platform there is a lamp and the time of the event. It stands there
with its doors lit while the event lasts, then leaves into a dark tunnel mouth at the door frame
and the next one comes out. Five minutes before, the signal changes. Second thing: it has one
coach for each thing left today, so the last train of the day has a single coach. After that the
line is dark but for one signal lamp. Music makes the lamps sway a little. No people needed. No
scan: the line is the surface's bottom edge.

What a guest sees: A toy train that stops at your plant.

Where the information comes from: A calendar file (`.ics`) on this computer or typed `14:30-15:00
Dentist` lines, as the *Day agenda* reads now. Not fetched: Google or Outlook online, since their
private calendar links are as good as a password.

Private: By default only the time is shown. *Show titles* is a choice. Places, notes and the
people invited are never shown.

Missing or stale: An exported file is a snapshot. Once it is over a week old the coaches run with
their lights off and the platform says TIMETABLE OF 3 DEC. No file and no lines: an empty platform
with NO TIMETABLE.

Settings: *Shelf shows* 1 to 6 hours, default 2; *Show titles*, default off; *Platform end* left
or right, default right; *Whistle*, default off.

Built from: `events_for_day` and `now_and_next` in `crates/lumap-sources/src/widget/agenda.rs`,
`widget/files.rs` (it already reads a file's modified time), `Rail::at` in
`room_fields/anchors.rs`.

Hard part: At this size detail dies. The train is a row of bright windows, 50 projector pixels
tall, with a dark body: windows and wheels only.

Done when: With an event in 60 minutes and a two-hour shelf the engine is at 50 % of the rail to
within 2 %; overlapping events do not make two trains; a file dated eight days ago renders the
dark coaches.

Size: medium. Wow: 4

Where it lives (checked 2026-12-22): a widget kind is a variant of `WidgetKind` in
crates/lumap-core/src/project/widget.rs. Adding it to `WidgetKind::ALL` gives it a Library tile
by itself (`WidgetPreset::ALL`, `label` and `blurb` in
crates/lumap-app/src/editor/panels/steps/content_widgets.rs), in Design, Library, *Widgets*. Its
settings are drawn by crates/lumap-app/src/editor/panels/steps/ambient_widget_inspector.rs.
Widgets are drawn in crates/lumap-sources/src/widget/ and never see the scan. Things that use
the real room (ledges, edges, pins) are room effects, drawn in crates/lumap-vision/src/room_fx/
from `RoomFields`. `room-effects-read-live-information` (open) is the groundwork that lets one
thing do both. This to-do waits for it. UI tests: crates/lumap-app/src/editor/ui_tests/ambient_widget_tests.rs and
content_tests.rs. Phone routes: crates/lumap-control/src/web/widget_routes.rs (`tile`, `habit`,
`message`), tested by tests/remote/. Pins are made in Map, *Tools*, *Pin a point*, and need a
scan.

UI/UX:
- Where: Design, Library, *Widgets*, a tile named **The next train** (the owner may rename) whose
  moving picture is a small lit train on a shelf, nearly at a platform lamp. It belongs in whichever group `widgets-are-easy-to-find-and-set`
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
- The calendar is a file (`.ics`) picked with the widget's file chooser, or typed lines
  (`14:30-15:00 Dentist`), as the Day agenda reads now. The inspector says why online calendars
  are not fetched: "Export your calendar to a file. lumap does not ask for your account."
- *Show titles* is off by default: only the time is on the wall. Places, notes and guests are
  never shown.
- The file's age is said in the inspector ("Timetable from 3 December") and on the wall when
  it is over a week old (TIMETABLE OF 3 DEC), as above. No file: NO TIMETABLE, and the
  inspector offers *Choose a file* and *Type the times*.
- A file that cannot be read: "This is not a calendar file lumap can read. Export it again as
  .ics." The wall keeps the last timetable.
- The platform's time is at least 90 projector px tall. *Whistle* (sound) is off by default.
- **Shelf shows** (1 to 6 hours) and **Platform end** (left or right) have those names.
- No scan: the line is the surface's bottom edge.
- Safety: a row of small bright windows moving slowly; the signal changing is a colour and a
  position change (the arm drops), never a flash.
- Phone remote: nothing.

Done looks like, added: a UI test types two events and reads the age line; a render test that with *Show titles*
off no title is in any frame; the tests above.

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
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-widget-the-next-train.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
