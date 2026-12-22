---
id: widget-the-neighbour
title: New widget: The neighbour, who fetches a broom when it is too loud too late
status: open
priority: 2
area: library
files: [crates/lumap-sources/src/live_input/now_playing.rs, crates/lumap-sources/src/pulse.rs, crates/lumap-sources/src/status/canvas.rs, crates/lumap-core/src/project/widget.rs, docs/design/widgets.md]
depends: []
added: 2026-12-15
---

Pitch: When the music is too loud too late, a window you had not noticed lights up on the wall and
the neighbour's silhouette walks up to the glass.

The moment: Arms folded. Then the broom comes out and thumps the ceiling. Turn it down and they
give a thumbs up and put the light out.

How it works: Sound over your limit in quiet hours, for longer than *Patience*, turns the window
on; staying loud brings the neighbour to the glass, then hands on hips, then the broom. Second
thing: the broom lands on the beat. They quite like the song. The window sits in a real frame or
door panel when the scan has one, otherwise it has its own drawn frame and sill. No people and no
scan needed. No music: the window is dark, so it is not there.

What a guest sees: A joke that needs no words, and that makes someone turn the music down.

Where the information comes from: The level and volume of what this computer plays, read from
Windows, plus the clock. No microphone is ever opened, so it hears the music, not the talking, and
the inspector says so.

Private: Nothing is recorded; one loudness number is kept for half a minute. Never on the wall:
the song.

Missing or stale: No sound reading means no window. It never scolds on a guess.

Settings: *Quiet from / until*, default 22:30 to 07:00; *Too loud* with a *Learn from now* button;
*Patience* 5 to 60 seconds, default 15; *Window size*.

Built from: `Volume` and `peak` in `crates/lumap-sources/src/live_input/now_playing.rs`,
`AudioPulse` in `crates/lumap-sources/src/pulse.rs`, polygons in
`crates/lumap-sources/src/status/canvas.rs`, a new `WidgetKind` in
`crates/lumap-core/src/project/widget.rs`.

Hard part: Windows may meter the sound before or after the volume knob. *Learn from now* sidesteps
it: the limit is whatever this room sounds like when you press it, stored as level and volume
together. Smooth over ten seconds so one loud chorus does not call them.

Done when: A fake level over the limit for 15 seconds at 23:00 lights the window and the same at
21:00 does not; the four poses can be told apart from across the room as plain silhouettes.

Size: small. Wow: 5

Where it lives (checked 2026-12-22): a widget kind is a variant of `WidgetKind` in
crates/lumap-core/src/project/widget.rs. Adding it to `WidgetKind::ALL` gives it a Library tile
by itself (`WidgetPreset::ALL`, `label` and `blurb` in
crates/lumap-app/src/editor/panels/steps/content_widgets.rs), in Design, Library, *Widgets*. Its
settings are drawn by crates/lumap-app/src/editor/panels/steps/ambient_widget_inspector.rs.
Widgets are drawn in crates/lumap-sources/src/widget/ and never see the scan. Things that use
the real room (ledges, edges, pins) are room effects, drawn in crates/lumap-vision/src/room_fx/
from `RoomFields`. `room-effects-read-live-information` (open) is the groundwork that lets one
thing do both. This one needs no scan (it has its own drawn frame), so it can be built now; sitting in a real frame or door panel is the extra that waits for the groundwork. UI tests: crates/lumap-app/src/editor/ui_tests/ambient_widget_tests.rs and
content_tests.rs. Phone routes: crates/lumap-control/src/web/widget_routes.rs (`tile`, `habit`,
`message`), tested by tests/remote/. Pins are made in Map, *Tools*, *Pin a point*, and need a
scan.

UI/UX:
- Where: Design, Library, *Widgets*, a tile named **The neighbour** (the owner may rename) whose
  moving picture is a lit window with somebody standing at it, arms folded. It belongs in whichever group `widgets-are-easy-to-find-and-set`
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
- **Quiet from / until** are two times with plain fields. **Too loud** has the button **Learn
  from now**: "Play the music as loud as is fair at night, then press this." After pressing:
  "Got it. The neighbour comes when it is louder than this for 15 seconds."
- The inspector says what it listens to, plainly: "lumap reads how loud this computer is
  playing. It never listens to the room, and nothing is recorded." And when there is no
  reading (another system, or no sound device): "lumap cannot read the volume here, so the
  neighbour stays in." docs/platforms.json gets its row.
- A **Try it** button in the inspector plays the four poses once, so the owner can see it
  without annoying anybody.
- It is a joke that points at people: off in a live show unless the owner ticks **Also during
  a show**.
- The poses are silhouettes that read by shape from across the room. The broom lands on the
  beat, at most 3 times a second; the window is warm and under full white; the window going
  out is a fade.
- Phone remote: nothing; turning the music down is the control.

Done looks like, added: a UI test presses *Learn from now* and *Try it* by name and reads the sentences; a test
that with no sound reading nothing is drawn.

Frame time: 8 ms a frame at 1920x1080 is the target. Measure it over 200 frames the way
crates/lumap-session/examples/room_fx_sheets.rs does for room effects (ms a frame, the worst
frame, 19 in 20 under) and write the numbers in the change.

Size: small, as marked.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/widgets.md` -- widget setup, styles, and safe placement.
  - `docs/design/screens.md` -- window/display capture, privacy cover, and phone trackpad.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-widget-the-neighbour.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
