# five-generative-room-effects: Wind Tunnel, the first of the five living patterns

Wind Tunnel came first because the to-do's own split puts it first: it needs least from the scan
(edges are enough, depth helps) and least new machinery (one solve per scan, then points that move).
Nothing here was built or run. Light and people are in it, so somebody who did not write it reads it
before it is built, and nobody shines it at a person before the two flash tests have passed.

## Files changed

- New: `crates/lumap-vision/src/room_fx/wind_tunnel.rs`, `wind_tunnel_tests.rs` beside it,
  `tryout/wind-tunnel-on-the-rig.md`, `todo/wind-tunnel-direction-and-way-out.md`.
- Registration, every place it is named:
  - `crates/lumap-vision/src/room_fx/mod.rs` (`mod`, `pub use`)
  - `crates/lumap-core/src/project/camera.rs` (variant, `ALL` now 16, `label`, `default_color`,
    `blurb`, `uses_live_camera_bonus`, `uses_audio`, `uses_controller`, `scan_tags`)
  - `crates/lumap-core/src/project/room_moment.rs`, `crates/lumap-core/src/autoshow/mod.rs`
    (`room_slug`)
  - `crates/lumap-session/src/room/light_fx.rs` (`draws`, `LightFx`, `render`)
  - `crates/lumap-session/src/room.rs` (one arm of `render_room_effect`: 999 lines now)
  - `crates/lumap-app/src/editor/panels/steps/room_previews.rs` (`OWN`, the picture)
- An existing test changed: in `camera.rs`, `ALL[11..]` is now `ALL[11..15]`, the same four effects.
- Tests only: `panels/steps/room/tuning.rs`, `ui_tests/room_fx_tests.rs` (both in lumap-app).
- Words: `docs/design/room-effects.md`, `docs/terms.json`, `CHANGELOG.md`,
  `.claude/skills/lumap-show/references/project-format.md`, `todo/five-generative-room-effects.md`.
- To regenerate with `cargo xtask docs`: `docs/reference/glossary.md` and the pages of `site/docs`.

## Tests written (name, and the exact command that runs them)

`cargo test -p lumap-vision wind_tunnel` (with `WindTunnel` missing none of these compile; what each
would catch is in brackets):

- `the_same_seed_gives_the_same_smoke_and_another_seed_other_smoke` (a seed that is not used)
- `the_air_parts_round_a_thing_fast_past_its_sides_and_slow_behind_it` (wind that ignores the scan:
  it is 1, 0 everywhere)
- `eddies_leave_one_side_of_a_thing_and_then_the_other` (no eddies: nothing up or down behind the box)
- `smoke_streams_past_the_box_on_both_sides_and_never_over_it` (smoke through things)
- `a_corner_of_the_room_does_not_stop_the_wind_but_a_thing_on_it_still_parts_it` (the height rule)
- `it_starts_from_black_with_one_streak_and_the_rest_come_after` (no way in)
- `nothing_flashes_whatever_the_speed_the_music_and_the_camera_do` (see below)
- `it_is_never_near_white_and_dimmer_on_a_pale_wall` (see below)
- `people_and_clutter_stay_dark_and_an_empty_room_is_as_calm_as_no_camera` (light on people)
- `a_press_and_the_music_blow_harder_and_speed_0_holds_the_wind` (gusts, a clock that is no number)
- `a_frame_with_nothing_in_it_is_drawn_without_a_word` (a division by an empty picture)

`cargo test -p lumap-core the_wind_tunnel_runs_from_the_scan` (its name in a file, what it answers to)

`cargo test -p lumap-session --lib room::` runs the new
`the_wind_blows_with_no_scan_and_never_flashes_at_any_speed_on_any_beat` (it fails if the effect's own
clock is handed to the light in place of real time) and the tests that loop over `RoomEffect::ALL`, which
Wind Tunnel is in by being in the list: `no_room_effect_lights_the_border_of_the_projector_s_light`,
`every_effect_with_a_moment_answers_a_press_and_no_other_does`,
`snow_and_marbles_watch_for_shadows_like_the_shadow_effects_do`. It was added to the list in
`each_light_effect_draws_from_the_scan_at_the_source_size`.

`cargo test -p lumap-app the_wind_tunnel_tile_goes_on_the_wall` (tile, settings, undo) and
`cargo test -p lumap-app every_room_effect_has_a_tile_picture_inside_its_tile`

There was no test that counts flashes or checks the brightest pixel for every room effect, so there was
none to join. How the two were reasoned:

- **Flash.** Each pixel's light follows the smoke through `shown`, which moves by at most `RATE` (0.45
  of full light) a real second. Up and down by a tenth takes 0.2 / 0.45 = 0.44 s in the frame's numbers.
  In the light those give (the sRGB curve, steepest at `PEAK`: 1.32) it takes 0.2 / 0.594 = 0.337 s, just
  over a third of a second. So three a second is out of reach whatever moves the smoke. The test checks
  the pace of every pixel in every frame, and counts swings, at four times the speed, five beats a
  second, and a person who is there every other frame. The counter is itself checked on a blinking light.
- **Brightest pixel.** `most` is 0.66 at most and 0.33 where the photo is pale; smoke, strength and the
  clutter share are each at most 1 and multiply it, and streaks that meet keep the brighter. The test
  runs twenty seconds with a white tint at full intensity on a grey and on a white wall, and also asks
  for some light, so a black picture does not pass.

## To check by hand in the app

- Design > Library, *Room FX*: the tile, its picture and its hover line; press it, press it again.
- Its panel: *Speed*, *Tint*, *Intensity*, *Audio reactivity*, *Big moment now*; no *Place a controller*.
- `cargo run --release -p lumap-session --features test-sandbox --example room_fx_sheets -- <folder> wind_tunnel`
  draws it in the test room and prints the milliseconds a frame. The target is 8 ms. Not measured.

## To check on the real rig

The sheet is `tryout/wind-tunnel-on-the-rig.md`. A person should see: black, then one pale blue streak
from the left, more over eight seconds; smoke that goes over and under each real thing and never across
it; a calmer patch to the right of a lamp with slow curls in it; soft light, no blinking, no white; a gust
on *Big moment now* that is faster and no brighter; with the camera on, no smoke on a person a second after
they step in.

## Least sure of (the specific lines or assumptions most likely not to compile or not to work, and why)

- **A real scan's lines.** `Air::find_things` makes things of every edge the photo shows. In a busy room
  they may join into one thing (smoke only round the outside) or into one as tall as the room (dropped,
  so nothing parts the wind but what stands proud). `SPECK`, `TALL` and `PROUD` are judgement, not measured.
- **Brightness.** The light limit means a streak shows at about 0.3 to 0.4 of full light at speed 1, and
  less at speed 4. That may be faint on a weak projector. Do not raise `RATE` to fix it: raise `TRAIL`.
- **`SWEEPS` and `RELAX`**: 250 sweeps at 1.9 should settle a 160 by 90 grid; reckoned, not timed. It
  runs once per scan, on the source's own thread.
- **Numbers in tests** (1.15 past the side, 0.6 in front, 0.5 behind, 0.1 for the eddies, 60 and 20 for
  the brightest pixel) come from the formulas by hand. If one misses narrowly, look at the wind first.
- **The UI test** takes one undo to be all of a tile's press, and "Wind Tunnel" to be on screen once before it.
- **Tint** is not held to the light's pace: a colour swept by MIDI changes as fast as it is sent.
- **The branch `worktree-agent-acd4528e44497b3b2`** changes the signature of no kit function called here
  (`Drive::step`, `hit`, `strength`, `rgb`, `people_at`, `unit`, `allowed`, `fits`, `Rng`, `swell`,
  `ease_in_out`, `BigMoments`, `nature::away`). It adds `Drive::real_dt`; every `Drive` built here ends in
  `..Drive::default()`, so nothing should break. When both are in, drop this effect's fourth argument
  `real_dt` for `drive.real_dt`. It also brings `SteadyMask`: people's shadows are read raw here, which the
  light limit makes safe but not steady, so the wind may twitch round a flickering shadow.
- `room.rs` is at 999 lines: another branch that adds two lines there breaks the 1000 limit.

## Left on the to-do

- `five-generative-room-effects`: Slime Roads, Turing Skin, Coral Edge, The Room Bends.
- `wind-tunnel-direction-and-way-out`: the wind's direction, a *New pattern* button, fading out over 2 s
  when it is taken off, and the frame time. The first two need new fields in the show file, so they are
  not for writing first.

## Second reading 2026-12-22

By an agent that did not write the change. Nothing was compiled or run in Rust. The wind, the smoke and
the light were ported to Python (not in the repository); every "model" number is from that port.

**The flash argument.** A flash needs a place to go up and down by a tenth of full light. At 0.45 a second
that takes 0.2 / 0.45 = 0.444 s in the frame's numbers, and at `PEAK`, where the sRGB curve is steepest
(2.4 / 1.055 x ((0.66 + 0.055) / 1.055)^1.4 = 1.32), 0.2 / 0.594 = 0.337 s in light: 2.97 a second. A front that
sweeps the wall is covered: if every pixel keeps to the pace so does any sum of them, so the whole wall
rising together is no faster than one pixel. Real time is what counts, so speed 2 or 4 changes nothing; a
frame of 0.1 s moves 0.045 and one of 1 s no more; a clock that stops, goes back or is no number moves 0.

Its weakest point: a flicker of *less* than a tenth is not held. At 5 a second it can be 4.5 % of full, on
the whole wall at once if the intensity is swept that fast. The usual rule does not count that as a flash.
D7 counts "rises": the lead says whether faint ones count.

**Every path**

- *Tint* was not held: from black to white and back it jumped 49 of 255 in one frame in the model. **Fixed**:
  the tint moves by at most 0.3 a second and what it uses is taken off the smoke's 0.45, so tint times alpha
  keeps the one limit (3.3 of 255 a frame in the model). Intensity and the tint's alpha were held already.
- *First frame* and *on and off quickly*: always from black, with two seconds of easing. A tenth of light takes
  over half a second to come, so pressing the tile fast stays under two a second.
- *Two on one wall* could reach about 3.5 a second as two layers, more with a layer set to Add. **Fixed**: those
  drawn for one projector within half a second share the light and the pace (`Wind::share`).
- *Not this effect's to hold*: a layer hidden, faded or cut by a cue, and Blackout pressed again and again,
  show the finished picture at once. So does another effect on the same wall. That is the limiter at the output
  (D7), which does not exist yet.

**Brightness.** 0.66 at most, 0.33 on a pale wall, also for two together. What is under it adds to it. The
fall-off at the border only takes away.

**People** (D1)

- The mask is the shadow a person casts, seen by the camera and carried through the scan
  (`shadows::from_camera`), so it is the pixels that hit them. It is only asked for with *Live camera reaction*
  on, which is off by default. Off, smoke crosses people: lumap does not look.
- **It does not fail towards dark.** No picture, no scan or no map for that camera: an empty mask, and light on
  people. A camera that stopped: the last mask stays for ever, dark where they *were*. And with nothing but this
  effect on a dark wall the camera is told to expect black, so no shadow can be found there. All the effects the
  camera only adds to have this. It is `camera-finds-nobody-on-a-dark-wall`, not fixed here.
- **Fixed**: light took 1.5 s to leave a person. It now goes in a quarter of a second and stays out for 0.6 s
  after the mask last showed them, so a mask that flickers cannot light them between two updates or blink
  (0.6 + 0.17 s a round: under two a second). Smoke that drifts on to a masked person is never lit. Somebody who
  moves is lit at their leading edge until the camera's next picture.

**How it ends.** A cut to whatever is under it. To black that is a fall. To a bright picture it is one sudden
rise. The two-second way out is on the to-do.

**The changed test.** `ALL[11..]` said the list ends with the four nature effects, and that each uses a controller
and the scan's features. Wind Tunnel uses neither, so it does not belong there: `[11..15]` is right and weakens
nothing about the four. Its own test now pins `ALL[15..]`, so the next effect has to be placed too.

**Its flash and brightness tests** measure colour times alpha of the effect's finished frame, before the layers and
the output. The session test measures it after the border's fall-off. The pace check fails without the limiter
(155 of 255 in one frame in the model, 4 with it). The *count* of flashes does not: it stays at 2 without it, so do
not lean on it. It now counts in light as well. No all-effects flash test for room effects is in this tree; the
one in `lumap-sources` is for generators.

**`room.rs`** is at 994 lines, five fewer than before this change was fixed and four fewer than the base. The nine
names that did nothing are one arm, which fails a debug build when an effect is drawn by nobody.

**Read as the compiler and found right**: every name and type in both new files, the exhaustive matches
(`label`, `default_color`, `blurb`, `uses_live_camera_bonus`, `uses_audio`, `uses_controller`, `scan_tags`,
`room_slug`, `render_room_effect`), the tests that loop over `RoomEffect::ALL`, and the UI test's two undos (the tile is
one `edit_named`, the tick box one edit). The model agrees with every number in the writer's tests.

**A busy scan and a weak projector.** In the model 150 random lines on a wall left 15 % of it solid with wakes,
not one big thing, but a real shelf of clutter may close up: a person would see a still dark shape and smoke only
round its outside. A streak's head gives about 12 % of full light at the default intensity and its tail far
less; the wall as a whole gets under 1 %. In a dark room that is thin smoke. With a lamp on, or on a weak
projector, it may not show. Both are under "To check on the real rig" below.

**To check on the real rig, added**

- A cluttered shelf: does it become one big dark shape? Send the scan.
- The weakest projector, dark and with a lamp on: can the smoke be seen from the sofa?
- *Live camera reaction* with a picture under the smoke and with none: does it find you?
- *Tint* dragged about, and two Wind Tunnels on one wall: nothing jumps, and two are no brighter than one.

**Not decided by reading**: the frame time (the light's loop now also counts down a number a pixel), the look, and
whether 0.6 s is long enough for a phone camera that sends few pictures. The fixes were written by the second
reader, so nobody else has read them.

**For the lane**, in this order:

1. `cargo check -p lumap-core -p lumap-vision -p lumap-session --all-features --all-targets`
2. `cargo nextest run -p lumap-vision --all-features -E 'test(/wind_tunnel/)'`
3. `cargo nextest run -p lumap-core --all-features -E 'test(/project::camera|occasions|autoshow/)'`
4. `cargo nextest run -p lumap-session --all-features -E 'test(/room::/)'`
5. `cargo nextest run -p lumap-app --all-features -E 'test(/room_fx_tests|room_previews|tuning/)'`
6. `cargo clippy --workspace --all-features --all-targets -- -D warnings`, then `cargo xtask docs`

Most likely to fail to compile: `follow_tint` and the borrow of `kept_off` in `show` (`wind_tunnel.rs`); the closures
over tuples in `Wind::share` (`light_fx.rs`); the closures `lights` and `is_red` in `wind_tunnel_tests.rs`.

With the Tesla arcs branch (`worktree-agent-a84f8290395d12e95`): both add the same `LiveSignals::at`; here
`moments.rs` fills it, there `room.rs` does, and one of the two can go. Expect conflicts in `light_fx.rs` (the
imports, `render`).
