---
id: room-let-it-fly
title: New room effect: Let it fly, a hand shadow comes off the wall as a bird
status: open
priority: 2
area: library
files: [crates/lumap-vision/src/shadow.rs, crates/lumap-vision/src/shadowplay.rs, crates/lumap-vision/src/room_fx/fireflies.rs, crates/lumap-session/src/room/shadows.rs, crates/lumap-core/src/project/camera.rs, docs/design/room-effects.md]
depends: []
added: 2026-12-15
---

Pitch: Hold up any hand shadow and keep still for a second: it comes off the wall as a bird, flaps
twice and flies to your shelf.

The moment: Any shape works. A fist, a rabbit, two hands, a child's whole arm. After an hour there
is a flock on the shelf made of everyone's hands.

How it works: A steady pool of lamplight invites hands. The still-shadow catcher takes a
hand-sized shadow (0.3 to 6 % of the frame), finds its long axis, and folds the two halves about
it, narrowing and widening them: any outline folded like that reads as wings. Birds are drawn as
warm light, always brighter than the pool, so the camera never takes one for a new shadow. They
steer like the fireflies, perch on ledges and corners, shuffle up for each other, and take off
together on a loud bar. The delay: holding still is the spell, so a bird that leaves two and a
half seconds later reads as the spell working. Every hand in the light is caught separately. No
camera: a few birds cut from the room's own found outlines live there. No scan: the camera cannot
place hands, so it asks for one.

Settings: Flock (5 to 40, default 20); pool size (0.2 to 0.6 of the width, default 0.4); how long
they stay (10 minutes to all night, default all night); colour.

Built from: `crates/lumap-vision/src/shadow.rs` (mask), the settling and following in
`crates/lumap-vision/src/shadowplay.rs`, the perches in
`crates/lumap-vision/src/room_fx/fireflies.rs`, the expected picture in
`crates/lumap-session/src/room/shadows.rs`.

Hard part: Catching a head or an elbow. Ignore anything wider than a third of the pool; cut an arm
at its narrowest place.

Done when: A shape fed still for a second gives one bird, the same shape moving gives none, two
shapes give two (tests). On the wall a child gets a bird on the first or second try.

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
for every effect. Its parts today: the mask in `crates/lumap-vision/src/shadow.rs`, perches in
`crates/lumap-vision/src/room_fx/fireflies.rs`, the expected picture `expectation` in
`crates/lumap-session/src/room/shadows.rs` (112).

Tile: "Let it fly". Picture on the tile: a hand-shadow shape with its two halves lifting as wings, and two small birds on a shelf line.

On a real bedroom wall: a steady pool of warm lamplight sits on the wall and invites hands. Someone
holds up a hand shadow and keeps still for a second: the shape comes off the wall as a bird of
warm light, flaps twice and flies to a real shelf, where it perches. After an hour there is a
flock. They shuffle up for each other and all take off together on a loud bar, then come back.
It ends when taken off (the birds fly out of the picture over two seconds). With no camera a few
birds cut from the room's own outlines live on the shelves.

UI/UX for this effect:
- Needs a scan to place hands ("Needs a scan of the room", "Scan the room"). No camera:
  it runs with its own few birds, and the panel says "With a camera, your hand shadows become
  birds".
- Settings, by these names: "Flock" (5 to 40), "Pool size" (0.2 to 0.6 of the width), "How
  long they stay" (10 minutes to all night), "Colour".
- The likely mistake is a hand that keeps moving: nothing happens, which looks broken. The
  pool's rim brightens a little while a shadow in it is holding still, so people learn that
  stillness is the spell without reading anything.
- A head or elbow in the pool is ignored (wider than a third of the pool); nothing is said.
- "Send them home" on the panel clears the flock; Undo brings it back.
- When the flock is full the oldest bird leaves as a new one comes.

Safety, this effect: birds are small warm lights, always brighter than the pool but far from white. The
take-off on a loud bar is movement, not a flash. The pool is at hand height, below faces for a
standing adult; keep its top edge soft.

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
1. The fold: a still shape in, a flapping bird out (the task's three tests).
2. Flight, perches on ledges, the flock and its take-off; the no-camera birds.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/room-effects.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/camera.md` -- camera selection, orientation, and health readouts.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-room-let-it-fly.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
