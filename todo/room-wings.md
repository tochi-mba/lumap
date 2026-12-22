---
id: room-wings
title: New room effect: Wings for whoever stands here
status: open
priority: 2
area: library
files: [crates/lumap-vision/src/shadowplay.rs, crates/lumap-core/src/project/camera.rs, docs/design/room-effects.md]
depends: []
added: 2026-12-15
---

Pitch: A huge pair of wings waits half folded on the wall with a gap in the middle; stand in the
gap and they are yours.

The moment: They open when you stand still.

How it works: Only the wings are lit, either side of a dark gap as wide as a person. Your own
shadow fills the gap the instant you step in, with no camera at all. With a camera, once a shadow
has stood still for a second the wings move to its shoulders, found where the shadow suddenly
widens, and unfold over two seconds. The delay reads as the wings waking up. One to four places
side by side, each with something else: wings, antlers, a crown, octopus arms. Feathers stir with
the music. Needs no scan to work fixed, and a scan to fit people.

Settings: What (wings, antlers, crown, octopus, a mix); places (1 to 4, default 1); height (child
to tall adult); colour.

Built from: the mask and following in `crates/lumap-vision/src/shadowplay.rs`, the pool; a fixed
version needs neither.

Hard part: Glare in the face. The gap stays dark from the head down, which makes this the kindest
effect to stand in. Without a camera the height is a guess, so the wings hang from a line the user
drags once.

Done when: Nothing is ever lit inside the gap, and the wings' roots sit within 6 px of the
shoulders of a test silhouette (tests).

Size: small. Wow: 4.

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
for every effect. Its parts today: `crates/lumap-vision/src/shadowplay.rs` (mask and following).

Tile: "Wings". Picture on the tile: a pair of half-folded wings with a dark, person-wide gap between them.

On a real bedroom wall: a huge pair of wings waits half folded on the wall, lit, with a dark gap
between them as wide as a person. Someone stands in the gap: their own real shadow fills it and
the wings are theirs, with no camera at all. With a camera, once the shadow has stood still for
a second the wings move to its shoulders and unfold over two seconds. Up to four places side
by side, each with something else. Feathers stir with the music. It ends, when taken off, by
folding and fading.

UI/UX for this effect:
- Needs no scan and no camera to work fixed; say what each adds on the panel: "With a
  camera, the wings find your shoulders."
- Settings, by these names: "What" (Wings, Antlers, Crown, Octopus, A mix), "Places" (1 to
  4), "Height" (Child to Tall adult), "Colour".
- Without a camera the height is a guess: the wings hang from a line the person drags once on
  the canvas ("Drag this line to shoulder height"); the line has a keyboard way too (the
  "Height" setting), and Undo puts it back.
- People do not know where to stand: the gap must read as a place to stand. A faint mark at
  the floor end of the gap, or the wings stirring when someone comes near (with a camera).
- A second person in a one-place setup: nothing odd happens; the wings stay with the first
  still shadow.

Safety, this effect: this is the effect most likely to have a face in the beam, and the task's rule is
its safety: nothing is ever lit inside the gap from the head down (tested). With a camera,
when the shadow leaves the gap the wings do not chase it across lit wall.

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
1. Fixed wings with a dark gap and the dragged line (no camera; the test that the
   gap is never lit).
2. With a camera: finding shoulders, unfolding, several places and the other shapes.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/room-effects.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/camera.md` -- camera selection, orientation, and health readouts.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-room-wings.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
