---
id: widget-the-egg
title: New widget: The egg, it hatches on the date
status: open
priority: 3
area: library
files: [crates/lumap-core/src/project/widget.rs, docs/design/widgets.md]
depends: []
added: 2026-12-15
---

Pitch: An egg sits on your real shelf with one spot for each day left, and on the date it hatches
and shows what is inside.

The moment: It moves. Someone saw it move. Days later there is light in the cracks.

How it works: The spots are the days left, so one goes each morning; above thirty, each spot is a
week. It rocks every few minutes at first and more as the day comes nearer. In the last week
cracks of light open, and in the last ten seconds the numbers glow through the shell. Then it
opens, the pieces fall and bounce off the real shelf, and your words or picture stand in the
light, as large as the surface allows. Second thing: a hand held near it makes it glow and beat
faster (live camera on). Music does nothing. No scan: it sits on the surface's bottom edge.

What a guest sees: An egg, and the only question anyone asks is what is in it.

Where the information comes from: The date and the words or picture you choose, and the computer's
clock.

Private: The inside is the point. It is never shown early, and the phone remote and the assistant
are told only "sealed".

Missing or stale: A date it cannot read gives an egg with no spots that never moves, and the
inspector says *Set a date as YYYY-MM-DD*. If lumap was off at the moment, it hatches the first
time it is shown in the day after. Afterwards the open shell stays until midnight.

Settings: *Hatches on* (date and time); *Inside* (words or a picture); *Size* 150 to 500 pixels,
default 260; *Answers to a hand*, default off.

Built from: `countdown` in `widget/kinds.rs`, `photo` in `widget/files.rs`, the bouncing in
`physics/balls.rs`, `Rail` for the seat.

Hard part: Thirty spots on a small egg are a blur. Under ten days draw large single spots of 14
pixels or more; above that draw them in rows of five and write the number under the egg for a
moment each hour.

Done when: Tests check the spots for 1, 10, 30 and 31 days; before the moment, no frame and no
reported state changes with what is inside; a render shows it sealed, cracked and open.

Size: small. Wow: 4

Where it lives (checked 2026-12-22): a widget kind is a variant of `WidgetKind` in
crates/lumap-core/src/project/widget.rs. Adding it to `WidgetKind::ALL` gives it a Library tile
by itself (`WidgetPreset::ALL`, `label` and `blurb` in
crates/lumap-app/src/editor/panels/steps/content_widgets.rs), in Design, Library, *Widgets*. Its
settings are drawn by crates/lumap-app/src/editor/panels/steps/ambient_widget_inspector.rs.
Widgets are drawn in crates/lumap-sources/src/widget/ and never see the scan. Things that use
the real room (ledges, edges, pins) are room effects, drawn in crates/lumap-vision/src/room_fx/
from `RoomFields`. `room-effects-read-live-information` (open) is the groundwork that lets one
thing do both. This to-do uses the real room (the shelf it sits on and the pieces bouncing off it, `Rail`) but `depends` is empty: until that groundwork is done, only the no-scan version described above can be built. UI tests: crates/lumap-app/src/editor/ui_tests/ambient_widget_tests.rs and
content_tests.rs. Phone routes: crates/lumap-control/src/web/widget_routes.rs (`tile`, `habit`,
`message`), tested by tests/remote/. Pins are made in Map, *Tools*, *Pin a point*, and need a
scan.

UI/UX:
- Where: Design, Library, *Widgets*, a tile named **The egg** (the owner may rename) whose
  moving picture is an egg on a shelf with a crack of light. It belongs in whichever group `widgets-are-easy-to-find-and-set`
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
- **Hatches on** is a date and time. Until `widgets-are-easy-to-find-and-set` brings a picker,
  it is typed as the countdown's is; a date that cannot be read is said in the inspector ("That
  is not a date. Type it as 2027-01-01 18:00"), never on the wall (today the countdown draws
  "Set a date as YYYY-MM-DD" on the wall: do not copy that).
- **Inside** is words or a picture. It is the secret: the inspector hides it behind **Show
  what is inside** after it is set, the phone remote and the assistant are told only "sealed",
  and no preview, thumbnail or log line shows it early.
- A date in the past: "That date has gone. It will hatch the next time it is shown." with
  **Hatch now** and **Pick another date**.
- **Hatch now** is in the inspector for a rehearsal; it asks once ("Hatch it now? It cannot be
  sealed again.") because the surprise cannot be put back. Undo does put the egg back in the
  editor.
- *Answers to a hand* needs the live camera; off, nothing is said.
- The hatch: ten seconds, cracks of light and falling pieces, never more than 3 flashes a
  second and never a full-white surface; with reduce motion on the shell fades and the inside
  stands.
- No scan: it sits on the surface's bottom edge.

Done looks like, added: a UI test sets a date, hides the inside and finds no text of it anywhere in the UI's
accessible tree; a test in tests/remote/ that the phone's state says only "sealed"; the tests
above.

Frame time: 8 ms a frame at 1920x1080 is the target. Measure it over 200 frames the way
crates/lumap-session/examples/room_fx_sheets.rs does for room effects (ms a frame, the worst
frame, 19 in 20 under) and write the numbers in the change.

Size: small, as marked.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/widgets.md` -- widget setup, styles, and safe placement.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): None expected unless a non-obvious architectural, schema, or protocol trade-off arises during implementation (see docs/adr/README.md).
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
