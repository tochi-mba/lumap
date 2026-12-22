# The game kit can carry a depth picture and the room's photo

Written 2026-12-22. Not built, not run.

## Files changed

- `crates/lumap-session/src/stage_kit/room_pictures.rs` (new): draws and writes `depth.png` and
  `room.jpg`, says why one cannot be made, and `Editor::kit_room_scans`.
- `crates/lumap-session/src/stage_kit/mod.rs`: `write_game_kit_with` takes the scans;
  `write_game_kit` keeps its signature (`cli.rs` calls it) and passes none.
- `crates/lumap-session/src/stage_kit/packs.rs`: `KitPacks::room_depth` and `room_photo`, false in
  `ALL` and `NONE`; two lines of the kit's README.
- `crates/lumap-session/src/stage_kit/film_kit.rs`: `surface_corners_vec2` is `pub(super)`.
- `crates/lumap-session/src/state/game_dev.rs` and `game_dev_tests.rs`: the export and its status.
- `crates/lumap-app/src/editor/panels/steps/game_kit.rs`: the two boxes and the question.
- `crates/lumap-app/src/editor/ui_tests/game_tests.rs`
- `docs/developers/game-kit.md`

## Tests written

- `the_kit_holds_the_depth_and_the_photo_only_when_asked`
- `a_picture_that_cannot_be_made_says_why_and_nothing_is_written`
- `a_game_with_one_surface_to_itself_gets_that_surface_corner_to_corner`
  - `cargo nextest run -p lumap-session room_pictures`
- `a_picture_of_the_room_goes_into_the_kit_only_when_asked_and_the_status_says_so`
  - `cargo nextest run -p lumap-session a_picture_of_the_room_goes_into_the_kit`
- `the_photo_of_the_room_is_asked_about_and_no_leaves_it_out_of_the_kit`
  - `cargo nextest run -p lumap-app the_photo_of_the_room_is_asked_about`

## To check by hand in the app

- Interactive, For game developers, Export Complete Game Kit...: with no scan both boxes are grey
  and the line under them says "Scan the room first".
- With a scan, tick the photo and export: the question shows, Enter leaves the photo out, Tab
  reaches *Put it in*. Escape closes the dialog, and it opens again with both boxes off.
- The dialog still fits on a small laptop screen with the two boxes and the question.
- The status line ends with what went in.

## To check on the real rig

- With two cameras: `depth.png` laid under the game's picture, the grey of a shelf falls on the
  shelf, and a thing nearer the viewer is brighter.
- How long the export takes on a 4K stage; it runs on the window's thread, as the baked warps do.

## Least sure of

- That `no.request_focus()` on the first frame of the question holds against the modal's own focus
  handling; the UI test looks at it.
- That `room.jpg` at the encoder's own quality keeps the colours within the test's wide limits.
- The depth in the tests is a room built by hand as a `StereoRoom`, not one worked out from two
  drawn cameras: `stereo_pose` has its own tests, and nothing here could be run to see whether a
  drawn room gives it enough.

## Left on the to-do

- Depth from a walkaround (one camera at two spots). It is known only to the walkaround panel
  (`WalkDepth` in `panels/scan/walkaround_ui.rs`, a held file), not to `ScanData`.
- "Game kit saved to ..." on the Game card does not say what went in; the status line does.
- `docs/ordinary-names.txt` is held by another crew. It may need these labels:
  `A depth picture of the room`, `The photo of the room`,
  `Put the photo of your room in the kit?`, `Put it in`.
- `cargo xtask docs` has to write the site's page again.

## Changelog line

- The Complete Game Kit can hold a depth picture of the room and, after asking you each time, its photo; both are off until you tick them.
