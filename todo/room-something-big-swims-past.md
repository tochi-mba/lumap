---
id: room-something-big-swims-past
title: New room effect: Something big swims past, behind your wardrobe, lamp and shelf
status: open
priority: 2
area: library
files: [crates/lumap-vision/src/room_fx/topography.rs, crates/lumap-core/src/project/camera.rs, docs/design/room-effects.md]
depends: [creatures-one-mind-roads-and-cover]
added: 2026-12-15
---

Pitch: A whale half as wide as the room glides along the wall and passes behind your wardrobe,
your lamp and your shelf.

The moment: The head goes in behind the real wardrobe and comes out the other side while the tail
is still going in.

How it works: The scan says what stands off the wall. The animal is drawn only on what lies
behind, so it is cut exactly along the real edge, which is right from every seat. As it passes, a
thin rim of its light catches the edge of whatever is in front. It is a spine with a slow wave
running down it, drawn as ribs and rows of dots of light, never a filled body. One crossing takes
about a minute. Anyone standing at the wall is in front of it too, with no camera and no delay.
Music: its strokes follow the loudness of the bar. Flat wall with nothing standing out: it dives
behind the longest ledge line and surfaces at the next. No scan: it crosses in front of
everything.

Settings: Who (whale, ray, shoal); size (0.2 to 0.8 of the width, default 0.5); how often (always,
to every 10 minutes, default every 2); colour.

Built from: `RoomFields::relief`, `steps_proj`, `edge_dt`; the fallback pattern of `Ground` in
`crates/lumap-vision/src/room_fx/topography.rs`.

Hard part: The relief is smoothed, so its border is a few px off the real edge and the cut would
look sloppy. Use the unsmoothed layer and pull its border to the nearest scan edge within 6 px.

Done when: No lit pixel falls on the near things (test), and on the wall the cut is within 3
projector px of the real edge.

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
for every effect. Its parts today: `RoomFields::relief`, `steps_proj`, `edge_dt` in
`crates/lumap-vision/src/room_fields/mod.rs`, and `Ground` in
`crates/lumap-vision/src/room_fx/topography.rs`. The front matter makes it wait for
`creatures-one-mind-roads-and-cover`; the whale itself needs only the cut, so check whether
that wait is still wanted.

Tile: "Something big swims past". Picture on the tile: the ribs and dotted back of a whale passing behind a wardrobe outline, head out one side, tail still in the other.

On a real bedroom wall: nothing, then a slow shape of ribs and dots of light, half as wide as the room,
glides in from one side. Its head goes in behind the real wardrobe and comes out the other
side while the tail is still going in; a thin rim of its light catches the wardrobe's edge as
it passes. One crossing takes about a minute; then the wall is dark until the next. It ends,
when taken off, by letting the animal finish and leave. Music: its strokes follow the loudness
of the bar. People: none read; anyone standing at the wall is in front of it by nature.

UI/UX for this effect:
- No scan: it crosses in front of everything, and the panel says "Scan the room and it
  will swim behind your furniture." A scan of a flat wall: it dives behind the longest ledge
  line.
- Settings, by these names: "Who" (Whale, Ray, Shoal), "Size" (0.2 to 0.8 of the width), "How
  often" (always, to every 10 minutes), "Colour".
- With "How often" at 10 minutes the wall is dark most of the time: the panel shows "Next
  one in 6 min" and a button "Send one now" (its big moment: the E key and "Big moment now").
- The cut along the real edge is the whole trick; if the projector or camera moved since the
  scan, the existing warning shows and the cut will look wrong: say "Put the picture back" is
  the fix.

Safety, this effect: ribs and dots, never a filled bright body; a shape half the room wide stays dim
enough that the room does not light up when it enters.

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
1. The cut: the animal drawn only behind what stands out, border pulled to the scan's
   edge (the task's test: no lit pixel on the near things).
2. The spine with its wave, the rim light, ray and shoal, music.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/room-effects.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/camera.md` -- camera selection, orientation, and health readouts.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-room-something-big-swims-past.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
