---
id: room-fill-it-with-light
title: New room effect: Fill it with light, hold a torch on something and colour floods it to its real edges
status: open
priority: 2
area: library
files: [crates/lumap-session/src/room.rs, crates/lumap-vision/src/room_fx/kintsugi.rs, crates/lumap-vision/src/wand.rs, crates/lumap-session/src/vision.rs, crates/lumap-core/src/project/camera.rs, docs/design/room-effects.md]
depends: []
added: 2026-12-15
---

(painting)

Pitch: Point your phone's torch at something real and hold still: colour wells up from that spot,
floods the thing to its real edges, and stops.

The moment: It stops exactly at the edge of the door, and nobody mapped the door.

How it works: When the torch has rested in one place for a second, that place is the tap. The
colour spreads outward by the shortest way that does not cross an edge or a depth step, with a
bright lip on its front, for two seconds. If the spot is inside an object the scan found, that
outline is the wall of the bath. Point again for the next colour; draw a circle to empty it. The
delay: you are holding still, so 1.5 s late reads as the light soaking in. People take turns with
the torch and the room stays coloured all evening. No music needed. No camera: the Simulated
Wall's pointer works for trying it. No scan: not possible.

Settings: Hold time (0.5 to 3 s, default 1); colours (a palette that moves on, or one); how long
it stays (1 minute to for ever, default for ever); surface (flat, rippling, bright at the edges).

Built from: `PaintInput::Light` and `pen_position` in `crates/lumap-session/src/room.rs`, the
shortest-way search in `crates/lumap-vision/src/room_fx/kintsugi.rs`, `pick` in
`crates/lumap-vision/src/wand.rs`, and `PaintFloor` in `crates/lumap-session/src/vision.rs`, which
already stops paint being taken for the torch.

Hard part: One gap in an edge and the wall floods. Treat anything within 3 px of an edge as
closed, cap a fill at a quarter of the frame, and if it hits the cap draw a soft 60 px puddle
instead.

Done when: In a test frame a closed box fills to 98 % with nothing outside, and a box with a 4 px
gap still holds.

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
for every effect.

Tile: "Fill it with light". Picture on the tile: a door outline half filled with colour rising from one bright spot, with a bright lip at the top of the fill.

On a real bedroom wall: the wall is dark. Someone holds a phone torch on the door for a second: a spot
of colour wells up there and floods outward to the door's real edges over two seconds, with a
bright lip on its front, and stops. The next thing gets the next colour. By the end of the
evening the room is coloured in. It stays until emptied (draw a circle with the torch, or
"Clear the paint"). Music: none needed. People: they take turns with the torch.

UI/UX for this effect:
- It belongs with "Paint with light" (the paint tiles in the Room FX section,
  `PaintInput::Light`): decide whether it is a new tile or a "Fill" brush of that one, and
  keep one way to clear ("Clear the paint", the address `/paint/<id>/clear`, which Undo takes
  back).
- Needs a scan and a camera. No scan: the tile says "Needs a scan of the room". No camera:
  "Needs a camera to see the torch. Try it with the Simulated Wall's pointer." (that pointer
  is `sim_pointer` in `LiveSignals`).
- Settings, by these names: "Hold time" (0.5 to 3 s), "Colours" (a palette that moves on, or
  one), "How long it stays" (1 minute to for ever), "Surface" (flat, rippling, bright at the
  edges).
- The likely mistake: the fill leaks through a gap and floods the wall. The task's rule (cap
  at a quarter of the frame, then a soft 60 px puddle) is the answer; nothing is said to the
  person, the puddle just looks deliberate.
- The torch not seen (too dim a torch, a bright room): after 10 s with the effect on and no
  spot, the panel says "lumap cannot see your torch. Dim the room, or hold the torch closer
  to the wall."
- Emptying is destructive: the circle gesture empties one fill; "Clear the paint" empties all
  and Undo brings it back.

Frame time, this effect: the shortest-way spread (as in `room_fx/kintsugi.rs`) runs once per fill, spread
over the two seconds of flooding; a frame only draws the stored fills.

Safety, this effect: fills are large areas of colour: cap their brightness well under white and bring a
fill up over the two seconds, never at once.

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
1. The fill from a given point to real edges, with the cap and the puddle (pure, with
   the task's two tests).
2. The torch's hold as the tap, colours moving on, the circle that empties, the words.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/room-effects.md` -- room effects responding to real room geometry.
  - `docs/rig/camera.md` -- camera selection, orientation, and health readouts.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
  - `docs/design/creatures-and-illusions.md` -- depth-aware creatures and 3D illusions.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-room-fill-it-with-light.md -- document algorithmic trade-offs, coordinate/channel assumptions, and fallback paths when hardware or sensors differ.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
