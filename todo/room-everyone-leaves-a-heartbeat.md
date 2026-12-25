---
id: room-everyone-leaves-a-heartbeat
title: New room effect: Everyone leaves a heartbeat
status: open
priority: 2
area: library
files: [crates/lumap-vision/src/room_fx/mod.rs]
depends: []
added: 2026-12-21
---
After Lozano-Hemmer's Pulse Room. Tap your pulse on a controller button or a phone; the lamp or light nearest starts beating with it, the controller beats it back in your hand, and it stays in the room when you go, one light for each person, the oldest leaving last. A party piece. Tapped, never measured: no health claims, no names unless given, all gone with Clear. From the TouchDesigner research of 2026-12-21. Several controllers and no controller, no camera, the effect kit, a dark wall and leaving it running are all thought through before it counts as done.

## Checked against the bar (2026-12-22)

Where it plugs in (seen by grep, 2026-12-22): a room effect is a variant of `RoomEffect` in
`crates/lumap-core/src/project/camera.rs` (`ALL`, `label`, `blurb`, `default_color`,
`needs_camera`). Being in `ALL` puts it in the Effect list and among the Room FX tiles
(`library_section` in `crates/lumap-app/src/editor/panels/steps/room.rs`), in the command
palette (`panels/command_palette.rs`) and on the contact sheets
(`crates/lumap-session/examples/room_fx_sheets.rs`). The drawing is a file in
`crates/lumap-vision/src/room_fx/` built on `fx_kit.rs` (edges round a point, afterglow,
easing, big moments); `crates/lumap-session/src/room.rs` runs it on the room thread at a third
of the projector's size, 30 times a second (`room/nature.rs` is the model for a simulation with
state). What it may read live is `LiveSignals` in `crates/lumap-session/src/room/signals.rs`
(lamps and controllers, trigger, beat, bar energy, the Simulated Wall's pointer) and the
camera's `Seen` in `crates/lumap-session/src/vision.rs`. Its tile picture is a drawing in
`crates/lumap-app/src/editor/panels/steps/room_previews.rs`, whose test wants one of its own
for every effect.

Tile: "Everyone leaves a heartbeat". Picture on the tile: a row of small soft lamps, each drawn at a different size as if caught at a different point of its beat.

On a real bedroom wall: it starts as one dim, still light on a ledge or lamp. Someone taps their pulse
(four taps are enough) and the nearest light starts to beat with it, softly: a rise and fall,
never an on-off. Each person adds a light. When the room is full (one light per person up to
the limit) the oldest fades out as a new one comes. It ends when taken off; "Clear" empties it
at once. Music: none read; the beats are people's own. With nobody tapping, the lights that are
there keep beating, so it is a quiet piece for a party's edge.

UI/UX for this effect:
- How a person joins, three ways with the same result: a controller's button (the lamp
  nearest that controller's located place takes the beat, and the controller beats it back
  with its rumble), a phone (a big round button "Tap your pulse" on the Game tab), or the
  panel's "Tap here" button for trying it alone.
- With no controller and no phone the tile still works: the panel's button, and a line "Tap
  along with your pulse".
- Fewer than four taps, or taps too uneven to be a pulse (outside 40 to 180 a minute): the
  light does not start and the phone says "Keep tapping, steadily".
- "Clear" on the panel takes every light away; it is undoable for a minute ("Bring them
  back"). Nothing is kept with the show unless the person saves it; say what is kept: only the
  pace of each light, no names.
- The words must never say or suggest that lumap measures a heart: "tap", never "measure",
  "detect" or "heart rate". No health claims anywhere, the blurb included.
- Suggested settings (the task names none): "How many lights" (1 to 30, default 12), "Colour"
  (one for all, or one per person), "Where" (on lamps, on ledges).

Safety, this effect: a beat is a slow swell (rise over at least 150 ms). Thirty lights beating at
different paces must still pass the 3-a-second rule for any quarter of the picture: test with
thirty lights at 180 a minute. Rumble: short and weak, and off with the controller's own
"rumble off".

The same for every room effect, and so for this one:
- Found in Design, Library, filter "Room FX"; one click on the tile puts it on the whole wall
  (the section says FULL WALL) and Undo takes it off. It is also in the Effect list of a
  room source and in the command palette (`Ctrl+K`, by its name).
- Settings sit in the content panel under the Effect list. The four shared ones are already
  there (`RoomTuning`: intensity, audio, clutter, camera); each setting named above that is new
  gets a labelled control (an accessible name for the UI tests) and a parameter address, so
  OSC, MIDI, cues and undo work with no extra code.
- It fades to nothing before the border of the picture (the one rule in
  `docs/design/room-effects.md`), stays off keep-dark clutter, and obeys the master and
  Blackout at once. In a live show it is content like any other: nothing of the editor goes on
  the wall.
- Safety: no more than 3 flashes a second anywhere (count them on drawn frames, the way
  `crates/lumap-sources/src/generator/flash_tests.rs` does for generators), never full white
  over a large area, and no bright light at head height where people stand.
- Frame time: under 8 ms for one frame at 640 x 360 (a third of 1920 x 1080) on the rig's
  laptop. Measure with `cargo run --release -p lumap-session --features test-sandbox --example
  room_fx_sheets -- <folder outside the repository> <effect> --jobs 1`, which prints how long a
  frame took in each scene, and write the figure in the change. It runs on its own thread, so a
  slow frame makes the effect less smooth, not the show.
- Left running all night it must not grow (memory, particles) or drift into a still, burnt-in
  picture.
- From the phone: nothing new here; starting it from the sofa comes with `remote-sofa-page`.
- Guide: a paragraph in `docs/design/room-effects.md`; a line in CHANGELOG.md; the name in
  `docs/terms.json` if it is a new word.

Done looks like, by the real way in (besides what the task already lists):
- a test in `crates/lumap-session/src/room/tests.rs` (or beside the effect) that runs it
  through `room_stage::Run` in every `Scene` (Silent, Beat, People, ThreeLamps, BlankWall): it
  draws something in each, nothing at the border, and never more than 3 flashes a second;
- a UI test in `crates/lumap-app/src/editor/ui_tests/room_fx_tests.rs` that clicks the tile,
  finds each new setting by its name and takes the effect off again with Undo;
- the contact sheet looked at by a person, and the frame time written down;
- on the real wall, the task's own "on the wall" line.

Split when taken:
1. Lights that beat at tapped paces, from the panel and a controller, with Clear.
2. The phone's "Tap your pulse" button (a route, a role check, a page test in
   `tests/remote/`).

## Docs & ADRs to update

docs/design/room-effects.md or docs/design/library.md, whichever lists it.
