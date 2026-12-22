---
id: room-a-childs-drawing-of-your-room
title: New room effect: A child's drawing of your room, the whole room in crayon
status: open
priority: 2
area: library
files: [crates/lumap-sources/src/room_edges.rs, crates/lumap-vision/src/room_view.rs, crates/lumap-vision/src/facets/mod.rs, crates/lumap-app/src/editor/panels/steps/roomview.rs, crates/lumap-core/src/project/camera.rs, docs/design/room-effects.md]
depends: []
added: 2026-12-15
---

(Design on the room)

Pitch: The whole room turns into a crayon drawing of itself: wobbly outlines on every real edge,
scribbled colour that goes over the lines, and a sun with a face in the corner.

The moment: The colours are nearly right. The wardrobe is scribbled brown, the lamp yellow, and
there is a cat on the shelf that you do not own.

How it works: It works in the camera's picture of the room and goes over every surface and
projector as one drawing. Outlines come from the room's edges, drawn three slightly different ways
and swapped four times a second, so the line is alive. The biggest faces get one direction of
hatching in an exaggerated version of their real colour, one in five deliberately wrong. It draws
itself over a minute, adds its extras, then rubs a part out and tries again. Strokes lie on real
edges, so it is right from any seat. Only strokes are lit, about a quarter of the wall. No music
or people needed. No scan: not offered, like the rest of Design on the room.

Settings: Artist's age (3 to 10: wobble and overshoot, default 5); time to draw (20 s to 5 min,
default 60 s); extras (on); crayon, chalk or felt pen.

Built from: `crates/lumap-sources/src/room_edges.rs` as the model for content in camera space,
`blended_edges` in `crates/lumap-vision/src/room_view.rs`, `facets::segment` in
`crates/lumap-vision/src/facets/mod.rs`, the section in
`crates/lumap-app/src/editor/panels/steps/roomview.rs`.

Hard part: Real photos split into hundreds of faces. Take the scan's found outlines first, merge
neighbours of like colour, colour 12 at most and leave the rest as line. A child would. Redraw off
the render thread, four times a second.

Done when: On a test photo every long edge has a stroke within 4 px and at most 12 faces are
coloured (tests). On the wall people name what each thing is.

Size: medium. Wow: 5.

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
for every effect. This one is in the family "Design on the room": it draws in the camera's picture of the room and is laid over every scanned projector, so beside `RoomEffect` read `SourceKind::RoomView` and `RoomEdges` in `crates/lumap-core/src/project/source_def.rs`, `lay_over_room` in `crates/lumap-session/src/room_view.rs` (680) and the library section "Design on the room" in `crates/lumap-app/src/editor/panels/steps/roomview.rs` (its button is "Put it over the whole room"). Decide in the change which of the two it is; the task's "Built from" points at the room view.

Tile: "A child's drawing of your room". Picture on the tile: a wobbly crayon house-shape of a door and a shelf, with a sun with a face in the corner.

On a real bedroom wall: it starts on a dark wall. Over a minute, wobbly lines appear on the door frame,
the wardrobe and the shelf, then scribbled colour that runs over the lines, then the extras (a
sun, a cat). It rests, rubs one part out and draws it again, for as long as it is left on. Only
strokes are lit, about a quarter of the wall, so the room stays dim. It ends by fading out over
a second when another look takes the wall or it is taken off. Music and people: none needed,
none read.

UI/UX for this effect:
- With no scan it is not offered: the tile is greyed and says "Needs a scan of the room" with
  the button "Scan the room" (the words room effects already use).
- Settings, by these names: "Artist's age" (3 to 10), "Time to draw" (20 s to 5 min),
  "Extras" (on/off), "Drawn with" (Crayon, Chalk, Felt pen).
- "Start again" is a button on the panel: the drawing begins anew. It is the effect's big
  moment, so the E key and "Big moment now" do it too.
- The wrong colours are on purpose; say so in the blurb ("Some colours are wrong on purpose")
  so nobody reports it.

Frame time, this effect: the outlines and faces are worked out once per scan off the room thread; the
redraw four times a second swaps between three ready-made line sets, so a frame is a blend of
ready pictures. Check that the first frame after a scan does not hold the wall.

Safety, this effect: the line swaps four times a second are small wobbles of thin lines, not flashes of
area; the flash test must still pass with age at 3.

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
1. Outlines on real edges in three wobbles, drawing themselves in, with the test on a
   photo (every long edge has a stroke within 4 px).
2. Faces: merge, colour at most 12, hatching.
3. Extras, rubbing out and trying again, the three materials.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/room-effects.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/camera.md` -- camera selection, orientation, and health readouts.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-room-a-childs-drawing-of-your-room.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
