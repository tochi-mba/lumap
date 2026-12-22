# looks-sharp-and-unstretched: tall scenes are fitted to their place, not stretched, and three looks share a bounded glow

Written 2026-12-22 by reading only. Nothing here was built, run or looked at. The change moves
light on a wall, so it needs a reviewer who did not write it as well as the flash tests.

What the to-do said, checked against the source: 256 pixels enlarged 5.6 times (341 across on a
1920 wall) is true; a 256x456 scene stretched 3.2 times too wide on 16:9 is true (`size_for` gave a
tall scene its own size whatever the place, and a surface's default fit stretches). "One glow for
every look" is not possible as written: the wall tests hold many looks to black gaps, so three
have it. Drawing at 512 was not done: the lead's note makes it wait for a measured cost.

**What a frame costs, counted from the loops, not timed.**

| Drawn | Before | Now |
|---|---|---|
| Tall scene on a place of its own shape, or place not known | 116,736 px of scene (256x456) | the same, the same path |
| Tall scene on a 16:9 wall | 116,736 px of scene | the same scene pixels; one read of them into 7,296 cells; 8 passes over those cells; 369,816 px laid (811x456), copies in the middle and up to about 200,000 four-cell mixes at the sides, shared by up to 4 threads |
| The same, uploaded each frame | 0.47 MB | 1.48 MB (3.3 MB on a 4:1 strip, the most) |
| Edge chase, Laser lissajous, Hearth embers | 65,536 px of look | the same; one read of them into 4,096 cells; 8 passes over those cells; then only the 4x4 blocks the glow reaches |
| Every other look | | nothing added but one `match` |

So the scene's own arithmetic, the dear part, is not multiplied, and the glow is one light pass
plus the lit blocks, on one thread. Edge chase is so cheap that the glow may be a large share of
its time all the same: `generator_costs` prints the glow alone and the fitted scene, so read those.

## Files changed

- `crates/lumap-sources/src/generator/glow.rs` (new): the glow, and `Quarter`, the small soft picture.
- `crates/lumap-sources/src/generator/fitted.rs` (new): how a tall scene meets its place.
- `crates/lumap-sources/src/generator/mod.rs`: `size_for`, one line each in `render_sized` and `moving`, two `mod` lines, one test.
- `crates/lumap-sources/src/generator/scratch.rs`: a thread keeps two spare frames' bytes, not one.
- `crates/lumap-sources/src/generator/canvas.rs`: `dither` is `pub(super)`.
- `crates/lumap-sources/src/generator/helpers.rs`: two more lines in the ignored cost print.
- `crates/lumap-sources/src/generator/wall_tests.rs`: one test changed.
- `crates/lumap-app/src/editor/panels/steps/content_previews.rs` (outside the generator folder): the comment and the test of `preview_size`; its code is as it was.
- `docs/design/looks.md`, `CHANGELOG.md`, the to-do. `site/docs` needs `cargo xtask docs`.

## Tests written (name, and the exact command that runs them)

`cargo test -p lumap-sources generator::` runs all of these and the ones that must stay green.

New, in `generator::glow::tests` (fail without `glow.rs`):
- `the_glow_lights_the_dark_beside_a_light_and_leaves_black_black`: without the glow the pixel beside the square is black.
- `a_glowing_look_is_itself_with_a_faint_light_in_its_dark_and_no_more`: compares each look as its module draws it with what `render_sized` and `render_live` give; without the two lines in `mod.rs` no pixel is lifted. Also holds every lifted part to 80 of 255 and the border unchanged.
- `nothing_that_can_flash_glows_and_the_glow_is_too_faint_to_be_a_flash`: fails if a flashing kind is added or `MOST` is raised past a tenth of full light.
- `a_small_picture_is_the_mean_of_its_pixels_to_the_last_row`: fails if a part cell is divided by 16.

New, in `generator::fitted::tests` (fail without `fitted.rs`):
- `a_picture_takes_the_shape_of_its_place_with_the_art_at_its_own_size`
- `on_a_wide_wall_the_art_is_whole_and_round_with_soft_sides_that_mirror_it`: drawn straight on the wide canvas, the disc is 3.2 times as wide as tall.
- `a_tall_slot_shows_the_art_whole_with_its_reflection_above_and_below`
- `a_place_near_the_arts_shape_cuts_it_and_ends_softly`
- `a_kind_that_takes_any_shape_is_drawn_straight_on_its_canvas`
- `a_fitted_scene_draws_into_the_same_bytes_again`: with one spare in `scratch.rs` a new buffer is made every frame.

Changed, because the old picture was the fault (each asserted that a tall scene ignores the wall):
- `generator::tests::a_generator_takes_the_shape_of_its_place_and_a_tall_photograph_is_fitted_to_it` (was `..._keeps_its_own`).
- `generator::wall_tests::a_scene_from_a_tall_photograph_is_drawn_tall`: all fourteen scenes, through `GeneratorSource`, are pixel for pixel the same in the middle of a 16:9 wall.
- `a_look_preview_takes_the_shape_it_is_shown_in_and_so_does_a_tall_photograph`: `cargo test -p lumap-app a_look_preview_takes_the_shape`.

Must stay green, and the ones to watch: `generator::flash_tests`, `no_look_jumps_where_its_loop_comes_round`,
`the_embers_smoulder_low_and_their_sparks_die_dark`, `each_lights_something_and_ends_in_black_at_any_shape`,
`no_generator_costs_many_times_what_the_others_do`.

Costs, before (the commit below this one) and after, in release; paste both tables here:
`cargo test --release -p lumap-sources -- --ignored --nocapture generator_costs`

**Golden images.** One case draws a look this changes: `tests/golden/cases/looks.lumap.toml`
(Edge chase; the other thirteen in it have no glow, and no case shows a tall scene).
1. `WGPU_BACKEND=vulkan LUMAP_REQUIRE_GPU=1 cargo test -p lumap-render --test golden`: expect only `software_matches_goldens`, only `looks.main`, and only the Edge chase tile. Read `tests/golden/looks.main.diff.png`. A difference in any other tile or case is a fault: stop.
2. `UPDATE_GOLDENS=1 cargo test -p lumap-render --test golden software_matches_goldens`, then look at `tests/golden/looks.main.png` and commit it. It is legitimate because the glow round Edge chase's light is what this change is for, and it is drawn before either renderer sees the picture.
3. `gpu_matches_software_oracle` must pass without any change. Also `cargo test -p lumap-render --test parity_all_content` (every scene on both renderers, with the larger fitted pictures).

## To check by hand in the app

- Library, *Looks*: a tall scene's tile (*Neon subway portal*) now fills its box with soft sides. Names and places are as they were.
- *Neon subway portal*, *Kyoto rain window* and *Cathedral corridor* on a full wall and on a door-shaped surface: whole or trimmed, no dark line where the reflection starts, no hard end. On the wide wall ask whether the reflection reads as light on the wall or as a second picture; `SIDES` in `fitted.rs` is its brightness.
- Drag a corner of a surface with a tall scene slowly through the point where it goes from trimmed to whole: the picture changes there in one step.
- The first-light page and the welcome card draw *Astrolabe vault* and others through `render_sized`: look at both.
- A tall scene on a wide wall, *Transform*, *Picture shape*: *Fill* covers the wall with the middle third of the scene, *Whole picture* shows all of it with soft sides, *Stretch* pulls it, Undo brings the automatic one back.
- Pictures to make again, looked at and committed:
  - `cargo test -p lumap-sources -- --ignored render_look_previews` writes `docs/images/looks/*.png`; of the committed ones only `edge-chase.png` (used in `README.md`) should change. It writes every look: do not commit the ones the repository does not have.
  - `cargo test -p lumap-app -- --ignored render_doc_screenshots` writes many; commit only `docs/images/welcome.png` and its copy `site/images/welcome.png` (see the second reading).
  - `cargo xtask docs` for `site/docs/design/looks.html` and the search file.

## To check on the real rig

- *Laser lissajous* and *Edge chase* in a dark room, still and with music: the glow is a faint light beside the lines, not a grey haze, and nothing pulses.
- *Abyssal hallway* on the real door, and on the whole wall: straight lines, no stretch, soft sides.
- The status while a tall scene is on the whole wall: no missed pictures it did not have before.

## Least sure of

- The numbers I chose without seeing a picture: `GAIN` 6, `MOST` 80, `FROM` 96 (`glow.rs`); `SIDES` 0.55, the 0.06 lip, the blur (`fitted.rs`).
- `flash_tests` with the glow: by itself it is under a tenth of full light, but added to a look already near the limit it could tip a place over. The three have no flash rate listed, and nobody measured them with it.
- `no_generator_costs_many_times_what_the_others_do` is timed at `opt-level = 1`, where the glow's loops are slower against the rest.
- `every_generator_is_deterministic_and_consistent` draws a tall scene in 32x32, now an 18x32 scene with sides. I expect it still to differ between two moments.
- Borrowing: `Fitted::new` borrows `art` in the closure for `soft` and moves it in the struct literal after; `lay_in` passes `&mut Frame` to `Quarter::of`, which takes `&Frame`.
- `size` and `art_size` in `fitted.rs` decide cut or whole from the exact shape and from the rounded size. Right at 1.35 they could disagree: the scene is then whole and slightly smaller, not broken.
- The graphics-card crew compares each look's shader with the processor's picture. For Edge chase, Laser and Embers the reference now has the glow; `looks::render` and `architectural::render` are the picture without it.
- I did not time the larger upload, nor read how the renderer reuses a texture when a source changes size.

## Left on the to-do

Drawing at 512 or more once the cost is measured (or on the graphics card), the glow for more looks
one at a time, and an *Automatic* choice in *Picture shape*.

## Second reading 2026-12-22

By an agent that did not write it. Read against the source; nothing was compiled or run. The
numbers below come from a port of `glow.rs`, `fitted.rs`, the three glowing looks and the count in
`flash_tests.rs` to Python: they say what the arithmetic does, not that the Rust does it.
Verdict: ready for the lane, with the fixes below.

**1. The glow.**
- *Only darker pixels, never over 80.* The one write is `part.max(80 * g / (g + 1) + dither)`. The
  first half is under 80 and the dither under half a step, so it rounds to 80 at most, and `max`
  leaves a brighter part as it was. The port checked every part of 1,620 frames.
- *A frame by hand.* A white square of 8 pixels on black at 128x128: 40 of 255 three pixels from
  it, 20 at seven pixels, 0 at fifteen. The square stays 255.
- *White.* Inside the picture it cannot add up to white. On the wall it can add: all three looks
  come with *Brighten (add)*, so the glow is added to what lies under their surface. The brightest
  glow seen was 56 of 255 (66 on the tiny 32x32 test picture), so it takes something already at 199
  or more to white, and only beside a line whose own 255 does that anyway.
- *Flash.* The rule: a place (a 64th of the picture) changes by 0.1 of full light, a quarter of the
  places do it, more than three times a second. A place wholly at the glow's limit gives 0.080.
  What was counted, 3 s at 30 a second, without the glow and with it:

| Look, size, speed, music | Flashes a second, a quarter of the picture | In the worst place | Most the glow alone moves a place | Mean light |
|---|---|---|---|---|
| Laser 32x32, speed 10 (the test's own) | 3, 3 | 5, 5 | 0.017 | 0.198, 0.201 |
| Laser 256x256, speed 10 | 0, 0 | 1, 1 | 0.006 | 0.0174, 0.0185 |
| Laser 341x192, speed 1, beats at 195 a minute | 0, 0 | 1, 2 | 0.007 | 0.0216, 0.0229 |
| Laser 341x192, speed 10, beats at 195 | 0, 0 | 2, 2 | 0.008 | 0.0205, 0.0218 |
| Edge chase 256x256, speed 10 | 3, 3 | 3, 3 | 0.008 | 0.0150, 0.0152 |
| Edge chase 341x192, speed 1 | 1, 1 | 1, 1 | 0.009 | 0.0123, 0.0125 |
| Embers 341x192, speed 10, beats at 195 | 0, 0 | 2, 2 | 0.003 | 0.0293, 0.0295 |

  So the glow does follow the sweep, by under a tenth of what counts, and moves no count of the
  rule. Laser and Edge chase already stood **at** the limit of 3 in the test before the glow: a
  higher `GAIN` or `MOST` has no room there.

**2. The mirrored sides.** They are already the blurred dim copy that was asked about: from the
quarter-size picture, at most 0.55 of its bytes, eased to nothing. They begin 16 pixels inside the
art, where its border starts to fade, so there is no black line and no step up. For the eleven
scenes with a photograph, on 16:9: the sides add 11 to 19 % to the art's light, and the wall as a
whole gets 0.36 to 0.49 of the light it got stretched. The brightest side is 112 of 255 (Ukiyo-e).
None of the photographs has text. People: *Neon subway portal* (astronaut), *Clockmaker workshop*
(a woman's face), *Cathedral stained glass* (a couple), *Paper-cut forest* (two small figures). In
the ported pictures of three of them no face can be made out in the sides; the astronaut leaves a
dark helmet-shaped blot. Nothing to change before it is seen on a wall. The three drawn scenes
(*Astrolabe vault*, *Cathedral corridor*, *Kyoto rain window*) were not ported.

**3. A person's choice is kept (fixed here).** Fit does have a "not chosen" value: `Fit::chosen` is
false. `shape.rs` now tells a source the choice with the shape. *Fill* and *Stretch* give the
scene's own picture and the surface cuts or pulls it, with the *Point to keep in view* working;
*Whole* shows all of it with soft sides, also within 1.35; without a choice it is automatic. A cue or
a controller that moves `/surface/<id>/fit` off 0 counts as a choice. Left open:
- The panel shows *Stretch* as picked while it is automatic (on the to-do: *Automatic*).
- A cue that glides from 0 to *Fill* on a tall scene changes its picture once, as it starts.
- One scene on two surfaces has one picture: the largest surface's choice decides it.

**4. Cost.** The one `GpuRenderer` (`lumap-app/src/editor/mod.rs`) uploads a source once for each new
picture (`source_view` in `gpu_draw.rs`), then makes its smaller copies. A generator gives a new
picture every time it is polled, so yes: every frame, for every tall scene shown. At 60 a second that
is 28 MB/s before, 89 now, 200 on a 4:1 strip, each. `slow-looks-are-said-and-eased` will see the
drawing and the fitting (`source_ms` and `late_sources` time `FrameSource::frame`), not the upload.
**The lane must run**, in release,
`cargo test --release -p lumap-sources -- --ignored --nocapture generator_costs`, and refuse the
change if *NeonSubway, fitted to a 16:9 wall* is over 8 ms, or is more than 4 ms over plain
*NeonSubway*, or *the glow alone* is over 1 ms. 8 ms is the lead's number; 4 and 1 are mine. The
fitting costs every tall scene about the same, so add that difference to the slowest of the fourteen
too. On the rig: no missed pictures with one tall scene on the whole wall that had none before.

**5. Goldens and pictures.**
- Golden: `tests/golden/looks.main.png`, its Edge chase tile. No other golden.
- Docs: `docs/images/looks/edge-chase.png`; `docs/images/welcome.png` and `site/images/welcome.png`
  (its card draws *Astrolabe vault* at 320x180, which was stretched). No other image.
- `render_doc_screenshots` also writes `editor.png` and pages under `steps/`. It no longer writes
  `steps/content.png` or `map.png`, which are of an older window. Do not commit those with this.
- `cargo xtask docs` for `site/docs/design/looks.html` and the search file.
- For the crew drawing looks on the graphics card. The processor's picture that is shown now
  differs from the look's own function for: `looks::render` (Edge chase), `architectural::render`
  (Laser lissajous), `hearth::render` (Hearth embers), each with `glow::over` after it; and
  `looks::render` for the fourteen tall scenes, drawn at the art's shape and laid in by
  `fitted::scene`. A shader must be compared either with those functions, without the glow and the
  sides, or do both passes itself. `size_for` now gives a tall scene a wide size.

**6. As compiler and engineer.**
- The two borrows: `Fitted::new` lends `art` to a closure that ends before the struct literal, whose
  last field moves `art` after `reach` is worked out: sound. `Quarter::of(f, ..)` with
  `f: &mut Frame` lends it again as `&Frame` and keeps nothing: sound.
- Tests that loop over every look: `flash_tests` (one), `wall_tests` (the loop seam, the tall list),
  `mod.rs` (deterministic, costs, silence, asked-for shape), `helpers_tests` (two), `glow` (two),
  `looks`, `scenes` and `illusions` (which draw without the fitting), and `parity_all_content`.
- **One was loosened without being touched, and is mended here.** `flash_tests::small` drew every
  look at 32x32. With the fitting, a tall scene there is 18 pixels of scene and 14 of sides, so what
  flashes in it filled just over half the picture it used to. It is now drawn at an eighth of its
  own size (32x57). If it fails there, that is a true finding about the scene.
- The changed tests in `wall_tests.rs`, `mod.rs` and `content_previews.rs` assert more than before.
- `no_generator_costs_many_times_what_the_others_do` draws a tall scene at its own size, so it does
  not see the fitting. Only the printed line does.
- Each new test fails without the change. The numbers in the tests of `glow.rs` and `fitted.rs`
  hold in the port (disc 80 by 80, reflection 108, 22 beside it).

**Fixed:** the choice of Fit (`shape.rs`, `lib.rs`, `source_set.rs`, `mod.rs`, `fitted.rs`), with
`shape::tests::a_tall_scene_fits_itself_until_somebody_chooses_how` through `SourceSet` and
`fitted::tests::what_a_person_chose_for_the_place_is_what_they_get`; `flash_tests::small`; a long
comment line in `scratch.rs`; the guide, the changelog and the to-do.

**For the lane, first:**
1. `cargo check -p lumap-sources --tests && cargo clippy -p lumap-sources --tests -- -D warnings`
2. `cargo test -p lumap-sources generator:: && cargo test -p lumap-sources shape::`
3. `cargo test -p lumap-app a_look_preview_takes_the_shape`

Most likely not to compile: `shape::tell(&mut **src, ..)` and `(&mut *src, ..)` in `source_set.rs`
(a borrow or a lint about it); the lifetimes of `shown_on` in `shape.rs`; the nested `fn drawn` and
its array of `(Fit, (u32, u32))` in the new `shape.rs` test.
