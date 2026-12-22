---
id: room-somebody-lives-in-the-wall
title: New room effect: Somebody lives in the wall, a lamp moves about behind the real cracks
status: open
priority: 2
area: library
files: [crates/lumap-session/src/vision.rs, crates/lumap-sources/src/ambient_sound.rs, crates/lumap-core/src/project/camera.rs, docs/design/room-effects.md]
depends: []
added: 2026-12-15
---

Pitch: Warm light leaks from the cracks of your real room, round the door, under the shelf, beside
the switch, and it moves, as if somebody with a lamp were walking about behind the wall.

The moment: The light under the door has two dark gaps in it. Feet. They stop.

How it works: An unseen lamp wanders behind the wall between a few places. Each crack is lit by
how near the lamp is, in a band 3 to 8 px wide on one side of a real edge, fading outward. Two
leg-shaped blockers between lamp and crack make the gaps, which slide as they walk. Habits: it
walks, sits down and reads (one steady crack), drops something, comes up to a crack to look, goes
to bed at the hour you set. Very little light, all on real edges, right from every seat. People:
when the room gets busy the lamp goes out, and comes back after 40 quiet seconds. Going out 1.5 s
late reads as somebody who heard you. No camera: it hides now and then anyway. No music needed. No
scan: the outlines of the mapped surfaces are the cracks.

Settings: How shy (0 to 1, default 0.6); brightness (0 to 1, default 0.5); lamp colour (default
candle); bedtime (off, or an hour, default 23).

Built from: `RoomFields::edge_dt`, `edge_grad`, `steps_proj`; `RoomMotion` in
`crates/lumap-session/src/vision.rs`; panned footsteps later through
`crates/lumap-sources/src/ambient_sound.rs`.

Hard part: With every edge glowing it is just Trace the room. Only long edges and depth steps
count as cracks, and at most a quarter of them are lit at once. The lamp's own movement also
counts as motion to the camera, so measure only where the projector throws no light.

Done when: Less than 6 % of the frame is ever lit and the lit place never jumps (tests). On the
wall somebody opens the real door to look.

Size: small. Wow: 5.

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
for every effect. Its parts today: `edge_dt`, `steps_proj` in
`crates/lumap-vision/src/room_fields/mod.rs` (81, 315) and `RoomMotion` in
`crates/lumap-session/src/vision.rs` (75).

Tile: "Somebody lives in the wall". Picture on the tile: a dark tile with a thin warm line of light under a door outline, broken by two short dark gaps.

On a real bedroom wall: the room is dark. A thin warm line of light shows under the real door, along
the shelf, beside the switch, as if a lamp were behind the wall. The light moves from crack to
crack: somebody is walking about in there. Under the door the line has two dark gaps, feet, and
they stop. It sits and reads (one steady crack), drops something, comes to a crack to look, and
goes to bed at the hour that was set, when the last crack goes dark until morning. Very little
light, all on real edges. With a camera, when the room gets busy the lamp goes out and comes
back after 40 quiet seconds. It ends, when taken off, with the lamp going out.

UI/UX for this effect:
- No scan: the outlines of the mapped surfaces are the cracks, and the panel says "Scan
  the room and the light will leak from its real cracks."
- Settings, by these names: "How shy" (0 to 1), "Brightness" (0 to 1), "Lamp colour"
  (default candle), "Bedtime" (Off, or an hour; default 23).
- After bedtime the wall is fully dark. A person who puts the effect on at midnight sees
  nothing and thinks it is broken: the panel then says "Gone to bed until 7:00. Set Bedtime
  to Off to see it now."
- It is a bedroom piece and could frighten a child: the blurb says what it is ("A friendly
  lamp behind the wall"), "How shy" at 1 keeps it far from the door, and nothing ever looks
  out at the room unless "How shy" is under half.
- Footsteps' sound is a later part and off by default.

Safety, this effect: under 6 % of the frame lit (the task's test), slow changes only, the lamp going
out is a fade of at least 300 ms.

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

Size: one change.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/room-effects.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/camera.md` -- camera selection, orientation, and health readouts.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-room-somebody-lives-in-the-wall.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
