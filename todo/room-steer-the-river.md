---
id: room-steer-the-river
title: New room effect: Steer the river with the controller
status: open
priority: 2
area: library
files: [crates/lumap-vision/src/room_fx/mod.rs]
depends: []
added: 2026-12-21
---
A stream of light runs down the wall round real shelves, frames and doors; a controller or a phone puts down a bank of light and the water finds another way. Lead it to a dry corner and something grows there. Two controllers build two banks. Leaves calmly by itself when nobody plays. Builds on waterfall.rs. From the TouchDesigner research of 2026-12-21. Several controllers and no controller, no camera, the effect kit, a dark wall and leaving it running are all thought through before it counts as done.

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

Tile: "Steer the river". Picture on the tile: a stream of light running down round a shelf outline, turned aside by a short bright bank.

On a real bedroom wall: a stream of light runs down the wall from the top, round the real shelves,
frames and doors, and pools where it can (this is today's "Cascade and pool",
`crates/lumap-vision/src/room_fx/waterfall.rs`, which it builds on). Someone with a controller
or a phone puts down a short bank of light and the water finds another way. Led into a dry
corner, something grows there (moss or small flowers of light). Banks fade after a while. When
nobody plays for a minute it becomes the plain stream again; it ends with the stream running
dry from the top.

UI/UX for this effect:
- Decide first whether this is a new tile or a "Steer it" mode of "Cascade and pool"; one
  stream with a switch is less to learn than two tiles that look alike.
- Putting down a bank, three ways: a located controller (hold the trigger and move), a phone
  (drag on the wall's picture or the trackpad page), or the mouse on the Simulated Wall. Two
  controllers build two banks, each in its controller's colour.
- No controller and no phone: it is the plain stream, and the panel says "Connect a
  controller or open the phone remote to steer the water."
- Suggested settings (the task names none): "Banks last" (10 s to for ever), "How much water"
  (it is the existing intensity), "What grows" (moss, flowers, nothing).
- "Wash the banks away" on the panel clears them; Undo brings them back.
- Dark wall, no scan: the stream falls straight; the existing words apply ("<projector> has no
  scan yet - falling without ledges").

Frame time, this effect: the waterfall already has a cost; banks are extra solids in its grid. Measure the
existing effect first and state the rise with ten banks.

Safety, this effect: moving water sparkles: keep the sparkle under the flash rule in any quarter of the
picture with the stream at full intensity.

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
1. Banks as solids the water runs round, put down from a controller and the
   Simulated Wall.
2. The phone's way of drawing a bank; growth in dry corners.

## Docs & ADRs to update

docs/design/room-effects.md or docs/design/library.md, whichever lists it.

Note (2026-12-22, lumap-todos): 2026-12-22 hand-over: work is on the local branch refs/heads/todo/steer-river at a74d948c in the repository at the clone on the owner's PC (not pushed, not in PR 65). Written and committed, never compiled or tested. Next: build its example in release (lumap-session example river_sheet, features test-sandbox), look at the sheets it writes, improve until good, remove the example, then cherry-pick onto claude/lumap-todos-1f7576, add its changelog line and run cargo xtask docs.  How to do each step is in lead-handover-2026-12-22.md in the session notes folder.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: Waits on the owner: D13 (work for this to-do exists only on an unpushed branch on the owner's PC; push it before anyone starts this again from nothing). Not reworded in the list pass of 2026-12-22 for that reason.
