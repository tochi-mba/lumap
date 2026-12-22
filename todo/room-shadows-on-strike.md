---
id: room-shadows-on-strike
title: New room effect: Shadows on strike, your furniture's shadows swing until one gets up and leaves
status: open
priority: 2
area: library
files: [crates/lumap-vision/src/room_fx/topography.rs, crates/lumap-vision/src/depth.rs, crates/lumap-core/src/mask.rs, crates/lumap-core/src/project/camera.rs, docs/design/room-effects.md]
depends: [creatures-one-mind-roads-and-cover]
added: 2026-12-15
---

Two brainstormers, one idea. Build the swinging lamp and honest shadows first; the one that
misbehaves comes after.

Pitch: A lamp you cannot see drifts across the room and your furniture's shadows swing with it,
until one shadow stays where it is, then gets up and leaves.

The moment: The wardrobe standing there with no shadow. When the lamp comes back round, all the
shadows run home.

How it works: A wide pool of lamplight, and for each pixel a short walk towards the lamp over the
relief to see whether something blocks it, at half size. Each thing that stands out owns its own
shadow. For the first minute it is simply beautiful light. Then one shadow falls two seconds
behind, then one stays put, slides along the wall, meets another. Shading and shadows on real
surfaces are right from every seat. No relief: the found outlines of doors and frames count as a
little raised. No camera. Music may set the lamp's pace. No scan: it asks for one.

Settings: Mischief (0 is plain lamplight, to 1, default 0.5); pace of the lamp (one crossing in 1
to 10 minutes, default 3); colour (candle to moon); brightness.

Built from: `RoomFields::relief`, `unreached_mask`; the shading in
`crates/lumap-vision/src/room_fx/topography.rs`; and `virtual_light_shade` in
`crates/lumap-vision/src/depth.rs`, which nothing calls yet, for rooms scanned with two cameras.

Hard part: The projector's own real shadow of each object never moves and gives a second one. Keep
the lamp on the side that throws the drawn shadow over the real one, and start each drawn shadow
from the unreached patch.

Done when: With mischief at 0 every shadow falls away from the lamp, and the light reaches 0
before the frame's edge (tests). On the wall somebody asks what the lamp is.

Size: medium. Wow: 5.

Also asked for as "Loose Shadows" (creatures 3d), to fold in:

Pitch: The things on your shelf throw shadows in the light of a swinging lamp, and one of the
shadows is not doing what its object does.

The moment: The vase's shadow turns to the mug's shadow and whispers. The vase has not moved.

How it works: A warm pool falls on the wall behind a few real objects. Their shadows are made from
their mapped outlines, stretched away from the lamp and softer further out, and for a while they
behave: the lamp swings a little and all the shadows swing the right way. That first minute is
what earns the rest. Then one scratches its head, two lean together, or one walks off along the
ledge and the object is left without a shadow until it comes back by the same way. They sway with
the music and stand to attention when somebody walks in. Move the lamp by holding the controller
in the light and locating it. With no music or people they misbehave every few minutes. With no
mapped objects there is nothing to do, and the panel says which to map.

Hard part: the projector already casts a true shadow beside each object. Keep the pretend lamp on
the projector's side of the objects, whatever the pin says about height and distance, so the two
shadows join into one, and the true one is never seen behaving while the false one plays.

Walking away: shadows lie on the wall, so it is right from everywhere, the best of all the 3D
pieces for a full room.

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
for every effect. Its parts today: the shading in `crates/lumap-vision/src/room_fx/topography.rs`,
`virtual_light_shade` in `crates/lumap-vision/src/depth.rs` (607, called by nothing yet),
`RoomFields::relief` and `relief_grad` in `crates/lumap-vision/src/room_fields/mod.rs`.

Tile: "Shadows on strike". Picture on the tile: a wardrobe shape with its long shadow leaning one way, and a second shadow beside it leaning the other way.

On a real bedroom wall: a wide pool of warm lamplight lies on the wall and an unseen lamp drifts
across the room. The furniture's shadows swing with it, correctly, for the first minute: it is
simply beautiful light, and that minute earns the rest. Then one shadow falls two seconds
behind; later one stays where it is, gets up, slides along the wall and meets another; the
wardrobe stands there with no shadow. When the lamp comes back round, all the shadows run home.
It loops with different mischief and ends, when taken off, with every shadow at home and a
fade. Music may set the lamp's pace; shadows sway with it. People: with a camera, the shadows
stand to attention when somebody walks in.

UI/UX for this effect:
- Needs a scan ("Needs a scan of the room", "Scan the room"). With a scan that has no
  depth, the outlines of doors and frames count as a little raised. With no mapped or found
  objects there is nothing to do, and the panel says which to map: "Nothing stands out from
  this wall yet. Map a shelf or a frame and it will get a shadow."
- Settings, by these names: "Mischief" (0 is plain lamplight, to 1), "Pace of the lamp" (one
  crossing in 1 to 10 minutes), "Colour" (candle to moon), "Brightness".
- "Mischief" at 0 is a finished, useful thing by itself (honest moving lamplight): the task
  says to build it first, and it is what `room-night-train` waits for.
- A controller held in the light and located moves the lamp; with several, the last one
  located leads; with none the lamp drifts by itself.
- The first mischief should not come before a minute has passed, or the trick is given away;
  "Big moment now" (the E key) makes one shadow misbehave at once for a host who wants it.

Frame time, this effect: for each pixel a short walk towards the lamp over the relief, at half the effect's
size: this is the costly part. Measure it on the rig before adding mischief, and lower the
walk's length before lowering the picture's size.

Safety, this effect: slow light only: the lamp crosses in minutes and shadows move at walking pace. The
pool is wide and warm, never white, and fades to nothing before the frame's edge (the task's
test: the light reaches 0 before the edge).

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
1. The swinging lamp and honest shadows (Mischief 0), with the task's tests. This is
   the part other effects reuse.
2. Shadows that own themselves: one lags, one stays, runs home.
3. The acted moments (scratching, leaning together, walking the ledge) and standing to
   attention; this part waits for `creatures-one-mind-roads-and-cover`.

## Docs & ADRs to update

- User documentation pages:
  - `docs/design/room-effects.md` -- already named in task; update behavior and examples to match final code.
  - `docs/rig/camera.md` -- camera selection, orientation, and health readouts.
  - `docs/design/library.md` -- Library browsing, starter clips, and presets.
- Docs sync & validation:
  - If user-facing behavior or config changes, update `docs/terms.json`, rebuild `site/` (`cargo xtask docs`), and run `cargo xtask check-docs`.
- Architecture Decision Record (ADR / Plans): docs/adr/NNNN-room-shadows-on-strike.md -- document algorithmic trade-offs, coordinate/channel assumptions, and fallback paths when hardware or sensors differ.
- Release notes & verification:
  - `CHANGELOG.md` & `docs/reference/whats-new/0-16.md` (under 0.16.1) -- add a concise user-facing entry if visible behavior, CLI, or kit exports change.
  - If this change requires physical rig verification, add or update a matching card in `tryout/` (without hiding/gating features).
- Implementer note: keep this list current -- check off or add any extra doc pages, ADRs, screenshots (`docs/images/`), or try-out cards discovered while building.
