---
id: room-your-shadow-dances-on
title: New room effect: Your shadow dances on after you sit down, or beside you a bar behind
status: open
priority: 2
area: library
files: [crates/lumap-session/src/vision.rs, crates/lumap-vision/src/shadow.rs, crates/lumap-session/src/room/signals.rs, crates/lumap-vision/src/shadowplay.rs, crates/lumap-session/src/scan/multicam.rs, crates/lumap-app/src/editor/panels/steps/content.rs, crates/lumap-core/src/project/source_def.rs]
depends: []
added: 2026-12-15
---

One recorder, two uses: eight seconds of shadow played back once the person has gone, and the same
recording read one, two and three bars late while they dance.

Pitch: Dance in the beam for eight seconds, sit down, and your shadow goes on dancing.

The moment: Someone walks back to the sofa and their shadow does not.

How it works: The wall gets a warm pool of light that fades out at its edges. The camera's outline
of the real shadow is recorded, then played back as a hole in that light, with the same soft edge
a real shadow has. Others join, up to eight. Start it from the tile, or by standing still with
both arms up. The second thing you notice: once music plays, each shadow is stretched to whole
bars and the crowd falls into step. No people: the old shadows dance dimly. No music: each loops
at its own length. No scan or camera: the tile says what is missing. Kept: black and white
outlines only, in memory until tonight ends, or with the show if you press *Keep*.

Settings: Length 4 to 16 seconds (8); Shadows kept 1 to 8 (5); Warmth of the light 0 to 100 %
(60); Keep: tonight or always (tonight).

Built from: `Seen::shadows` in `crates/lumap-session/src/vision.rs`,
`crates/lumap-vision/src/shadow.rs` and `shadowplay.rs`, `known_beat` in
`crates/lumap-session/src/room/signals.rs`, `expectation` in `room/shadows.rs`.

Hard part: lumap must not take a played-back shadow for a person. The old shadows have to be part
of what the camera is told to expect. Slow cameras give jerky outlines, so blend the shape between
two of them.

Done when: a test records a moving shape and plays it back within 4 px; with five playing and
nobody there, the finder reports no shadow for a minute.

Size: medium. Wow: 5.

Also asked for as "Shadow round" (room fx), to fold in:

Pitch: Dance in the light, and you from one, two and three bars ago dance beside you in colour, in
time, like people singing a round.

The moment: Realising you can plan for it, and waving to yourself.

How it works: The last 32 seconds of shadows are kept small (160 x 90, black and white). Each echo
replays them whole bars late. The camera's delay is taken off that wait, so an echo lands on the
beat even when the camera is 1.5 s behind: one bar at 120 beats a minute is 2 s, and a song whose
bar is shorter than the delay waits two. Echoes step sideways and are coloured light, always
brighter than the pool, so they never count as new shadows. Everyone in the light gets their own.
No music: steps of 4 s. Nobody there: the last phrase goes round twice more, fading. No camera:
the tile says it needs one.

Hard part: A phone's delay drifts. Measure it again when the effect starts by dimming the pool
gently once and timing when the camera sees it, and allow a nudge by hand.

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
for every effect. Its parts today: `Seen::shadows` in `crates/lumap-session/src/vision.rs` (192),
`crates/lumap-vision/src/shadow.rs`, `crates/lumap-vision/src/shadowplay.rs`, `known_beat` in
`crates/lumap-session/src/room/signals.rs` (178), `expectation` in
`crates/lumap-session/src/room/shadows.rs` (112).

Tile: "Your shadow dances on". Picture on the tile: a pool of warm light with three dark dancing figures in it, one fainter than the others.

On a real bedroom wall: the wall gets a warm pool of light that fades out at its edges. Someone dances
in the beam for eight seconds and sits down: their shadow goes on dancing, as a real-looking
hole in the light. Others join, up to eight. Once music plays, each shadow is stretched to
whole bars and the crowd falls into step. With nobody there the old shadows dance dimly. The
second use ("Shadow round"): while someone dances, their shadow from one, two and three bars
ago dances beside them in coloured light. It ends, when taken off, by the shadows walking out
and the pool fading. Outlines are kept in memory until tonight ends.

UI/UX for this effect:
- Needs a scan and a camera: the tile says which is missing ("Needs a camera", "Needs a
  scan of the room") with the button that gets it.
- Starting a recording, three ways: "Record my shadow" on the panel, standing still with both
  arms up, or a controller's trigger. A ring or a bar of light counts the eight seconds so the
  dancer knows when it starts and stops.
- Settings, by these names: "Length" (4 to 16 s), "Shadows kept" (1 to 8), "Warmth of the
  light" (0 to 100 %), "Keep" (Tonight, Always).
- "Keep: Always" saves people's outlines in the show's file: ask once ("The shapes of the
  people who danced will be saved in this show's file.") and offer "Forget all shadows",
  which is undoable until the show is closed.
- One recorder, two uses: make the round a switch on the same effect ("Echo me while I
  dance"), not a second tile.
- The camera's lag is measured when the effect starts by dimming the pool once, gently; the
  panel shows the figure ("Camera is 1.4 s behind") with a nudge for an expert ("Earlier",
  "Later").
- No music: each shadow loops at its own length; the round steps every 4 s.

Frame time, this effect: 32 seconds of 160 x 90 black and white outlines per the task; state the memory
for eight recordings and the cost of blending between two outlines per shadow per frame.

Safety, this effect: the pool is steady light and the shadows are darkness in it: nothing flashes. The
one gentle dim that measures the lag is a single slow dip. Echoes are coloured light beside the
dancer, never on them.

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
1. The recorder and play-back as a hole in the pool, with the played shadows added
   to what the camera is told to expect (the task's two tests).
2. Stretching to whole bars; several shadows; Keep.
3. The round: echoes one, two and three bars late, with the lag measured.

## Docs & ADRs to update

- User documentation pages:
  - `docs/rig/scan.md` -- room scan workflow, aiming, and user recovery prompts.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- UI copy, glossary & docs validation:
  - `docs/terms.json` & `docs/ordinary-names.txt` -- register any new user-facing labels, buttons, or glossary concepts.
  - Rebuild `site/` (`cargo xtask docs`) and run `cargo xtask check-docs` + `cargo xtask check-site-docs` before finishing.
- Architecture Decision Record (ADR / Plans): Consider docs/adr/NNNN-room-your-shadow-dances-on.md if cross-crate boundaries or persisted data formats change; check relevant docs/plans/*.md too.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
