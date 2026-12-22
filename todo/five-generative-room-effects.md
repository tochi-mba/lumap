---
id: five-generative-room-effects
title: Four generative room effects left of five: living patterns that grow on the real room
status: open
priority: 1
area: library
files: [crates/lumap-vision/src/room_fx/mod.rs]
depends: []
added: 2026-12-21
---
Asked for by the owner on 2026-12-21, after the ten of ten-more-room-effects: five more, better, from research into generative art (reaction-diffusion, slime-mould agents, differential growth, flow fields) and room projection research (Microsoft's IllumiRoom, RoomAlive and Reality Distortion Room). Each is a simulation that runs ON the scanned room, so it could not exist on a blank wall. Each runs its simulation on a small grid (about 160 wide) and draws it up, is the same for the same seed and time, and never draws near the border of the projector's picture.

1. Slime Roads (slime-mould agents). Thousands of tiny agents leave glowing trails and follow each other's. The room's things and corners are food: within a minute the trails settle into a living network of roads that joins every object by the shortest ways, going round what is in the way. Move the seed and it finds other roads. Moment: it has drawn the map of your room without being told where anything is. Settings: how many, how fast it forgets, colour.

2. Turing Skin (reaction-diffusion). A pattern of spots and stripes grows over every face like an animal's coat, and each thing gets its own: the two numbers that decide spots or stripes are set from the room (stripes run along edges, spots on open wall, finer on near things, coarser on far ones), and the pattern never crosses a real edge. Moment: the shelf is a zebra and the wall behind it a leopard, and the line between them is the shelf's own edge. Settings: scale, speed, two colours.

3. Coral Edge (differential growth). A thin line starts on a real edge and grows longer than the room it has, so it folds and ruffles like coral or a lettuce leaf, filling the face it is on without ever crossing itself or an edge. Over minutes a bare wall becomes a brain-coral. Moment: it reaches the picture frame and folds round it. Settings: how fast, how tight the folds, colour; it recedes when full.

4. Wind Tunnel (flow field). WRITTEN 2026-12-22, not built or run (docs/plans/untested/five-generative-room-effects.md): the pattern the other four follow. What it has not got is `wind-tunnel-direction-and-way-out`.

5. The Room Bends (after the Reality Distortion Room). Shading only, no pattern: lumap knows how far each place is, so it can light the room as if its shape were different. A slow swell passes through and the flat wall seems to bulge towards you and sink back; a real box seems to flatten into the wall; the far corner seems to stretch away. Moment: a wall you know is flat is breathing. Settings: which bend (swell, stretch, flatten), depth of the bend, speed. Needs depth or its ordering from the scan: on a scan with none it says so and is not offered.

Added 2026-12-22 (to-do review).

Where it lives: each room effect is a file in `crates/lumap-vision/src/room_fx/` (see
`kintsugi.rs`, `vines.rs` and `fx_kit.rs`, listed in `mod.rs`) drawn from
`crate::room_fields::RoomFields`; its name is a variant of `RoomEffect`
(`crates/lumap-core/src/project/camera.rs`); the session draws it in
`crates/lumap-session/src/room.rs` and `crates/lumap-session/src/room/`; its settings card is `crates/lumap-app/src/editor/panels/steps/room/tuning.rs`; its
tile picture is `crates/lumap-app/src/editor/panels/steps/room_previews.rs`; it is listed in the Library under the
filter "Room FX" (`panels/steps/content_features.rs`); UI tests are
`crates/lumap-app/src/editor/ui_tests/room_fx_tests.rs`. Guide: `docs/design/room-effects.md`.

For each of the four left, in addition to the text above:

On a real bedroom wall, start and end. All are drawn in thin bright lines or soft
shading on black, so the room stays dark and only the pattern lights it. Each fades in over
2 s from black and fades out over 2 s when switched off or when a cue leaves it; none starts
by filling the wall.
- Slime Roads: starts as a few sparks at the seed, the roads settle within a minute, and it
  then breathes; left alone it slowly forgets and redraws every few minutes.
- Turing Skin: starts as faint specks that grow into the coat over about 30 s, then drifts.
- Coral Edge: starts as one line on an edge, fills a face over minutes, recedes when full.
- The Room Bends: starts flat; one swell every 10 to 20 s; ends flat.

Music and people. With music: Slime Roads pulse along the roads on the beat; Turing Skin
swaps its two colours slowly on a new part of the song; Coral grows a little on each bar;
the Bend swells on the bar. With a person in the
camera's view, where shadows are followed (`crates/lumap-session/src/room/shadows.rs`): roads go round them, the coral does not grow over them, and the Bend rests while someone
stands close, since shading aimed at a face is light in the eyes.

Frame time: 8 ms a frame is the target for the whole wall with this piece on it. Measure it with `crates/lumap-session/src/pace.rs` (`p95_ms`, `part_ms`) in a session test that plays the piece for 600 frames at 1920 x 1080 on the software path, and say the p50 and p95 in the PR; what only the rig can show (the weak laptop, two projectors) is a `tryout/` card, never a claim. The simulation grid is about 160 wide, as the text says; if a step costs too much it
runs every second frame and the drawing interpolates.

Safety: nothing here blinks. Cap any answer to the beat at 3 a second, keep the brightest
part under full white (about two thirds, and a third on pale things), and never draw near
the border of the projector's picture (the text says so already). The Bend is slow: no
swell faster than 3 s, since fast full-wall shading can make people queasy; say so on its
card ("Slow on purpose").

Tiles (name and picture), under "Room FX": "Slime Roads" (glowing roads joining a shelf and
a lamp), "Turing Skin" (a zebra shelf on a leopard wall), "Coral Edge" (a ruffled line
folding round a picture frame), "The Room
Bends" (a wall with a soft bulge). Each tile's hover line is its "Moment" sentence.

UI/UX: a person finds each as a tile and puts it on the wall with one click. With no scan
the tile is still shown, with the line "Needs a room scan" and the button "Scan the room"
(to Rig); The Room Bends, on a scan with no depth, says "This scan has no depth. Scan again
with a corner of the room in view." and is not offered. The settings named above are sliders
and colour buttons with accessible names and parameter addresses (so OSC, MIDI, cues and
undo work), and a "New pattern" button changes the seed. Removing an effect is undone with
Ctrl+Z. During a show an effect is changed by cues like any other; nothing of the editor is
drawn on the wall, and blackout blacks it. The phone remote shows them wherever room effects
are already listed. Each gets a section in `docs/design/room-effects.md` and a `CHANGELOG.md`
line.

Done looks like, for each: a test that the same seed and time give the same picture; a test
that it never draws within the border; a test on a made-up room of what makes it special
(roads join the objects; the pattern never crosses an edge; the line never crosses itself;
the shading follows depth); the frame time said in the PR;
a UI test that clicks the tile and changes one setting; a `tryout/` card for the real wall.

Split when taken (four changes left, one effect each, in this order: the ones that need least
from the scan first):
1. Slime Roads. 2. Turing Skin. 3. Coral Edge. 4. The Room Bends (needs depth).

How to follow the first one (`crates/lumap-vision/src/room_fx/wind_tunnel.rs`): one file and its
tests beside it; made once per scan from `RoomFields`; `render(out, fields, drive, real_dt)`,
where `drive.dt` has the show's speed in it and `real_dt` has not. Light follows the simulation
through one buffer that may change by no more than `RATE` a real second, which is what keeps any
simulation from flashing; `PEAK` caps it, half on a pale wall. When a second effect needs that
buffer, move it into a file of the kit and use it from both. Registration: `camera.rs` (variant,
`ALL`, seven matches), `room_moment.rs`, `autoshow/mod.rs` (`room_slug`), session
`room/light_fx.rs` (its `draws` and its `render`; session `room.rs`, at 994 lines, needs no arm: its
match ends in one that does nothing, so the compiler no longer names an effect nobody draws; only a
debug build says so, and a release build shows black), app
`room_previews.rs`, then `docs/terms.json`, `docs/design/room-effects.md` and the lumap-show
skill's `project-format.md`. `RoomTuning` has only intensity, audio, clutter and camera: a second
colour, a scale or a seed needs a new optional field there, which is the show file's format and
so is never written first.

## Docs & ADRs to update

docs/design/room-effects.md and docs/design/library.md.

Note (2026-12-22, lumap-todos): 2026-12-22: not started. The owner asked for five more generative room effects, better than the ten, after researching generative art; wait until ten-more-room-effects is merged so they share its kit.

Note (2026-12-22, agent-a7986009 wind-tunnel writer): Written 2026-12-22, not built or run: see docs/plans/untested/five-generative-room-effects.md
