---
id: room-tip-the-room
title: New room effect: Tip the room, grains of light pour off your shelves when you tilt the controller
status: open
priority: 2
area: library
files: [crates/lumap-session/src/room/solids.rs, crates/lumap-sources/src/live_input/gamepad/mod.rs, crates/lumap-core/src/project/camera.rs, docs/design/room-effects.md]
depends: []
added: 2026-12-15
---

Pitch: A few thousand grains of light lie on your shelves and door frames; tilt the controller and
the room tips, the sand pours off sideways, and the side of the door becomes the floor.

The moment: Turning the pad upside down.

How it works: A falling-sand grid, 320 x 180 cells, about 6,000 grains, with gravity in any
direction. Real edges are solid. Resting grains glow dim and warm, moving ones bright. Sand that
reaches the frame's edge falls out and trickles back in over the highest ledge, so the projector's
rectangle never fills up and shows itself. Gravity comes from the pad's motion sensor; with no
such pad the room tips a quarter turn by itself every 40 s, on a bar when music plays. With a
camera the room can lean towards the side where most people are, over 4 s: the crowd is the
ballast, and the 1.5 s vanish inside the lean. No scan: three shelves of its own.

Settings: What tips it (controller, by itself, people); how much sand (0 to 1, default 0.5); grain
(1 to 3 px, default 2); colour.

Built from: `structure` and `seal` in `crates/lumap-session/src/room/solids.rs`,
`GamepadState::accel` in `crates/lumap-sources/src/live_input/gamepad/mod.rs`, one new field in
`LiveSignals`, filled in `Runtime::listen`.

Hard part: Sand finds every gap in a broken edge. Seal the solids and close gaps up to 4 px along
each line; the leaning ledges do the rest.

Done when: The number of grains never changes, gravity to the right piles sand against upright
edges, and a step takes under 4 ms (tests).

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
for every effect. Its parts today: `structure` and `seal` in
`crates/lumap-session/src/room/solids.rs`, `GamepadState::accel` in
`crates/lumap-sources/src/live_input/gamepad/mod.rs` (141), `LiveSignals` in
`crates/lumap-session/src/room/signals.rs` (52). `Runtime::listen` was not found by grep for
`fn listen` in `room.rs`: find where `LiveSignals` is filled.

Tile: "Tip the room". Picture on the tile: grains of light heaped on a shelf line and pouring off its right end in a thin stream.

On a real bedroom wall: a few thousand dim, warm grains of light lie on the real shelves and door
frames. Tilt the controller and the room tips: the sand pours off sideways, brightening as it
moves, and piles against the side of the door, which is now the floor. Turn the pad upside
down and it all falls up. Sand that leaves the picture trickles back in over the highest
ledge. With no such pad the room tips a quarter turn by itself every 40 s, on a bar when music
plays. With a camera it can lean towards the side where most people are. It ends, when taken
off, by the sand settling and fading.

UI/UX for this effect:
- No scan: three shelves of its own, and the panel says "Scan the room and the sand will
  lie on your real shelves."
- Settings, by these names: "What tips it" (Controller, By itself, People), "How much sand"
  (0 to 1), "Grain" (1 to 3 px), "Colour".
- "Controller" chosen with no pad that has a motion sensor: the panel says "This controller
  has no motion sensor. The room tips by itself instead." and it does. Several controllers:
  the one moved last tips the room (say which on the panel: "Tipped by: Controller 2").
- "People" chosen with no camera: "Needs a camera to see where people are."
- A controller lying on a table at an angle would hold the room tilted for ever: gravity
  goes back to straight down after the pad has been still for ten seconds.
- Motion sickness: the picture itself does not tilt, only the sand's fall, which is why it is
  kind. Keep it that way.

Frame time, this effect: the task's own test: a step of the 320 x 180 sand grid takes under 4 ms, which
leaves half the 8 ms for drawing.

Safety, this effect: moving grains are bright: a full pour across the frame must stay under the flash
rule and well under white where grains pile.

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
1. The sand grid on real edges with gravity in any direction, tipping by itself (the
   task's three tests).
2. Gravity from the controller's motion sensor (the new `LiveSignals` field).
3. Leaning towards people.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/room-effects.md` -- room effects responding to real room geometry.
  - `docs/rig/camera.md` -- camera selection, orientation, and health readouts.
  - `docs/rig/controllers.md` -- controller pairing, roles, and room location.
  - `docs/rig/sticks-and-rumble.md` -- stick calibration and haptic feedback.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-room-tip-the-room.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
