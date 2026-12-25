---
id: room-a-second-ago
title: New room effect: A second ago, the wall shows you in slices of time
status: open
priority: 1
area: library
files: [crates/lumap-vision/src/room_fx/mod.rs]
depends: []
added: 2026-12-21
---
Your picture from the camera is cut into bands along the room's real edges, each a little older than the last, so an arm wave runs across the wardrobe like a ribbon. A late camera is the effect, not a fault: the lag is the first slice. Drawn as light on black from the outline and its colours, never a grey camera picture. Stays on this computer; nothing is kept. Without a camera the tile says so and offers the phone as one. From the TouchDesigner research of 2026-12-21. Several controllers and no controller, no camera, the effect kit, a dark wall and leaving it running are all thought through before it counts as done.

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

Tile: "A second ago". Picture on the tile: a figure's outline repeated five times across the tile, each copy a little fainter and shifted.

On a real bedroom wall: a person steps into the camera's view and their outline appears on the wall as
light on black, cut into upright bands along the room's real edges (the wardrobe's side, the
door frame). Each band shows them a little later than the one before, so a wave of the arm runs
across the furniture like a ribbon. With nobody there the bands show the room's own outline,
breathing slowly, so the wall is never dead. It starts when put on and ends with a one-second
fade. Music: the gap between bands can follow the bar (a wave crosses the wall in one bar).
People: it is made of them; several people give several ribbons.

UI/UX for this effect:
- Needs a camera. Without one the tile says "Needs a camera. Use my phone as one" and the
  button opens Rig's camera card (the same "Use my phone" that is there today). With a camera
  that is not sending pictures, the panel uses the existing line "The camera is not sending
  pictures."
- Privacy, on the panel and in the blurb: "Your picture stays on this computer. Nothing is
  kept." Only the outline and its colours are drawn, never the grey camera picture; a recording
  of the show films the wall, as always.
- Suggested settings (the task names none): "Slices" (3 to 12, default 6), "Time between
  slices" (0.1 to 2 s, default 0.3, or "one bar" when music plays), "Colour" (from the
  person, or one tint).
- A controller is not needed. With controllers connected, the trigger freezes the slices for
  as long as it is held (several controllers: any of them). Say so in the blurb only if built.
- Dark wall: outlines are thin; use the kit's afterglow so they read from the sofa.

Frame time, this effect: the cost is keeping the last few seconds of outlines (keep them at the effect's
own small size, not the camera's) and drawing N bands. State the memory for 12 slices at 2 s
each.

Safety, this effect: light is drawn where people stand: keep it to outlines and dim fills, never a
bright patch at face height, and never follow a face with light.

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
1. The slices from the camera's outline, with the no-camera words and the privacy
   line.
2. Bands cut along the room's real edges, and the bar-length timing.

## Docs & ADRs to update

docs/design/room-effects.md or docs/design/library.md, whichever lists it.

Note (2026-12-22, lumap-todos): 2026-12-22 hand-over: work is on the local branch refs/heads/todo/a-second-ago at a7b7a246 in the repository at the clone on the owner's PC (not pushed, not in PR 65). Written and committed, never compiled or tested. Next: build its example in release (lumap-session example second_ago_sheet, features test-sandbox), look at the sheets it writes, improve until good, remove the example, then cherry-pick onto claude/lumap-todos-1f7576, add its changelog line and run cargo xtask docs. room.rs is at exactly 1000 lines there.  How to do each step is in lead-handover-2026-12-22.md in the session notes folder.

Note (2026-12-22, claude/lumap-todos-1f7576-r4zgil): Lead 2026-12-22: Waits on the owner: D13 (work for this to-do exists only on an unpushed branch on the owner's PC; push it before anyone starts this again from nothing). Not reworded in the list pass of 2026-12-22 for that reason.
