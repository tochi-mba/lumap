---
id: room-stillness-grows
title: New room effect: Hold still, flowers grow while you do and scatter when you move
status: open
priority: 1
area: library
files: [crates/lumap-vision/src/room_fx/mod.rs]
depends: []
added: 2026-12-21
---
teamLab's idea, on real edges: stay still and flowers climb the shelf and door nearest you; move and they all blow off at once, down to the real floor and shelves. Kind to a camera a second late, since growing takes seconds. A controller held still grows its own colour; a shake scatters. With no camera or controller it follows the music's quiet parts. From the TouchDesigner research of 2026-12-21. Several controllers and no controller, no camera, the effect kit, a dark wall and leaving it running are all thought through before it counts as done.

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
for every effect. Flowers on edges are close to today's "Bioluminescent overgrowth"
(`crates/lumap-vision/src/room_fx/vines.rs`): reuse its growth along edges.

Tile: "Hold still". Picture on the tile: flowers climbing one side of a door outline, and a few petals blowing off to the right.

On a real bedroom wall: the wall is dark with a few buds on the real edges. When someone stays still,
flowers climb the shelf and door nearest them, slowly, over tens of seconds. When they move,
all the flowers blow off at once and drift down to the real floor and shelves, where they lie
and fade. Then it starts again. It ends, when taken off, with a last scatter. With no camera
and no controller it follows the music: it grows in the quiet parts and scatters at a loud bar;
with no music either, it grows and scatters on a slow clock.

UI/UX for this effect:
- Who it watches: with a camera, the room's stillness nearest each edge; with a
  controller, one held still grows flowers in its own colour and a shake scatters them
  (several controllers: each has its own patch). All of these can be on at once.
- No camera: the panel says "With a camera, flowers grow while you hold still. Now they
  follow the music."
- The likely confusion is that nothing seems to happen for the first seconds: buds on the
  nearest edge must appear within two seconds of stillness, so people see they are doing it.
- Suggested settings (the task names none): "How fast they grow" (10 s to 2 min to full),
  "How still" (how much movement scatters them), "Flowers" (a few kinds), "Colour".
- "Scatter now" is its big moment (the E key, "Big moment now").

Safety, this effect: the scatter is the risk: every flower leaving at once must be movement, not a
flash; petals dim as they go and the total light may only fall.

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
1. Growth along the nearest real edges from a stillness number, and the scatter that
   lands on ledges (driven by the fake camera and by the music's quiet parts).
2. Controllers: held still grows a colour, a shake scatters.

## Docs & ADRs to update

docs/design/room-effects.md or docs/design/library.md, whichever lists it.

Note (2026-12-22, lumap-todos): 2026-12-22 hand-over: work is on the local branch refs/heads/todo/stillness-grows at 88580baf in the repository at the clone on the owner's PC (not pushed, not in PR 65). Written and committed, never compiled or tested. Next: build its example in release (lumap-session example stillness_sheet, features test-sandbox; run again with "still moment --size 960x540" for the 8 ms limit), look at the sheets it writes, improve until good, remove the example, then cherry-pick onto claude/lumap-todos-1f7576, add its changelog line and run cargo xtask docs. room.rs is at exactly 1000 lines there.  How to do each step is in lead-handover-2026-12-22.md in the session notes folder.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: Waits on the owner: D13 (work for this to-do exists only on an unpushed branch on the owner's PC; push it before anyone starts this again from nothing). Not reworded in the list pass of 2026-12-22 for that reason.
