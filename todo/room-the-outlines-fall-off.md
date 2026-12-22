---
id: room-the-outlines-fall-off
title: New room effect: The outlines fall off, and pile up on the real shelf
status: open
priority: 2
area: library
files: [crates/lumap-vision/src/trace.rs, crates/lumap-session/src/room/solids.rs, crates/lumap-core/src/project/camera.rs, docs/design/room-effects.md]
depends: []
added: 2026-12-15
---

Pitch: The room is drawn in light along its real edges, then one end of a line comes loose,
swings, and the whole outline of your door drops and piles up on the shelf below.

The moment: The first one to go, with a bounce. Then the drop in the song, and the room has no
outlines left. The second thing: they climb back and fit exactly.

How it works: Each edge chain is a rope pinned in place. Coming loose unpins it from one end; it
then falls, swings, lands on real ledges and slides off their ends. After a rest the lines crawl
back up along their own path and snap home. A beat loosens one; a trigger pull loosens everything
in reach of the controller. It reads edges, ledges and depth steps. No music: one lets go every
few seconds. It ignores people: a rope on a shoulder that moved away 1.5 s ago gives the trick
away. No scan: a door and a shelf of its own, so the tile still shows something.

Settings: How loose (share off the wall at once, 0.1 to 1, default 0.3); weight (string, rope,
chain); tidy up after (5 to 60 s, default 15); music.

Built from: the chains of `crates/lumap-vision/src/trace.rs` (private today), `structure` and
`seal` in `crates/lumap-session/src/room/solids.rs`. The rope solver is new and is used again by
The draught.

Hard part: Edges come in broken bits, and falling bits look like dropped noodles. Join chains
whose ends are within 8 px and 15 degrees, and leave out anything shorter than 40 px.

Done when: A rope's length stays within 3 % for ten seconds of falling, nothing passes through a
ledge, and every point ends within half a px of where it began (tests).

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
for every effect. Its parts today: the edge chains of `crates/lumap-vision/src/trace.rs`, and
`structure` (136) and `seal` (43) in `crates/lumap-session/src/room/solids.rs`.

Tile: "The outlines fall off". Picture on the tile: a door outline with its top line hanging loose by one end, and a small heap of line on a shelf below.

On a real bedroom wall: the room is drawn in light along its real edges (as "Trace the room" does).
Then one end of a line comes loose, swings, and the whole outline of the door drops and piles
up on the real shelf below, sliding off its ends. On the drop in the song the room has no
outlines left. After a rest the lines crawl back up their own paths and snap home exactly. It
loops, and ends, when taken off, by putting every line home and fading. No music: one lets go
every few seconds. A controller's trigger loosens everything within reach of where the
controller is located. It ignores people on purpose.

UI/UX for this effect:
- No scan: it shows a door and a shelf of its own so the tile still does something, and
  the panel says "Scan the room and its real outlines will fall."
- Settings, by these names: "How loose" (0.1 to 1), "Weight" (String, Rope, Chain), "Tidy
  up after" (5 to 60 s), "Music" (on/off).
- "Drop them all" is its big moment (the E key, "Big moment now", a trigger pull).
- The rope solver is new and is used again by `room-the-draught`: put it where both can
  reach it (`crates/lumap-vision/src/physics/` exists) and give it its own tests.
- `trace.rs`'s chains are private today: making them public is part of this task.

Frame time, this effect: the task's hard part (joining chains, dropping bits under 40 px) also bounds the
cost: state how many rope points a busy scan gives and the solver's time for them.

Safety, this effect: lines only; the snap home must not blink the whole outline: each line brightens
for a moment by itself.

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
1. The rope solver, pure, with the task's three tests (length within 3 %, nothing
   through a ledge, home within half a px).
2. The effect: chains joined, coming loose on beats and triggers, piling up, climbing home.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/room-effects.md` -- room effects responding to real room geometry.
  - `docs/rig/camera.md` -- camera selection, orientation, and health readouts.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
  - `docs/design/creatures-and-illusions.md` -- depth-aware creatures and 3D illusions.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-room-the-outlines-fall-off.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
