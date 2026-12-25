---
id: room-comes-apart
title: New room effect: The room comes apart into points of light and puts itself together
status: open
priority: 1
area: library
files: [crates/lumap-vision/src/room_fx/mod.rs]
depends: []
added: 2026-12-21
---
The scan already knows the wall photo, edges and rough depth: draw the real room as thousands of points exactly on top of itself, then let them lift off, swirl with the bass or round a controller, and fall back into place. Nearer things leave first. Must land to the pixel, since that is the wonder. A strong candidate for the moment after a scan (the-reveal-after-a-scan-is-amazing). Cost at 1920x1080 stated. From the TouchDesigner research of 2026-12-21. Several controllers and no controller, no camera, the effect kit, a dark wall and leaving it running are all thought through before it counts as done.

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

Tile: "The room comes apart". Picture on the tile: a door and a shelf drawn in dots, the top right corner of them lifting off as a swirl of points.

On a real bedroom wall: it opens with the real room drawn as thousands of points of light exactly on
top of itself: every edge and texture sits on the real thing. After a few seconds the nearest
things let go first; the points lift off, swirl, and then fall back into place and land to the
pixel. Then it rests and goes again. It ends by landing everything and fading. Music: the
points swirl with the bass, and a loud bar is when they let go. People: none needed.
Controllers: the points round a located controller swirl about it; with none, they follow the
beat or a slow clock.

UI/UX for this effect:
- Needs a scan (the wall photo, edges and depth). Without one the tile says "Needs a scan
  of the room" with "Scan the room".
- Suggested settings (the task names none): "How many points" (10,000 to 100,000), "How far
  they fly" (0 to 1), "How often" (always, to every 5 minutes).
- "Come apart now" is its big moment (the E key and "Big moment now" do it).
- This is a candidate for the moment after a scan (`the-reveal-after-a-scan-is-amazing`):
  build it so it can be started for one projector from code with no tile click, and leave the
  reveal's own wiring to that task.
- If the projector or camera has moved since the scan the points no longer sit on the room;
  the panel then shows the existing warning ("A projector or the camera has moved since the
  scan") and the effect still runs.

Frame time, this effect: the task asks for the cost at 1920x1080 to be stated. The effect draws at 640 x
360; say how many points fit in 8 ms there, and set the upper limit of "How many points" from
that measurement, not from a guess.

Safety, this effect: the landing must not be a flash: points settle over at least half a second and
the whole picture never goes to full white (a pale wall photo drawn as points is the risk; cap
the summed light).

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
1. Points that sit on the room to the pixel and rest (the test: every point within
   half a projector pixel of its home).
2. Lifting off by depth, the swirl with bass and controllers, falling back.

## Docs & ADRs to update

docs/design/room-effects.md or docs/design/library.md, whichever lists it.

Note (2026-12-22, lumap-todos): 2026-12-22 hand-over: work is on the local branch refs/heads/todo/room-comes-apart at 1fcaea7c in the repository at the clone on the owner's PC (not pushed, not in PR 65). Written and committed, never compiled or tested. Next: build its example in release (lumap-vision example apart_look), look at the sheets it writes, improve until good, remove the example, then cherry-pick onto claude/lumap-todos-1f7576, add its changelog line and run cargo xtask docs. Remove the // TIMING lines and apart_look.rs before merging.  How to do each step is in lead-handover-2026-12-22.md in the session notes folder.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: Waits on the owner: D13 (work for this to-do exists only on an unpushed branch on the owner's PC; push it before anyone starts this again from nothing). Not reworded in the list pass of 2026-12-22 for that reason.
