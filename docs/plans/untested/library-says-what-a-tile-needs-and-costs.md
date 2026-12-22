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
- *slow here* on *Last Light*, *Borrow a Colour* or *Dome over Your Mug* that is on, in the narrowest tiles, may touch
  the *on ... now* line.

## Left on the to-do

*Lighter* on the tile, real pictures for the drawn tiles and the check for them, a list of Spout senders, *Make
unique* for looks, where the film kit sits, and remembering what was slow.

## Second reading

2026-12-22, by an agent that did not write it. Read against the source; nothing was built or run
(`rustfmt --check` on the changed files and `todo.py check` only).

**Fixed**

- The date. `season` in `content_looks.rs` reads the computer's clock when `LibraryState::today` is `None`, and only
  `tile_needs_tests.rs` set it. Every other UI test that opens the Library with an empty search on *All* or *Looks*
  would have had one more row on 1 to 14 February, 10 to 31 October and 1 to 26 December, today included. Most
  exposed are those that measure or press by place (`layout_tests`, `library_press_tests`, `text_size_tests`,
  `every_control_tests`), then `content_tests`, `library_menu_tests`, `room_fx_tests`, `looks_tests`,
  `a11y_tests` and the pictures of `render_doc_screenshots`. Now `app()` in `ui_tests/mod.rs`, which every harness
  goes through, sets 1 July 2026, and the copy of that line in `tile_needs_tests.rs` is gone. The three tests that
  call `LumapApp::new` themselves never open the Library.
- `docs/design/library.md` says that *needs music* stays while music plays, because it does.

**Checked**

- Names, signatures, imports, visibility and types of everything the diff calls; no fault found.
- Greyed out or not: the Room FX tiles, the command palette's list and the mark all ask `tile_needs::why_not`. The
  camera words come from `Borrow::no_camera`, `RoomEffect::needs_camera` and `lights_only_shadows` (which `backlit`
  now uses too), the hands words from `hands_missing`, the slow words from `slow_looks` and `slow_words`. No second
  list. Nothing mentions money.
- The marks are the tile's description in the accessibility tree; the painted words are no node, so no lookup by label
  gains a match from them. The tooltip is a label only while a tile is pointed at; no test's search text is in it.
- Colours: the mark is `TEXT` on see-through black, no new accent. The light tiles are pictures of light.
- `content.rs`: this change adds 2 lines (990 to 992). With the other change from the same base (996, so 6 more) it
  comes to 998. `library_menu.rs`: one added line.
- `without_a_camera_only_the_shadow_effects_leave_the_wall_dark` is true as read. With no scan the source is 640 x 360.
  Letters: one every 0.12 s from just above the top at 28 to 72 pixels a second, so the first is wholly in the
  picture within a second and 58 or more pixels down at 3 s. Bouncing light: 36 balls in the air on the first
  step. Marble run: a marble every 0.6 s, falling at 324 pixels a second squared. Snow falls from the first steps.
  Shadow fill and Shadow monsters draw nothing with no shadow and no backdrop.
- `lumap-core`: `near` and `lights_only_shadows` are pure and store nothing. `near` is tested at its edges;
  `lights_only_shadows` is reached only from `lumap-session` tests, one line that the core floor will not notice.
- The heading in `0-16.md` is `## New in 0.16.1`. Nothing here is of the never-written-first class.

**Doubts**

- `tile_needs.rs`, `needs`: *needs music* is said even while music plays. To-do
  `library-needs-music-goes-when-music-plays`.
- `tile_needs.rs`, `slow`: the hover names the look by its id (*look-campfire: about 8 pictures a second*), as the
  status bar already does.
- `site/` is stale until `cargo xtask docs` is run, so `check-site-docs` fails until then.

Verdict: **ready to build**.
