# library-says-what-a-tile-needs-and-costs

Written 2026-12-22, not built, not run. Only `rustfmt` has read the code.

A Library tile says on its picture, on hover and to a screen reader what it lacks now (a camera, hand
tracking, a gyro, music) and when what it put on the wall is too slow. The White, warm and Hidden Strip
Lights tiles show their light. In the weeks of a day people decorate for, one button searches for it.

## Files changed

- `crates/lumap-app/src/editor/panels/steps/tile_needs.rs` (new): the words, and `why_not`, the one place that
  says a tile cannot be used.
- `crates/lumap-app/src/editor/panels/steps/tile_pictures.rs` (new): the pictures of the light tiles.
- `crates/lumap-app/src/editor/panels/steps/library_menu.rs`: one line in `attach`, which every tile goes through.
- `crates/lumap-app/src/editor/panels/steps/room.rs`, `library_list.rs`: ask `why_not`; their own copies are gone.
- `crates/lumap-app/src/editor/panels/steps/content_looks.rs`, `content.rs`: the button for the day that is near, and
  `LibraryState::today` for tests.
- `crates/lumap-app/src/editor/panels/steps/content_drop.rs`, `content_previews.rs`: use the new pictures.
- `crates/lumap-core/src/looks/occasions.rs`: `near`. `crates/lumap-core/src/project/camera.rs`:
  `RoomEffect::lights_only_shadows`, which `lumap-session/src/room.rs` (`backlit`) now uses too.
- `crates/lumap-session/src/pace.rs` (`slow_words` is public), `state/ambient.rs` (`month_of_day` is re-exported).
- `CHANGELOG.md`, `docs/design/library.md`, `docs/reference/whats-new/0-16.md`. Site docs not regenerated: run
  `cargo xtask docs`.

## Tests written

- `cargo nextest run -p lumap-app --all-features -E 'test(/tile_needs_tests|tile_pictures/)'`
  - `tiles_say_that_there_is_no_camera_until_there_is_one`
  - `a_tile_that_draws_with_a_controller_says_so_while_it_is_greyed_out`
  - `the_audio_scope_says_it_needs_music_and_a_clock_needs_nothing`
  - `in_december_one_press_finds_what_suits_christmas`
  - `every_light_has_a_lit_picture_of_its_own`
- `cargo nextest run -p lumap-app --all-features -E 'test(/slow_look_tests/)'`:
  `a_slow_look_says_so_on_its_tile_until_it_is_quick_again`
- `cargo nextest run -p lumap-session --all-features -E 'test(/without_a_camera_only_the_shadow_effects/)'`
- `cargo nextest run -p lumap-core -E 'test(/a_day_people_decorate_for/)'`

Neighbours: `cargo nextest run -p lumap-app --all-features -E 'test(/library|content|room_fx|borrow_ring|palette|terms|a11y|every_control|layout|switch/)'`,
`cargo nextest run -p lumap-session --all-features -E 'test(/room::|pace/)'`.

## To check by hand in the app

1. Unplug the camera (or turn it off in lumap): *Shadow fill* and *Paint with light* say *needs a camera*, *Snow
   that settles* says *no camera*. Plug it in: the words go.
2. The words fit the smallest tile, and stay clear of *on ... now*, the scope tag and the *...* button.
3. Put a heavy look up: *slow here* on its tile about a second later. Point at it.
4. The five light tiles look like their light. In December, *Ideas for Christmas*.

## To check on the real rig

- That *no camera* effects really run on the wall with no camera, and look as they should.

## Least sure of

- That it compiles: names and signatures were read, not checked.
- `Editor::borrow.no_camera` is used as "is there a camera". The app sets it every frame for the show's own camera;
  a second camera that watches while the main one is gone is only allowed for with hand paint.
- `Letters`, `Bounce` and `Marble run` light something within three seconds with no scan: read, not seen.
- *Paint with your hand* looks for its model files each frame its section is drawn, as the inspector already does.
- *slow here* is known only while the look is on the wall; nothing is remembered once it is off.
- The button appears by the computer's date, so in its weeks the Library is one row longer in every other UI test.
- *slow here* on *Last Light*, *Borrow a Colour* or *Dome over Your Mug* that is on, in the narrowest tiles, may touch
  the *on ... now* line.

## Left on the to-do

*Lighter* on the tile, real pictures for the drawn tiles and the check for them, a list of Spout senders, *Make
unique* for looks, where the film kit sits, and remembering what was slow.
