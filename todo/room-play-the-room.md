---
id: room-play-the-room
title: New room effect: Play the room, a bar of light plays your shelves, corners and door like a music box
status: open
priority: 2
area: library
files: [crates/lumap-vision/src/trace.rs, crates/lumap-sources/src/soundscape.rs, crates/lumap-sources/src/audio/mixer.rs, crates/lumap-core/src/project/camera.rs, docs/design/room-effects.md]
depends: []
added: 2026-12-15
---

Pitch: An upright bar of light crosses the wall like the comb of a music box and plays what it
touches: shelves are long notes, corners are bells, the door is the bass.

The moment: The tune is this room's own. Move the chair, scan again, and the tune has changed.
Stand against the wall and the next time round there is a chord where you are.

How it works: Left to right is time, height is pitch, snapped to a five-note scale so it cannot
sound wrong. Level lines become notes as long as they are, upright ones a quick strum, corners and
peaks bells, at most 24 notes a pass and 3 at once, all on eighth notes. Each touched line lights
in its note's colour and rings out. One pass takes 4 bars. The tune of a scan never changes, so
the whole pass is made once as a sound loop and the bar follows where that loop is being heard,
which keeps light and sound together. If one of the show's songs is playing, the bar keeps its
beat and stays silent. People: a shadow standing still when the bar passes adds its chord to the
next pass, so a camera 1.5 s late does not matter. No camera: the room alone. No scan: the mapped
surfaces' outlines are the notes.

Settings: Pass length (2, 4 or 8 bars, default 4); mood (bright, wistful, strange; default
bright); instrument (music box, marimba, soft bells); volume (0 to 1, default 0.5).

Built from: the edge chains of `crates/lumap-vision/src/trace.rs`, `RoomAnchors`, a loop computed
and cached the way `crates/lumap-sources/src/soundscape.rs` does it, played through
`crates/lumap-sources/src/audio/mixer.rs`.

Hard part: Making it a tune and not a spill. Keep the best-scored lines, repeat the first bar's
shape in the third, always end on the home note. Try the rule on the saved scans by ear before
drawing anything.

Done when: The same scan always gives the same notes and two scans give different ones (tests); in
a recording the bar and its notes are within 50 ms.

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

Tile: "Play the room". Picture on the tile: an upright bar of light crossing a shelf and a door outline, with three small notes rising from where it touches.

On a real bedroom wall: an upright bar of light crosses the wall from left to right in four bars of
music. Where it touches a shelf, a long note sounds and the shelf lights in that note's colour
and rings out; a corner is a bell; the door is the bass. Then it comes round again: the tune is
this room's own and is the same every pass. It starts with the bar at the left edge and ends,
when taken off, by finishing the pass and fading. When one of the show's songs is playing the
bar keeps that song's beat and makes no sound of its own. People: a shadow standing still when
the bar passes adds a chord the next time round.

UI/UX for this effect:
- It makes sound, so say where the sound comes from: the room's sound (the same output as
  the soundscapes), under the master volume, silent in quiet hours and when the show's own
  music plays. The panel shows a small speaker mark with words: "Playing through: <output>"
  or "Silent: your music is playing".
- Settings, by these names: "Pass length" (2, 4 or 8 bars), "Mood" (Bright, Wistful,
  Strange), "Instrument" (Music box, Marimba, Soft bells), "Volume" (0 to 1).
- No sound output found: the light still runs, and the panel says "No sound: lumap found
  nothing to play through. The light plays alone."
- No scan: the mapped surfaces' outlines are the notes; the panel says "Scan the room and the
  tune will be the room's own."
- After a new scan the tune changes; say so once: "New scan, new tune."
- The first sound in a quiet bedroom must not startle: the first pass fades its volume up.

Frame time, this effect: the tune is made once per scan as a sound loop off the room thread (the way
`crates/lumap-sources/src/soundscape.rs` caches); a frame draws a bar and a few ringing lines.
State how long making the loop takes and show "Composing..." on the panel if over a second.

Safety, this effect: the bar is a moving line, not a flash; lines that ring out fade, never blink.
Volume starts at 0.5 and the loop is limited so 3 notes at once cannot clip.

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
1. The rule that turns a scan's lines into notes, tried by ear on saved scans (the
   task's hard part), with the two determinism tests. No drawing yet.
2. The sound loop through `audio/mixer.rs` and the bar that follows where the loop is heard
   (within 50 ms in a recording).
3. Following the show's song silently; a still shadow's chord.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/room-effects.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/camera.md` -- camera selection, orientation, and health readouts.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-room-play-the-room.md -- document algorithmic trade-offs, coordinate/channel assumptions, and fallback paths when hardware or sensors differ.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
