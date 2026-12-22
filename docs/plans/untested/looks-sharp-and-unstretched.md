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
- A surface with a tall scene set to *Fit: Fill* or *Whole*: it now shows the soft sides whichever is chosen (on the to-do).
- Pictures to make again, looked at and committed:
  - `cargo test -p lumap-sources -- --ignored render_look_previews` writes `docs/images/looks/*.png`; of the committed ones only `edge-chase.png` (used in `README.md`) should change. It writes every look: do not commit the ones the repository does not have.
  - `cargo test -p lumap-app -- --ignored render_doc_screenshots` (`docs/images/welcome.png`, `docs/images/steps/content.png`), only if the welcome card or a tile in view changed. `site/images` holds copies.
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
one at a time, and what *Fill* and *Whole* should do on a tall scene.
