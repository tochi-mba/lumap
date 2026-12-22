---
id: room-the-draught
title: New room effect: The draught, streamers on every shelf swing when somebody walks past
status: open
priority: 3
area: library
files: [crates/lumap-sources/src/widget/weather.rs, crates/lumap-core/src/project/camera.rs, docs/design/room-effects.md]
depends: [media-photos-on-a-line]
added: 2026-12-15
---

Shares the rope that Photos on a line builds.

Pitch: Long paper streamers hang from every real shelf and door frame, and when somebody walks
past they swing a moment later, as they would.

The moment: You feel for the draught.

How it works: 6 to 14 streamers hang from each ledge. The air is a slow breeze plus gusts. A
person moving sends a gust outward from where they are, and air takes a second or two to arrive,
so the camera's 1.5 s is part of the physics. Several people stir it from several sides. Music:
the loudness of the bar is a breeze. No camera: gusts come by themselves. No scan: they hang from
the mapped surfaces' top edges. The weather widget already asks a free service for the sky; the
wind speed could come with it, so the streamers move with the wind outside.

Settings: What hangs (streamers, bead curtain, washing line, or grass growing up instead); length
(20 to 120 px, default 70); breeze (0 to 1, default 0.3); wind from outside (off).

Built from: the rope solver of The outlines fall off, the leaning ledges, people's shadows, and
`crates/lumap-sources/src/widget/weather.rs` for the wind.

Hard part: Motion measured over the whole picture sees the streamers themselves and would blow for
ever. Use people's shadows, or only the camera pixels that the projector does not light.

Done when: With the streamers themselves as the only movement in front of a fake camera the air
dies down within 10 s, and a person passing left to right swings the left ones first (tests).

Size: small (after the rope solver). Wow: 4.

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

Tile: "The draught". Picture on the tile: a shelf line with eight paper streamers hanging from it, the left ones swung to the right.

On a real bedroom wall: 6 to 14 thin streamers of light hang from every real shelf and door frame and
stir in a slow breeze. Somebody walks past: a moment later the streamers nearest them swing,
then the next, as a gust would travel. Several people stir it from several sides. It runs as
long as it is on and ends by the streamers going still and fading. Music: the loudness of the
bar is a breeze. No camera: gusts come by themselves. No scan: they hang from the mapped
surfaces' top edges.

UI/UX for this effect:
- It waits for the rope solver (`room-the-outlines-fall-off` builds it; the front matter
  names `media-photos-on-a-line`: check which of the two really builds the rope and make
  `depends` say so).
- Settings, by these names: "What hangs" (Streamers, Bead curtain, Washing line, Grass),
  "Length" (20 to 120 px), "Breeze" (0 to 1), "Wind from outside" (off).
- "Wind from outside" uses the weather the weather widget fetches
  (`crates/lumap-sources/src/widget/weather.rs`). It is off by default and may only be turned
  on where internet fetching is already allowed ("Allow internet fetch (opt-in)" on the weather
  widget); with that off, the switch says "Needs Allow internet fetch" and does nothing. When
  the reading is stale the streamers go back to the plain breeze.
- No camera: the panel says "With a camera, people walking past stir them."
- The likely fault is streamers that never settle (they see their own movement): the task's
  test covers it; on the wall, check ten minutes with nobody in the room.

Safety, this effect: thin moving lines; nothing flashes. Grass growing up from the floor edge stays
low.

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
1. Streamers on ledges with breeze and self-made gusts (after the rope solver).
2. Gusts from people's shadows, travelling outward; music as breeze.
3. Wind from outside.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/room-effects.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/camera.md` -- camera selection, orientation, and health readouts.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
  - `docs/design/widgets.md` -- widget setup, styles, and safe placement.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-room-the-draught.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
